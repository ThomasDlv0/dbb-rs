//! Les fenêtres de DBB : la barre de recherche (toujours créée, cachée tant qu'on ne
//! l'appelle pas), les fenêtres d'édition et les réglages.

use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

use crate::shortcut;
use crate::state::AppState;

const PALETTE: &str = "palette";
const SETTINGS: &str = "settings";

/// Événement envoyé à l'interface chaque fois que la barre de recherche s'affiche :
/// elle remet alors le curseur dans le champ et actualise les résultats.
const PALETTE_SHOWN_EVENT: &str = "palette-shown";
/// Événement envoyé aux Réglages déjà ouverts pour qu'ils changent d'onglet.
const SETTINGS_TAB_EVENT: &str = "settings-tab";

/// Délai pendant lequel on ignore la perte de focus juste après l'affichage : certains
/// systèmes envoient un « focus perdu » parasite au moment où la fenêtre apparaît.
const BLUR_GRACE_MS: i64 = 300;

/// Crée la barre de recherche, cachée.
pub fn create_palette(app: &AppHandle) -> tauri::Result<()> {
    let builder =
        WebviewWindowBuilder::new(app, PALETTE, WebviewUrl::App("index.html#/palette".into()))
            .title("DBB")
            .inner_size(780.0, 500.0)
            .resizable(false)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible_on_all_workspaces(true)
            .shadow(true)
            .visible(false);
    // Sur Mac, fond transparent pour avoir des coins arrondis.
    #[cfg(target_os = "macos")]
    let builder = builder.transparent(true);
    let window = builder.build()?;

    // Comme Spotlight : la barre disparaît dès qu'on clique ailleurs.
    let app = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            let shown_at = app
                .state::<AppState>()
                .palette_shown_at
                .load(Ordering::Relaxed);
            if now_ms() - shown_at > BLUR_GRACE_MS {
                hide_palette(&app);
            }
        }
    });
    Ok(())
}

/// Affiche la barre de recherche sur l'écran où se trouve la souris.
pub fn show_palette(app: &AppHandle) {
    let Some(window) = app.get_webview_window(PALETTE) else {
        return;
    };
    app.state::<AppState>()
        .palette_shown_at
        .store(now_ms(), Ordering::Relaxed);
    place_on_active_screen(app, &window);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = app.emit(PALETTE_SHOWN_EVENT, ());
    // Les fiches modifiées sur un autre ordinateur arrivent pendant qu'on tape.
    crate::sync::request_if_stale(app);
}

pub fn hide_palette(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PALETTE) {
        let _ = window.hide();
    }
}

/// Le raccourci global ouvre la barre, ou la referme si elle est déjà au premier plan.
pub fn toggle_palette(app: &AppHandle) {
    let Some(window) = app.get_webview_window(PALETTE) else {
        return;
    };
    let in_front = window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false);
    if in_front {
        let _ = window.hide();
    } else {
        show_palette(app);
    }
}

/// Ouvre une fiche dans sa propre fenêtre, ou une fenêtre de nouvelle fiche
/// (avec éventuellement un titre déjà rempli).
pub fn open_editor(
    app: &AppHandle,
    id: Option<String>,
    title: Option<String>,
) -> tauri::Result<()> {
    let label = match &id {
        Some(id) => format!("editor-{}", label_part(id)),
        None => format!("editor-new-{}", now_ms()),
    };
    if let Some(window) = app.get_webview_window(&label) {
        return bring_to_front(&window);
    }

    let mut params = Vec::new();
    if let Some(id) = &id {
        params.push(format!("id={}", encode_component(id)));
    }
    if let Some(title) = title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
    {
        params.push(format!("title={}", encode_component(title)));
    }
    let mut url = String::from("index.html#/editor");
    if !params.is_empty() {
        url.push('?');
        url.push_str(&params.join("&"));
    }

    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title(if id.is_some() {
            "Fiche — DBB"
        } else {
            "Nouvelle fiche — DBB"
        })
        .inner_size(980.0, 720.0)
        .min_inner_size(640.0, 460.0)
        .center()
        .build()?;
    window.set_focus()
}

/// Ouvre les Réglages, sur un onglet précis si besoin (`general`, `ai`, `entries`,
/// `updates`). Déjà ouverts, ils passent devant et changent d'onglet.
pub fn open_settings(app: &AppHandle, tab: Option<&str>) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(SETTINGS) {
        if let Some(tab) = tab {
            app.emit_to(SETTINGS, SETTINGS_TAB_EVENT, tab)?;
        }
        return bring_to_front(&window);
    }
    let url = match tab {
        Some(tab) => format!("index.html#/settings?tab={}", encode_component(tab)),
        None => "index.html#/settings".to_string(),
    };
    let window = WebviewWindowBuilder::new(app, SETTINGS, WebviewUrl::App(url.into()))
        .title("Réglages — DBB")
        .inner_size(620.0, 600.0)
        .min_inner_size(480.0, 420.0)
        .center()
        .build()?;
    // Si la fenêtre se ferme pendant l'enregistrement d'un raccourci, on réactive l'ancien.
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            shortcut::resume(&handle);
        }
    });
    window.set_focus()
}

fn bring_to_front(window: &WebviewWindow) -> tauri::Result<()> {
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

/// Centre la fenêtre horizontalement, au premier cinquième de l'écran où est la souris.
fn place_on_active_screen(app: &AppHandle, window: &WebviewWindow) {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|cursor| app.monitor_from_point(cursor.x, cursor.y).ok().flatten())
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let (Some(monitor), Ok(size)) = (monitor, window.outer_size()) else {
        let _ = window.center();
        return;
    };
    let origin = monitor.position();
    let screen = monitor.size();
    let x = origin.x + (screen.width as i32 - size.width as i32) / 2;
    let y = origin.y + (screen.height as f64 * 0.2) as i32;
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Les étiquettes de fenêtre n'acceptent que certains caractères.
fn label_part(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Encode une valeur pour la placer dans l'URL de la fenêtre.
fn encode_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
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

    #[test]
    fn encodes_titles_for_urls() {
        assert_eq!(
            encode_component("Erreur 502 & co"),
            "Erreur%20502%20%26%20co"
        );
        assert_eq!(encode_component("é"), "%C3%A9");
    }

    #[test]
    fn window_labels_are_safe() {
        assert_eq!(label_part("0193-ab/c d"), "0193-ab_c_d");
    }
}
