//! Synchronisation de la base locale avec le serveur DBB.
//!
//! Chaque fiche modifiée ici est marquée `dirty` jusqu'à ce que le serveur l'ait reçue, et la base
//! garde à côté la version que le serveur connaît. Une fiche reçue du serveur remplace la nôtre. Si
//! la nôtre a changé aussi, les deux modifications sont réunies ; et si elles portent sur les mêmes
//! lignes, la plus récente gagne et l'autre est gardée dans une fiche à part.

use dbb_types::{
    cut, merge_entries, normalize_tags, tf, EntryInput, EntryKind, SyncEntry, TITLE_MAX_CHARS,
};
use rusqlite::{params, OptionalExtension, Row};

use crate::{now_ms, split_tags, without_nul, Result, Store};

/// Le serveur accepte 32 Mo par envoi. Écrit en JSON, un texte prend un peu plus de place.
const MOST_BYTES: usize = 8 * 1024 * 1024;

/// Les fiches qui attendent de partir, les plus anciennes d'abord.
const PENDING: &str = "SELECT id, kind, title, body, tags, created_at, updated_at, deleted_at
     FROM entries
     WHERE dirty = 1
     ORDER BY updated_at, pk";

impl Store {
    /// Fiches modifiées ici depuis le dernier envoi, suppressions comprises, les plus
    /// anciennes d'abord : `limit` au plus, et pas plus qu'un envoi ne peut en porter.
    ///
    /// Le serveur refuse tout un envoi pour une seule fiche trop longue. Celle-là reste donc ici (voir
    /// [`Store::stuck_entry`]), ou part raccourcie si elle est supprimée : il ne s'agit plus que de
    /// l'annoncer.
    pub fn pending_changes(&self, limit: usize) -> Result<Vec<SyncEntry>> {
        let mut stmt = self.conn.prepare_cached(PENDING)?;
        let mut rows = stmt.query([])?;
        let mut changes: Vec<SyncEntry> = Vec::new();
        let mut bytes = 0;
        while changes.len() < limit {
            let Some(row) = rows.next()? else { break };
            let mut entry = sync_entry_from_row(row)?;
            if entry.problem().is_some() {
                if entry.deleted_at.is_none() {
                    continue;
                }
                entry = entry.shortened();
            }
            bytes += entry.title.len() + entry.body.len();
            if bytes > MOST_BYTES && !changes.is_empty() {
                break;
            }
            changes.push(entry);
        }
        Ok(changes)
    }

