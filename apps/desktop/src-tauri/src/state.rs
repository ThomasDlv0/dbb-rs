//! État partagé par les commandes et les fenêtres.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::sync::{Mutex, MutexGuard};

use dbb_store::Store;
use dbb_types::{t, GlassShape};

use crate::windows::Focus;

pub struct AppState {
    store: Mutex<Store>,
    /// Dossier des données de l'app (base SQLite).
    pub data_dir: PathBuf,
    /// Raccourci global enregistré, par exemple `Alt+Space`.
    pub shortcut: Mutex<String>,
    /// Vrai pendant l'enregistrement d'un nouveau raccourci : l'actuel est désactivé.
    pub shortcut_suspended: AtomicBool,
    /// Moment (en ms) où la barre de recherche a été affichée pour la dernière fois.
    pub palette_shown_at: AtomicI64,
    /// Fenêtres de DBB qu'on a regardées, et si la dernière est encore devant.
    pub focus: Mutex<Focus>,
    /// Les Réglages ont été ouverts depuis une fiche : les fermer y ramène.
    pub settings_from_entry: AtomicBool,
    /// Pièces de verre de chaque fenêtre, telles que sa page les a mesurées.
    pub glass_shapes: Mutex<HashMap<String, Vec<GlassShape>>>,
}

impl AppState {
    pub fn new(store: Store, data_dir: PathBuf) -> Self {
        Self {
            store: Mutex::new(store),
            data_dir,
            shortcut: Mutex::new(String::new()),
            shortcut_suspended: AtomicBool::new(false),
            palette_shown_at: AtomicI64::new(0),
            focus: Mutex::default(),
            settings_from_entry: AtomicBool::new(false),
            glass_shapes: Mutex::new(HashMap::new()),
        }
    }

    /// La base locale, pour la synchronisation qui la verrouille brièvement entre deux
    /// échanges réseau.
    pub fn store_lock(&self) -> &Mutex<Store> {
        &self.store
    }

    /// Accès exclusif à la base locale.
    pub fn store(&self) -> Result<MutexGuard<'_, Store>, String> {
        self.store.lock().map_err(|_| {
            t!(
                "La base locale est bloquée : relance DBB.",
                "The local database is locked: restart DBB."
            )
            .to_string()
        })
    }
}
