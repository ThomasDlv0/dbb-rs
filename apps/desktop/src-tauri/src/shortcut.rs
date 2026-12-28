//! Le raccourci clavier global qui ouvre la barre de recherche.

use std::sync::atomic::Ordering;

use dbb_types::{pretty_shortcut, tf, DEFAULT_SHORTCUT};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::state::AppState;

const SETTING_KEY: &str = "shortcut";
const LABEL_KEY: &str = "shortcut_label";

/// Nom de la touche du raccourci tel qu'écrit sur le clavier de l'utilisateur, s'il est connu.
pub fn label(state: &AppState) -> Option<String> {
    state
        .store()
        .ok()
        .and_then(|store| store.setting(LABEL_KEY).ok().flatten())
        .filter(|label| !label.trim().is_empty())
}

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
    *current_lock(app) = saved;
}

/// Remplace le raccourci global. L'ancien reste actif si le nouveau est refusé.
pub fn change(app: &AppHandle, accelerator: &str, label: Option<&str>) -> Result<(), String> {
    let accelerator = accelerator.trim();
    let new = parse(accelerator)?;
    let state = app.state::<AppState>();
    let mut current = current_lock(app);
    // Pendant un enregistrement, l'ancien raccourci est déjà désactivé.
    let suspended = state.shortcut_suspended.load(Ordering::SeqCst);
    let active = parse(&current).ok().filter(|_| !suspended);
    let manager = app.global_shortcut();

    if active != Some(new) {
        manager.register(new).map_err(|err| {
            let shown = pretty_shortcut(accelerator, cfg!(target_os = "macos"));
            tf!(
                "Impossible d'utiliser {shown} : ce raccourci est sans doute déjà pris par le système ou une autre app ({err}).",
                "Couldn't use {shown}: this shortcut is probably already taken by the system or another app ({err}).",
                shown,
                err
            )
        })?;
        if let Some(old) = active {
            let _ = manager.unregister(old);
        }
    }
    state.shortcut_suspended.store(false, Ordering::SeqCst);
    {
        let store = state.store()?;
        store
            .set_setting(SETTING_KEY, accelerator)
            .map_err(|err| err.to_string())?;
        // Nom de la touche sur le clavier de l'utilisateur ; vide pour les raccourcis proposés.
        store
            .set_setting(LABEL_KEY, label.map(str::trim).unwrap_or_default())
            .map_err(|err| err.to_string())?;
    }
    *current = accelerator.to_string();
    #[cfg(debug_assertions)]
    eprintln!("[dbb] raccourci actif : {accelerator}");
    Ok(())
}

/// Désactive le raccourci le temps d'en enregistrer un nouveau : sinon le système
/// l'intercepte avant qu'il n'arrive à la fenêtre des réglages.
pub fn suspend(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.shortcut_suspended.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Ok(shortcut) = parse(&current_lock(app)) {
        let _ = app.global_shortcut().unregister(shortcut);
    }
    #[cfg(debug_assertions)]
    eprintln!("[dbb] raccourci en pause");
}

/// Réactive le raccourci s'il était en pause.
pub fn resume(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.shortcut_suspended.swap(false, Ordering::SeqCst) {
        return;
    }
    let current = current_lock(app).clone();
    let registered = parse(&current).and_then(|shortcut| {
        app.global_shortcut()
            .register(shortcut)
            .map_err(|err| err.to_string())
    });
    if let Err(err) = registered {
        eprintln!("DBB : le raccourci « {current} » n'a pas pu être réactivé : {err}");
    }
    #[cfg(debug_assertions)]
    eprintln!("[dbb] raccourci réactivé : {current}");
}

fn current_lock(app: &AppHandle) -> std::sync::MutexGuard<'_, String> {
    app.state::<AppState>()
        .inner()
        .shortcut
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn parse(accelerator: &str) -> Result<Shortcut, String> {
    accelerator.parse::<Shortcut>().map_err(|err| {
        tf!(
            "Raccourci « {accelerator} » invalide : {err}",
            "Invalid shortcut “{accelerator}”: {err}",
            accelerator,
            err
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toutes les touches que la fenêtre Réglages peut enregistrer doivent être comprises
    /// par le gestionnaire de raccourcis globaux.
    #[test]
    fn every_recordable_key_is_accepted() {
        let keys = [
            "A",
            "K",
            "Z",
            "0",
            "9",
            "F1",
            "F12",
            "Space",
            "Enter",
            "Backquote",
            "Minus",
            "Equal",
            "BracketLeft",
            "BracketRight",
            "Backslash",
            "Semicolon",
            "Quote",
            "Comma",
            "Period",
            "Slash",
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
            "Home",
            "End",
            "PageUp",
            "PageDown",
        ];
        for key in keys {
            for modifiers in ["Alt", "Control+Shift", "Command+Alt", "Super"] {
                let accelerator = format!("{modifiers}+{key}");
                assert!(parse(&accelerator).is_ok(), "{accelerator} refusé");
            }
        }
        for preset in dbb_types::SHORTCUT_PRESETS {
            assert!(parse(preset).is_ok(), "{preset} refusé");
        }
    }
}