    /// Une fiche que le serveur refuserait, et pourquoi. Elle attend sur cet ordinateur qu'on la
    /// corrige, sans retenir les autres.
    pub fn stuck_entry(&self) -> Result<Option<(SyncEntry, &'static str)>> {
        let mut stmt = self.conn.prepare_cached(PENDING)?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let entry = sync_entry_from_row(row)?;
            if let Some(problem) = entry.problem().filter(|_| entry.deleted_at.is_none()) {
                return Ok(Some((entry, problem)));
            }
        }
        Ok(None)
    }

    /// Nombre de fiches modifiées ici et pas encore envoyées.
    pub fn pending_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM entries WHERE dirty = 1", [], |row| {
                row.get(0)
            })?)
    }

    /// Le serveur a reçu ces fiches : elles ne sont plus à envoyer, sauf celles modifiées
    /// pendant l'échange.
    pub fn mark_sent(&self, entries: &[SyncEntry]) -> Result<()> {
        let tx = self.write()?;
        {
            let mut stmt = tx
                .prepare_cached("UPDATE entries SET dirty = 0 WHERE id = ?1 AND updated_at = ?2")?;
            for entry in entries {
                stmt.execute(params![entry.id, entry.updated_at])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Applique une fiche reçue du serveur. Renvoie vrai si la base locale a changé.
    pub fn apply_remote(&self, entry: &SyncEntry) -> Result<bool> {
        // D'un bloc : DBB arrêté au milieu ne perd aucune des deux versions.
        let tx = self.write()?;
        let changed = self.apply(entry)?;
        tx.commit()?;
        Ok(changed)
    }

    fn apply(&self, entry: &SyncEntry) -> Result<bool> {
        let Some((local, dirty)) = self.local_version(&entry.id)? else {
            // Une suppression d'une fiche jamais vue ici : rien à faire.
            if entry.deleted_at.is_some() {
                return Ok(false);
            }
            self.conn.execute(
                "INSERT INTO entries (id, kind, title, body, created_at, updated_at, dirty)
                 VALUES (?1, '', '', '', 0, 0, 0)",
                [&entry.id],
            )?;
            self.write_version(entry, false)?;
            return Ok(true);
        };
        // Même version : c'est le retour de ce qu'on vient d'envoyer.
        if local.updated_at == entry.updated_at {
            self.conn.execute(
                "UPDATE entries SET dirty = 0 WHERE id = ?1 AND updated_at = ?2",
                params![entry.id, local.updated_at],
            )?;
            return Ok(false);
        }
        if let Some(base) = self.base(&entry.id)?.filter(|_| dirty) {
            return self.reconcile(&base, &local, entry);
        }
        // La copie locale est plus récente : elle sera envoyée au prochain échange.
        if local.updated_at > entry.updated_at {
            return Ok(false);
        }
        self.write_version(entry, false)?;
        Ok(true)
    }

    /// La fiche a changé ici et ailleurs depuis `base`. Renvoie vrai si la base locale a changé.
    fn reconcile(&self, base: &EntryInput, local: &SyncEntry, remote: &SyncEntry) -> Result<bool> {
        let ours_last = local.updated_at > remote.updated_at;
        let after_both = local.updated_at.max(remote.updated_at) + 1;
        // Effacée pour de bon d'un côté, alors que l'autre l'a restaurée ou modifiée : on garde la
        // fiche.
        if erased(local) && remote.deleted_at.is_none() {
            self.write_version(remote, false)?;
            return Ok(true);
        }
        if erased(remote) && local.deleted_at.is_none() {
            self.remember_base(remote)?;
            self.conn.execute(
                "UPDATE entries SET updated_at = ?2 WHERE id = ?1",
                params![local.id, after_both],
            )?;
            return Ok(false);
        }

        let (ours, theirs) = (content(local), content(remote));
        let (mut merged, body) = merge_entries(base, &ours, &theirs, ours_last);
        let last = if ours_last { local } else { remote };
        // Les mêmes lignes ont changé des deux côtés : personne n'est là pour choisir. La version la
        // plus récente reste, l'autre est gardée à part.
        let mut apart = None;
        if body.overlap && !erased(local) && !erased(remote) {
            merged.body = content(last).body;
            apart = Some(if ours_last { &theirs } else { &ours });
        }
        let merged = SyncEntry {
            kind: merged.kind,
            title: merged.title,
            body: merged.body,
            tags: merged.tags,
            deleted_at: last.deleted_at,
            ..remote.clone()
        };
        let deletions_agree =
            |other: &SyncEntry| merged.deleted_at.is_some() == other.deleted_at.is_some();
        let ours_changes = content(&merged) != ours || !deletions_agree(local);
        if content(&merged) == theirs && deletions_agree(remote) {
            // L'autre version contient déjà tout ce qu'on avait écrit.
            self.write_version(remote, false)?;
        } else {
            let updated_at = if ours_changes || !ours_last {
                after_both
            } else {
                local.updated_at
            };
            let merged = SyncEntry {
                updated_at,
                ..merged
            };
            self.write_version(&merged, true)?;
            self.remember_base(remote)?;
        }
        if let Some(other) = apart.filter(|_| last.deleted_at.is_none()) {
            self.put(EntryInput {
                id: None,
                title: tf!(
                    "{title} (autre version)",
                    "{title} (other version)",
                    title = cut(&other.title, TITLE_MAX_CHARS - 50)
                ),
                ..other.clone()
            })?;
            return Ok(true);
        }
        Ok(ours_changes)
    }

    /// Une fiche de la base, même supprimée, et si elle attend de partir au serveur.
    pub(crate) fn local_version(&self, id: &str) -> Result<Option<(SyncEntry, bool)>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kind, title, body, tags, created_at, updated_at, deleted_at, dirty
             FROM entries
             WHERE id = ?1",
        )?;
        let version = stmt.query_row([id], |row| Ok((sync_entry_from_row(row)?, row.get(8)?)));
        Ok(version.optional()?)
    }

    /// Remplace une fiche de la base. `dirty` : cette version reste à envoyer.
    fn write_version(&self, entry: &SyncEntry, dirty: bool) -> Result<()> {
        let before = self.local_version(&entry.id)?;
        let deleted_here = before.and_then(|(local, dirty)| local.deleted_at.filter(|_| dirty));
        match (deleted_here, entry.deleted_at) {
            // Supprimée ailleurs, peut-être par un DBB qui ne connaît pas les sources.
            (_, Some(deleted_at)) => self.delete_sources_of(&entry.id, deleted_at)?,
            // Sa suppression d'ici est annulée, celle de ses sources aussi.
            (Some(deleted_at), None) => self.restore_sources_of(&entry.id, deleted_at, now_ms())?,
            (None, None) => {}
        }
        self.conn.execute(
            "UPDATE entries
             SET kind = ?2, title = ?3, body = ?4, tags = ?5, created_at = ?6, updated_at = ?7,
                 deleted_at = ?8, dirty = ?9
             WHERE id = ?1",
            params![
                entry.id,
                entry.kind.as_str(),
                entry.title,
                entry.body,
                normalize_tags(&entry.tags).join(" "),
                entry.created_at,
                entry.updated_at,
                entry.deleted_at,
                dirty,
            ],
        )?;
        Ok(())
    }

    /// Ce que le serveur connaît d'une fiche modifiée ici. Rien s'il ne l'a jamais reçue.
    fn base(&self, id: &str) -> Result<Option<EntryInput>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT entry_id, kind, title, body, tags FROM bases WHERE entry_id = ?1",
        )?;
        let base = stmt.query_row([id], |row| {
            let kind: String = row.get(1)?;
            let tags: String = row.get(4)?;
            Ok(EntryInput {
                id: row.get(0)?,
                kind: EntryKind::parse(&kind).unwrap_or_default(),
                title: row.get(2)?,
                body: row.get(3)?,
                tags: split_tags(&tags),
            })
        });
        Ok(base.optional()?)
    }

    /// Le serveur connaît maintenant cette version, à partir de laquelle la nôtre a été réunie.
    fn remember_base(&self, known: &SyncEntry) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO bases (entry_id, kind, title, body, tags)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                known.id,
                known.kind.as_str(),
                known.title,
                known.body,
                normalize_tags(&known.tags).join(" "),
            ],
        )?;
        Ok(())
    }

    /// Tout renvoyer au prochain échange, par exemple après la connexion à un autre compte.
    pub fn mark_all_pending(&self) -> Result<()> {
        // Ce que connaissait l'ancien serveur ne dit rien du nouveau.
        self.conn.execute("DELETE FROM bases", [])?;
        self.conn
            .execute("UPDATE entries SET dirty = 1 WHERE deleted_at IS NULL", [])?;
        self.conn
            .execute("UPDATE sources SET dirty = 1 WHERE deleted_at IS NULL", [])?;
        self.conn
            .execute("UPDATE favorites SET dirty = 1 WHERE favorite = 1", [])?;
        Ok(())
    }
}

