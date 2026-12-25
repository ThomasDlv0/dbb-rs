//! Les deux étoiles de l'assistant IA. Pendant qu'il écrit, elles se tournent autour ; le dessin
//! du mouvement est dans la feuille de style.

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Still,
    /// Elles se tournent autour.
    Dancing,
    /// La réponse est là : elles scintillent l'une après l'autre.
    Landing,
}

/// `busy` : l'assistant écrit. Un tour ramène les étoiles exactement à leur place : celui qui
/// est commencé se termine toujours, et rien ne saute.
pub fn sparkle(class: &'static str, busy: RwSignal<bool>) -> impl IntoView {
    let phase = RwSignal::new(Phase::Still);
    Effect::new(move |_| {
        if busy.get() {
            phase.set(Phase::Dancing);
        }
    });
    let turn_done = move |_| {
        if phase.get_untracked() == Phase::Dancing && !busy.get_untracked() {
            phase.set(Phase::Landing);
        }
    };
    let landed = move |_| {
        if phase.get_untracked() == Phase::Landing {
            phase.set(Phase::Still);
        }
    };

    view! {
        <svg
            class=format!("sparkle {class}")
            class:dancing=move || phase.get() == Phase::Dancing
            class:landing=move || phase.get() == Phase::Landing
            viewBox="0 0 24 24"
            aria-hidden="true"
        >
            // Un groupe par mouvement : le long de l'orbite, puis en travers.
            <g class="big along">
                <g class="big across">
                    <path class="big spin" d="M12 2.5l2 5.6 5.5 2-5.5 2-2 5.6-2-5.6-5.5-2 5.5-2z" />
                </g>
            </g>
            <g class="small along">
                <g class="small across">
                    <path
                        class="small spin"
                        d="M19 15l.9 2.3 2.3.9-2.3.9-.9 2.4-.9-2.4-2.3-.9 2.3-.9z"
                        on:animationiteration=turn_done
                        on:animationend=landed
                    />
                </g>
            </g>
        </svg>
    }
}
