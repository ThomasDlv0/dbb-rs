//! Petites fonctions utilitaires de l'interface.

use dbb_types::{
    decimal, lang, t, tf, GlassState, GlassStyle, Lang, DEFAULT_WINDOW_TINT, HIGHLIGHT_END,
    HIGHLIGHT_START,
};
use leptos::prelude::request_animation_frame;
use wasm_bindgen::{JsCast, JsValue};

pub fn window() -> web_sys::Window {
    web_sys::window().expect("aucune fenêtre")
}

pub fn document() -> web_sys::Document {
    window().document().expect("aucun document")
}

/// Fait défiler sa liste, s'il le faut, pour que l'élément `id` soit visible.
pub fn keep_visible(id: String) {
    request_animation_frame(move || {
        if let Some(element) = document().get_element_by_id(&id) {
            let options = web_sys::ScrollIntoViewOptions::new();
            options.set_block(web_sys::ScrollLogicalPosition::Nearest);
            element.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
}

fn user_agent() -> String {
    window().navigator().user_agent().unwrap_or_default()
}

/// `mac`, `windows` ou `linux`. Dans un navigateur (mode démo), `?platform=windows` dans
/// l'adresse permet de voir l'interface d'un autre système.
pub fn platform() -> &'static str {
    if !crate::api::in_app() {
        let search = window().location().search().unwrap_or_default();
        if let Some(forced) = query_param(search.trim_start_matches('?'), "platform") {
            match forced.as_str() {
                "mac" => return "mac",
                "windows" => return "windows",
                "linux" => return "linux",
                _ => {}
            }
        }
    }
    let agent = user_agent();
    if agent.contains("Mac") {
        "mac"
    } else if agent.contains("Windows") {
        "windows"
    } else {
        "linux"
    }
}

pub fn is_mac() -> bool {
    platform() == "mac"
}

/// Ajoute une classe sur `<html>`, pour adapter le style à la fenêtre ou au système.
pub fn add_root_class(class: &str) {
    if let Some(root) = document().document_element() {
        let _ = root.class_list().add_1(class);
    }
}

/// `<html>` porte-t-il cette classe ?
pub fn has_root_class(class: &str) -> bool {
    document()
        .document_element()
        .is_some_and(|root| root.class_list().contains(class))
}

/// Ajoute `mac`, `windows` ou `linux` sur `<html>`.
pub fn tag_platform() {
    add_root_class(platform());
}

/// Ajoute ou retire une classe sur `<html>`.
pub fn set_root_class(class: &str, present: bool) {
    if let Some(root) = document().document_element() {
        let classes = root.class_list();
        let _ = if present {
            classes.add_1(class)
        } else {
            classes.remove_1(class)
        };
    }
}

/// Paramètre de l'adresse de la fenêtre (`#/editor?glass=1`). Dans un navigateur (mode
/// démo), on le cherche aussi avant le `#` : `?glass=native#/palette`.
pub fn window_param(name: &str) -> Option<String> {
    window()
        .location()
        .hash()
        .ok()
        .and_then(|hash| {
            hash.split_once('?')
                .and_then(|(_, query)| query_param(query, name))
        })
        .or_else(|| {
            let search = window().location().search().unwrap_or_default();
            query_param(search.trim_start_matches('?'), name)
        })
}

/// L'apparence des fenêtres : la page la reçoit dans son adresse (`glass=native` pour le vrai
/// verre de macOS, `glass=1` ailleurs, avec `glass_style` et `glass_tint`), puis à chaque
/// changement dans les Réglages.
pub fn apply_appearance() {
    let glass = window_param("glass");
    show_glass(GlassState {
        enabled: matches!(glass.as_deref(), Some("1" | "native")),
        native: glass.as_deref() == Some("native"),
        style: window_param("glass_style")
            .and_then(|value| GlassStyle::parse(&value))
            .unwrap_or_default(),
        tint: window_param("glass_tint")
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_WINDOW_TINT),
    });
    crate::api::on_glass_changed(show_glass);
}

/// Classes de `<html>` selon l'apparence :
/// - `glass-native` : la page est posée sur le vrai verre de macOS 26, transparente sous ses
///   pièces de verre ;
/// - `glass` : les macOS plus anciens, fonds translucides sur l'effet de fenêtre ;
/// - `see-through` : Windows et Linux, un fond que la page peint avec l'opacité `--tint` ;
/// - `on-glass` : le premier ou le troisième cas, les couleurs d'une page qu'on voit au
///   travers ;
/// - `glass-clear` : rien ne floute ce qu'il y a derrière, les textes ont une ombre.
pub fn show_glass(state: GlassState) {
    let native = state.enabled && is_mac() && state.native;
    let see_through = state.enabled && !is_mac();
    let on_glass = native || see_through;
    set_root_class("glass", state.enabled && is_mac() && !native);
    set_root_class("glass-native", native);
    set_root_class("see-through", see_through);
    set_root_class("on-glass", on_glass);
    set_root_class("glass-clear", on_glass && state.style == GlassStyle::Clear);
    if let Some(root) = document()
        .document_element()
        .and_then(|root| root.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let tint = format!("{}%", state.tint.min(100));
        let _ = root.style().set_property("--tint", &tint);
    }
}

/// Préférence de l'interface gardée sur cet ordinateur (stockage local de la fenêtre).
pub fn local_get(key: &str) -> Option<String> {
    window()
        .local_storage()
        .ok()
        .flatten()?
        .get_item(key)
        .ok()
        .flatten()
}

pub fn local_set(key: &str, value: &str) {
    if let Some(storage) = window().local_storage().ok().flatten() {
        let _ = storage.set_item(key, value);
    }
}

/// La touche vise-t-elle un bouton ou un lien ? Entrée doit alors l'actionner, et rien d'autre.
pub fn on_button(event: &web_sys::KeyboardEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|element| element.closest("button, a[href]").ok().flatten())
        .is_some()
}

