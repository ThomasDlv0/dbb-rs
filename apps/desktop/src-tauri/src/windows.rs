//! Les fenêtres de DBB : la barre de recherche (toujours créée, cachée tant qu'on ne
//! l'appelle pas), les fenêtres d'édition et les réglages.

use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use dbb_types::{lang, t, Lang};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::state::AppState;
use crate::{appearance, glass, shortcut};

pub const PALETTE: &str = "palette";
const SETTINGS: &str = "settings";
/// Début du nom des fenêtres qui montrent une fiche.
const EDITOR_PREFIX: &str = "editor-";
/// Début du nom de celles qui en créent une.
const NEW_EDITOR_PREFIX: &str = "editor-new-";

/// Événement envoyé à l'interface chaque fois que la barre de recherche s'affiche :
/// elle remet alors le curseur dans le champ et actualise les résultats.
const PALETTE_SHOWN_EVENT: &str = "palette-shown";
/// Événement envoyé quand elle se cache : l'interface retient la fiche qu'on regardait.
const PALETTE_HIDDEN_EVENT: &str = "palette-hidden";
/// Événement envoyé aux Réglages déjà ouverts pour qu'ils changent d'onglet.
const SETTINGS_TAB_EVENT: &str = "settings-tab";

/// Délai pendant lequel on ignore la perte de focus juste après l'affichage : certains
/// systèmes envoient un « focus perdu » parasite au moment où la fenêtre apparaît.
const BLUR_GRACE_MS: i64 = 300;

/// Taille de la barre de recherche, et sa hauteur la plus grande pendant un aperçu.
const PALETTE_SIZE: (f64, f64) = (780.0, 500.0);
const PALETTE_LARGE_HEIGHT: f64 = 860.0;
/// Place gardée sous la barre agrandie, pour le Dock ou la barre des tâches.
const PALETTE_BOTTOM_MARGIN: f64 = 96.0;

/// Ce que chaque page doit savoir avant de s'afficher, dans son adresse : sa langue et son
/// apparence.
pub fn page_params(app: &AppHandle) -> String {
    let language = format!("lang={}", lang().as_str());
    match appearance::url_params(app) {
        Some(look) => format!("{language}&{look}"),
        None => language,
    }
}

/// Le titre d'une fenêtre. Sur Mac, il est caché.
fn title_of(label: &str) -> &'static str {
    if label == SETTINGS {
        t!("Réglages — DBB", "Settings — DBB")
    } else if label.starts_with(NEW_EDITOR_PREFIX) {
        t!("Nouvelle fiche — DBB", "New note — DBB")
    } else if label.starts_with(EDITOR_PREFIX) {
        t!("Fiche — DBB", "Note — DBB")
    } else {
        "DBB"
    }
}

/// La langue a changé : les titres des fenêtres ouvertes suivent. Pas sur Mac : ils y sont
/// cachés, et en changer un remet les boutons de la fenêtre dans son coin.
pub fn translate(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SETTINGS) {
        widen_settings(&window);
    }
    if cfg!(target_os = "macos") {
        return;
    }
    for (label, window) in app.webview_windows() {
        let _ = window.set_title(title_of(&label));
    }
}

/// Largeur des Réglages, et la plus petite. Sous Windows, les rubriques sont dans une colonne à
/// gauche, comme les Paramètres. Ailleurs, la ligne des six rubriques (et, sur Mac, les boutons de
/// la fenêtre) tient dans cette largeur ; plus étroite, la fenêtre ne garde que leurs icônes.
fn settings_width() -> (f64, f64) {
    if cfg!(target_os = "windows") {
        return (820.0, 640.0);
    }
    let width = match lang() {
        Lang::Fr | Lang::En | Lang::De | Lang::Pl => 780.0,
        Lang::It | Lang::Nl | Lang::Pt | Lang::Uk => 830.0,
        Lang::Es | Lang::Ru => 900.0,
    };
    (width, 560.0)
}

/// Élargit les Réglages si les noms des rubriques sont plus longs dans la nouvelle langue.
fn widen_settings(window: &WebviewWindow) {
    let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) else {
        return;
    };
    let size = size.to_logical::<f64>(scale);
    let (width, _) = settings_width();
    if size.width < width {
        let _ = window.set_size(LogicalSize::new(width, size.height));
    }
}

