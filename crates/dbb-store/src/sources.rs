//! Les sources d'une fiche : des fichiers joints (PDF, images, documents…).
//!
//! La base retient leur nom, leur taille et l'empreinte de leur contenu ; les fichiers sont
//! rangés à côté par l'app. Comme les fiches, une source modifiée ici est `dirty` jusqu'à ce
//! que le serveur l'ait reçue, et une suppression reste dans la base pour se synchroniser.

use dbb_types::{t, SyncSource, SOURCES_PER_ENTRY};
use rusqlite::{params, OptionalExtension, Row};

use crate::{now_ms, Error, Result, Store};

const COLUMNS: &str = "id, entry_id, name, size, hash, created_at, updated_at, deleted_at, \
                       file_hash, file_mtime";

/// Une source et le fichier qui lui correspond sur cet ordinateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSource {
    pub source: SyncSource,
    pub file: Option<LocalFile>,
}

/// Ce que DBB sait du fichier d'une source sur cet ordinateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFile {
    /// Empreinte du contenu écrit ou relu la dernière fois.
    pub hash: String,
    /// Date de modification du fichier à ce moment-là, en millisecondes.
    pub mtime: i64,
}

impl LocalSource {
    /// Le fichier d'ici est-il bien la version attendue ?
    pub fn is_current(&self) -> bool {
        self.file
            .as_ref()
            .is_some_and(|file| file.hash == self.source.hash)
    }
}

/// Un identifiant neuf, pour une fiche ou une source.
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

impl Store {
    /// Joint un fichier à une fiche. `id` vient de [`new_id`] : l'app range d'abord le
    /// fichier sous ce nom.
    pub fn add_source(
        &self,
        id: &str,
        entry_id: &str,
        name: &str,
        size: u64,
        hash: &str,
    ) -> Result<SyncSource> {
        if self.get(entry_id)?.is_none() {
            return Err(Error::NotFound);
        }
        if self.sources(entry_id)?.len() >= SOURCES_PER_ENTRY {
            return Err(Error::Invalid(t!(
                "50 sources au plus par fiche.",
                "50 sources at most per note."
            )));
        }
        let now = now_ms();
        let source = SyncSource {
            id: id.to_string(),
            entry_id: entry_id.to_string(),
            name: name.to_string(),
            size,
            hash: hash.to_string(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        if let Some(problem) = source.problem() {
            return Err(Error::Invalid(problem));
        }
        self.write_source(&source, true)?;
        Ok(source)
    }

    /// Les sources d'une fiche, dans l'ordre où elles ont été ajoutées.
    pub fn sources(&self, entry_id: &str) -> Result<Vec<LocalSource>> {
        self.select_sources(
            "WHERE entry_id = ?1 AND deleted_at IS NULL ORDER BY created_at, id",
            params![entry_id],
        )
    }

    /// Une source, sauf si elle a été retirée.
    pub fn source(&self, id: &str) -> Result<Option<LocalSource>> {
        Ok(self
            .select_sources("WHERE id = ?1 AND deleted_at IS NULL", params![id])?
            .pop())
    }

    /// Toutes les sources des fiches existantes.
    pub fn live_sources(&self) -> Result<Vec<LocalSource>> {
        self.select_sources(
            "WHERE deleted_at IS NULL
               AND entry_id IN (SELECT id FROM entries WHERE deleted_at IS NULL)
             ORDER BY created_at, id",
            params![],
        )
    }

    /// Les sources dont le fichier est à garder : celles des fiches existantes, et celles parties à
    /// la corbeille avec leur fiche.
    pub fn kept_sources(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT s.id
             FROM sources AS s
             JOIN entries AS e ON e.id = s.entry_id
             WHERE (s.deleted_at IS NULL AND e.deleted_at IS NULL)
                OR (s.deleted_at = e.deleted_at AND e.title <> '')",
        )?;
        let ids = stmt.query_map([], |row| row.get(0))?;
        Ok(ids.collect::<rusqlite::Result<_>>()?)
    }

    /// Retient le fichier écrit sur cet ordinateur pour une source.
    pub fn set_source_file(&self, id: &str, file: &LocalFile) -> Result<()> {
        self.conn.execute(
            "UPDATE sources SET file_hash = ?2, file_mtime = ?3 WHERE id = ?1",
            params![id, file.hash, file.mtime],
        )?;
        Ok(())
    }

    /// Le fichier d'une source a été modifié ici avec une autre app : sa nouvelle version
    /// part au serveur.
    pub fn source_edited(&self, id: &str, size: u64, file: &LocalFile) -> Result<()> {
        self.conn.execute(
            "UPDATE sources
             SET size = ?2, hash = ?3, file_hash = ?3, file_mtime = ?4,
                 updated_at = max(?5, updated_at + 1), dirty = 1
             WHERE id = ?1 AND deleted_at IS NULL",
            params![id, size as i64, file.hash, file.mtime, now_ms()],
        )?;
        Ok(())
    }

    /// Retire une source de sa fiche.
    pub fn remove_source(&self, id: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE sources
             SET deleted_at = ?2, updated_at = max(?2, updated_at + 1), dirty = 1
             WHERE id = ?1 AND deleted_at IS NULL",
            params![id, now_ms()],
        )?;
        if changed == 0 {
            return Err(Error::Invalid(t!(
                "Cette source n'existe plus.",
                "This source no longer exists."
            )));
        }
        Ok(())
    }

