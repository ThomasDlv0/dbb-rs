//! Les favoris : les fiches marquées d'une étoile.
//!
//! L'étoile est rangée à part de la fiche : la mettre ou la retirer ne change ni la date de la
//! fiche, ni l'ordre des résultats. Comme une fiche, une étoile changée ici est `dirty` jusqu'à
//! ce que le serveur l'ait reçue.

use dbb_types::{SearchHit, SyncFavorite};
use rusqlite::params;

use crate::search::{self, Scope};
use crate::{now_ms, Error, Result, Store};

impl Store {
    /// Met ou retire l'étoile d'une fiche.
    pub fn set_favorite(&self, entry_id: &str, favorite: bool) -> Result<()> {
        if self.get(entry_id)?.is_none() {
            return Err(Error::NotFound);
        }
        self.conn.execute(
            "INSERT INTO favorites (entry_id, favorite, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (entry_id) DO UPDATE SET
                favorite = excluded.favorite,
                updated_at = max(excluded.updated_at, favorites.updated_at + 1),
                dirty = 1
             WHERE favorites.favorite <> excluded.favorite",
            params![entry_id, favorite, now_ms()],
        )?;
        Ok(())
    }

    /// Comme [`Store::search`], mais seulement dans les favoris. Une recherche vide les
    /// renvoie en commençant par le dernier ajouté.
    pub fn search_favorites(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        search::search(&self.conn, query, limit, Scope::Favorites)
    }

