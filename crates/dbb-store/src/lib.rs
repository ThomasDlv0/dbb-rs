//! Stockage local de DBB : une base SQLite avec recherche plein texte (FTS5).
//!
//! Chaque PC garde sa propre copie des fiches : la recherche est instantanée et marche
//! hors ligne. Le module `sync` échange les modifications avec le serveur DBB.

mod consulted;
mod favorites;
mod import;
mod migrations;
mod nearby;
mod search;
mod sources;
mod sync;
mod trash;

use std::borrow::Cow;
use std::cell::Cell;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dbb_types::{
    entry_problem, normalize_tags, t, Entry, EntryInput, EntryKind, SavedEntry, SearchHit,
};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};

pub use import::Imported;
pub use search::build_fts_query;
use search::Scope;
pub use sources::{new_id, LocalFile, LocalSource};

/// Résultat des opérations du stockage.
pub type Result<T> = std::result::Result<T, Error>;

/// Erreurs du stockage, avec des messages lisibles par l'utilisateur.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{what} {err}", what = t!("erreur de la base locale :", "local database error:"), err = .0)]
    Sqlite(#[from] rusqlite::Error),
    #[error("{}", t!("Cette fiche n'existe plus.", "This note no longer exists."))]
    NotFound,
    #[error("{0}")]
    Invalid(&'static str),
}

/// Accès à la base locale.
pub struct Store {
    conn: Connection,
    /// Ce que SQLite disait des écritures des autres programmes, la dernière fois qu'on a regardé.
    outside: Cell<i64>,
}

impl Store {
    /// Ouvre (ou crée) la base au chemin donné et met son schéma à jour si besoin.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    /// Ouvre une base en mémoire, pour les tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        // Journal WAL : plus rapide et plus robuste en cas de coupure. Sans effet en mémoire.
        let _mode: String =
            conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrations::run(&conn)?;
        nearby::prepare(&conn)?;
        let store = Self {
            conn,
            outside: Cell::new(0),
        };
        store.changed_outside();
        Ok(store)
    }

    /// Un autre programme a-t-il écrit dans la base depuis la dernière fois qu'on a posé la question ?
    /// C'est le cas quand une IA branchée sur DBB crée ou modifie une fiche.
    pub fn changed_outside(&self) -> bool {
        let now = self
            .conn
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .unwrap_or_default();
        self.outside.replace(now) != now
    }

    /// Une suite d'écritures, toutes faites ou aucune. Un autre programme qui écrirait en même temps
    /// attend la fin dès le début : sinon, l'un des deux échouerait en cours de route.
    fn write(&self) -> rusqlite::Result<Transaction<'_>> {
        Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)
    }

    /// Enregistre une fiche ouverte dans l'éditeur, sauf si elle a changé entre-temps.
    ///
    /// `seen` est sa date de modification quand elle a été ouverte. Une autre date, et
    /// l'enregistrer effacerait ce qui a été écrit ailleurs sans que personne ne l'ait vu.
    pub fn save_seen(&self, input: EntryInput, seen: Option<i64>) -> Result<SavedEntry> {
        self.save_over(input, seen, None)
    }

    /// Comme [`Store::save_seen`], et la version remplacée va dans la corbeille sous le titre
    /// `kept_as` : de quoi la retrouver quand personne n'a relu la modification.
    pub fn save_over(
        &self,
        input: EntryInput,
        seen: Option<i64>,
        kept_as: Option<&str>,
    ) -> Result<SavedEntry> {
        check(&input)?;
        let tx = self.write()?;
        let current = match input.id.as_deref() {
            Some(id) => self.get(id)?,
            None => None,
        };
        if let Some(current) = current {
            if seen.is_some_and(|seen| seen != current.updated_at) {
                return Ok(SavedEntry::Changed(current));
            }
            if let Some(title) = kept_as {
                self.trash_copy(&current, title)?;
            }
        }
        let saved = self.put(input)?;
        tx.commit()?;
        Ok(SavedEntry::Saved(saved))
    }

    /// Crée la fiche (si `input.id` est absent) ou la met à jour, puis la renvoie. Supprimée
    /// entre-temps, elle sort de la corbeille : on ne perd pas ce qu'on vient d'écrire.
    pub fn save(&self, input: EntryInput) -> Result<Entry> {
        check(&input)?;
        let tx = self.write()?;
        let saved = self.put(input)?;
        tx.commit()?;
        Ok(saved)
    }

    /// L'enregistrement lui-même, dans une suite d'écritures déjà commencée.
    fn put(&self, input: EntryInput) -> Result<Entry> {
        let (title, body) = (without_nul(&input.title), without_nul(&input.body));
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid(t!(
                "Donne un titre à la fiche.",
                "Give the note a title."
            )));
        }
        let tags = without_nul(&normalize_tags(&input.tags).join(" ")).into_owned();
        let now = now_ms();
        let id = match input.id.filter(|id| !id.is_empty()) {
            Some(id) => {
                self.undelete(&id, now)?;
                // Toujours plus récente que la version d'avant, même écrite par un ordinateur dont
                // l'horloge avance : sinon le serveur la refuserait.
                let changed = self.conn.execute(
                    "UPDATE entries
                     SET kind = ?2, title = ?3, body = ?4, tags = ?5,
                         updated_at = max(?6, updated_at + 1), dirty = 1
                     WHERE id = ?1",
                    params![id, input.kind.as_str(), title, body, tags, now],
                )?;
                if changed == 0 {
                    return Err(Error::NotFound);
                }
                id
            }
            None => {
                let id = new_id();
                self.conn.execute(
                    "INSERT INTO entries (id, kind, title, body, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                    params![id, input.kind.as_str(), title, body, tags, now],
                )?;
                id
            }
        };
        self.get(&id)?.ok_or(Error::NotFound)
    }

    /// Renvoie la fiche, sauf si elle n'existe pas ou a été supprimée.
    pub fn get(&self, id: &str) -> Result<Option<Entry>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kind, title, body, tags, created_at, updated_at
             FROM entries
             WHERE id = ?1 AND deleted_at IS NULL",
        )?;
        Ok(stmt.query_row([id], entry_from_row).optional()?)
    }

    /// Supprime la fiche. Elle est seulement marquée supprimée : la synchronisation l'annonce aux
    /// autres ordinateurs, et la corbeille peut la rendre (voir le module `trash`).
    pub fn delete(&self, id: &str) -> Result<()> {
        let now = now_ms();
        let changed = self.conn.execute(
            "UPDATE entries
             SET deleted_at = ?2, updated_at = max(?2, updated_at + 1), dirty = 1
             WHERE id = ?1 AND deleted_at IS NULL",
            params![id, now],
        )?;
        self.delete_sources_of(id, now)?;
        if changed == 0 {
            Err(Error::NotFound)
        } else {
            Ok(())
        }
    }

    /// Nombre de fiches (hors fiches supprimées).
    pub fn count(&self) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM entries WHERE deleted_at IS NULL",
            [],
            |row| row.get(0),
        )?)
    }

    /// Toutes les fiches, de la plus ancienne à la plus récente, et si elles ont une étoile.
    pub fn all_entries(&self) -> Result<Vec<(Entry, bool)>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kind, title, body, tags, created_at, updated_at,
                    EXISTS (SELECT 1 FROM favorites WHERE entry_id = entries.id AND favorite = 1)
             FROM entries
             WHERE deleted_at IS NULL
             ORDER BY created_at, pk",
        )?;
        let entries = stmt.query_map([], |row| Ok((entry_from_row(row)?, row.get(7)?)))?;
        Ok(entries.collect::<rusqlite::Result<_>>()?)
    }

    /// Cherche dans les titres, contenus et tags. Une recherche vide renvoie les dernières
    /// fiches consultées, puis les autres en commençant par la dernière modifiée. Quand presque
    /// aucune ne contient tout ce qui est tapé, les plus proches suivent, marquées `close`.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        search::search(&self.conn, query, limit, Scope::All)
    }

    /// Les fiches les plus proches d'un texte libre, comme une demande faite à l'IA. Un mot en
    /// commun suffit ; plus il est rare et proche du titre, plus il compte.
    pub fn similar(&self, text: &str, limit: usize) -> Result<Vec<Entry>> {
        search::similar(&self.conn, text, limit)
    }

    /// Lit un réglage.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    /// Enregistre un réglage.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

