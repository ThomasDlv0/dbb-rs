//! Le vrai Liquid Glass de macOS (macOS 26 et plus) : l'app native pose des pièces de verre
//! sous la page, à la forme des éléments marqués `data-glass`. La page est transparente à
//! ces endroits et opaque ailleurs. Ce module mesure ces éléments et envoie leur forme à
//! l'app native, à l'affichage puis à chaque changement de taille, de mise en page ou de
//! réglage du verre.
//!
//! La valeur de `data-glass` dit comment la pièce suit la fenêtre qu'on redimensionne
//! (`fill` : toute la fenêtre ; vide : en haut à gauche, taille fixe).

use std::cell::Cell;
use std::time::Duration;

use dbb_types::{GlassAnchor, GlassShape};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::{api, util};

/// Le temps que l'app native pose ou retire le verre, et que la page s'affiche.
const SETTLE: Duration = Duration::from_millis(80);

thread_local! {
    /// Un envoi est déjà prévu pour la prochaine image.
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
    /// La page était posée sur le verre au dernier changement.
    static ON_GLASS: Cell<bool> = const { Cell::new(false) };
}

/// Suit les pièces de verre de la page. À appeler une fois par fenêtre.
pub fn watch() {
    if !api::in_app() || !util::is_mac() {
        return;
    }
    ON_GLASS.set(util::has_root_class("glass-native"));
    // Juste après l'affichage de la page, même si la fenêtre est encore cachée (la barre de
    // recherche est créée invisible) : son verre est prêt avant sa première apparition.
    set_timeout(
        || {
            report_now();
            observe();
        },
        Duration::ZERO,
    );
    let _ = window_event_listener(ev::resize, |_| report());
    api::on_glass_changed(|_| settle());
}

/// Le verre est activé, coupé ou réglé. Quand il arrive ou s'en va, la page garde un fond opaque
/// pendant que l'app native fait son travail dessous : on ne voit jamais une fenêtre vide. Sans
/// attendre la prochaine image, qui ne vient pas dans une fenêtre cachée.
fn settle() {
    let native = util::has_root_class("glass-native");
    let was_native = ON_GLASS.replace(native);
    match (was_native, native) {
        (false, true) => {
            util::set_root_class("settling", true);
            report_now();
            set_timeout(|| util::set_root_class("settling", false), SETTLE);
        }
        (true, false) => set_timeout(report_now, SETTLE),
        _ => report(),
    }
}

/// Envoie la forme des pièces à la prochaine image (une seule fois par image, même si
/// plusieurs changements arrivent en même temps).
pub fn report() {
    if SCHEDULED.with(|scheduled| scheduled.replace(true)) {
        return;
    }
    request_animation_frame(|| {
        SCHEDULED.with(|scheduled| scheduled.set(false));
        report_now();
    });
}

fn report_now() {
    let shapes = if util::has_root_class("glass-native") {
        measure()
    } else {
        Vec::new()
    };
    spawn_local(async move { api::set_window_glass(&shapes).await });
}

fn glass_elements() -> Vec<web_sys::Element> {
    let Ok(nodes) = util::document().query_selector_all("[data-glass]") else {
        return Vec::new();
    };
    (0..nodes.length())
        .filter_map(|index| nodes.item(index))
        .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
        .collect()
}

/// Les pièces visibles, en points depuis le coin haut gauche de la fenêtre.
fn measure() -> Vec<GlassShape> {
    glass_elements()
        .into_iter()
        .filter_map(|element| {
            let style = util::window().get_computed_style(&element).ok().flatten()?;
            if style.get_property_value("visibility").ok().as_deref() == Some("hidden") {
                return None;
            }
            let rect = element.get_bounding_client_rect();
            if rect.width() <= 0.0 || rect.height() <= 0.0 {
                return None;
            }
            // Le verre se pose là où la pièce finit sa course, pas au milieu d'un glissement
            // (le panneau IA arrive en glissant de quelques points).
            let (slide_x, slide_y) = translation(&style);
            let radius = style
                .get_property_value("border-top-left-radius")
                .ok()
                .and_then(|value| value.trim().trim_end_matches("px").parse::<f64>().ok())
                .unwrap_or(0.0);
            Some(GlassShape {
                x: rect.x() - slide_x,
                y: rect.y() - slide_y,
                width: rect.width(),
                height: rect.height(),
                radius,
                anchor: GlassAnchor::parse(
                    &element.get_attribute("data-glass").unwrap_or_default(),
                ),
            })
        })
        .collect()
}

/// Déplacement en cours d'une pièce par une animation (`transform: matrix(…, x, y)`).
fn translation(style: &web_sys::CssStyleDeclaration) -> (f64, f64) {
    let value = style.get_property_value("transform").unwrap_or_default();
    let numbers: Vec<f64> = value
        .strip_prefix("matrix(")
        .and_then(|inner| inner.strip_suffix(')'))
        .map(|inner| {
            inner
                .split(',')
                .filter_map(|number| number.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default();
    match numbers.as_slice() {
        [_, _, _, _, x, y] => (*x, *y),
        _ => (0.0, 0.0),
    }
}

/// Un changement de taille d'une pièce (panneau IA qui s'ouvre, séparateur qu'on tire)
/// renvoie sa forme.
fn observe() {
    let callback = Closure::<dyn FnMut(JsValue, JsValue)>::new(|_, _| report());
    let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) else {
        return;
    };
    for element in glass_elements() {
        observer.observe(&element);
    }
    // L'observation dure toute la vie de la fenêtre.
    callback.forget();
    std::mem::forget(observer);
}
