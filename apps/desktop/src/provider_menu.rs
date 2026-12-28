//! Le menu qui choisit l'IA, en tête de l'assistant : chaque fournisseur avec son logo et son
//! modèle.

use dbb_types::{t, AiProvider, AiSettings};
use leptos::prelude::*;

use crate::logos::provider_logo;
use crate::menu::{menu, Choice};

impl Choice for AiProvider {
    fn name(self) -> &'static str {
        self.label()
    }

    fn icon(self) -> AnyView {
        provider_logo(self)
    }
}

/// `to_set_up` : il manque sa clé, ou son modèle local, à ce fournisseur.
pub fn provider_menu(
    settings: RwSignal<Option<AiSettings>>,
    busy: RwSignal<bool>,
    to_set_up: impl Fn(AiProvider) -> bool + Copy + Send + Sync + 'static,
    choose: impl Fn(AiProvider) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let provider = Memo::new(move |_| {
        settings.with(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.provider)
                .unwrap_or_default()
        })
    });
    let detail = move |option: AiProvider| {
        if to_set_up(option) {
            return t!("à configurer", "to set up").to_string();
        }
        settings.with(|settings| {
            settings
                .as_ref()
                .map(|settings| option.model_name(&settings.get(option).model))
                .unwrap_or_default()
        })
    };
    menu(
        "ai-provider",
        t!("Fournisseur d'IA", "AI provider"),
        AiProvider::ALL.to_vec(),
        provider.into(),
        busy.into(),
        detail,
        move |provider, _| choose(provider),
    )
}
