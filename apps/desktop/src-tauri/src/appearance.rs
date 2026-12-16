//! Apparence des fenêtres : l'effet Liquid Glass de macOS, réglable dans Réglages →
//! Général. La barre de recherche est posée sur le vrai verre de macOS 26 (voir
//! [`crate::glass`]) ; l'éditeur et les Réglages reçoivent l'effet de fenêtre de Tauri, que
//! macOS 15 et avant remplacent par le verre dépoli classique. Les autres systèmes gardent
//! des fenêtres opaques.

use dbb_types::{GlassState, GlassStyle, DEFAULT_GLASS_TINT};
use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::glass;
use crate::state::AppState;
use crate::windows::PALETTE;

const GLASS_SETTING: &str = "glass";
const GLASS_STYLE_SETTING: &str = "glass_style";
const GLASS_TINT_SETTING: &str = "glass_tint";
/// Événement envoyé aux fenêtres quand l'effet change, pour adapter leurs fonds.
pub const GLASS_EVENT: &str = "glass-changed";
/// Rayon des coins de la barre de recherche classique, le même qu'en CSS.
pub const PALETTE_RADIUS: f64 = 14.0;

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    app.state::<AppState>()
        .store()
        .ok()
        .and_then(|store| store.setting(key).ok().flatten())
}

/// L'effet verre est-il actif ? Seulement sur Mac, où il est activé par défaut.
pub fn glass_enabled(app: &AppHandle) -> bool {
    cfg!(target_os = "macos") && setting(app, GLASS_SETTING).as_deref() != Some("0")
}

/// Verre de la barre de recherche : dépoli par défaut.
pub fn glass_style(app: &AppHandle) -> GlassStyle {
    setting(app, GLASS_STYLE_SETTING)
        .and_then(|value| GlassStyle::parse(&value))
        .unwrap_or_default()
}

/// Teinte posée sur ce verre, de 0 à 100.
pub fn glass_tint(app: &AppHandle) -> u8 {
    setting(app, GLASS_TINT_SETTING)
        .and_then(|value| value.parse::<u8>().ok())
        .map_or(DEFAULT_GLASS_TINT, |tint| tint.min(100))
}

/// Ce que les fenêtres doivent savoir de l'effet.
pub fn state(app: &AppHandle) -> GlassState {
    GlassState {
        enabled: glass_enabled(app),
        native: glass::available(),
        style: glass_style(app),
    }
}

/// Paramètres à ajouter à l'adresse d'une fenêtre, pour qu'elle s'affiche directement avec
/// le bon fond : `glass=1` (effet de fenêtre), `glass=native` (vrai verre sous la barre de
/// recherche) et le style de ce verre.
pub fn url_params(app: &AppHandle, label: &str) -> Option<String> {
    if !glass_enabled(app) {
        return None;
    }
    if label == PALETTE && glass::available() {
        Some(format!(
            "glass=native&glass_style={}",
            glass_style(app).as_str()
        ))
    } else {
        Some("glass=1".to_string())
    }
}

/// Pose (ou retire) l'effet de fenêtre. La barre de recherche, quand le vrai verre existe,
/// n'en a pas : elle a ses propres pièces de verre.
pub fn apply(window: &WebviewWindow, enabled: bool, radius: Option<f64>) {
    if !cfg!(target_os = "macos") || (window.label() == PALETTE && glass::available()) {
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

fn save(app: &AppHandle, key: &str, value: &str) -> Result<(), String> {
    app.state::<AppState>()
        .store()?
        .set_setting(key, value)
        .map_err(|err| err.to_string())
}

/// Prévient les fenêtres que l'effet a changé.
fn announce(app: &AppHandle) {
    let _ = app.emit(GLASS_EVENT, state(app));
}

/// Active ou coupe l'effet, sur toutes les fenêtres ouvertes.
pub fn set_glass(app: &AppHandle, enabled: bool) -> Result<(), String> {
    save(app, GLASS_SETTING, if enabled { "1" } else { "0" })?;
    for (label, window) in app.webview_windows() {
        let radius = (label == PALETTE).then_some(PALETTE_RADIUS);
        apply(&window, enabled, radius);
    }
    glass::refresh_palette(app);
    announce(app);
    Ok(())
}

/// Change le verre de la barre de recherche : appliqué tout de suite, même pendant qu'on
/// fait glisser le curseur de la teinte.
pub fn set_glass_look(app: &AppHandle, style: GlassStyle, tint: u8) -> Result<(), String> {
    let style_changed = style != glass_style(app);
    save(app, GLASS_STYLE_SETTING, style.as_str())?;
    save(app, GLASS_TINT_SETTING, &tint.min(100).to_string())?;
    glass::refresh_palette(app);
    // La page de la barre adapte ses textes au verre transparent.
    if style_changed {
        announce(app);
    }
    Ok(())
}
