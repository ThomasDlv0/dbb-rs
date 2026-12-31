//! Les types de fiche côte à côte, dans Réglages → Fiches : un clic montre celui à modifier, un
//! glissement change leur ordre.
//!
//! Pendant le geste, la page ne change pas : chaque bouton est seulement décalé. Celui qu'on
//! tient suit le pointeur, les autres glissent vers la place qu'ils auront. Une fois tout le
//! monde arrivé, les boutons changent vraiment d'ordre, au même endroit à l'écran.

use std::time::Duration;

use dbb_types::{t, tf, EntryKind};
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::util;

/// En dessous, un appui qui tremble reste un clic.
const DRAG_START: f64 = 4.0;
/// Le temps de rejoindre sa place : `--medium`, dans la feuille de style.
const SETTLE: Duration = Duration::from_millis(180);

/// Un bouton tel que posé dans la page.
#[derive(Clone, Copy)]
struct Place {
    kind: EntryKind,
    left: f64,
    width: f64,
}

/// Un geste en cours.
#[derive(Clone)]
struct Drag {
    /// Les boutons, de gauche à droite.
    places: Vec<Place>,
    held: EntryKind,
    /// Décalage du bouton qu'on tient, par rapport à sa place.
    shift: f64,
    /// L'ordre des boutons si on lâche maintenant.
    order: Vec<EntryKind>,
    /// Lâché : il rejoint sa place.
    dropped: bool,
}

impl Drag {
    fn new(places: Vec<Place>, held: EntryKind) -> Self {
        let order = places.iter().map(|place| place.kind).collect();
        Drag {
            places,
            held,
            shift: 0.0,
            order,
            dropped: false,
        }
    }

    /// Le pointeur est à `shift` pixels de son départ. Le bouton reste dans la rangée, et vise
    /// la place la plus proche.
    fn move_by(&mut self, shift: f64) {
        let (Some(first), Some(last), Some(place)) = (
            self.places.first(),
            self.places.last(),
            self.place(self.held),
        ) else {
            return;
        };
        let end = last.left + last.width - place.width;
        let left = (place.left + shift).max(first.left).min(end);
        self.shift = left - place.left;
        let distance = |order: &Vec<EntryKind>| (self.left_in(order, self.held) - left).abs();
        let nearest = (0..self.places.len())
            .map(|index| self.with_held_at(index))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        if let Some(nearest) = nearest {
            self.order = nearest;
        }
    }

    /// Au clavier : une place vers la gauche (-1) ou vers la droite (1).
    fn step(&mut self, by: isize) {
        let last = self.places.len().saturating_sub(1);
        let index = self.order.iter().position(|kind| *kind == self.held);
        if let Some(index) = index {
            self.order = self.with_held_at(index.saturating_add_signed(by).min(last));
        }
    }

    /// Où dessiner un bouton, par rapport à sa place dans la page.
    fn offset(&self, kind: EntryKind) -> f64 {
        if kind == self.held && !self.dropped {
            return self.shift;
        }
        self.place(kind)
            .map_or(0.0, |place| self.left_in(&self.order, kind) - place.left)
    }

    fn place(&self, kind: EntryKind) -> Option<&Place> {
        self.places.iter().find(|place| place.kind == kind)
    }

    /// Les autres dans leur ordre, et le bouton qu'on tient à cette position.
    fn with_held_at(&self, index: usize) -> Vec<EntryKind> {
        let mut order: Vec<_> = self
            .places
            .iter()
            .map(|place| place.kind)
            .filter(|kind| *kind != self.held)
            .collect();
        order.insert(index.min(order.len()), self.held);
        order
    }

    /// Le bord gauche d'un bouton si la rangée était dans cet ordre.
    fn left_in(&self, order: &[EntryKind], kind: EntryKind) -> f64 {
        let start = self.places.first().map_or(0.0, |place| place.left);
        let gap = match self.places.as_slice() {
            [first, second, ..] => second.left - first.left - first.width,
            _ => 0.0,
        };
        let before = order.iter().take_while(|other| **other != kind);
        start
            + before
                .filter_map(|other| self.place(*other))
                .map(|place| place.width + gap)
                .sum::<f64>()
    }
}

