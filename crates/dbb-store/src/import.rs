//! L'import : remettre les fiches d'un export, sur cet ordinateur ou un autre.
//!
//! Chaque fiche est reconnue à son identifiant. Relire deux fois le même export ne fait donc pas de
//! doublon, et une fiche modifiée depuis garde ses modifications.

use dbb_types::{
    cut, normalize_tags, t, tf, Entry, EntryInput, SyncEntry, TAGS_MAX, TAG_MAX_CHARS,
    TITLE_MAX_CHARS,
};
use rusqlite::params;

use crate::sync::erased;
use crate::{without_nul, Error, Result, Store};

/// Ce que devient une fiche importée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Imported {
    /// Elle manquait, ou l'export en a une version plus récente.
    Done,
    /// Elle est déjà là, avec le même contenu.
    Same,
    /// Elle a été modifiée ici depuis l'export : on n'y touche pas.
    Newer,
}

impl Store {
    /// Remet une fiche. Une fiche supprimée sort de la corbeille. Quand un autre contenu est
    /// remplacé, il va dans la corbeille sous un titre à lui.
    pub fn import(&self, entry: &Entry, favorite: bool) -> Result<Imported> {
        // Ce que le serveur refuserait est raccourci : un titre, des tags. Un texte trop long reste
        // entier, sur cet ordinateur.
        let title = without_nul(&entry.title);
        let title = cut(title.trim(), TITLE_MAX_CHARS).trim();
        let mut tags = normalize_tags(&entry.tags);
        tags.retain(|tag| !tag.contains('\0') && tag.chars().count() <= TAG_MAX_CHARS);
        tags.truncate(TAGS_MAX);
        if title.is_empty() {
            return Err(Error::Invalid(t!(
                "Donne un titre à la fiche.",
                "Give the note a title."
            )));
        }
        let wanted = EntryInput {
            id: Some(entry.id.clone()),
            kind: entry.kind,
            title: title.to_string(),
            body: without_nul(&entry.body).into_owned(),
            tags,
        };
        let tx = self.write()?;
        match self.local_version(&entry.id)? {
            None => {
                tx.execute(
                    "INSERT INTO entries (id, kind, title, body, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        entry.id,
                        wanted.kind.as_str(),
                        wanted.title,
                        wanted.body,
                        wanted.tags.join(" "),
                        entry.created_at,
                        entry.updated_at,
                    ],
                )?;
            }
            Some((local, _)) => {
                let same = same_content(&local, &wanted);
                if local.deleted_at.is_none() {
                    if same {
                        return Ok(Imported::Same);
                    }
                    // L'export n'écrit les dates qu'à la seconde.
                    if local.updated_at / 1_000 >= entry.updated_at / 1_000 {
                        return Ok(Imported::Newer);
                    }
                }
                if !same && !erased(&local) {
                    self.trash_copy(
                        &as_entry(&local),
                        &tf!(
                            "{title} (version d'avant)",
                            "{title} (previous version)",
                            title = local.title
                        ),
                    )?;
                }
                self.put(wanted)?;
            }
        }
        if favorite {
            self.set_favorite(&entry.id, true)?;
        }
        tx.commit()?;
        Ok(Imported::Done)
    }
}

/// L'export ne garde pas les lignes vides à la fin d'une fiche : elles ne comptent pas.
fn same_content(local: &SyncEntry, wanted: &EntryInput) -> bool {
    local.kind == wanted.kind
        && local.title == wanted.title
        && local.body.trim_end() == wanted.body.trim_end()
        && normalize_tags(&local.tags) == wanted.tags
}

fn as_entry(local: &SyncEntry) -> Entry {
    Entry {
        id: local.id.clone(),
        kind: local.kind,
        title: local.title.clone(),
        body: local.body.clone(),
        tags: local.tags.clone(),
        created_at: local.created_at,
        updated_at: local.updated_at,
    }
}

#[cfg(test)]
mod tests {
    use dbb_types::EntryKind;

    use super::*;

    const DAY: i64 = 86_400_000;

    fn exported(id: &str, body: &str, updated_at: i64) -> Entry {
        Entry {
            id: id.into(),
            kind: EntryKind::Snippet,
            title: "Vider le cache DNS".into(),
            body: body.into(),
            tags: vec!["réseau".into(), "windows".into()],
            created_at: 5 * DAY,
            updated_at,
        }
    }

    fn trash(store: &Store) -> Vec<String> {
        let trash = store.trash().unwrap();
        trash.into_iter().map(|entry| entry.title).collect()
    }

