//! Les fiches dans les autres apps d'IA, dans Réglages → Assistant IA : un bouton par app installée.

use dbb_types::{t, AiApp};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;

/// À créer avec la page, pas avec l'onglet : les réponses de l'app peuvent arriver après lui.
#[derive(Clone, Copy)]
pub struct OtherAis {
    /// Celles qui sont installées.
    apps: RwSignal<Vec<AiApp>>,
    /// Ce qu'il reste à faire pour la dernière choisie, ou ce qui l'a empêchée : (erreur ?, texte).
    next: RwSignal<Option<(bool, String)>>,
}

impl OtherAis {
    pub fn new() -> Self {
        let ais = OtherAis {
            apps: RwSignal::new(Vec::new()),
            next: RwSignal::new(None),
        };
        spawn_local(async move { ais.apps.set(api::ai_apps().await) });
        ais
    }

    fn connect(self, app: AiApp) {
        spawn_local(async move {
            self.next.set(Some(match api::connect_ai_app(app).await {
                Ok(next) => (false, next),
                Err(err) => (true, err),
            }));
        });
    }
}

pub fn connector_card(ais: OtherAis) -> impl IntoView {
    view! {
        <section class="card" aria-labelledby="connector-title">
            <h2 id="connector-title">{t!("Tes fiches dans d'autres IA", "Your notes in other AIs")}</h2>
            <p class="help">{t!(
                "Claude, ChatGPT ou une autre app d'IA peut chercher, lire et écrire tes fiches, sans clé d'API. Ce qu'elle lit part chez son éditeur, comme ce que tu lui écris. Elle ne peut rien supprimer.",
                "Claude, ChatGPT or another AI app can search, read and write your notes, with no API key. What it reads goes to its publisher, like what you write to it. It can't delete anything."
            )}</p>
            <div class="row wrap">
                {move || ais.apps.get()
                    .into_iter()
                    .map(|app| view! {
                        <button type="button" class="button" on:click=move |_| ais.connect(app)>
                            {app.label()}
                        </button>
                    })
                    .collect_view()}
            </div>
            <div role="status">
                {move || ais.next.get().map(|(error, text)| view! {
                    <p class="status" class:error=error>{text}</p>
                })}
            </div>
        </section>
    }
}