/// Crée la barre de recherche, cachée.
pub fn create_palette(app: &AppHandle) -> tauri::Result<()> {
    let url = format!("index.html#/palette?{}", page_params(app));
    #[cfg(debug_assertions)]
    eprintln!(
        "[dbb] barre de recherche : {url} (vrai verre : {})",
        glass::available()
    );
    let builder = WebviewWindowBuilder::new(app, PALETTE, WebviewUrl::App(url.into()))
        .title(title_of(PALETTE))
        .inner_size(PALETTE_SIZE.0, PALETTE_SIZE.1)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .shadow(true)
        // C'est la page qui peint le fond : coins arrondis et verre sur Mac, transparence
        // réglable ailleurs.
        .transparent(true)
        .visible(false);
    let window = builder.build()?;
    appearance::apply(&window);
    // Le vrai verre, s'il existe : posé dès que la page aura mesuré ses pièces.
    glass::refresh(&window);

    // Comme Spotlight : la barre disparaît dès qu'on clique ailleurs.
    let app = app.clone();
    window.on_window_event(move |event| {
        // La teinte du verre suit le thème clair ou sombre.
        if let WindowEvent::ThemeChanged(_) = event {
            if let Some(window) = app.get_webview_window(PALETTE) {
                glass::refresh(&window);
                appearance::paint_backdrop(&window);
            }
        }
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
    // Un aperçu était peut-être ouvert quand la barre s'est cachée.
    enlarge_palette(app, false);
    place_on_active_screen(app, &window);
    let _ = window.show();
    let _ = window.set_focus();
    glass::fade_in_palette(app);
    let _ = app.emit(PALETTE_SHOWN_EVENT, ());
    // Les fiches modifiées sur un autre ordinateur arrivent pendant qu'on tape.
    crate::sync::request_if_stale(app);
}

/// Agrandit la barre vers le bas, dans la limite de l'écran, le temps de regarder une source ;
/// ou lui rend sa taille.
pub fn enlarge_palette(app: &AppHandle, large: bool) {
    let Some(window) = app.get_webview_window(PALETTE) else {
        return;
    };
    let (width, normal) = PALETTE_SIZE;
    let room = || {
        let monitor = window.current_monitor().ok().flatten()?;
        let top = window.outer_position().ok()?.y;
        let bottom = monitor.position().y + monitor.size().height as i32;
        Some(f64::from(bottom - top) / monitor.scale_factor() - PALETTE_BOTTOM_MARGIN)
    };
    let height = if large {
        room().unwrap_or(normal).clamp(normal, PALETTE_LARGE_HEIGHT)
    } else {
        normal
    };
    let _ = window.set_size(LogicalSize::new(width, height));
}

pub fn hide_palette(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PALETTE) {
        let _ = window.hide();
        let _ = app.emit(PALETTE_HIDDEN_EVENT, ());
    }
}

/// Le raccourci global ouvre la barre, ou la referme si elle est déjà au premier plan.
pub fn toggle_palette(app: &AppHandle) {
    let Some(window) = app.get_webview_window(PALETTE) else {
        return;
    };
    let in_front = window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false);
    if in_front {
        hide_palette(app);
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
        Some(id) => format!("{EDITOR_PREFIX}{}", label_part(id)),
        None => format!("{NEW_EDITOR_PREFIX}{}", now_ms()),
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
    params.push(page_params(app));
    let url = format!("index.html#/editor?{}", params.join("&"));

    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
        .title(title_of(&label))
        .inner_size(1080.0, 740.0)
        .min_inner_size(680.0, 460.0)
        // Les fichiers glissés sur la fiche vont à la page, qui les joint à la conversation
        // avec l'IA.
        .disable_drag_drop_handler()
        .center();
    let window = framed_window(app, builder).build()?;
    appearance::apply(&window);
    follow_glass(&window);
    if id.is_none() {
        back_to_palette(&window, |_| true);
    }
    window.set_focus()
}

/// Vrai pour une fenêtre qui montre une fiche.
pub fn is_editor(window: &WebviewWindow) -> bool {
    window.label().starts_with(EDITOR_PREFIX)
}

/// Ouvre les Réglages, sur un onglet précis si besoin (`general`, `appearance`, `entries`,
/// `ai`, `sync`, `updates`). Déjà ouverts, ils passent devant et changent d'onglet.
///
/// La barre de recherche se ferme, et revient avec la fermeture des Réglages. Pas quand ils
/// ont été ouverts depuis une fiche (`from_entry`) : on revient alors à cette fiche.
pub fn open_settings(app: &AppHandle, tab: Option<&str>, from_entry: bool) -> tauri::Result<()> {
    hide_palette(app);
    app.state::<AppState>()
        .settings_from_entry
        .store(from_entry, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window(SETTINGS) {
        if let Some(tab) = tab {
            app.emit_to(SETTINGS, SETTINGS_TAB_EVENT, tab)?;
        }
        return bring_to_front(&window);
    }
    let mut params = Vec::new();
    if let Some(tab) = tab {
        params.push(format!("tab={}", encode_component(tab)));
    }
    params.push(page_params(app));
    let url = format!("index.html#/settings?{}", params.join("&"));
    let (width, min_width) = settings_width();
    let builder = WebviewWindowBuilder::new(app, SETTINGS, WebviewUrl::App(url.into()))
        .title(title_of(SETTINGS))
        .inner_size(width, 640.0)
        .min_inner_size(min_width, 440.0)
        .center();
    let window = framed_window(app, builder).build()?;
    appearance::apply(&window);
    follow_glass(&window);
    // Si la fenêtre se ferme pendant l'enregistrement d'un raccourci, on réactive l'ancien.
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            shortcut::resume(&handle);
        }
    });
    back_to_palette(&window, |app| {
        let state = app.state::<AppState>();
        !state.settings_from_entry.load(Ordering::Relaxed)
    });
    window.set_focus()
}