    #[test]
    fn a_missing_entry_comes_back_as_it_was() {
        let store = Store::open_in_memory().unwrap();
        let entry = exported("a", "ipconfig /flushdns", 9 * DAY);
        assert_eq!(store.import(&entry, true).unwrap(), Imported::Done);
        // Ses dates aussi, et son étoile.
        assert_eq!(store.get("a").unwrap().unwrap(), entry);
        assert_eq!(store.search_favorites("", 5).unwrap().len(), 1);
        assert_eq!(store.search("flushdns", 5).unwrap().len(), 1);
        // Elle partira au serveur, s'il y en a un.
        assert_eq!(store.pending_count().unwrap(), 1);

        // Relue une deuxième fois, même avec des lignes vides en plus : rien ne change.
        let again = exported("a", "ipconfig /flushdns\n\n", 9 * DAY);
        assert_eq!(store.import(&again, true).unwrap(), Imported::Same);
        assert_eq!(store.count().unwrap(), 1);
        assert!(trash(&store).is_empty());
        let untitled = Entry {
            title: " ".into(),
            ..exported("b", "", 0)
        };
        assert!(store.import(&untitled, false).is_err());
    }

    #[test]
    fn what_changed_here_since_the_export_is_kept() {
        let store = Store::open_in_memory().unwrap();
        let entry = exported("a", "avant", 9 * DAY);
        store.import(&entry, false).unwrap();
        let input = |body: &str| EntryInput {
            id: Some("a".into()),
            title: entry.title.clone(),
            body: body.into(),
            ..EntryInput::default()
        };
        store.save(input("modifiée ici")).unwrap();
        assert_eq!(store.import(&entry, false).unwrap(), Imported::Newer);
        assert_eq!(store.get("a").unwrap().unwrap().body, "modifiée ici");

        // L'export d'un autre ordinateur, où elle a changé après : sa version arrive, et celle
        // d'ici reste dans la corbeille.
        let later = store.get("a").unwrap().unwrap().updated_at + 5_000;
        let newer = exported("a", "modifiée ailleurs", later);
        assert_eq!(store.import(&newer, false).unwrap(), Imported::Done);
        assert_eq!(store.get("a").unwrap().unwrap().body, "modifiée ailleurs");
        assert_eq!(trash(&store), ["Vider le cache DNS (version d'avant)"]);
        let kept = store.restore(&store.trash().unwrap()[0].id).unwrap();
        assert_eq!(kept.body, "modifiée ici");
    }

    #[test]
    fn a_deleted_entry_comes_back() {
        let store = Store::open_in_memory().unwrap();
        let entry = exported("a", "texte", 9 * DAY);
        store.import(&entry, true).unwrap();
        // Encore dans la corbeille, telle quelle.
        store.delete("a").unwrap();
        assert_eq!(store.import(&entry, true).unwrap(), Imported::Done);
        assert!(trash(&store).is_empty());
        assert_eq!(store.get("a").unwrap().unwrap().body, "texte");

        // Modifiée, puis supprimée : la dernière version reste à portée de main.
        store
            .save(EntryInput {
                id: Some("a".into()),
                title: entry.title.clone(),
                body: "modifiée".into(),
                ..EntryInput::default()
            })
            .unwrap();
        store.delete("a").unwrap();
        store.import(&entry, true).unwrap();
        assert_eq!(store.get("a").unwrap().unwrap().body, "texte");
        assert_eq!(trash(&store), ["Vider le cache DNS (version d'avant)"]);

        // Effacée pour de bon : sa suppression est déjà connue du serveur, elle doit être plus récente.
        store.delete("a").unwrap();
        store.empty_trash().unwrap();
        let erased_at = store.local_version("a").unwrap().unwrap().0.updated_at;
        assert_eq!(store.import(&entry, true).unwrap(), Imported::Done);
        let back = store.get("a").unwrap().unwrap();
        assert_eq!((back.title, back.body), (entry.title, entry.body));
        assert!(back.updated_at > erased_at);
        assert!(trash(&store).is_empty());
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn an_import_is_brought_to_what_the_server_accepts() {
        let store = Store::open_in_memory().unwrap();
        let mut entry = exported("a", "1\0 2", DAY);
        entry.title = "é".repeat(700);
        entry.tags = (0..60).map(|n| format!("t{n}")).collect();
        entry.tags.insert(0, "x".repeat(80));
        assert_eq!(store.import(&entry, false).unwrap(), Imported::Done);
        assert!(store.stuck_entry().unwrap().is_none());
        let saved = store.get("a").unwrap().unwrap();
        assert_eq!((saved.title.chars().count(), saved.tags.len()), (500, 50));
        assert_eq!(saved.body, "1 2");
        // Relu une deuxième fois, il est reconnu.
        assert_eq!(store.import(&entry, false).unwrap(), Imported::Same);
    }
}
