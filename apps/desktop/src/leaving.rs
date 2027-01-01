//! La question posée avant de fermer une fiche dont le texte n'est pas enregistré : l'enregistrer,
//! l'abandonner, ou y revenir.
//!
//! Elle a le clavier : Entrée enregistre, Échap revient au texte, et les flèches ou Tab passent d'un
//! bouton à l'autre (sur Mac, Tab ne va pas de lui-même sur les boutons).

use dbb_types::{t, Leaving};
use leptos::ev;
use leptos::html;
use leptos::prelude::*;

pub fn leaving_question(
    leaving: Leaving,
    saving: RwSignal<bool>,
    save: impl Fn() + Copy + Send + Sync + 'static,
    discard: impl Fn() + Copy + Send + Sync + 'static,
    stay: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let question = match leaving {
        Leaving::Close => t!("Enregistrer avant de fermer ?", "Save before closing?"),
        Leaving::Quit => t!(
            "Enregistrer avant de quitter DBB ?",
            "Save before quitting DBB?"
        ),
        Leaving::Update => t!(
            "Enregistrer avant la mise à jour ?",
            "Save before the update?"
        ),
    };
    let help = match leaving {
        Leaving::Update => t!(
            "DBB va redémarrer. Sans enregistrer, ce que tu viens d'écrire sera perdu.",
            "DBB is about to restart. Without saving, what you just wrote will be lost."
        ),
        _ => t!(
            "Sans enregistrer, ce que tu viens d'écrire sera perdu.",
            "Without saving, what you just wrote will be lost."
        ),
    };
    let buttons = [(); 3].map(|()| NodeRef::<html::Button>::new());
    let [stay_ref, discard_ref, save_ref] = buttons;
    Effect::new(move |_| {
        if let Some(button) = save_ref.get() {
            let _ = button.focus();
        }
    });
    let on_key = move |event: ev::KeyboardEvent| {
        // La fiche, dessous, a ses propres raccourcis : Échap y redemanderait à fermer.
        event.stop_propagation();
        let step = match event.key().as_str() {
            "Escape" => {
                event.prevent_default();
                // Encore enfoncée depuis l'appui qui a fait venir la question.
                if !event.repeat() {
                    stay();
                }
                return;
            }
            "ArrowRight" | "ArrowDown" => 1,
            "ArrowLeft" | "ArrowUp" => buttons.len() - 1,
            "Tab" if event.shift_key() => buttons.len() - 1,
            "Tab" => 1,
            _ => return,
        };
        event.prevent_default();
        let active = crate::util::document().active_element();
        let at = buttons.iter().position(|button| {
            let button = button.get_untracked();
            button.is_some_and(|button| {
                active
                    .as_ref()
                    .is_some_and(|active| active.is_same_node(Some(&button)))
            })
        });
        let next = at.map_or(buttons.len() - 1, |at| (at + step) % buttons.len());
        if let Some(button) = buttons[next].get_untracked() {
            let _ = button.focus();
        }
    };

    view! {
        // Un clic à côté ne retire pas le clavier à la question.
        <div class="leaving" on:keydown=on_key on:mousedown=|event| event.prevent_default()>
            <div
                class="leaving-card"
                role="alertdialog"
                aria-modal="true"
                aria-labelledby="leaving-title"
                aria-describedby="leaving-help"
            >
                <h2 id="leaving-title">{question}</h2>
                <p id="leaving-help">{help}</p>
                <div class="leaving-actions">
                    <button type="button" class="button" node_ref=stay_ref on:click=move |_| stay()>
                        {t!("Annuler", "Cancel")}
                    </button>
                    <button type="button" class="button danger" node_ref=discard_ref on:click=move |_| discard()>
                        {t!("Ne pas enregistrer", "Don't save")}
                    </button>
                    <button
                        type="button"
                        class="button primary"
                        node_ref=save_ref
                        disabled=move || saving.get()
                        on:click=move |_| save()
                    >
                        {t!("Enregistrer", "Save")}
                    </button>
                </div>
            </div>
        </div>
    }
}
