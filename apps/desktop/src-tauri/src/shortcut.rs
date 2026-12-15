//! Le raccourci clavier global qui ouvre la barre de recherche.

use dbb_types::DEFAULT_SHORTCUT;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::state::AppState;

const SETTING_KEY: &str = "shortcut";

/// Active le raccourci enregistré (ou celui par défaut) au démarrage.
pub fn register_saved(app: &AppHandle) {
    let state = app.state::<AppState>();
    let saved = state
        .store()
        .ok()
        .and_then(|store| store.setting(SETTING_KEY).ok().flatten())
        .unwrap_or_else(|| DEFAULT_SHORTCUT.to_string());

    let registered = parse(&saved).and_then(|shortcut| {
        app.global_shortcut()
            .register(shortcut)
            .map_err(|err| err.to_string())
    });
    if let Err(err) = registered {
        // L'app reste utilisable via l'icône du menu ; le réglage permet d'en choisir un autre.
        eprintln!("DBB : le raccourci « {saved} » n'a pas pu être activé : {err}");
    }
    let mut current = state
        .shortcut
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *current = saved;
}

/// Remplace le raccourci global. L'ancien reste actif si le nouveau est refusé.
pub fn change(app: &AppHandle, accelerator: &str) -> Result<(), String> {
    let accelerator = accelerator.trim();
    let new = parse(accelerator)?;
    let state = app.state::<AppState>();
    let mut current = state
        .shortcut
        .lock()
        .map_err(|_| "Réglages bloqués : relance DBB.".to_string())?;
    let old = parse(&current).ok();
    let manager = app.global_shortcut();

    if old != Some(new) {
        manager.register(new).map_err(|err| {
            format!("Impossible d'utiliser « {accelerator} » ({err}). Il est peut-être déjà pris par une autre app.")
        })?;
        if let Some(old) = old {
            let _ = manager.unregister(old);
        }
    }
    state
        .store()?
        .set_setting(SETTING_KEY, accelerator)
        .map_err(|err| err.to_string())?;
    *current = accelerator.to_string();
    Ok(())
}

fn parse(accelerator: &str) -> Result<Shortcut, String> {
    accelerator
        .parse::<Shortcut>()
        .map_err(|err| format!("Raccourci « {accelerator} » invalide : {err}"))
}