/// `order` : les types dans l'ordre enregistré ; `shown` : celui qu'on modifie. `show` en montre
/// un autre, `reorder` enregistre un nouvel ordre.
pub fn kind_switch(
    order: Signal<Vec<EntryKind>>,
    shown: Signal<EntryKind>,
    label: impl Fn(EntryKind) -> String + Copy + Send + Sync + 'static,
    show: impl Fn(EntryKind) + Copy + Send + Sync + 'static,
    reorder: impl Fn(Vec<EntryKind>) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let drag = RwSignal::new(None::<Drag>);
    // Appui en cours : le type, et où était le pointeur.
    let press = StoredValue::new(None::<(EntryKind, f64)>);

    let places = move || {
        let place = |kind| {
            let button = util::document().get_element_by_id(&button_id(kind))?;
            let rect = button.get_bounding_client_rect();
            Some(Place {
                kind,
                left: rect.left(),
                width: rect.width(),
            })
        };
        order.with_untracked(|order| order.iter().copied().filter_map(place).collect::<Vec<_>>())
    };
    // Les boutons rejoignent leur place, puis changent vraiment d'ordre.
    let settle = move |focus: bool| {
        set_timeout(
            move || {
                // On a pu changer d'onglet entre-temps.
                let Some(done) = drag.try_get_untracked().flatten() else {
                    return;
                };
                drag.set(None);
                if done.order != order.get_untracked() {
                    reorder(done.order);
                }
                if focus {
                    // Déplacé dans la page, le bouton a perdu le focus.
                    request_animation_frame(move || {
                        let button = util::document().get_element_by_id(&button_id(done.held));
                        if let Some(button) = button.and_then(|button| button.dyn_into().ok()) {
                            let button: web_sys::HtmlElement = button;
                            let _ = button.focus();
                        }
                    });
                }
            },
            SETTLE,
        );
    };

    let on_down = move |kind: EntryKind, event: ev::PointerEvent| {
        if event.button() != 0 || drag.with_untracked(Option::is_some) {
            return;
        }
        if let Some(button) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        {
            let _ = button.set_pointer_capture(event.pointer_id());
        }
        press.set_value(Some((kind, event.client_x() as f64)));
    };
    let on_move = move |event: ev::PointerEvent| {
        let Some((held, start)) = press.get_value() else {
            return;
        };
        let shift = event.client_x() as f64 - start;
        if drag.with_untracked(Option::is_none) {
            if shift.abs() < DRAG_START {
                return;
            }
            show(held);
            drag.set(Some(Drag::new(places(), held)));
        }
        drag.update(|drag| {
            if let Some(drag) = drag {
                drag.move_by(shift);
            }
        });
    };
    // Geste interrompu par le système : rien ne change.
    let release = move |cancelled: bool| {
        let pressed = press.try_update_value(Option::take).flatten();
        if pressed.is_none() || drag.with_untracked(Option::is_none) {
            return;
        }
        drag.update(|drag| {
            if let Some(drag) = drag {
                if cancelled {
                    drag.order = drag.places.iter().map(|place| place.kind).collect();
                }
                drag.dropped = true;
            }
        });
        settle(false);
    };
    let on_key = move |kind: EntryKind, event: ev::KeyboardEvent| {
        let by = match event.key().as_str() {
            "ArrowLeft" => -1,
            "ArrowRight" => 1,
            _ => return,
        };
        if !event.alt_key() || drag.with_untracked(Option::is_some) {
            return;
        }
        event.prevent_default();
        let mut moved = Drag::new(places(), kind);
        moved.step(by);
        moved.dropped = true;
        if moved.order != order.get_untracked() {
            drag.set(Some(moved));
            settle(true);
        }
    };

    let alt = if util::platform() == "mac" {
        "⌥"
    } else {
        "Alt +"
    };
    let title = tf!(
        "Glisse pour changer l'ordre ({alt} ← ou →)",
        "Drag to change the order ({alt} ← or →)",
        alt
    );
    let button = move |kind: EntryKind| {
        let held = move || drag.with(|drag| drag.as_ref().is_some_and(|drag| drag.held == kind));
        view! {
            <button
                type="button"
                id=button_id(kind)
                class="segment"
                class:active=move || shown.get() == kind
                class:held=held
                style=move || {
                    drag.with(|drag| {
                        drag.as_ref()
                            .map(|drag| format!("transform: translateX({}px)", drag.offset(kind)))
                            .unwrap_or_default()
                    })
                }
                title=title.clone()
                aria-pressed=move || (shown.get() == kind).to_string()
                aria-keyshortcuts="Alt+ArrowLeft Alt+ArrowRight"
                on:pointerdown=move |event| on_down(kind, event)
                on:pointermove=on_move
                on:pointerup=move |_| release(false)
                on:pointercancel=move |_| release(true)
                on:keydown=move |event| on_key(kind, event)
                on:click=move |_| show(kind)
            >
                {move || label(kind)}
            </button>
        }
    };

    view! {
        <div
            class="segmented kind-switch"
            class:sorting=move || drag.with(Option::is_some)
            class:dropped=move || drag.with(|drag| drag.as_ref().is_some_and(|drag| drag.dropped))
            role="group"
            aria-label=t!("Type à modifier", "Note type to edit")
        >
            <For each=move || order.get() key=|kind| *kind children=button />
        </div>
    }
}

