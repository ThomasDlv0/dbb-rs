//! Les fenêtres de DBB : la barre de recherche (toujours créée, cachée tant qu'on ne
//! l'appelle pas), les fenêtres d'édition et les réglages.

use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dbb_types::{lang, t, Lang};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::state::AppState;
use crate::{appearance, glass, shortcut, sync, unsaved};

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

/// Sous Linux, appuyer sur le raccourci retire le focus à la fenêtre avant que DBB n'en soit
/// averti : pendant ce délai, elle compte encore comme celle de devant.
const SHORTCUT_BLUR_MS: i64 = 200;

/// Ce qu'une IA écrit dans les fiches se voit au bout d'une seconde, pendant qu'on regarde DBB.
const WATCH_EVERY: Duration = Duration::from_secs(1);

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
    // Sous Windows, une barre de taille fixe a un cadre blanc tout autour. Elle peut donc s'étirer, mais
    // seulement vers le bas, comme pendant un aperçu ; elle reprend sa taille quand elle se rouvre.
    #[cfg(target_os = "windows")]
    let builder = builder
        .resizable(true)
        .maximizable(false)
        .min_inner_size(PALETTE_SIZE.0, PALETTE_SIZE.1)
        .max_inner_size(PALETTE_SIZE.0, PALETTE_LARGE_HEIGHT);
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
    take_keyboard(app);
    // Un aperçu était peut-être ouvert quand la barre s'est cachée.
    enlarge_palette(app, false);
    place_on_active_screen(app, &window);
    let _ = window.show();
    let _ = window.set_focus();
    glass::fade_in_palette(app);
    let _ = app.emit(PALETTE_SHOWN_EVENT, ());
    // Les fiches modifiées sur un autre ordinateur arrivent pendant qu'on tape.
    sync::request_if_stale(app);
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

/// Cache la barre de recherche, et rend le clavier à l'app où on était.
pub fn hide_palette(app: &AppHandle) {
    put_palette_away(app);
    give_keyboard_back(app);
}

/// Cache la barre de recherche, quand une autre fenêtre de DBB prend sa place.
fn put_palette_away(app: &AppHandle) {
    let palette = app.get_webview_window(PALETTE);
    if let Some(window) = palette.filter(|window| window.is_visible().unwrap_or(true)) {
        let _ = window.hide();
        let _ = app.emit(PALETTE_HIDDEN_EVENT, ());
    }
}

