//! Apparence des fenêtres : l'effet Liquid Glass de macOS, réglable dans Réglages →
//! Général. Sur macOS 15 et avant, Tauri le remplace par le verre dépoli classique. Les
//! autres systèmes gardent des fenêtres opaques.

use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::state::AppState;

const GLASS_SETTING: &str = "glass";
/// Événement envoyé aux fenêtres quand l'effet change, pour adapter leurs fonds.
pub const GLASS_EVENT: &str = "glass-changed";
/// Rayon des coins de la barre de recherche, le même qu'en CSS.
pub const PALETTE_RADIUS: f64 = 14.0;

/// L'effet verre est-il actif ? Seulement sur Mac, où il est activé par défaut.
pub fn glass_enabled(app: &AppHandle) -> bool {
    cfg!(target_os = "macos")
        && app
            .state::<AppState>()
            .store()
            .ok()
            .and_then(|store| store.setting(GLASS_SETTING).ok().flatten())
            .as_deref()
            != Some("0")
}

/// Paramètre à ajouter à l'adresse d'une fenêtre, pour qu'elle s'affiche directement avec
/// le bon fond.
pub fn url_param(app: &AppHandle) -> Option<&'static str> {
    glass_enabled(app).then_some("glass=1")
}

/// Pose (ou retire) l'effet sur une fenêtre.
pub fn apply(window: &WebviewWindow, enabled: bool, radius: Option<f64>) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let effects = enabled.then(|| effects(radius));
    if let Err(err) = window.set_effects(effects) {
        eprintln!("DBB : impossible d'appliquer l'effet verre : {err}");
    }
}

/// Liquid Glass sur macOS 26 et plus, verre dépoli avant.
fn effects(radius: Option<f64>) -> WindowEffectsConfig {
    let builder = EffectsBuilder::new()
        .effect(Effect::LiquidGlassRegular)
        .effect(Effect::UnderWindowBackground);
    match radius {
        Some(radius) => builder.radius(radius).build(),
        None => builder.build(),
    }
}

/// Active ou coupe l'effet, sur toutes les fenêtres ouvertes.
pub fn set_glass(app: &AppHandle, enabled: bool) -> Result<(), String> {
    app.state::<AppState>()
        .store()?
        .set_setting(GLASS_SETTING, if enabled { "1" } else { "0" })
        .map_err(|err| err.to_string())?;
    for (label, window) in app.webview_windows() {
        let radius = (label == crate::windows::PALETTE).then_some(PALETTE_RADIUS);
        apply(&window, enabled, radius);
    }
    let _ = app.emit(GLASS_EVENT, enabled);
    Ok(())
}
