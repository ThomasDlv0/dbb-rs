//! Synchronisation de la base locale avec le serveur DBB.
//!
//! Chaque fiche modifiée ici est marquée `dirty` jusqu'à ce que le serveur l'ait reçue.
//! Les fiches reçues du serveur remplacent la copie locale si elles sont plus récentes :
//! en cas de modification de la même fiche sur deux ordinateurs, la dernière gagne.

use dbb_types::{normalize_tags, EntryKind, SyncEntry};
use rusqlite::{params, OptionalExtension, Row};

use crate::{split_tags, Result, Store};

impl Store {
    /// Fiches modifiées ici depuis le dernier envoi, suppressions comprises, les plus
    /// anciennes d'abord.
    pub fn pending_changes(&self, limit: usize) -> Result<Vec<SyncEntry>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kind, title, body, tags, created_at, updated_at, deleted_at
             FROM entries
             WHERE dirty = 1
             ORDER BY updated_at, pk
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], sync_entry_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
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
        let tx = self.conn.unchecked_transaction()?;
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
        let local: Option<i64> = self
            .conn
            .query_row(
                "SELECT updated_at FROM entries WHERE id = ?1",
                [&entry.id],
                |row| row.get(0),
            )
            .optional()?;
        let tags = normalize_tags(&entry.tags).join(" ");
        match local {
            // Une suppression d'une fiche jamais vue ici : rien à faire.
            None if entry.deleted_at.is_some() => Ok(false),
            None => {
                self.conn.execute(
                    "INSERT INTO entries
                        (id, kind, title, body, tags, created_at, updated_at, deleted_at, dirty)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0)",
                    params![
                        entry.id,
                        entry.kind.as_str(),
                        entry.title,
                        entry.body,
                        tags,
                        entry.created_at,
                        entry.updated_at,
                        entry.deleted_at,
                    ],
                )?;
                Ok(true)
            }
            // La copie locale est plus récente : elle sera envoyée au prochain échange.
            Some(local) if local > entry.updated_at => Ok(false),
            // Même version : c'est le retour de ce qu'on vient d'envoyer.
            Some(local) if local == entry.updated_at => {
                self.conn.execute(
                    "UPDATE entries SET dirty = 0 WHERE id = ?1 AND updated_at = ?2",
                    params![entry.id, local],
                )?;
                Ok(false)
            }
            // Le serveur a une version plus récente : elle remplace la copie locale.
            Some(_) => {
                self.conn.execute(
                    "UPDATE entries
                     SET kind = ?2, title = ?3, body = ?4, tags = ?5, created_at = ?6,
                         updated_at = ?7, deleted_at = ?8, dirty = 0
                     WHERE id = ?1",
                    params![
                        entry.id,
                        entry.kind.as_str(),
                        entry.title,
                        entry.body,
                        tags,
                        entry.created_at,
                        entry.updated_at,
                        entry.deleted_at,
                    ],
                )?;
                // Supprimée ailleurs, peut-être par un DBB qui ne connaît pas les sources.
                if let Some(deleted_at) = entry.deleted_at {
                    self.delete_sources_of(&entry.id, deleted_at)?;
                }
                Ok(true)
            }
        }
    }

    /// Tout renvoyer au prochain échange, par exemple après la connexion à un autre compte.
    pub fn mark_all_pending(&self) -> Result<()> {
        self.conn
            .execute("UPDATE entries SET dirty = 1 WHERE deleted_at IS NULL", [])?;
        self.conn
            .execute("UPDATE sources SET dirty = 1 WHERE deleted_at IS NULL", [])?;
        self.conn
            .execute("UPDATE favorites SET dirty = 1 WHERE favorite = 1", [])?;
        Ok(())
    }
}

fn sync_entry_from_row(row: &Row<'_>) -> rusqlite::Result<SyncEntry> {
    let kind: String = row.get(1)?;
    let tags: String = row.get(4)?;
    Ok(SyncEntry {
        id: row.get(0)?,
        kind: EntryKind::parse(&kind).unwrap_or_default(),
        title: row.get(2)?,
        body: row.get(3)?,
        tags: split_tags(&tags),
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
}