/// Sur Mac, une app garde le clavier même sans aucune fenêtre à l'écran : on ne peut pas coller dans
/// l'app d'avant sans cliquer dessus. Se cacher elle-même le lui rend, comme ⌘H. Ailleurs, le
/// système le fait tout seul.
pub fn give_keyboard_back(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let on_screen = |window: &WebviewWindow| window.is_visible().unwrap_or(false);
        if !app.webview_windows().values().any(on_screen) {
            let _ = app.hide();
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// L'app s'était cachée : ses fenêtres ne se montreraient pas.
fn take_keyboard(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.show();
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// Le raccourci global ouvre la barre de recherche, ou la referme si elle est devant.
///
/// Quand les Réglages ou des fiches sont ouverts, c'est eux qu'il cache tous ensemble, puis qu'il
/// ramène comme on les a laissés. Rien n'est fermé : un texte en cours d'écriture attend là.
pub fn toggle(app: &AppHandle) {
    let Some(palette) = app.get_webview_window(PALETTE) else {
        return;
    };
    if in_front(&palette) {
        hide_palette(app);
        return;
    }
    let windows = open_windows(app);
    if windows.is_empty() || palette.is_visible().unwrap_or(false) {
        show_palette(app);
        return;
    }
    // La dernière regardée passe après les autres : le focus quitte DBB en une fois, et c'est elle
    // qui revient devant.
    let hide = windows.last().is_some_and(in_front);
    for window in &windows {
        let _ = if hide {
            window.hide()
        } else {
            bring_to_front(window)
        };
    }
    if hide {
        give_keyboard_back(app);
    }
}

/// Les Réglages et les fiches, même cachés ou derrière une autre app, la dernière regardée à la
/// fin. Pas ceux qu'on a réduits : on les a mis de côté, et le raccourci ouvre alors la recherche.
fn open_windows(app: &AppHandle) -> Vec<WebviewWindow> {
    let mut windows: Vec<_> = app
        .webview_windows()
        .into_values()
        .filter(|window| window.label() != PALETTE && !window.is_minimized().unwrap_or(false))
        .collect();
    if let Ok(focus) = app.state::<AppState>().focus.lock() {
        windows.sort_by_key(|window| focus.rank(window.label()));
    }
    windows
}

/// Les fenêtres de DBB dans l'ordre où on les a regardées.
///
/// On le retient ici au lieu de demander à une fenêtre si elle a le focus : sous Windows, elle
/// répond non quand c'est sa page qui l'a.
#[derive(Default)]
pub struct Focus {
    /// La dernière regardée est à la fin.
    order: Vec<String>,
    /// Moment (en ms) où elle a perdu le focus. `None` : elle l'a encore.
    lost_at: Option<i64>,
    /// On guette ce qu'une IA écrit dans les fiches (voir [`watch_outside_changes`]).
    watching: bool,
}

impl Focus {
    fn gained(&mut self, label: &str) {
        self.order.retain(|known| known != label);
        self.order.push(label.to_string());
        self.lost_at = None;
    }

    /// Sans effet si une autre fenêtre de DBB a déjà pris le focus.
    fn lost(&mut self, label: &str, at: i64) {
        if self.order.last().is_some_and(|last| last == label) {
            self.lost_at = Some(at);
        }
    }

    fn rank(&self, label: &str) -> Option<usize> {
        self.order.iter().position(|known| known == label)
    }

    /// Une fenêtre de DBB est devant.
    fn is_here(&self) -> bool {
        !self.order.is_empty() && self.lost_at.is_none()
    }
}

/// Une fenêtre de DBB a pris ou perdu le focus.
pub fn note_focus(app: &AppHandle, label: &str, focused: bool) {
    let state = app.state::<AppState>();
    let Ok(mut focus) = state.focus.lock() else {
        return;
    };
    if focused {
        if !std::mem::replace(&mut focus.watching, true) {
            watch_outside_changes(app);
        }
        // Les fenêtres fermées depuis sont oubliées.
        focus
            .order
            .retain(|known| app.get_webview_window(known).is_some());
        focus.gained(label);
    } else {
        focus.lost(label, now_ms());
    }
}

/// Tant que DBB est devant, ce qu'une IA écrit dans les fiches s'affiche aussitôt. Le reste du temps,
/// personne ne le regarde.
fn watch_outside_changes(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        sync::notice_outside_changes(&app);
        std::thread::sleep(WATCH_EVERY);
        let state = app.state::<AppState>();
        let Ok(mut focus) = state.focus.lock() else {
            return;
        };
        if !focus.is_here() {
            focus.watching = false;
            return;
        }
    });
}

/// Vrai si cette fenêtre est devant les autres, avec le focus.
fn in_front(window: &WebviewWindow) -> bool {
    // Avant de prendre le verrou : la réponse vient du fil principal, qui l'attend peut-être pour
    // noter un changement de focus.
    let visible = window.is_visible().unwrap_or(false);
    let state = window.state::<AppState>();
    let Ok(focus) = state.focus.lock() else {
        return false;
    };
    if focus.order.last().is_none_or(|last| last != window.label()) {
        return false;
    }
    match focus.lost_at {
        None => visible,
        Some(at) => cfg!(target_os = "linux") && now_ms() - at < SHORTCUT_BLUR_MS,
    }
}

/// Ouvre une fiche dans sa propre fenêtre, ou une fenêtre de nouvelle fiche
/// (avec éventuellement un titre déjà rempli).
pub fn open_editor(
    app: &AppHandle,
    id: Option<String>,
    title: Option<String>,
) -> tauri::Result<()> {
    put_palette_away(app);
    let label = match &id {
        Some(id) => format!("{EDITOR_PREFIX}{}", label_part(id)),
        None => format!("{NEW_EDITOR_PREFIX}{}", now_ms()),
    };
    if let Some(window) = app.get_webview_window(&label) {
        return bring_to_front(&window);
    }
    let window = build_editor(app, &label, id, title, true)?;
    take_keyboard(app);
    window.set_focus()
}

/// Rouvre la fenêtre d'une fiche dont le texte n'avait pas été enregistré, sous le même nom : c'est
/// celui de son brouillon.
pub fn reopen_editor(
    app: &AppHandle,
    label: &str,
    id: Option<String>,
    visible: bool,
) -> tauri::Result<()> {
    build_editor(app, label, id, None, visible).map(|_| ())
}

fn build_editor(
    app: &AppHandle,
    label: &str,
    id: Option<String>,
    title: Option<String>,
    visible: bool,
) -> tauri::Result<WebviewWindow> {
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

    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title(title_of(label))
        .visible(visible)
        .inner_size(1080.0, 740.0)
        .min_inner_size(680.0, 460.0)
        // Les fichiers glissés sur la fiche vont à la page, qui les joint à la conversation
        // avec l'IA.
        .disable_drag_drop_handler()
        .center();
    let window = framed_window(app, builder).build()?;
    appearance::apply(&window);
    follow_glass(&window);
    // Son texte d'abord. Ensuite, une nouvelle fiche laisse la place à la barre de recherche.
    let (handle, is_new) = (window.clone(), label.starts_with(NEW_EDITOR_PREFIX));
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            if !unsaved::may_close(&handle) {
                api.prevent_close();
            } else if is_new && !unsaved::is_leaving(handle.app_handle()) {
                show_palette(handle.app_handle());
            }
        }
    });
    Ok(window)
}

