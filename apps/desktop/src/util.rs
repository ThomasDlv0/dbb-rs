//! Petites fonctions utilitaires de l'interface.

use dbb_types::{HIGHLIGHT_END, HIGHLIGHT_START};
use wasm_bindgen::JsValue;

pub fn window() -> web_sys::Window {
    web_sys::window().expect("aucune fenêtre")
}

pub fn document() -> web_sys::Document {
    window().document().expect("aucun document")
}

fn user_agent() -> String {
    window().navigator().user_agent().unwrap_or_default()
}

pub fn is_mac() -> bool {
    user_agent().contains("Mac")
}

/// Ajoute une classe sur `<html>`, pour adapter le style à la fenêtre ou au système.
pub fn add_root_class(class: &str) {
    if let Some(root) = document().document_element() {
        let _ = root.class_list().add_1(class);
    }
}

/// Ajoute `mac`, `windows` ou `linux` sur `<html>`.
pub fn tag_platform() {
    let agent = user_agent();
    let platform = if agent.contains("Mac") {
        "mac"
    } else if agent.contains("Windows") {
        "windows"
    } else {
        "linux"
    };
    add_root_class(platform);
}

/// Vrai si la touche principale est enfoncée : Cmd sur Mac, Ctrl ailleurs.
pub fn primary_modifier(event: &web_sys::KeyboardEvent) -> bool {
    if is_mac() {
        event.meta_key()
    } else {
        event.ctrl_key()
    }
}

/// Nom de la touche principale, pour les aides affichées.
pub fn mod_key() -> &'static str {
    if is_mac() {
        "⌘"
    } else {
        "Ctrl"
    }
}

/// Rend un raccourci lisible : `Alt+Space` devient `⌥ Espace` sur Mac, `Alt+Espace` ailleurs.
pub fn pretty_shortcut(accelerator: &str) -> String {
    let mac = is_mac();
    let parts: Vec<String> = accelerator
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let name = match part.to_ascii_lowercase().as_str() {
                "alt" | "option" => {
                    if mac {
                        "⌥"
                    } else {
                        "Alt"
                    }
                }
                "shift" => {
                    if mac {
                        "⇧"
                    } else {
                        "Maj"
                    }
                }
                "control" | "ctrl" => {
                    if mac {
                        "⌃"
                    } else {
                        "Ctrl"
                    }
                }
                "command" | "cmd" | "super" | "meta" => {
                    if mac {
                        "⌘"
                    } else {
                        "Win"
                    }
                }
                "commandorcontrol" | "cmdorctrl" => {
                    if mac {
                        "⌘"
                    } else {
                        "Ctrl"
                    }
                }
                "space" => "Espace",
                _ => part,
            };
            name.to_string()
        })
        .collect();
    parts.join(if mac { " " } else { "+" })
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

/// « il y a 5 min », « hier », ou la date pour les fiches plus anciennes.
pub fn relative_time(timestamp_ms: i64) -> String {
    let seconds = ((js_sys::Date::now() as i64 - timestamp_ms) / 1000).max(0);
    match seconds {
        0..=59 => "à l'instant".to_string(),
        60..=3_599 => format!("il y a {} min", seconds / 60),
        3_600..=86_399 => format!("il y a {} h", seconds / 3_600),
        86_400..=172_799 => "hier".to_string(),
        172_800..=2_591_999 => format!("il y a {} jours", seconds / 86_400),
        _ => js_sys::Date::new(&JsValue::from_f64(timestamp_ms as f64))
            .to_locale_date_string("fr-FR", &JsValue::UNDEFINED)
            .into(),
    }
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