/// Vrai si la touche principale est enfoncée : Cmd sur Mac, Ctrl ailleurs.
pub fn primary_modifier(event: &web_sys::KeyboardEvent) -> bool {
    if is_mac() {
        event.meta_key()
    } else {
        event.ctrl_key()
    }
}

/// La touche d'un raccourci : `s` pour ⌘S ou Ctrl+S. Avec un clavier russe ou ukrainien, la touche S
/// écrit « ы » ou « і » : c'est alors la lettre qu'elle a sur un clavier latin, comme dans les
/// autres apps.
pub fn shortcut_key(event: &web_sys::KeyboardEvent) -> String {
    latin_key(&event.key(), &event.code())
}

/// `key` : ce que la touche écrit. `code` : sa place sur le clavier.
fn latin_key(key: &str, code: &str) -> String {
    let is_character = key.chars().count() == 1;
    if is_character && !key.is_ascii() {
        if let Some(letter) = code.strip_prefix("Key") {
            return letter.to_lowercase();
        }
        if code == "Comma" {
            return ",".to_string();
        }
    }
    if is_character {
        key.to_lowercase()
    } else {
        key.to_string()
    }
}

/// Le chiffre d'une touche, de 1 à 9. C'est sa place qui compte : sur un clavier français, la touche 2
/// écrit « é ».
pub fn digit(event: &web_sys::KeyboardEvent) -> Option<usize> {
    digit_of(&event.code())
}

fn digit_of(code: &str) -> Option<usize> {
    let digit = code.strip_prefix("Digit").or(code.strip_prefix("Numpad"))?;
    digit.parse().ok().filter(|digit| (1..=9).contains(digit))
}

/// La personne a demandé à son système de réduire les animations.
pub fn reduced_motion() -> bool {
    window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches())
}

/// Nom de la touche principale, pour les aides affichées.
pub fn mod_key() -> &'static str {
    if is_mac() {
        "⌘"
    } else {
        t!("Ctrl", "Ctrl")
    }
}

/// Rend un raccourci lisible : `Alt+Space` devient `⌥ Espace` sur Mac, `Alt+Espace` ailleurs.
pub fn pretty_shortcut(accelerator: &str) -> String {
    dbb_types::pretty_shortcut(accelerator, is_mac())
}

/// Un coût en dollars, lisible : « 4 centimes », « 0,1 centime », « 1,25 $ » (« 4 cents »,
/// « 0.1 cents », « $1.25 » en anglais).
pub fn format_cost(usd: f64) -> String {
    let cents = usd * 100.0;
    if cents < 0.05 {
        t!("moins de 0,1 centime", "less than 0.1 cents").to_string()
    } else if cents < 1.0 {
        let cents = decimal(format!("{cents:.1}"));
        tf!("{cents} centime", "{cents} cents", cents)
    } else if cents < 100.0 {
        let rounded = cents.round() as u64;
        let plural = if rounded > 1 { "s" } else { "" };
        tf!(
            "{rounded} centime{plural}",
            "{rounded} cent{plural}",
            rounded,
            plural
        )
    } else {
        let dollars = decimal(format!("{usd:.2}"));
        tf!("{dollars} $", "${dollars}", dollars)
    }
}

/// Coût habituel d'une fiche rédigée par un modèle (≈ 2 500 tokens envoyés, 1 500 produits).
pub fn typical_draft_cost(model: &dbb_types::AiModel) -> String {
    format_cost(model.cost(2_500, 1_500))
}

/// Comme [`pretty_shortcut`], avec le nom de la touche tel qu'écrit sur le clavier.
pub fn pretty_shortcut_labeled(accelerator: &str, label: Option<&str>) -> String {
    dbb_types::pretty_shortcut_labeled(accelerator, label, is_mac())
}

/// Échappe un texte pour l'insérer dans du HTML.
pub fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        push_escaped(&mut escaped, c);
    }
    escaped
}

fn push_escaped(out: &mut String, c: char) {
    match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\'' => out.push_str("&#39;"),
        _ => out.push(c),
    }
}