fn entry_from_row(row: &Row<'_>) -> rusqlite::Result<Entry> {
    let kind: String = row.get(1)?;
    let tags: String = row.get(4)?;
    Ok(Entry {
        id: row.get(0)?,
        kind: EntryKind::parse(&kind).unwrap_or_default(),
        title: row.get(2)?,
        body: row.get(3)?,
        tags: split_tags(&tags),
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

/// Une fiche trop longue pour le serveur est refusée tout de suite, pendant qu'on l'a sous les yeux.
fn check(input: &EntryInput) -> Result<()> {
    let problem = entry_problem(
        input.title.trim(),
        &input.body,
        &normalize_tags(&input.tags),
    );
    problem.map_or(Ok(()), |problem| Err(Error::Invalid(problem)))
}

/// Un texte sans caractère nul : collé depuis un fichier abîmé, il ne se voit pas, et PostgreSQL, la
/// base du serveur, le refuse.
pub(crate) fn without_nul(text: &str) -> Cow<'_, str> {
    if text.contains('\0') {
        Cow::Owned(text.replace('\0', ""))
    } else {
        Cow::Borrowed(text)
    }
}

pub(crate) fn split_tags(tags: &str) -> Vec<String> {
    tags.split_whitespace().map(str::to_owned).collect()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbb_types::{HIGHLIGHT_END, HIGHLIGHT_START};

    fn store() -> Store {
        Store::open_in_memory().expect("base en mémoire")
    }

    fn new_entry(kind: EntryKind, title: &str, body: &str, tags: &[&str]) -> EntryInput {
        EntryInput {
            id: None,
            kind,
            title: title.into(),
            body: body.into(),
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
        }
    }

    fn titles(hits: &[SearchHit]) -> Vec<&str> {
        hits.iter().map(|hit| hit.title.as_str()).collect()
    }

    #[test]
    fn errors_follow_the_language() {
        use dbb_types::{with_lang, Lang};
        let untitled = || store().save(EntryInput::default()).unwrap_err().to_string();
        assert_eq!(untitled(), "Donne un titre à la fiche.");
        assert_eq!(with_lang(Lang::En, untitled), "Give the note a title.");
        let database = || Error::from(rusqlite::Error::InvalidQuery).to_string();
        assert!(database().starts_with("erreur de la base locale : "));
        assert!(with_lang(Lang::En, database).starts_with("local database error: "));
    }

    #[test]
    fn a_request_finds_the_closest_entries_whatever_its_words() {
        let store = store();
        for (title, body, tags) in [
            (
                "diskmgmt.msc : gérer les disques",
                "```\ndiskmgmt.msc\n```\nWin + R",
                ["windows"],
            ),
            (
                "Vider le cache DNS",
                "```\nipconfig /flushdns\n```",
                ["réseau"],
            ),
            (
                "Réparation des fichiers système",
                "```\nsfc /scannow\n```",
                ["windows"],
            ),
            (
                "Annuler le dernier commit",
                "```\ngit reset --soft HEAD~1\n```",
                ["git"],
            ),
        ] {
            store
                .save(new_entry(EntryKind::Snippet, title, body, &tags))
                .unwrap();
        }
        let closest = |text: &str| {
            let found = store.similar(text, 5).unwrap();
            found
                .first()
                .map(|entry| entry.title.clone())
                .unwrap_or_default()
        };
        // Demandées autrement que par leur titre : aucune ne contient tous ces mots.
        let request = "fais-moi une fiche pour ouvrir le gestionnaire de disque avec windows r";
        assert!(store
            .search(request, 5)
            .unwrap()
            .iter()
            .all(|hit| hit.close));
        assert_eq!(closest(request), "diskmgmt.msc : gérer les disques");
        assert_eq!(
            closest("comment réparer mon système ?"),
            "Réparation des fichiers système"
        );
        assert_eq!(closest("purger le cache dns"), "Vider le cache DNS");
        assert_eq!(
            closest("revenir sur mon dernier commit git"),
            "Annuler le dernier commit"
        );

        assert!(store.similar("crée une fiche", 5).unwrap().is_empty());
        assert!(store.similar("recette de crêpes", 5).unwrap().is_empty());
        assert_eq!(store.similar("windows disque système", 1).unwrap().len(), 1);
        let deleted = store.similar("cache dns", 1).unwrap().remove(0);
        store.delete(&deleted.id).unwrap();
        assert!(store.similar("cache dns", 5).unwrap().is_empty());
    }

    #[test]
    fn save_then_get() {
        let store = store();
        let saved = store
            .save(new_entry(
                EntryKind::Fix,
                "  Port 80 pris  ",
                "lsof -i :80",
                &["Réseau", "#linux"],
            ))
            .unwrap();
        assert_eq!(saved.title, "Port 80 pris");
        assert_eq!(saved.tags, vec!["réseau", "linux"]);
        assert_eq!(store.get(&saved.id).unwrap(), Some(saved));
        assert_eq!(store.count().unwrap(), 1);
    }

    #[test]
    fn title_is_required() {
        let err = store()
            .save(new_entry(EntryKind::Note, "   ", "texte", &[]))
            .unwrap_err();
        assert!(matches!(err, Error::Invalid(_)));
    }

    #[test]
    fn what_the_server_would_refuse_is_not_saved() {
        let store = store();
        let refused = |title: &str, body: &str, tags: &[&str]| {
            let saved = store.save(new_entry(EntryKind::Note, title, body, tags));
            matches!(saved, Err(Error::Invalid(_)))
        };
        assert!(refused(&"a".repeat(501), "texte", &[]));
        assert!(refused("Titre", &"a".repeat(1_000_001), &[]));
        assert!(refused("Titre", "texte", &[&"t".repeat(65)]));
        assert_eq!(store.count().unwrap(), 0);
        // Les espaces autour du titre ne sont pas gardés : ils ne comptent pas.
        assert!(!refused(&format!("  {}  ", "a".repeat(500)), "texte", &[]));
    }

    #[test]
    fn update_changes_content_and_search_index() {
        let store = store();
        let saved = store
            .save(new_entry(EntryKind::Note, "Ancien titre", "rien", &[]))
            .unwrap();
        let updated = store
            .save(EntryInput {
                id: Some(saved.id.clone()),
                title: "Nouveau titre".into(),
                ..new_entry(EntryKind::Note, "", "rien", &[])
            })
            .unwrap();
        assert_eq!(updated.id, saved.id);
        assert!(store.search("ancien", 10).unwrap().is_empty());
        assert_eq!(
            titles(&store.search("nouveau", 10).unwrap()),
            vec!["Nouveau titre"]
        );
    }

    #[test]
    fn updating_a_missing_entry_fails() {
        let input = EntryInput {
            id: Some("inconnu".into()),
            ..new_entry(EntryKind::Fix, "Titre", "", &[])
        };
        assert!(matches!(store().save(input).unwrap_err(), Error::NotFound));
    }

    #[test]
    fn search_ignores_accents_and_case() {
        let store = store();
        store
            .save(new_entry(
                EntryKind::Fix,
                "Problème de CERTIFICAT",
                "Le certificat a expiré.",
                &[],
            ))
            .unwrap();
        assert_eq!(
            titles(&store.search("probleme certif", 10).unwrap()),
            vec!["Problème de CERTIFICAT"]
        );
        assert_eq!(
            titles(&store.search("EXPIRE", 10).unwrap()),
            vec!["Problème de CERTIFICAT"]
        );
    }

    #[test]
    fn search_by_tag_only_looks_at_tags() {
        let store = store();
        store
            .save(new_entry(
                EntryKind::Snippet,
                "Lister les conteneurs",
                "docker ps",
                &["docker"],
            ))
            .unwrap();
        store
            .save(new_entry(
                EntryKind::Note,
                "Cours réseau",
                "on parle de docker",
                &["reseau"],
            ))
            .unwrap();
        assert_eq!(
            titles(&store.search("#dock", 10).unwrap()),
            vec!["Lister les conteneurs"]
        );
        assert_eq!(store.search("docker", 10).unwrap().len(), 2);
    }

    #[test]
    fn title_matches_rank_first() {
        let store = store();
        store
            .save(new_entry(
                EntryKind::Note,
                "Cours de maths",
                "un peu de nginx ici",
                &[],
            ))
            .unwrap();
        store
            .save(new_entry(
                EntryKind::Fix,
                "Erreur 502 nginx",
                "redémarrer le service",
                &[],
            ))
            .unwrap();
        assert_eq!(
            titles(&store.search("nginx", 10).unwrap())[0],
            "Erreur 502 nginx"
        );
    }

    #[test]
    fn snippet_marks_matches() {
        let store = store();
        store
            .save(new_entry(
                EntryKind::Fix,
                "Titre",
                "Il faut vider le cache DNS du poste.",
                &[],
            ))
            .unwrap();
        let hit = &store.search("cache", 10).unwrap()[0];
        assert!(
            hit.snippet
                .contains(&format!("{HIGHLIGHT_START}cache{HIGHLIGHT_END}")),
            "{:?}",
            hit.snippet
        );
    }

    /// Avec ou sans recherche, l'extrait se lit pareil. Les passages trouvés sont écrits ici entre
    /// crochets.
    #[test]
    fn snippets_read_the_same_with_and_without_a_query() {
        let store = store();
        store
            .save(new_entry(
                EntryKind::Fix,
                "Port 80 déjà pris",
                "## Cause\n\n- Apache tourne encore\n- il occupe le port\n\n## Solution\n\n\
                 ```bash\nsudo lsof -i :80\nsudo systemctl disable --now apache2\n\
                 sudo systemctl restart nginx\n```\n",
                &[],
            ))
            .unwrap();
        for (query, expected) in [
            (
                "",
                "Apache tourne encore · il occupe le port · sudo lsof -i :80 · \
                 sudo systemctl disable --now apache2 · sudo systemctl restart nginx",
            ),
            // Dans un titre, dans une liste, juste après le début d'un bloc de code.
            (
                "solution",
                "Apache tourne encore · il occupe le port · [Solution] · sudo lsof -i :80 · \
                 sudo systemctl disable --now apache2 · sudo systemctl restart nginx",
            ),
            (
                "occupe",
                "Apache tourne encore · il [occupe] le port · sudo lsof -i :80 · \
                 sudo systemctl disable --now apache2 · sudo systemctl restart nginx",
            ),
            (
                "sudo",
                "Apache tourne encore · il occupe le port · [sudo] lsof -i :80 · \
                 [sudo] systemctl disable --now apache2 · [sudo] systemctl restart nginx",
            ),
            // Trop loin du début de la fiche pour s'y voir.
            ("nginx", "…sudo systemctl restart [nginx]"),
            // Le langage du bloc de code, et un passage sur deux lignes, dont la sienne.
            (
                "bash",
                "Apache tourne encore · il occupe le port · sudo lsof -i :80 · \
                 sudo systemctl disable --now apache2 · sudo systemctl restart nginx",
            ),
            (
                "bash/sudo",
                "Apache tourne encore · il occupe le port · [sudo] lsof -i :80 · \
                 sudo systemctl disable --now apache2 · sudo systemctl restart nginx",
            ),
        ] {
            let snippet = store.search(query, 10).unwrap()[0]
                .snippet
                .replace(HIGHLIGHT_START, "[")
                .replace(HIGHLIGHT_END, "]");
            assert_eq!(snippet, expected, "« {query} »");
        }
    }

    #[test]
    fn deleted_entries_are_hidden() {
        let store = store();
        let saved = store
            .save(new_entry(EntryKind::Fix, "À supprimer", "texte", &[]))
            .unwrap();
        store.delete(&saved.id).unwrap();
        assert_eq!(store.get(&saved.id).unwrap(), None);
        assert!(store.search("supprimer", 10).unwrap().is_empty());
        assert!(store.search("", 10).unwrap().is_empty());
        assert_eq!(store.count().unwrap(), 0);
        assert!(matches!(
            store.delete(&saved.id).unwrap_err(),
            Error::NotFound
        ));
    }

    #[test]
    fn empty_query_lists_most_recent_first() {
        let store = store();
        store
            .save(new_entry(
                EntryKind::Note,
                "Première",
                "## Résumé\nTexte",
                &[],
            ))
            .unwrap();
        std::thread::sleep(Duration::from_millis(5));
        store
            .save(new_entry(EntryKind::Note, "Deuxième", "", &[]))
            .unwrap();
        let hits = store.search("   ", 10).unwrap();
        assert_eq!(titles(&hits), vec!["Deuxième", "Première"]);
        assert_eq!(hits[1].snippet, "Texte");
    }

    #[test]
    fn odd_input_never_breaks_search() {
        let store = store();
        store
            .save(new_entry(
                EntryKind::Snippet,
                "C++ et (parenthèses)",
                "a\"b NOT x",
                &[],
            ))
            .unwrap();
        for query in [
            "\"",
            "-",
            "*",
            "(",
            ")",
            "AND",
            "NOT x",
            "a\"b",
            "#",
            "c++",
            "NEAR(a b)",
            "^",
            "x:y",
        ] {
            assert!(
                store.search(query, 10).is_ok(),
                "la recherche « {query} » a échoué"
            );
        }
    }

    #[test]
    fn settings_roundtrip() {
        let store = store();
        assert_eq!(store.setting("shortcut").unwrap(), None);
        store.set_setting("shortcut", "Alt+Space").unwrap();
        store.set_setting("shortcut", "Control+K").unwrap();
        assert_eq!(
            store.setting("shortcut").unwrap().as_deref(),
            Some("Control+K")
        );
    }

    #[test]
    fn data_survives_reopening() {
        let path = std::env::temp_dir().join(format!("dbb-test-{}.sqlite3", uuid::Uuid::now_v7()));
        let id = {
            let store = Store::open(&path).unwrap();
            store
                .save(new_entry(EntryKind::Fix, "Persistant", "toujours là", &[]))
                .unwrap()
                .id
        };
        let store = Store::open(&path).unwrap();
        assert_eq!(
            store.get(&id).unwrap().map(|entry| entry.title),
            Some("Persistant".into())
        );
        drop(store);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
}