/// Vrai pour une fenêtre qui montre une fiche.
pub fn is_editor(window: &WebviewWindow) -> bool {
    is_editor_label(window.label())
}

pub fn is_editor_label(label: &str) -> bool {
    label.starts_with(EDITOR_PREFIX)
}

/// Ouvre les Réglages, sur un onglet précis si besoin (`general`, `appearance`, `entries`,
/// `ai`, `sync`, `updates`). Déjà ouverts, ils passent devant et changent d'onglet.
///
/// La barre de recherche se ferme, et revient avec la fermeture des Réglages. Pas quand ils
/// ont été ouverts depuis une fiche (`from_entry`) : on revient alors à cette fiche.
pub fn open_settings(app: &AppHandle, tab: Option<&str>, from_entry: bool) -> tauri::Result<()> {
    put_palette_away(app);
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
    // La barre de recherche revient avant que la fenêtre ne disparaisse : DBB garde ainsi le
    // clavier.
    let handle = app.clone();
    window.on_window_event(move |event| {
        let state = handle.state::<AppState>();
        if matches!(event, WindowEvent::CloseRequested { .. })
            && !state.settings_from_entry.load(Ordering::Relaxed)
        {
            show_palette(&handle);
        }
    });
    take_keyboard(app);
    window.set_focus()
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
    // Un portable réglé à 150 % n'a que 720 points de haut : sans ça, les boutons du bas de l'éditeur
    // passent sous la barre des tâches.
    let mut builder = builder.transparent(true).prevent_overflow();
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

pub fn bring_to_front(window: &WebviewWindow) -> tauri::Result<()> {
    take_keyboard(window.app_handle());
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

/// Centre la fenêtre horizontalement, au premier cinquième de l'écran où est la souris, ou plus haut
/// s'il est trop petit pour elle.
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
    let work = monitor.work_area();
    let y = palette_top(
        (origin.y, screen.height),
        (work.position.y, work.size.height),
        (PALETTE_SIZE.1 * monitor.scale_factor()) as i32,
    );
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Où commence la barre de recherche. `screen` et `work` : le haut et la hauteur de l'écran, puis de ce
/// que la barre des menus et celle des tâches en laissent.
fn palette_top(screen: (i32, u32), work: (i32, u32), height: i32) -> i32 {
    let usual = screen.0 + (f64::from(screen.1) * 0.2) as i32;
    let lowest = work.0 + work.1 as i32 - height;
    usual.min(lowest).max(work.0)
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
    fn windows_come_back_in_the_order_they_were_used() {
        let mut focus = Focus::default();
        assert!(!focus.is_here());
        focus.gained("editor-1");
        focus.gained(SETTINGS);
        // En retard : les Réglages ont déjà pris le focus, ils l'ont toujours.
        focus.lost("editor-1", 10);
        assert!(focus.is_here());
        assert!(focus.rank("editor-1") < focus.rank(SETTINGS));

        focus.lost(SETTINGS, 20);
        assert_eq!(focus.lost_at, Some(20));
        assert!(!focus.is_here());

        // On revient à la fiche : elle passe devant.
        focus.gained("editor-1");
        assert_eq!(focus.order, [SETTINGS, "editor-1"]);
        assert!(focus.is_here());
        // Une fenêtre jamais regardée passe derrière.
        assert!(focus.rank("editor-2") < focus.rank(SETTINGS));
    }

    #[test]
    fn the_search_bar_fits_on_small_screens() {
        // 1920 × 1080 : au premier cinquième.
        assert_eq!(palette_top((0, 1080), (0, 1032), 500), 216);
        // 1366 × 768 à 125 % : elle remonte, au-dessus de la barre des tâches.
        assert_eq!(palette_top((0, 768), (0, 708), 625), 83);
        // Trop petit pour elle : son champ reste visible. Un deuxième écran commence ailleurs.
        assert_eq!(palette_top((0, 480), (25, 400), 500), 25);
        assert_eq!(palette_top((-1080, 1080), (-1080, 1040), 500), -864);
    }

    #[test]
    fn window_labels_are_safe() {
        assert_eq!(label_part("0193-ab/c d"), "0193-ab_c_d");
    }
}
