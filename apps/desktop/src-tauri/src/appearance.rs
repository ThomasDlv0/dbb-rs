//! Apparence des fenêtres, réglable dans Réglages → Apparence.
//!
//! - Mac : l'effet Liquid Glass. Sur macOS 26 et plus, les pages sont posées sur le vrai verre
//!   (voir [`crate::glass`]) ; avant, les fenêtres reçoivent l'effet de fenêtre de Tauri, le
//!   verre dépoli classique.
//! - Windows et Linux : des fenêtres transparentes, si on le demande. La page peint son fond
//!   avec l'opacité choisie. Windows peut en plus flouter ce qu'il y a derrière ; sous Linux,
//!   ce flou appartient au bureau (GNOME, KDE…), une app ne peut pas le demander.

use dbb_types::{GlassState, GlassStyle, DEFAULT_GLASS_TINT, DEFAULT_WINDOW_TINT};
use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Color, Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, Theme, WebviewWindow};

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

/// L'effet est-il actif ? Par défaut, sur Mac seulement.
pub fn glass_enabled(app: &AppHandle) -> bool {
    match setting(app, GLASS_SETTING).as_deref() {
        Some("0") => false,
        Some("1") => true,
        _ => cfg!(target_os = "macos"),
    }
}

/// Le verre des fenêtres : dépoli par défaut, toujours transparent sous Linux.
pub fn glass_style(app: &AppHandle) -> GlassStyle {
    if cfg!(target_os = "linux") {
        return GlassStyle::Clear;
    }
    setting(app, GLASS_STYLE_SETTING)
        .and_then(|value| GlassStyle::parse(&value))
        .unwrap_or_default()
}

/// Teinte posée sur ce verre, de 0 à 100.
pub fn glass_tint(app: &AppHandle) -> u8 {
    let default = if cfg!(target_os = "macos") {
        DEFAULT_GLASS_TINT
    } else {
        DEFAULT_WINDOW_TINT
    };
    setting(app, GLASS_TINT_SETTING)
        .and_then(|value| value.parse::<u8>().ok())
        .map_or(default, |tint| tint.min(100))
}

/// Ce que les fenêtres doivent savoir de l'effet.
pub fn state(app: &AppHandle) -> GlassState {
    GlassState {
        enabled: glass_enabled(app),
        native: glass::available(),
        style: glass_style(app),
        tint: glass_tint(app),
    }
}

/// Paramètres à ajouter à l'adresse d'une fenêtre, pour qu'elle s'affiche directement avec
/// le bon fond : `glass=native` (vrai verre sous ses pièces, macOS 26 et plus) avec le
/// style de ce verre, ou `glass=1` : l'effet de fenêtre des macOS plus anciens, et les fenêtres
/// transparentes de Windows et de Linux, avec leur opacité.
pub fn url_params(app: &AppHandle) -> Option<String> {
    if !glass_enabled(app) {
        return None;
    }
    let kind = if glass::available() { "native" } else { "1" };
    Some(format!(
        "glass={kind}&glass_style={}&glass_tint={}",
        glass_style(app).as_str(),
        glass_tint(app)
    ))
}

/// Pose (ou retire) l'effet de fenêtre du système : le verre dépoli des macOS sans le vrai
/// verre, le flou de Windows.
pub fn apply(window: &WebviewWindow) {
    let app = window.app_handle();
    let enabled = glass_enabled(app);
    let effects = if cfg!(target_os = "macos") {
        // Avec le vrai verre, les fenêtres n'ont pas d'effet : ses pièces sont posées sous la
        // page.
        if glass::available() {
            return;
        }
        enabled.then(|| vibrancy(window.label() == PALETTE))
    } else if cfg!(target_os = "windows") {
        paint_backdrop(window);
        let blurred = enabled && glass_style(app) == GlassStyle::Regular;
        blurred.then(|| EffectsBuilder::new().effect(Effect::Acrylic).build())
    } else {
        return;
    };
    if let Err(err) = window.set_effects(effects) {
        eprintln!("DBB : impossible d'appliquer l'effet de fenêtre : {err}");
    }
}

/// Sous Windows, ce qui est peint sous une page : rien si on doit voir au travers, sinon le fond
/// du thème (`--bg`, dans la feuille de style). Sans cela, Windows laisse du blanc : une fenêtre
/// transparente resterait blanche, et une fenêtre sombre s'ouvrirait sur un éclair.
pub fn backdrop(app: &AppHandle, theme: Option<Theme>) -> Color {
    if glass_enabled(app) {
        Color(0, 0, 0, 0)
    } else if theme == Some(Theme::Dark) {
        Color(32, 32, 32, 255)
    } else {
        Color(243, 243, 243, 255)
    }
}

/// Met ce fond à jour : l'apparence ou le thème a changé.
pub fn paint_backdrop(window: &WebviewWindow) {
    if !cfg!(target_os = "windows") {
        return;
    }
    let color = backdrop(window.app_handle(), window.theme().ok());
    if let Err(err) = window.set_background_color(Some(color)) {
        eprintln!("DBB : impossible de changer le fond de la fenêtre : {err}");
    }
}

fn apply_all(app: &AppHandle) {
    for window in app.webview_windows().values() {
        apply(window);
    }
}

/// Le verre dépoli des macOS sans Liquid Glass, aux coins arrondis pour la barre de recherche.
fn vibrancy(palette: bool) -> WindowEffectsConfig {
    let builder = EffectsBuilder::new().effect(Effect::UnderWindowBackground);
    if palette {
        builder.radius(PALETTE_RADIUS).build()
    } else {
        builder.build()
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

/// Active ou coupe l'effet, sur toutes les fenêtres ouvertes. Avec le vrai verre de macOS,
/// c'est chaque page qui fait ensuite poser ou retirer ses pièces, une fois son fond prêt : on
/// ne voit jamais une fenêtre vide.
pub fn set_glass(app: &AppHandle, enabled: bool) -> Result<(), String> {
    save(app, GLASS_SETTING, if enabled { "1" } else { "0" })?;
    apply_all(app);
    announce(app);
    Ok(())
}

/// Change le verre des fenêtres : appliqué tout de suite, même pendant qu'on fait glisser
/// le curseur de la teinte.
pub fn set_glass_look(app: &AppHandle, style: GlassStyle, tint: u8) -> Result<(), String> {
    let style_changed = style != glass_style(app);
    save(app, GLASS_STYLE_SETTING, style.as_str())?;
    save(app, GLASS_TINT_SETTING, &tint.min(100).to_string())?;
    glass::refresh_all(app);
    if style_changed {
        apply_all(app);
    }
    // Les pages adaptent leurs textes au verre transparent. Sous Windows et Linux, elles
    // peignent aussi la teinte.
    if style_changed || !cfg!(target_os = "macos") {
        announce(app);
    }
    Ok(())
}
