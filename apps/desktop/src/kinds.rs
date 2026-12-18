//! Les noms, les couleurs et les modèles des types de fiche, tels que la personne les a
//! choisis dans Réglages → Fiches. Chaque fenêtre les charge à l'ouverture, puis suit leurs
//! changements.

use dbb_types::{text_on, EntryKind, Kinds};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::{api, util};

/// Les types de fiche, à jour : ceux d'origine le temps du chargement, puis ceux des
/// réglages.
pub fn watch() -> RwSignal<Kinds> {
    let kinds = RwSignal::new(Kinds::default());
    spawn_local(async move {
        if let Ok(loaded) = api::get_kinds().await {
            kinds.set(loaded);
        }
    });
    api::on_kinds_changed(move |changed| kinds.set(changed));
    kinds
}

/// Le style du nom d'un type dont on a choisi la couleur. Vide sinon : la feuille de style
/// donne alors celle d'origine.
pub fn color_style(kinds: &Kinds, kind: EntryKind) -> String {
    kinds
        .color(kind)
        .map(|color| format!("color: {}; background: {color}", text_on(color)))
        .unwrap_or_default()
}

/// La couleur d'origine d'un type, lue dans la feuille de style : elle dépend du thème.
pub fn original_color(kind: EntryKind) -> String {
    util::document()
        .document_element()
        .and_then(|root| util::window().get_computed_style(&root).ok().flatten())
        .and_then(|style| {
            let name = format!("--kind-{}-bg", kind.as_str());
            style.get_property_value(&name).ok()
        })
        .map(|color| color.trim().to_string())
        .unwrap_or_default()
}
