//! L'app et le connecteur des IA ouvrent la même base, chacun dans son programme.

use std::path::PathBuf;
use std::sync::Barrier;
use std::thread;

use dbb_store::{new_id, Store};
use dbb_types::{EntryInput, SavedEntry};
use rusqlite::Connection;

/// Une base dans un dossier à elle, effacé à la fin.
struct Shared(PathBuf);

impl Shared {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("dbb-deux-{}", new_id()));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn open(&self) -> Store {
        Store::open(self.0.join("dbb.sqlite3")).unwrap()
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn note(id: Option<&str>, title: &str, body: &str) -> EntryInput {
    EntryInput {
        id: id.map(str::to_string),
        title: title.into(),
        body: body.into(),
        ..EntryInput::default()
    }
}

/// Après une mise à jour de DBB : le premier qui ouvre la base la met au goût du jour, l'autre attend.
#[test]
fn both_can_open_an_older_database_at_once() {
    for _ in 0..8 {
        let shared = Shared::new();
        shared.open().save(note(None, "Fiche", "")).unwrap();
        Connection::open(shared.0.join("dbb.sqlite3"))
            .unwrap()
            .execute_batch(
                "DROP TRIGGER entries_keep_base;
                 DROP TRIGGER entries_forget_base;
                 DROP TABLE bases;
                 PRAGMA user_version = 4;",
            )
            .unwrap();
        let start = Barrier::new(4);
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    start.wait();
                    shared.open().save(note(None, "Fiche", "")).unwrap();
                });
            }
        });
        assert_eq!(shared.open().count().unwrap(), 5);
    }
}

#[test]
fn the_app_learns_what_the_connector_wrote() {
    let shared = Shared::new();
    let (app, connector) = (shared.open(), shared.open());
    assert!(!app.changed_outside());
    app.save(note(None, "Écrite ici", "")).unwrap();
    assert!(!app.changed_outside());

    connector.save(note(None, "Écrite par une IA", "")).unwrap();
    assert!(app.changed_outside());
    // Une fois dit, c'est dit.
    assert!(!app.changed_outside());
    assert_eq!(app.search("IA", 5).unwrap().len(), 1);
    assert_eq!(app.pending_count().unwrap(), 2);
}

#[test]
fn neither_overwrites_the_other() {
    let shared = Shared::new();
    let id = shared.open().save(note(None, "Compteur", "0")).unwrap().id;
    // Chacun ajoute 1, cinquante fois, en relisant quand l'autre est passé avant lui.
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                let store = shared.open();
                for _ in 0..50 {
                    loop {
                        let seen = store.get(&id).unwrap().unwrap();
                        let next = seen.body.parse::<u32>().unwrap() + 1;
                        let input = note(Some(&id), "Compteur", &next.to_string());
                        match store.save_over(input, Some(seen.updated_at), None).unwrap() {
                            SavedEntry::Saved(_) => break,
                            SavedEntry::Changed(_) => {}
                        }
                    }
                }
            });
        }
    });
    assert_eq!(shared.open().get(&id).unwrap().unwrap().body, "100");
}

#[test]
fn a_replaced_version_waits_in_the_trash() {
    let store = Store::open_in_memory().unwrap();
    let first = store.save(note(None, "DNS", "avant")).unwrap();
    let change = note(Some(&first.id), "DNS", "après");
    let saved = store
        .save_over(change.clone(), Some(first.updated_at), Some("DNS (avant)"))
        .unwrap();
    assert!(matches!(saved, SavedEntry::Saved(entry) if entry.body == "après"));
    let kept = store.trash().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].title, "DNS (avant)");
    assert_eq!(store.count().unwrap(), 1);
    assert_eq!(store.restore(&kept[0].id).unwrap().body, "avant");

    // Rien n'est remplacé : rien n'est gardé.
    let refused = store
        .save_over(change, Some(first.updated_at), Some("DNS (avant)"))
        .unwrap();
    assert!(matches!(refused, SavedEntry::Changed(_)));
    assert!(store.trash().unwrap().is_empty());
}