    /// Étoiles changées ici depuis le dernier envoi, retraits compris.
    pub fn pending_favorites(&self, limit: usize) -> Result<Vec<SyncFavorite>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT entry_id, favorite, updated_at
             FROM favorites
             WHERE dirty = 1
             ORDER BY updated_at, entry_id
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], |row| {
            Ok(SyncFavorite {
                entry_id: row.get(0)?,
                favorite: row.get(1)?,
                updated_at: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Le serveur a reçu ces étoiles, sauf celles changées pendant l'échange.
    pub fn mark_favorites_sent(&self, favorites: &[SyncFavorite]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for favorite in favorites {
            tx.execute(
                "UPDATE favorites SET dirty = 0 WHERE entry_id = ?1 AND updated_at = ?2",
                params![favorite.entry_id, favorite.updated_at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Applique une étoile reçue du serveur, si elle est plus récente. Renvoie vrai si elle a
    /// changé ici. Sa fiche peut arriver après elle.
    pub fn apply_remote_favorite(&self, favorite: &SyncFavorite) -> Result<bool> {
        if !favorite.is_valid() {
            return Ok(false);
        }
        let changed = self.conn.execute(
            "INSERT INTO favorites (entry_id, favorite, updated_at, dirty) VALUES (?1, ?2, ?3, 0)
             ON CONFLICT (entry_id) DO UPDATE SET
                favorite = excluded.favorite, updated_at = excluded.updated_at, dirty = 0
             WHERE favorites.updated_at < excluded.updated_at",
            params![favorite.entry_id, favorite.favorite, favorite.updated_at],
        )?;
        Ok(changed > 0)
    }
}

#[cfg(test)]
mod tests {
    use dbb_types::{EntryInput, EntryKind};

    use super::*;

    fn save(store: &Store, title: &str) -> String {
        let input = EntryInput {
            kind: EntryKind::Snippet,
            title: title.into(),
            body: "```text\nregedit\n```".into(),
            ..EntryInput::default()
        };
        store.save(input).unwrap().id
    }

    fn titles(hits: &[SearchHit]) -> Vec<&str> {
        hits.iter().map(|hit| hit.title.as_str()).collect()
    }

    fn remote(entry_id: &str, favorite: bool, updated_at: i64) -> SyncFavorite {
        SyncFavorite {
            entry_id: entry_id.into(),
            favorite,
            updated_at,
        }
    }

    #[test]
    fn a_star_shows_in_every_list_without_touching_the_entry() {
        let store = Store::open_in_memory().unwrap();
        let old = save(&store, "Ancienne fiche");
        std::thread::sleep(std::time::Duration::from_millis(2));
        save(&store, "Fiche récente");
        store
            .mark_sent(&store.pending_changes(10).unwrap())
            .unwrap();
        let before = store.get(&old).unwrap();

        store.set_favorite(&old, true).unwrap();
        // Ni la date, ni l'ordre, ni l'envoi de la fiche ne changent.
        assert_eq!(store.get(&old).unwrap(), before);
        assert_eq!(store.pending_count().unwrap(), 0);
        let recent = store.search("", 10).unwrap();
        assert_eq!(titles(&recent), vec!["Fiche récente", "Ancienne fiche"]);
        let stars = |hits: &[SearchHit]| hits.iter().map(|hit| hit.favorite).collect::<Vec<_>>();
        assert_eq!(stars(&recent), vec![false, true]);
        assert_eq!(stars(&store.search("ancienne", 10).unwrap()), vec![true]);
        assert_eq!(stars(&store.search("recente", 10).unwrap()), vec![false]);

        store.set_favorite(&old, false).unwrap();
        assert_eq!(stars(&store.search("", 10).unwrap()), vec![false, false]);
        assert!(store.search_favorites("", 10).unwrap().is_empty());
        assert!(matches!(
            store.set_favorite("inconnue", true),
            Err(Error::NotFound)
        ));
    }

    #[test]
    fn favorites_are_listed_and_searched_alone() {
        let store = Store::open_in_memory().unwrap();
        let ids: Vec<String> = ["regedit", "taskmgr", "regedit avancé", "supprimée"]
            .map(|title| save(&store, title))
            .into();
        for (at, index) in [2, 1, 3].into_iter().enumerate() {
            store
                .apply_remote_favorite(&remote(&ids[index], true, at as i64))
                .unwrap();
        }
        store.delete(&ids[3]).unwrap();

        // Le dernier ajouté d'abord, et jamais une fiche supprimée.
        let all = store.search_favorites("", 10).unwrap();
        assert_eq!(titles(&all), vec!["taskmgr", "regedit avancé"]);
        assert!(all.iter().all(|hit| hit.favorite));
        assert_eq!(titles(&store.search_favorites("", 1).unwrap()), ["taskmgr"]);
        // « regedit » est dans le contenu de toutes les fiches : seuls les favoris sortent.
        assert_eq!(store.search("regedit", 10).unwrap().len(), 3);
        assert_eq!(store.search_favorites("regedit", 10).unwrap().len(), 2);
        let found = store.search_favorites("avance", 10).unwrap();
        assert_eq!(titles(&found), vec!["regedit avancé"]);
        assert!(store.search_favorites("docker", 10).unwrap().is_empty());
    }

    #[test]
    fn a_star_waits_until_the_server_has_it() {
        let store = Store::open_in_memory().unwrap();
        let id = save(&store, "regedit");
        store.set_favorite(&id, true).unwrap();
        let sent = store.pending_favorites(10).unwrap();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].favorite);
        // La remettre ne change rien : elle garde sa place dans la liste.
        store.set_favorite(&id, true).unwrap();
        assert_eq!(store.pending_favorites(10).unwrap(), sent);

        // Retirée pendant l'échange, même dans la même milliseconde : le retrait reste à envoyer.
        store.set_favorite(&id, false).unwrap();
        store.mark_favorites_sent(&sent).unwrap();
        let removal = store.pending_favorites(10).unwrap();
        assert_eq!(removal.len(), 1);
        assert!(!removal[0].favorite && removal[0].updated_at > sent[0].updated_at);
        store.mark_favorites_sent(&removal).unwrap();
        assert!(store.pending_favorites(10).unwrap().is_empty());
    }

    #[test]
    fn the_latest_star_wins() {
        let store = Store::open_in_memory().unwrap();
        let id = save(&store, "regedit");
        store.set_favorite(&id, true).unwrap();
        let mine = store.pending_favorites(10).unwrap().remove(0);

        // Plus ancienne, ou l'écho de la nôtre : rien ne bouge.
        let older = remote(&id, false, mine.updated_at - 1);
        assert!(!store.apply_remote_favorite(&older).unwrap());
        assert!(!store.apply_remote_favorite(&mine).unwrap());
        assert_eq!(store.search_favorites("", 10).unwrap().len(), 1);
        // Retirée plus tard sur un autre ordinateur.
        let newer = remote(&id, false, mine.updated_at + 1);
        assert!(store.apply_remote_favorite(&newer).unwrap());
        assert!(store.search_favorites("", 10).unwrap().is_empty());
        assert!(store.pending_favorites(10).unwrap().is_empty());

        // Une étoile peut arriver avant sa fiche, mais pas avec n'importe quel identifiant.
        assert!(store
            .apply_remote_favorite(&remote("pas-encore-la", true, 1))
            .unwrap());
        assert!(!store
            .apply_remote_favorite(&remote("../fiche", true, 1))
            .unwrap());
    }

    #[test]
    fn another_account_receives_the_current_favorites() {
        let store = Store::open_in_memory().unwrap();
        let (kept, removed) = (save(&store, "gardée"), save(&store, "retirée"));
        store.set_favorite(&kept, true).unwrap();
        store.set_favorite(&removed, true).unwrap();
        store.set_favorite(&removed, false).unwrap();
        store
            .mark_favorites_sent(&store.pending_favorites(10).unwrap())
            .unwrap();
        store.mark_all_pending().unwrap();
        let pending = store.pending_favorites(10).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].entry_id, kept);
    }
}
