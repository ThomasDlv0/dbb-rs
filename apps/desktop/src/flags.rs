//! Les drapeaux ronds du choix de la langue, dessinés dans la page comme les logos des
//! fournisseurs d'IA. Ceux du site (`site/images/flag-*.svg`) ont les mêmes tracés.

use dbb_types::Lang;
use leptos::prelude::*;

/// Le drapeau d'une langue, ou un globe pour celle du système. Le nom est toujours écrit à
/// côté : les lecteurs d'écran ignorent donc le dessin. L'arrondi est dans la feuille de style.
pub fn flag(language: Option<Lang>) -> AnyView {
    let Some(language) = language else {
        return view! {
            <svg class="globe" viewBox="0 0 24 24" aria-hidden="true">
                <circle cx="12" cy="12" r="9" />
                <path d="M3 12h18M12 3c2.6 2.6 3.9 5.6 3.9 9s-1.3 6.4-3.9 9c-2.6-2.6-3.9-5.6-3.9-9S9.4 5.6 12 3z" />
            </svg>
        }
        .into_any();
    };
    let drawing = match language {
        Lang::Fr => view! {
            <svg viewBox="0 0 30 30">
                <path fill="#fff" d="M0 0h30v30H0z" />
                <path fill="#000091" d="M0 0h10v30H0z" />
                <path fill="#e1000f" d="M20 0h10v30H20z" />
            </svg>
        }
        .into_any(),
        Lang::En => view! {
            <svg viewBox="0 0 30 30">
                <path fill="#012169" d="M0 0h30v30H0z" />
                <path stroke="#fff" stroke-width="6" d="m0 0 30 30M30 0 0 30" />
                <path
                    fill="#c8102e"
                    d="m0 0 15 15h-2.8L0 2.8zM0 30l15-15v2.8L2.8 30zM30 30 15 15h2.8L30 27.2zM30 0 15 15v-2.8L27.2 0z"
                />
                <path stroke="#fff" stroke-width="10" d="M15 0v30M0 15h30" />
                <path stroke="#c8102e" stroke-width="6" d="M15 0v30M0 15h30" />
            </svg>
        }
        .into_any(),
    };
    view! { <span class="flag" aria-hidden="true">{drawing}</span> }.into_any()
}
