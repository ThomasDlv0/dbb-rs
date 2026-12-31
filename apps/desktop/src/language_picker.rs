//! Le choix d'une langue, dans les Réglages : une case par langue, toutes visibles. Rien ne
//! s'ouvre par-dessus la page, et « Automatique » écrit la langue qu'il donne.
//!
//! Il sert pour la langue de DBB, et pour celle qu'on parle en dictant.

use std::iter::once;

use dbb_types::{t, Lang};
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::flags::flag;
use crate::menu::next_by_letter;
use crate::util;

/// Les cases de la langue de DBB, dans la page.
pub const DBB: &str = "language";

/// « Automatique », puis les langues dans l'ordre de leur nom.
fn choices() -> impl Iterator<Item = Option<Lang>> {
    once(None).chain(Lang::ALL.map(Some))
}

fn name(choice: Option<Lang>) -> &'static str {
    choice.map_or(t!("Automatique", "Automatic"), Lang::name)
}

/// La case où mène une touche depuis la case `from`, dans une grille de `columns` colonnes :
/// flèches, début, fin, ou la première lettre d'un nom. « Automatique » tient deux places, donc
/// la case `n` est à la place `n + 1`.
fn tile_after(names: &[&str], columns: usize, from: usize, key: &str) -> Option<usize> {
    let last = names.len() - 1;
    let place = if from == 0 { 0 } else { from + 1 };
    match key {
        "ArrowRight" => Some((from + 1).min(last)),
        "ArrowLeft" => Some(from.saturating_sub(1)),
        "ArrowDown" => {
            let below = (place + columns).saturating_sub(1);
            Some(if below <= last { below } else { from })
        }
        "ArrowUp" => Some(
            place
                .checked_sub(columns)
                .map_or(from, |above| above.saturating_sub(1)),
        ),
        "Home" => Some(0),
        "End" => Some(last),
        _ => next_by_letter(names, from, key),
    }
}

/// Le nombre de colonnes affichées : il dépend de la largeur de la fenêtre.
fn columns(id: &str) -> usize {
    util::document()
        .get_element_by_id(id)
        .and_then(|grid| util::window().get_computed_style(&grid).ok().flatten())
        .and_then(|style| style.get_property_value("grid-template-columns").ok())
        .map_or(1, |columns| columns.split_whitespace().count().max(1))
}

fn focus(selector: &str) {
    if let Some(tile) = util::document()
        .query_selector(selector)
        .ok()
        .flatten()
        .and_then(|tile| tile.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = tile.focus();
    }
}

/// Après un changement de langue, la fenêtre rechargée revient à ce choix. Au clavier, le curseur
/// se remet sur la langue choisie.
pub fn come_back(by_keyboard: bool) {
    if let Some(tiles) = util::document().get_element_by_id(DBB) {
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Center);
        tiles.scroll_into_view_with_scroll_into_view_options(&options);
    }
    if by_keyboard {
        focus(&format!("#{DBB} [aria-checked=\"true\"]"));
    }
}

