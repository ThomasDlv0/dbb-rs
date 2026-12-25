//! Les fiches consultées depuis la barre de recherche : les dernières sont proposées d'abord
//! quand rien n'est tapé.
//!
//! Rangées à part, comme les favoris : consulter une fiche ne change pas sa date. Elles ne sont
//! pas synchronisées, chaque ordinateur a les siennes.

use rusqlite::params;

use crate::{now_ms, Result, Store};

impl Store {
    /// La fiche vient d'être consultée : elle passe en tête des propositions.
    pub fn mark_consulted(&self, entry_id: &str) -> Result<()> {
        // Toujours après la précédente, même dans la même milliseconde ou si l'horloge recule.
        self.conn.execute(
            "INSERT INTO consulted (entry_id, consulted_at)
             VALUES (?1, max(?2, (SELECT coalesce(max(consulted_at), 0) + 1 FROM consulted)))
             ON CONFLICT (entry_id) DO UPDATE SET consulted_at = excluded.consulted_at",
            params![entry_id, now_ms()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use dbb_types::EntryInput;

    use super::*;

    /// Une base avec ces fiches, la dernière modifiée en premier, et leurs identifiants.
    fn store_with<const N: usize>(titles: [&str; N]) -> (Store, [String; N]) {
        let store = Store::open_in_memory().unwrap();
        let ids = titles.map(|title| {
            let input = EntryInput {
                title: title.into(),
                body: "contenu".into(),
                ..EntryInput::default()
            };
            store.save(input).unwrap().id
        });
        for (age, id) in ids.iter().enumerate() {
            store
                .conn
                .execute(
                    "UPDATE entries SET updated_at = ?2 WHERE id = ?1",
                    params![id, 1_000_000 - age as i64],
                )
                .unwrap();
        }
        (store, ids)
    }

    fn titles(store: &Store, query: &str, limit: usize) -> Vec<String> {
        let hits = store.search(query, limit).unwrap();
        hits.into_iter().map(|hit| hit.title).collect()
    }

    #[test]
    fn last_consulted_entries_come_first() {
        let (store, [_, b, c]) = store_with(["a", "b", "c"]);
        assert_eq!(titles(&store, "", 10), ["a", "b", "c"]);

        store.mark_consulted(&c).unwrap();
        assert_eq!(titles(&store, "", 10), ["c", "a", "b"]);
        store.mark_consulted(&b).unwrap();
        assert_eq!(titles(&store, "", 10), ["b", "c", "a"]);
        // De nouveau consultée : elle remonte, sans apparaître deux fois.
        store.mark_consulted(&c).unwrap();
        assert_eq!(titles(&store, "", 10), ["c", "b", "a"]);
        assert_eq!(titles(&store, "", 2), ["c", "b"]);
        assert_eq!(titles(&store, "", 1), ["c"]);
    }

    #[test]
    fn consulting_changes_nothing_else() {
        let (store, [a, b]) = store_with(["fiche a", "fiche b"]);
        store
            .mark_sent(&store.pending_changes(10).unwrap())
            .unwrap();
        store.set_favorite(&a, true).unwrap();
        store.set_favorite(&b, true).unwrap();
        let entry = store.get(&b).unwrap();
        let found = titles(&store, "fiche", 10);
        let favorites = store.search_favorites("", 10).unwrap();

        store.mark_consulted(&a).unwrap();
        store.mark_consulted(&b).unwrap();
        // Ni la fiche, ni son envoi, ni l'ordre d'une recherche ou des favoris.
        assert_eq!(store.get(&b).unwrap(), entry);
        assert!(store.pending_changes(10).unwrap().is_empty());
        assert_eq!(titles(&store, "fiche", 10), found);
        assert_eq!(store.search_favorites("", 10).unwrap(), favorites);
    }

    #[test]
    fn a_deleted_entry_is_no_longer_suggested() {
        let (store, [_, b, _]) = store_with(["a", "b", "c"]);
        store.mark_consulted(&b).unwrap();
        store.delete(&b).unwrap();
        assert_eq!(titles(&store, "", 10), ["a", "c"]);
    }

    #[test]
    fn other_entries_keep_their_place_after_many_consultations() {
        let names: Vec<String> = (0..30).map(|number| format!("{number:02}")).collect();
        let refs: [&str; 30] = std::array::from_fn(|index| names[index].as_str());
        let (store, ids) = store_with(refs);
        // De la plus ancienne à la plus récente, sauf les cinq dernières modifiées.
        for id in ids[5..].iter().rev() {
            store.mark_consulted(id).unwrap();
        }
        let shown = titles(&store, "", 50);
        assert_eq!(shown.len(), 30);
        // Les 20 dernières consultées, puis les autres par date de modification.
        assert_eq!(shown[..20], names[5..25]);
        assert_eq!(shown[20..25], names[..5]);
        assert_eq!(shown[25..], names[25..]);
    }
}