fn button_id(kind: EntryKind) -> String {
    format!("kind-switch-{}", kind.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use EntryKind::{Fix, Note, Snippet};

    /// Trois boutons, séparés de 2 pixels.
    fn row(widths: [f64; 3]) -> Vec<Place> {
        let mut left = 10.0;
        EntryKind::ALL
            .into_iter()
            .zip(widths)
            .map(|(kind, width)| {
                let place = Place { kind, left, width };
                left += width + 2.0;
                place
            })
            .collect()
    }

    fn offsets(drag: &Drag) -> [f64; 3] {
        EntryKind::ALL.map(|kind| drag.offset(kind))
    }

    #[test]
    fn the_others_make_room_for_the_held_button() {
        let mut drag = Drag::new(row([100.0; 3]), Snippet);
        // Pas encore à mi-chemin : rien ne bouge, sauf lui.
        drag.move_by(-40.0);
        assert_eq!(drag.order, [Fix, Note, Snippet]);
        assert_eq!(offsets(&drag), [0.0, 0.0, -40.0]);
        drag.move_by(-60.0);
        assert_eq!(drag.order, [Fix, Snippet, Note]);
        assert_eq!(offsets(&drag), [0.0, 102.0, -60.0]);
        // Trop loin : il s'arrête au bord de la rangée.
        drag.move_by(-900.0);
        assert_eq!(drag.order, [Snippet, Fix, Note]);
        assert_eq!(offsets(&drag), [102.0, 102.0, -204.0]);
        // Et il peut revenir.
        drag.move_by(900.0);
        assert_eq!(drag.order, [Fix, Note, Snippet]);
        assert_eq!(offsets(&drag), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn once_dropped_every_button_is_exactly_where_it_will_be() {
        let places = row([160.0, 90.0, 60.0]);
        let mut drag = Drag::new(places.clone(), Fix);
        drag.move_by(130.0);
        drag.dropped = true;
        assert_eq!(drag.order, [Note, Snippet, Fix]);
        // Les largeurs diffèrent : chacun se cale sur la nouvelle rangée.
        let left = |kind| drag.place(kind).unwrap().left + drag.offset(kind);
        assert_eq!(left(Note), 10.0);
        assert_eq!(left(Snippet), 102.0);
        assert_eq!(left(Fix), 164.0);
    }

    #[test]
    fn arrows_move_one_step_and_stop_at_the_ends() {
        let mut drag = Drag::new(row([100.0; 3]), Snippet);
        drag.step(1);
        assert_eq!(drag.order, [Fix, Note, Snippet]);
        drag.step(-1);
        assert_eq!(drag.order, [Fix, Snippet, Note]);
        drag.step(-1);
        drag.step(-1);
        assert_eq!(drag.order, [Snippet, Fix, Note]);
    }
}