/// `id` : celui des cases dans la page. Leur titre et leur aide ont le même, suivi de `-title` et
/// de `-help`. `chosen` : le choix enregistré, ou rien tant que les réglages ne sont pas lus.
/// `automatic` : la langue que donne « Automatique ». `choose` reçoit le nouveau choix, et s'il a
/// été fait au clavier.
///
/// Changer la langue de DBB recharge la fenêtre : les flèches ne font donc que se déplacer,
/// Entrée ou Espace choisit.
pub fn language_picker(
    id: &'static str,
    chosen: Signal<Option<Option<Lang>>>,
    automatic: Signal<Option<Lang>>,
    choose: impl Fn(Option<Lang>, bool) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    // La case où est le curseur du clavier. Ailleurs, Tab mène à la langue choisie.
    let focused = RwSignal::new(None::<usize>);
    let reachable = move || {
        focused.get().unwrap_or_else(|| {
            chosen
                .get()
                .and_then(|chosen| choices().position(|choice| choice == chosen))
                .unwrap_or_default()
        })
    };

    let on_key_down = move |event: ev::KeyboardEvent| {
        if util::primary_modifier(&event) {
            return;
        }
        let names: Vec<_> = choices().map(name).collect();
        let from = focused.get_untracked().unwrap_or_default();
        if let Some(tile) = tile_after(&names, columns(id), from, &event.key()) {
            event.prevent_default();
            focus(&format!("#{id} > :nth-child({})", tile + 1));
        }
    };

    let tiles = choices()
        .enumerate()
        .map(|(index, choice)| {
            let checked = move || chosen.get() == Some(choice);
            view! {
                <button
                    type="button"
                    class="language-tile"
                    role="radio"
                    aria-checked=move || checked().to_string()
                    tabindex=move || if reachable() == index { "0" } else { "-1" }
                    on:focus=move |_| focused.set(Some(index))
                    on:blur=move |_| focused.set(None)
                    on:click=move |event| {
                        if chosen.get_untracked() != Some(choice) {
                            // Un clic fait au clavier ne compte aucun appui de souris.
                            choose(choice, event.detail() == 0);
                        }
                    }
                >
                    {flag(choice)}
                    <span class="language-name" lang=choice.map(Lang::as_str)>{name(choice)}</span>
                    {choice.is_none().then(|| view! {
                        <span class="language-detail" lang=move || automatic.get().map(Lang::as_str)>
                            {move || automatic.get().map(Lang::name)}
                        </span>
                    })}
                    <svg class="menu-check" viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M5 12.5l4.5 4.5L19 7.5" />
                    </svg>
                </button>
            }
        })
        .collect_view();

    view! {
        <div
            id=id
            class="language-tiles"
            role="radiogroup"
            aria-labelledby=format!("{id}-title")
            aria-describedby=format!("{id}-help")
            on:keydown=on_key_down
        >
            {tiles}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_after(columns: usize, from: Option<Lang>, key: &str) -> Option<&'static str> {
        let names: Vec<_> = choices().map(name).collect();
        let from = choices().position(|choice| choice == from)?;
        tile_after(&names, columns, from, key).map(|tile| names[tile])
    }

    /// Trois colonnes : Automatique ×2, Deutsch / English, Español, Français / Italiano,
    /// Nederlands, Polski / Português, Русский, Українська.
    #[test]
    fn arrows_follow_the_rows_and_columns() {
        let after = |from, key| name_after(3, from, key);
        assert_eq!(after(None, "ArrowDown"), Some("English"));
        assert_eq!(after(None, "ArrowRight"), Some("Deutsch"));
        assert_eq!(after(Some(Lang::De), "ArrowDown"), Some("Français"));
        assert_eq!(after(Some(Lang::Fr), "ArrowUp"), Some("Deutsch"));
        assert_eq!(after(Some(Lang::Es), "ArrowUp"), Some("Automatique"));
        assert_eq!(after(Some(Lang::En), "ArrowUp"), Some("Automatique"));
        assert_eq!(after(Some(Lang::Nl), "ArrowDown"), Some("Русский"));
        assert_eq!(after(Some(Lang::It), "ArrowLeft"), Some("Français"));
    }

    #[test]
    fn arrows_stop_at_the_edges() {
        for columns in [2, 3, 4] {
            let after = |from, key| name_after(columns, from, key);
            assert_eq!(after(None, "ArrowUp"), Some("Automatique"));
            assert_eq!(after(None, "ArrowLeft"), Some("Automatique"));
            assert_eq!(after(Some(Lang::Uk), "ArrowDown"), Some("Українська"));
            assert_eq!(after(Some(Lang::Uk), "ArrowRight"), Some("Українська"));
            assert_eq!(after(Some(Lang::Fr), "Home"), Some("Automatique"));
            assert_eq!(after(Some(Lang::Fr), "End"), Some("Українська"));
        }
    }

    #[test]
    fn a_language_answers_to_the_letters_of_its_alphabet() {
        let after = |from, key| name_after(3, Some(from), key);
        assert_eq!(after(Lang::Fr, "р"), Some("Русский"));
        assert_eq!(after(Lang::Ru, "У"), Some("Українська"));
        assert_eq!(after(Lang::Fr, "p"), Some("Polski"));
        assert_eq!(after(Lang::Pl, "p"), Some("Português"));
        assert_eq!(after(Lang::En, "e"), Some("Español"));
    }

    /// Entrée et Espace cliquent sur la case, Tab en sort, Échap ferme la fenêtre.
    #[test]
    fn other_keys_do_nothing() {
        for key in ["Enter", " ", "Tab", "Escape", "Shift", "F5"] {
            assert_eq!(name_after(3, Some(Lang::Fr), key), None, "{key}");
        }
    }
}