/// Ce qui se réunit d'une fiche : tout, sauf ses dates.
fn content(entry: &SyncEntry) -> EntryInput {
    EntryInput {
        id: Some(entry.id.clone()),
        kind: entry.kind,
        title: entry.title.clone(),
        body: entry.body.clone(),
        tags: normalize_tags(&entry.tags),
    }
}

/// Effacée de la corbeille : il ne reste que sa date de suppression.
pub(crate) fn erased(entry: &SyncEntry) -> bool {
    entry.deleted_at.is_some() && entry.title.is_empty()
}

fn sync_entry_from_row(row: &Row<'_>) -> rusqlite::Result<SyncEntry> {
    let kind: String = row.get(1)?;
    let tags: String = row.get(4)?;
    // Une fiche écrite par un ancien DBB peut avoir un caractère nul, que le serveur refuse.
    let text = |index| -> rusqlite::Result<String> {
        let text: String = row.get(index)?;
        Ok(without_nul(&text).into_owned())
    };
    Ok(SyncEntry {
        id: row.get(0)?,
        kind: EntryKind::parse(&kind).unwrap_or_default(),
        title: text(2)?,
        body: text(3)?,
        tags: split_tags(&without_nul(&tags)),
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        deleted_at: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use dbb_types::EntryInput;

    use super::*;

    fn store() -> Store {
        Store::open_in_memory().expect("base en mémoire")
    }

    fn save(store: &Store, title: &str) -> String {
        store
            .save(EntryInput {
                id: None,
                kind: EntryKind::Snippet,
                title: title.into(),
                body: "docker ps".into(),
                tags: vec!["docker".into()],
            })
            .unwrap()
            .id
    }

    fn remote(id: &str, title: &str, updated_at: i64) -> SyncEntry {
        SyncEntry {
            id: id.into(),
            kind: EntryKind::Note,
            title: title.into(),
            body: "venue du serveur".into(),
            tags: vec!["Réseau".into()],
            created_at: 1,
            updated_at,
            deleted_at: None,
        }
    }

    #[test]
    fn local_changes_wait_until_the_server_has_them() {
        let store = store();
        let id = save(&store, "Lister les conteneurs");
        let pending = store.pending_changes(10).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, id);
        assert_eq!(pending[0].tags, vec!["docker"]);
        assert_eq!(store.pending_count().unwrap(), 1);

        store.mark_sent(&pending).unwrap();
        assert_eq!(store.pending_count().unwrap(), 0);

        // Une suppression se synchronise aussi.
        store.delete(&id).unwrap();
        let pending = store.pending_changes(10).unwrap();
        assert!(pending[0].deleted_at.is_some());
    }

    #[test]
    fn an_entry_edited_during_the_exchange_stays_pending() {
        let store = store();
        save(&store, "Avant");
        let mut sent = store.pending_changes(10).unwrap();
        sent[0].updated_at -= 1; // le serveur a reçu une version plus ancienne
        store.mark_sent(&sent).unwrap();
        assert_eq!(store.pending_count().unwrap(), 1);
    }

    #[test]
    fn newer_remote_entries_replace_the_local_copy() {
        let store = store();
        // Nouvelle fiche venue d'un autre ordinateur.
        assert!(store
            .apply_remote(&remote("a", "Depuis le PC du travail", 100))
            .unwrap());
        let entry = store.get("a").unwrap().unwrap();
        assert_eq!(entry.title, "Depuis le PC du travail");
        assert_eq!(entry.tags, vec!["réseau"]);
        assert_eq!(store.pending_count().unwrap(), 0);
        assert_eq!(store.search("travail", 10).unwrap().len(), 1);

        // Plus récente : remplace.
        assert!(store.apply_remote(&remote("a", "Modifiée", 200)).unwrap());
        assert_eq!(store.get("a").unwrap().unwrap().title, "Modifiée");
        // Plus ancienne : ignorée.
        assert!(!store.apply_remote(&remote("a", "Vieille", 150)).unwrap());
        assert_eq!(store.get("a").unwrap().unwrap().title, "Modifiée");
    }

    #[test]
    fn a_newer_local_edit_wins_and_stays_pending() {
        let store = store();
        let id = save(&store, "Modifiée ici");
        let local = store.pending_changes(1).unwrap().remove(0);
        assert!(!store
            .apply_remote(&remote(&id, "Plus ancienne", local.updated_at - 10))
            .unwrap());
        assert_eq!(store.get(&id).unwrap().unwrap().title, "Modifiée ici");
        assert_eq!(store.pending_count().unwrap(), 1);
    }

    /// Une fiche que le serveur connaît déjà, telle quelle.
    fn shared(store: &Store, body: &str) -> SyncEntry {
        let entry = SyncEntry {
            body: body.into(),
            title: "Nginx".into(),
            ..remote("a", "", 1_000)
        };
        store.apply_remote(&entry).unwrap();
        entry
    }

    fn edit(store: &Store, body: &str) {
        let entry = store.get("a").unwrap().unwrap();
        let input = EntryInput {
            id: Some(entry.id),
            kind: entry.kind,
            title: entry.title,
            body: body.into(),
            tags: entry.tags,
        };
        store.save(input).unwrap();
    }

    fn bases(store: &Store) -> i64 {
        let count = "SELECT count(*) FROM bases";
        store.conn.query_row(count, [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn edits_made_on_two_computers_are_merged() {
        // L'autre modification est plus ancienne que la nôtre, puis plus récente.
        for later in [false, true] {
            let store = store();
            let known = shared(&store, "départ\nfin");
            edit(&store, "départ\nfin\najout du Mac");
            let here = store.get("a").unwrap().unwrap().updated_at;
            let there = if later { here + 5_000 } else { here - 5_000 };
            let other = SyncEntry {
                body: "ajout du PC\ndépart\nfin".into(),
                updated_at: there,
                ..known
            };
            assert!(store.apply_remote(&other).unwrap());
            let merged = store.get("a").unwrap().unwrap();
            assert_eq!(merged.body, "ajout du PC\ndépart\nfin\najout du Mac");
            // Elle part au serveur, qui la prendra : elle est plus récente que les deux.
            assert!(merged.updated_at > here.max(there));
            let pending = store.pending_changes(10).unwrap();
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].body, merged.body);
            assert_eq!(store.count().unwrap(), 1);

            // Une fois reçue par le serveur, il ne reste rien de ces versions.
            assert!(!store.apply_remote(&pending[0]).unwrap());
            assert_eq!((store.pending_count().unwrap(), bases(&store)), (0, 0));
        }
    }

    #[test]
    fn the_same_line_edited_twice_keeps_both_entries() {
        for later in [false, true] {
            let store = store();
            let known = shared(&store, "port 80\nfin");
            edit(&store, "port 8080\nfin");
            let here = store.get("a").unwrap().unwrap().updated_at;
            let other = SyncEntry {
                body: "port 443\nfin".into(),
                updated_at: if later { here + 5_000 } else { here - 5_000 },
                ..known
            };
            assert!(store.apply_remote(&other).unwrap());
            let (last, before) = if later {
                ("443", "8080")
            } else {
                ("8080", "443")
            };
            assert_eq!(
                store.get("a").unwrap().unwrap().body,
                format!("port {last}\nfin")
            );
            let apart = store.search("autre version", 10).unwrap();
            assert_eq!(apart[0].title, "Nginx (autre version)");
            let apart = store.get(&apart[0].id).unwrap().unwrap();
            assert_eq!(apart.body, format!("port {before}\nfin"));
            assert_eq!(apart.tags, vec!["réseau"]);
            assert_eq!(store.count().unwrap(), 2);
            // La fiche mise à part part au serveur. L'autre aussi, sauf si c'est la sienne.
            assert_eq!(store.pending_count().unwrap(), if later { 1 } else { 2 });
        }
    }

    #[test]
    fn the_same_edit_on_both_sides_changes_nothing() {
        let store = store();
        let known = shared(&store, "départ");
        edit(&store, "corrigé");
        let other = SyncEntry {
            body: "corrigé".into(),
            updated_at: store.get("a").unwrap().unwrap().updated_at - 10,
            ..known
        };
        assert!(!store.apply_remote(&other).unwrap());
        assert_eq!(
            (store.count().unwrap(), store.pending_count().unwrap()),
            (1, 0)
        );
    }

    #[test]
    fn an_edit_is_found_back_in_the_trash_of_a_deleted_entry() {
        let store = store();
        let known = shared(&store, "départ");
        edit(&store, "départ\najout du Mac");
        let here = store.get("a").unwrap().unwrap().updated_at;
        let deleted = SyncEntry {
            updated_at: here + 10,
            deleted_at: Some(here + 10),
            ..known.clone()
        };
        assert!(store.apply_remote(&deleted).unwrap());
        assert!(store.get("a").unwrap().is_none());
        assert_eq!(store.restore("a").unwrap().body, "départ\najout du Mac");

        // Supprimée ici avant d'apprendre qu'elle avait changé ailleurs : la corbeille a la
        // dernière version, ici et partout.
        let store = self::store();
        let known = shared(&store, "départ");
        store.delete("a").unwrap();
        let edited = SyncEntry {
            body: "départ\najout du PC".into(),
            updated_at: known.updated_at + 1,
            ..known
        };
        store.apply_remote(&edited).unwrap();
        assert!(store.get("a").unwrap().is_none());
        let pending = store.pending_changes(1).unwrap().remove(0);
        assert!(pending.deleted_at.is_some());
        assert_eq!(pending.body, "départ\najout du PC");
    }

    #[test]
    fn a_deletion_older_than_an_edit_is_undone_with_its_sources() {
        let store = store();
        let known = shared(&store, "départ");
        store
            .add_source("plan", "a", "plan.pdf", 3, &"ab".repeat(32))
            .unwrap();
        store.delete("a").unwrap();
        let edited = SyncEntry {
            body: "modifiée après".into(),
            updated_at: now_ms() + 60_000,
            ..known
        };
        assert!(store.apply_remote(&edited).unwrap());
        assert_eq!(store.get("a").unwrap().unwrap().body, "modifiée après");
        assert_eq!(store.sources("a").unwrap().len(), 1);
    }

    #[test]
    fn an_emptied_trash_never_takes_a_restored_entry_away() {
        // Effacée ici, alors que l'autre ordinateur l'avait restaurée : elle revient.
        let store = store();
        let known = shared(&store, "départ");
        store.delete("a").unwrap();
        store.empty_trash().unwrap();
        let restored = SyncEntry {
            updated_at: known.updated_at + 50,
            ..known.clone()
        };
        assert!(store.apply_remote(&restored).unwrap());
        assert_eq!(store.get("a").unwrap().unwrap().body, "départ");
        assert_eq!(store.pending_count().unwrap(), 0);

        // Effacée là-bas, alors qu'on la modifiait ici : elle reste, et repart au serveur.
        edit(&store, "toujours là");
        let erased = SyncEntry {
            title: String::new(),
            body: String::new(),
            tags: Vec::new(),
            updated_at: now_ms() + 60_000,
            deleted_at: Some(1_500),
            ..known
        };
        assert!(!store.apply_remote(&erased).unwrap());
        let kept = store.pending_changes(10).unwrap();
        assert_eq!(kept[0].body, "toujours là");
        assert!(kept[0].updated_at > erased.updated_at && kept[0].deleted_at.is_none());

        // Sans rien de nouveau ici, elle est effacée aussi.
        store.mark_sent(&kept).unwrap();
        let erased = SyncEntry {
            updated_at: kept[0].updated_at + 1,
            ..erased
        };
        assert!(store.apply_remote(&erased).unwrap());
        assert!(store.get("a").unwrap().is_none() && store.trash().unwrap().is_empty());
    }

    /// Un ordinateur dont l'horloge avance a écrit la dernière version : la nôtre doit quand même
    /// passer après.
    #[test]
    fn an_edit_is_always_newer_than_the_version_it_replaces() {
        let store = store();
        let ahead = now_ms() + 3_600_000;
        store.apply_remote(&remote("a", "Du futur", ahead)).unwrap();
        edit(&store, "corrigée ici");
        assert_eq!(store.get("a").unwrap().unwrap().updated_at, ahead + 1);
        store.delete("a").unwrap();
        assert_eq!(store.pending_changes(1).unwrap()[0].updated_at, ahead + 2);
        assert_eq!(store.restore("a").unwrap().updated_at, ahead + 3);
    }

    #[test]
    fn an_editor_does_not_overwrite_a_version_it_has_not_seen() {
        use dbb_types::SavedEntry;
        let store = store();
        let known = shared(&store, "départ");
        let input = |body: &str| EntryInput {
            id: Some("a".into()),
            title: "Nginx".into(),
            body: body.into(),
            ..EntryInput::default()
        };
        let Ok(SavedEntry::Saved(saved)) = store.save_seen(input("ici"), Some(known.updated_at))
        else {
            panic!("rien n'a changé ailleurs : la fiche devait être enregistrée");
        };
        store.mark_sent(&store.pending_changes(1).unwrap()).unwrap();
        let other = SyncEntry {
            body: "ici\net là-bas".into(),
            updated_at: saved.updated_at + 1,
            ..known
        };
        store.apply_remote(&other).unwrap();
        let refused = store
            .save_seen(input("ici encore"), Some(saved.updated_at))
            .unwrap();
        assert!(matches!(refused, SavedEntry::Changed(entry) if entry.body == "ici\net là-bas"));
        assert_eq!(store.get("a").unwrap().unwrap().body, "ici\net là-bas");
        // Une fois cette version vue, ou pour une nouvelle fiche, rien ne s'y oppose.
        for seen in [Some(other.updated_at), None] {
            let saved = store.save_seen(input("les deux"), seen).unwrap();
            assert!(matches!(saved, SavedEntry::Saved(_)));
        }
    }

    #[test]
    fn the_echo_of_a_sent_entry_clears_it() {
        let store = store();
        save(&store, "Envoyée");
        let sent = store.pending_changes(1).unwrap().remove(0);
        assert!(!store.apply_remote(&sent).unwrap());
        assert_eq!(store.pending_count().unwrap(), 0);
    }

    #[test]
    fn remote_deletions_remove_the_entry_everywhere() {
        let store = store();
        store
            .apply_remote(&remote("a", "À supprimer", 100))
            .unwrap();
        let mut deleted = remote("a", "À supprimer", 200);
        deleted.deleted_at = Some(200);
        assert!(store.apply_remote(&deleted).unwrap());
        assert!(store.get("a").unwrap().is_none());
        assert!(store.search("supprimer", 10).unwrap().is_empty());
        assert_eq!(store.count().unwrap(), 0);

        // Suppression d'une fiche jamais vue ici : ignorée.
        let mut unknown = remote("b", "Inconnue", 300);
        unknown.deleted_at = Some(300);
        assert!(!store.apply_remote(&unknown).unwrap());
    }

    #[test]
    fn switching_account_sends_everything_again() {
        let store = store();
        save(&store, "Une");
        save(&store, "Deux");
        let sent = store.pending_changes(10).unwrap();
        store.mark_sent(&sent).unwrap();
        store.mark_all_pending().unwrap();
        assert_eq!(store.pending_count().unwrap(), 2);
    }

    /// Écrit dans la base ce que l'app refuse maintenant d'enregistrer, comme l'a fait un ancien DBB.
    fn force(store: &Store, id: &str, title: &str, tags: &str) {
        store
            .conn
            .execute(
                "UPDATE entries SET title = ?2, tags = ?3, dirty = 1 WHERE id = ?1",
                params![id, title, tags],
            )
            .unwrap();
    }

    #[test]
    fn an_entry_the_server_refuses_does_not_hold_back_the_others() {
        let store = store();
        let (long, tagged) = (save(&store, "Longue"), save(&store, "Tags"));
        save(&store, "Bonne");
        force(&store, &long, &"é".repeat(600), "");
        force(&store, &tagged, "Tags", &"t".repeat(65));
        let titles = |store: &Store| -> Vec<String> {
            let sent = store.pending_changes(10).unwrap().into_iter();
            sent.map(|entry| entry.title).collect()
        };
        assert_eq!(titles(&store), ["Bonne"]);
        // Même quand un envoi ne prend qu'une fiche.
        assert_eq!(store.pending_changes(1).unwrap().len(), 1);
        assert_eq!(store.stuck_entry().unwrap().unwrap().0.id, long);
        assert_eq!(store.pending_count().unwrap(), 3);

        // Supprimée, elle part quand même : les autres ordinateurs doivent l'apprendre.
        store.delete(&long).unwrap();
        let sent = store.pending_changes(10).unwrap();
        let deleted = sent.iter().find(|entry| entry.id == long).unwrap();
        assert_eq!(deleted.title.chars().count(), TITLE_MAX_CHARS);
        assert!(deleted.deleted_at.is_some() && deleted.problem().is_none());
        assert_eq!(store.stuck_entry().unwrap().unwrap().0.id, tagged);

        // Corrigée, elle part aussi.
        store
            .save(EntryInput {
                id: Some(tagged),
                title: "Tags".into(),
                ..EntryInput::default()
            })
            .unwrap();
        assert!(store.stuck_entry().unwrap().is_none());
        assert_eq!(store.pending_changes(10).unwrap().len(), 3);
    }

    #[test]
    fn a_nul_letter_never_reaches_the_server() {
        let store = store();
        let id = save(&store, "Avant");
        force(&store, &id, "a\0b", "c\0d");
        let sent = store.pending_changes(10).unwrap().remove(0);
        assert_eq!(
            (sent.title.as_str(), &sent.tags[..]),
            ("ab", &["cd".to_string()][..])
        );
        let saved = store
            .save(EntryInput {
                title: "x\0y".into(),
                body: "1\u{0}2".into(),
                ..EntryInput::default()
            })
            .unwrap();
        assert_eq!((saved.title.as_str(), saved.body.as_str()), ("xy", "12"));
    }

    #[test]
    fn an_exchange_stays_under_what_the_server_accepts() {
        let store = store();
        for number in 0..12 {
            store
                .save(EntryInput {
                    title: format!("Journal {number}"),
                    body: "a".repeat(1_000_000),
                    ..EntryInput::default()
                })
                .unwrap();
        }
        let mut sent = 0;
        while store.pending_count().unwrap() > 0 {
            let changes = store.pending_changes(200).unwrap();
            assert!((1..=8).contains(&changes.len()), "{}", changes.len());
            sent += changes.len();
            store.mark_sent(&changes).unwrap();
        }
        assert_eq!(sent, 12);
    }
}