/// Quand on ferme cette fenêtre, la barre de recherche revient, si `wanted` le veut à ce
/// moment-là. Elle s'affiche avant que la fenêtre ne disparaisse : elle garde ainsi le focus.
/// Quitter DBB ne passe pas par là.
fn back_to_palette(window: &WebviewWindow, wanted: impl Fn(&AppHandle) -> bool + Send + 'static) {
    let app = window.app_handle().clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::CloseRequested { .. }) && wanted(&app) {
            show_palette(&app);
        }
    });
}

/// Le verre d'une fenêtre suit le thème clair ou sombre, et s'oublie à sa fermeture.
fn follow_glass(window: &WebviewWindow) {
    glass::refresh(window);
    let handle = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::ThemeChanged(_) => {
            glass::refresh(&handle);
            appearance::paint_backdrop(&handle);
        }
        WindowEvent::Destroyed => glass::forget(handle.app_handle(), handle.label()),
        _ => {}
    });
}

/// La fenêtre d'une fiche ou des Réglages. La page peint son fond, opaque ou non : l'apparence
/// peut changer pendant qu'elle est ouverte.
///
/// Sur Mac, la barre de titre est intégrée au contenu, avec les boutons de la fenêtre par-dessus.
/// Ils sont centrés sur la bande du haut, avec et sans verre : une fenêtre ouverte ne permet
/// plus de les déplacer, donc rien ne doit bouger quand on change d'apparence.
fn framed_window<'a>(
    app: &AppHandle,
    builder: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let mut builder = builder.transparent(true);
    if cfg!(target_os = "windows") {
        let theme = app
            .get_webview_window(PALETTE)
            .and_then(|window| window.theme().ok());
        builder = builder.background_color(appearance::backdrop(app, theme));
    }
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        // Réglé à l'œil : avec cette valeur, le centre des boutons tombe sur celui de la bande.
        .traffic_light_position(tauri::LogicalPosition::new(24.0, BAND_CENTER + 2.0));
    builder
}

/// Milieu de la bande du haut de l'éditeur et des Réglages (8 points de marge, 52 de haut), le
/// même qu'en CSS.
#[cfg(target_os = "macos")]
const BAND_CENTER: f64 = 34.0;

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
    let Some(monitor) = monitor else {
        let _ = window.center();
        return;
    };
    let origin = monitor.position();
    let screen = monitor.size();
    // Sa largeur est connue. La demander à la fenêtre ne suffit pas : sous Linux, elle n'est
    // pas encore la bonne au premier affichage.
    let width = PALETTE_SIZE.0 * monitor.scale_factor();
    let x = origin.x + (screen.width as i32 - width as i32) / 2;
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
    fn each_window_has_its_title() {
        assert_eq!(title_of("editor-new-1766700000000"), "Nouvelle fiche — DBB");
        assert_eq!(title_of("editor-0193-ab"), "Fiche — DBB");
        let english = |label| dbb_types::with_lang(dbb_types::Lang::En, || title_of(label));
        assert_eq!(english(SETTINGS), "Settings — DBB");
        assert_eq!(english("editor-new-1766700000000"), "New note — DBB");
        assert_eq!(english(PALETTE), "DBB");
    }

    #[test]
    fn window_labels_are_safe() {
        assert_eq!(label_part("0193-ab/c d"), "0193-ab_c_d");
    }
}