/// HTML sûr d'un extrait de recherche : texte échappé, passages trouvés dans des `<mark>`.
pub fn highlight(snippet: &str) -> String {
    let mut html = String::with_capacity(snippet.len() + 16);
    let mut open = false;
    for c in snippet.chars() {
        match c {
            HIGHLIGHT_START if !open => {
                html.push_str("<mark>");
                open = true;
            }
            HIGHLIGHT_END if open => {
                html.push_str("</mark>");
                open = false;
            }
            HIGHLIGHT_START | HIGHLIGHT_END => {}
            _ => push_escaped(&mut html, c),
        }
    }
    if open {
        html.push_str("</mark>");
    }
    html
}

/// « il y a 5 min », « hier », ou la date pour les fiches plus anciennes. Sauf en français, le mois
/// est écrit en lettres : `3/4` n'est pas le même jour à Londres et à New York.
pub fn relative_time(timestamp_ms: i64) -> String {
    let seconds = ((js_sys::Date::now() as i64 - timestamp_ms) / 1000).max(0);
    match seconds {
        0..=59 => t!("à l'instant", "just now").to_string(),
        60..=3_599 => tf!(
            "il y a {minutes} min",
            "{minutes} min ago",
            minutes = seconds / 60
        ),
        3_600..=86_399 => tf!("il y a {hours} h", "{hours} h ago", hours = seconds / 3_600),
        86_400..=172_799 => t!("hier", "yesterday").to_string(),
        172_800..=2_591_999 => tf!(
            "il y a {days} jours",
            "{days} days ago",
            days = seconds / 86_400
        ),
        _ => date(&js_sys::Date::new(&JsValue::from_f64(timestamp_ms as f64))),
    }
}

/// La date du jour, pour nommer un fichier : `2027-01-31`.
pub fn today() -> String {
    let now = js_sys::Date::new_0();
    format!(
        "{}-{:02}-{:02}",
        now.get_full_year(),
        now.get_month() + 1,
        now.get_date()
    )
}

fn date(date: &js_sys::Date) -> String {
    let options = js_sys::Object::new();
    if lang() != Lang::Fr {
        let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"medium".into());
    }
    date.to_locale_date_string(&locale(), &options).into()
}

/// La façon d'écrire les dates de la personne, si son système parle la langue de l'app : `en-US`
/// met le mois avant le jour, `en-GB` après. Sinon, celle qui va avec la langue.
fn locale() -> String {
    window()
        .navigator()
        .language()
        .filter(|locale| locale.split('-').next() == Some(lang().as_str()))
        .unwrap_or_else(|| lang().locale().to_string())
}

/// Lit un paramètre dans une chaîne `a=1&b=2`.
pub fn query_param(query: &str, name: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| {
            js_sys::decode_uri_component(value)
                .map(String::from)
                .unwrap_or_else(|_| value.to_string())
        })
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_read_from_their_place() {
        assert_eq!(digit_of("Digit2"), Some(2));
        assert_eq!(digit_of("Numpad9"), Some(9));
        for other in ["Digit0", "KeyA", "Numpad0", "NumpadEnter", "F2", ""] {
            assert_eq!(digit_of(other), None, "{other}");
        }
    }

    #[test]
    fn costs_are_readable() {
        assert_eq!(format_cost(0.04), "4 centimes");
        assert_eq!(format_cost(0.001), "0,1 centime");
        assert_eq!(format_cost(0.0001), "moins de 0,1 centime");
        assert_eq!(format_cost(1.234), "1,23 $");
        dbb_types::with_lang(dbb_types::Lang::En, || {
            assert_eq!(format_cost(0.04), "4 cents");
            assert_eq!(format_cost(0.01), "1 cent");
            assert_eq!(format_cost(0.001), "0.1 cents");
            assert_eq!(format_cost(0.0001), "less than 0.1 cents");
            assert_eq!(format_cost(1.234), "$1.23");
        });
    }

    #[test]
    fn shortcuts_work_with_every_keyboard() {
        for (key, code, expected) in [
            ("s", "KeyS", "s"),
            // Maj ou verrouillage des majuscules.
            ("S", "KeyS", "s"),
            // Clavier français : la lettre écrite compte, pas la place de la touche.
            ("a", "KeyQ", "a"),
            (",", "KeyM", ","),
            // Claviers russe et ukrainien.
            ("ы", "KeyS", "s"),
            ("і", "KeyS", "s"),
            ("А", "KeyF", "f"),
            ("б", "Comma", ","),
            // Ces lettres-là n'ont pas de raccourci.
            ("é", "Digit2", "é"),
            ("ö", "Semicolon", "ö"),
            ("Enter", "Enter", "Enter"),
            ("ArrowDown", "ArrowDown", "ArrowDown"),
        ] {
            assert_eq!(latin_key(key, code), expected, "{key} ({code})");
        }
    }

    #[test]
    fn highlight_escapes_and_marks() {
        let snippet = format!("<b>{HIGHLIGHT_START}cache{HIGHLIGHT_END} & co");
        assert_eq!(highlight(&snippet), "&lt;b&gt;<mark>cache</mark> &amp; co");
    }

    #[test]
    fn highlight_closes_unbalanced_marks() {
        let snippet = format!("{HIGHLIGHT_START}début");
        assert_eq!(highlight(&snippet), "<mark>début</mark>");
    }
}