    /// La fiche est supprimée : ses sources aussi.
    pub(crate) fn delete_sources_of(&self, entry_id: &str, at: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE sources
             SET deleted_at = ?2, updated_at = max(?2, updated_at + 1), dirty = 1
             WHERE entry_id = ?1 AND deleted_at IS NULL",
            params![entry_id, at],
        )?;
        Ok(())
    }

    /// La fiche sort de la corbeille : les sources supprimées avec elle, à `deleted_at`, reviennent.
    /// Pas celles qu'on avait retirées avant.
    pub(crate) fn restore_sources_of(
        &self,
        entry_id: &str,
        deleted_at: i64,
        at: i64,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE sources
             SET deleted_at = NULL, updated_at = max(?3, updated_at + 1), dirty = 1
             WHERE entry_id = ?1 AND deleted_at = ?2",
            params![entry_id, deleted_at, at],
        )?;
        Ok(())
    }

    /// Sources modifiées ici depuis le dernier envoi, retraits compris.
    pub fn pending_sources(&self, limit: usize) -> Result<Vec<SyncSource>> {
        let pending = self.select_sources(
            "WHERE dirty = 1 ORDER BY updated_at, id LIMIT ?1",
            params![limit as i64],
        )?;
        Ok(pending.into_iter().map(|local| local.source).collect())
    }

    /// Le serveur a reçu ces sources, sauf celles modifiées pendant l'échange.
    pub fn mark_sources_sent(&self, sources: &[SyncSource]) -> Result<()> {
        let tx = self.write()?;
        for source in sources {
            tx.execute(
                "UPDATE sources SET dirty = 0 WHERE id = ?1 AND updated_at = ?2",
                params![source.id, source.updated_at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Applique une source reçue du serveur, si elle est plus récente. Renvoie vrai si
    /// quelque chose a changé ici.
    pub fn apply_remote_source(&self, source: &SyncSource) -> Result<bool> {
        if source.problem().is_some() {
            return Ok(false);
        }
        let local: Option<i64> = self
            .conn
            .query_row(
                "SELECT updated_at FROM sources WHERE id = ?1",
                [&source.id],
                |row| row.get(0),
            )
            .optional()?;
        match local {
            None if source.deleted_at.is_some() => Ok(false),
            Some(local) if local >= source.updated_at => Ok(false),
            _ => {
                self.write_source(source, false)?;
                Ok(true)
            }
        }
    }

    fn write_source(&self, source: &SyncSource, dirty: bool) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sources
                (id, entry_id, name, size, hash, created_at, updated_at, deleted_at, dirty)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET
                entry_id = excluded.entry_id, name = excluded.name, size = excluded.size,
                hash = excluded.hash, created_at = excluded.created_at,
                updated_at = excluded.updated_at, deleted_at = excluded.deleted_at,
                dirty = excluded.dirty",
            params![
                source.id,
                source.entry_id,
                source.name,
                source.size as i64,
                source.hash,
                source.created_at,
                source.updated_at,
                source.deleted_at,
                dirty,
            ],
        )?;
        Ok(())
    }

    fn select_sources(
        &self,
        condition: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<LocalSource>> {
        let mut stmt = self
            .conn
            .prepare_cached(&format!("SELECT {COLUMNS} FROM sources {condition}"))?;
        let rows = stmt.query_map(params, source_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn source_from_row(row: &Row<'_>) -> rusqlite::Result<LocalSource> {
    let source = SyncSource {
        id: row.get(0)?,
        entry_id: row.get(1)?,
        name: row.get(2)?,
        size: row.get::<_, i64>(3)?.max(0) as u64,
        hash: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        deleted_at: row.get(7)?,
    };
    let file = match (row.get(8)?, row.get(9)?) {
        (Some(hash), Some(mtime)) => Some(LocalFile { hash, mtime }),
        _ => None,
    };
    Ok(LocalSource { source, file })
}

#[cfg(test)]
mod tests {
    use dbb_types::{EntryInput, EntryKind};

    use super::*;

    fn store_with_entry() -> (Store, String) {
        let store = Store::open_in_memory().unwrap();
        let entry = store
            .save(EntryInput {
                id: None,
                kind: EntryKind::Note,
                title: "Cours réseau".into(),
                body: String::new(),
                tags: vec![],
            })
            .unwrap();
        (store, entry.id)
    }

    fn add(store: &Store, entry_id: &str, name: &str) -> SyncSource {
        store
            .add_source(&new_id(), entry_id, name, 12, &"a".repeat(64))
            .unwrap()
    }

    /// Les sources d'une fiche, sans ce qui concerne cet ordinateur.
    fn listed(store: &Store, entry_id: &str) -> Vec<SyncSource> {
        let sources = store.sources(entry_id).unwrap();
        sources.into_iter().map(|local| local.source).collect()
    }

    #[test]
    fn a_file_edited_here_is_sent_again() {
        let (store, entry) = store_with_entry();
        let source = add(&store, &entry, "tp.docx");
        let file = |hash: &str, mtime| LocalFile {
            hash: hash.repeat(64),
            mtime,
        };
        assert!(!store.source(&source.id).unwrap().unwrap().is_current());
        store.set_source_file(&source.id, &file("a", 1)).unwrap();
        store
            .mark_sources_sent(std::slice::from_ref(&source))
            .unwrap();
        assert!(store.source(&source.id).unwrap().unwrap().is_current());

        store.source_edited(&source.id, 99, &file("b", 2)).unwrap();
        let edited = store.source(&source.id).unwrap().unwrap();
        assert!(edited.is_current());
        assert_eq!(
            (edited.source.size, edited.source.hash),
            (99, "b".repeat(64))
        );
        assert_eq!(store.pending_sources(10).unwrap().len(), 1);

        // Modifiée ailleurs : le fichier d'ici n'est plus le bon.
        let mut remote = store.pending_sources(1).unwrap().remove(0);
        remote.updated_at += 5;
        remote.hash = "c".repeat(64);
        assert!(store.apply_remote_source(&remote).unwrap());
        assert!(!store.source(&source.id).unwrap().unwrap().is_current());
    }

    #[test]
    fn sources_are_added_listed_and_removed() {
        let (store, entry) = store_with_entry();
        let pdf = add(&store, &entry, "cours.pdf");
        let image = add(&store, &entry, "schéma.png");
        assert_eq!(listed(&store, &entry), vec![pdf.clone(), image]);

        store.remove_source(&pdf.id).unwrap();
        assert_eq!(store.sources(&entry).unwrap().len(), 1);
        assert!(store.source(&pdf.id).unwrap().is_none());
        assert!(store.remove_source(&pdf.id).is_err());

        let unknown = store.add_source(&new_id(), "inconnue", "x.pdf", 1, &"a".repeat(64));
        assert!(matches!(unknown, Err(Error::NotFound)));
        assert!(store
            .add_source("../x", &entry, "x.pdf", 1, &"a".repeat(64))
            .is_err());
    }

    #[test]
    fn deleting_an_entry_deletes_its_sources() {
        let (store, entry) = store_with_entry();
        let source = add(&store, &entry, "cours.pdf");
        store
            .mark_sources_sent(std::slice::from_ref(&source))
            .unwrap();
        assert!(store.pending_sources(10).unwrap().is_empty());

        store.delete(&entry).unwrap();
        assert!(store.live_sources().unwrap().is_empty());
        // Le retrait part au serveur.
        let pending = store.pending_sources(10).unwrap();
        assert_eq!(pending.len(), 1);
        assert!(pending[0].deleted_at.is_some());
        assert!(pending[0].updated_at > source.updated_at);
    }

    #[test]
    fn an_entry_deleted_elsewhere_loses_its_sources() {
        let (store, entry) = store_with_entry();
        add(&store, &entry, "cours.pdf");
        let mut remote = store.pending_changes(1).unwrap().remove(0);
        remote.updated_at += 1_000;
        remote.deleted_at = Some(remote.updated_at);
        store.apply_remote(&remote).unwrap();
        assert!(store.sources(&entry).unwrap().is_empty());
        assert!(store.live_sources().unwrap().is_empty());
    }

    #[test]
    fn newer_remote_sources_win() {
        let (store, entry) = store_with_entry();
        let local = add(&store, &entry, "cours.pdf");
        // L'écho de ce qu'on a envoyé ne change rien.
        assert!(!store.apply_remote_source(&local).unwrap());

        let mut removed = local.clone();
        removed.updated_at += 10;
        removed.deleted_at = Some(removed.updated_at);
        assert!(store.apply_remote_source(&removed).unwrap());
        assert!(store.sources(&entry).unwrap().is_empty());

        let other = SyncSource {
            id: new_id(),
            name: "tp.docx".into(),
            deleted_at: None,
            ..removed
        };
        assert!(store.apply_remote_source(&other).unwrap());
        assert_eq!(listed(&store, &entry), vec![other.clone()]);
        assert!(!store
            .apply_remote_source(&SyncSource {
                id: "../../x".into(),
                ..other
            })
            .unwrap());
    }
}
