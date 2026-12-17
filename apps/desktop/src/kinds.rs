//! Les noms et les modèles des types de fiche, tels que la personne les a choisis dans
//! Réglages → Fiches. Chaque fenêtre les charge à l'ouverture, puis suit leurs changements.

use dbb_types::Kinds;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;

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
