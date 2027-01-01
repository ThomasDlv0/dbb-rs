//! La corbeille : une fiche supprimée y reste un mois, et peut en sortir.
//!
//! Une fiche supprimée garde sa ligne dans la base, pour que la synchronisation l'annonce aux
//! autres ordinateurs. Effacée pour de bon, elle la garde encore, mais vide : sans titre, elle n'est
//! plus dans la corbeille.

use dbb_types::{excerpt, Entry, EntryKind, TrashedEntry, TRASH_DAYS};
use rusqlite::{params, OptionalExtension};

use crate::{new_id, now_ms, Error, Result, Store};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

impl Store {
    /// Les fiches supprimées, en commençant par la dernière.
    pub fn trash(&self) -> Result<Vec<TrashedEntry>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kind, title, substr(body, 1, 600), deleted_at
             FROM entries
             WHERE deleted_at IS NOT NULL AND title <> ''
             ORDER BY deleted_at DESC, pk DESC",
        )?;
        let entries = stmt.query_map([], |row| {
            let kind: String = row.get(1)?;
            Ok(TrashedEntry {
                id: row.get(0)?,
                kind: EntryKind::parse(&kind).unwrap_or_default(),
                title: row.get(2)?,
                snippet: excerpt(row.get_ref(3)?.as_str()?, ""),
                deleted_at: row.get(4)?,
            })
        })?;
        Ok(entries.collect::<rusqlite::Result<_>>()?)
    }

    /// Sort une fiche de la corbeille, avec ses sources.
    pub fn restore(&self, id: &str) -> Result<Entry> {
        let tx = self.write()?;
        let erased = tx
            .query_row(
                "SELECT title = '' FROM entries WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(true);
        if erased {
            return Err(Error::NotFound);
        }
        self.undelete(id, now_ms())?;
        tx.commit()?;
        self.get(id)?.ok_or(Error::NotFound)
    }

    /// Met une copie de cette version dans la corbeille, sous un autre titre.
    pub(crate) fn trash_copy(&self, entry: &Entry, title: &str) -> Result<()> {
        let tags = entry.tags.join(" ");
        self.conn.execute(
            "INSERT INTO entries (id, kind, title, body, tags, created_at, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                new_id(),
                entry.kind.as_str(),
                title,
                entry.body,
                tags,
                entry.created_at,
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// Annule la suppression d'une fiche et des sources parties avec elle. Sans effet sur une fiche
    /// qui n'est pas supprimée.
    pub(crate) fn undelete(&self, id: &str, now: i64) -> Result<()> {
        let deleted_at: Option<i64> = self
            .conn
            .query_row(
                "SELECT deleted_at FROM entries WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        let Some(deleted_at) = deleted_at else {
            return Ok(());
        };
        self.restore_sources_of(id, deleted_at, now)?;
        self.conn.execute(
            "UPDATE entries
             SET deleted_at = NULL, updated_at = max(?2, updated_at + 1), dirty = 1
             WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    /// Efface pour de bon toutes les fiches de la corbeille. Renvoie leur nombre.
    pub fn empty_trash(&self) -> Result<usize> {
        self.erase_deleted_before(i64::MAX)
    }

    /// Efface pour de bon les fiches supprimées depuis plus d'un mois. Renvoie leur nombre.
    pub fn erase_old_trash(&self) -> Result<usize> {
        self.erase_deleted_before(now_ms() - TRASH_DAYS * DAY_MS)
    }

    /// Leur ligne reste, vide, pour que les autres ordinateurs et le serveur les effacent aussi.
    fn erase_deleted_before(&self, before: i64) -> Result<usize> {
        let tx = self.write()?;
        tx.execute(
            "DELETE FROM consulted
             WHERE entry_id IN (SELECT id FROM entries WHERE deleted_at < ?1)",
            [before],
        )?;
        let erased = tx.execute(
            "UPDATE entries
             SET title = '', body = '', tags = '', updated_at = max(?2, updated_at + 1), dirty = 1
             WHERE deleted_at < ?1 AND title <> ''",
            params![before, now_ms()],
        )?;
        tx.commit()?;
        Ok(erased)
    }
}

#[cfg(test)]
mod tests {
    use dbb_types::EntryInput;

    use super::*;

    fn save(store: &Store, title: &str) -> String {
        store
            .save(EntryInput {
                title: title.into(),
                body: format!("## Solution\n\nContenu de {title}"),
                tags: vec!["test".into()],
                ..EntryInput::default()
            })
            .unwrap()
            .id
    }

    fn titles(store: &Store) -> Vec<String> {
        let trash = store.trash().unwrap();
        trash.into_iter().map(|entry| entry.title).collect()
    }

    #[test]
    fn a_deleted_entry_can_come_back() {
        let store = Store::open_in_memory().unwrap();
        let (nginx, docker) = (save(&store, "Nginx"), save(&store, "Docker"));
        assert!(store.trash().unwrap().is_empty());
        store.set_favorite(&nginx, true).unwrap();
        store.delete(&nginx).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        store.delete(&docker).unwrap();

        // La dernière supprimée d'abord, avec de quoi la reconnaître.
        assert_eq!(titles(&store), ["Docker", "Nginx"]);
        assert_eq!(store.trash().unwrap()[1].snippet, "Contenu de Nginx");
        assert!(store.search("nginx", 10).unwrap().is_empty());

        let restored = store.restore(&nginx).unwrap();
        assert_eq!(restored.title, "Nginx");
        assert_eq!(titles(&store), ["Docker"]);
        // Telle qu'elle était, étoile comprise.
        let found = store.search("nginx", 10).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].favorite);
        // Déjà restaurée, ou jamais vue.
        assert!(store.restore(&nginx).is_ok());
        assert!(matches!(store.restore("inconnue"), Err(Error::NotFound)));
    }

    #[test]
    fn sources_come_back_with_their_entry() {
        let store = Store::open_in_memory().unwrap();
        let id = save(&store, "Cours");
        let hash = "ab".repeat(32);
        for source in ["retiree", "gardee"] {
            store
                .add_source(source, &id, "cours.pdf", 3, &hash)
                .unwrap();
        }
        store.remove_source("retiree").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        store.delete(&id).unwrap();
        // Le fichier reste sur le disque tant que la fiche est dans la corbeille.
        assert!(store.live_sources().unwrap().is_empty());
        assert_eq!(store.kept_sources().unwrap(), ["gardee"]);

        store.restore(&id).unwrap();
        let sources = store.sources(&id).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].source.id, "gardee");

        store.delete(&id).unwrap();
        store.empty_trash().unwrap();
        assert!(store.kept_sources().unwrap().is_empty());
    }

    #[test]
    fn the_trash_is_emptied_on_request_and_after_a_month() {
        let store = Store::open_in_memory().unwrap();
        let (old, recent, kept) = (
            save(&store, "Vieille"),
            save(&store, "Récente"),
            save(&store, "Gardée"),
        );
        store.delete(&old).unwrap();
        store.delete(&recent).unwrap();
        let long_ago = now_ms() - (TRASH_DAYS + 1) * DAY_MS;
        store
            .conn
            .execute(
                "UPDATE entries SET deleted_at = ?2 WHERE id = ?1",
                params![old, long_ago],
            )
            .unwrap();

        assert_eq!(store.erase_old_trash().unwrap(), 1);
        assert_eq!(titles(&store), ["Récente"]);
        assert_eq!(store.erase_old_trash().unwrap(), 0);
        assert_eq!(store.empty_trash().unwrap(), 1);
        assert!(titles(&store).is_empty());
        assert!(matches!(store.restore(&recent), Err(Error::NotFound)));
        // Les autres fiches ne bougent pas, et il ne reste rien du texte effacé.
        assert_eq!(store.get(&kept).unwrap().unwrap().title, "Gardée");
        let left: i64 = store
            .conn
            .query_row(
                "SELECT count(*) FROM entries WHERE body LIKE '%cente%'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
    }

    /// L'éditeur est resté ouvert pendant que la fiche partait à la corbeille : enregistrer la
    /// ramène, au lieu de refuser le texte.
    #[test]
    fn saving_a_deleted_entry_brings_it_back() {
        let store = Store::open_in_memory().unwrap();
        let id = save(&store, "Nginx");
        store.delete(&id).unwrap();
        let input = |title: &str| EntryInput {
            id: Some(id.clone()),
            title: title.into(),
            body: "texte en cours".into(),
            ..EntryInput::default()
        };
        assert_eq!(
            store.save(input("Nginx, corrigé")).unwrap().body,
            "texte en cours"
        );
        assert!(store.trash().unwrap().is_empty());
        // Même effacée pour de bon : le texte est encore dans l'éditeur.
        store.delete(&id).unwrap();
        store.empty_trash().unwrap();
        assert_eq!(store.save(input("De retour")).unwrap().title, "De retour");
    }
}
