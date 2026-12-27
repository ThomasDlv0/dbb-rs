//! Le menu qui choisit l'IA, en tête de l'assistant : chaque fournisseur avec son logo et
//! son modèle. La liste déroulante du système n'affiche que du texte : celle-ci est dessinée
//! par l'app, et répond aux mêmes touches.

use dbb_types::{t, AiProvider, AiSettings};
use leptos::ev;
use leptos::prelude::*;

use crate::logos::provider_logo;
use crate::util;

const LIST_ID: &str = "ai-provider-list";

fn option_id(index: usize) -> String {
    format!("ai-provider-{index}")
}

fn index_of(provider: AiProvider) -> usize {
    AiProvider::ALL
        .iter()
        .position(|option| *option == provider)
        .unwrap_or_default()
}

/// La ligne où mène une touche depuis la ligne `from` : flèches, début, fin, ou la première
/// lettre d'un nom (la même lettre passe au suivant).
fn line_after(from: usize, key: &str) -> Option<usize> {
    let count = AiProvider::ALL.len();
    let mut letters = key.chars();
    match key {
        "ArrowDown" => Some((from + 1).min(count - 1)),
        "ArrowUp" => Some(from.saturating_sub(1)),
        "Home" | "PageUp" => Some(0),
        "End" | "PageDown" => Some(count - 1),
        _ => {
            let letter = letters.next().filter(|_| letters.next().is_none())?;
            (1..=count).map(|step| (from + step) % count).find(|index| {
                let name = AiProvider::ALL[*index].label();
                name.starts_with(letter.to_ascii_uppercase())
            })
        }
    }
}

/// `to_set_up` : il manque sa clé, ou son modèle local, à ce fournisseur.
pub fn provider_menu(
    settings: RwSignal<Option<AiSettings>>,
    busy: RwSignal<bool>,
    to_set_up: impl Fn(AiProvider) -> bool + Copy + Send + Sync + 'static,
    choose: impl Fn(AiProvider) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let button_ref = NodeRef::<leptos::html::Button>::new();
    let open = RwSignal::new(false);
    // La ligne que désignent les flèches ou la souris.
    let active = RwSignal::new(0_usize);
    // Ouvert à la souris : pas de cadre de focus autour du bouton.
    let by_mouse = RwSignal::new(false);
    let provider = Memo::new(move |_| {
        settings.with(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.provider)
                .unwrap_or_default()
        })
    });

    let show = move || {
        active.set(index_of(provider.get_untracked()));
        open.set(true);
    };
    let pick = move |index: usize| {
        open.set(false);
        let chosen = AiProvider::ALL[index];
        if chosen != provider.get_untracked() {
            choose(chosen);
        }
    };
    // Le bouton est désactivé pendant que l'IA écrit : la liste se ferme avec lui.
    Effect::new(move |_| {
        if busy.get() {
            open.set(false);
        }
    });
    // Fenêtre trop petite pour toute la liste : elle suit la ligne désignée.
    Effect::new(move |_| {
        if open.get() {
            util::keep_visible(option_id(active.get()));
        }
    });

    let on_key_down = move |event: ev::KeyboardEvent| {
        by_mouse.set(false);
        // Ctrl+S, Ctrl+J… restent les raccourcis de l'éditeur.
        if util::primary_modifier(&event) {
            return;
        }
        let key = event.key();
        let shown = open.get_untracked();
        match key.as_str() {
            "Escape" if shown => open.set(false),
            "Enter" | " " if shown => pick(active.get_untracked()),
            "Enter" | " " | "ArrowDown" | "ArrowUp" if !shown => show(),
            _ => {
                if !shown {
                    active.set(index_of(provider.get_untracked()));
                }
                let Some(line) = line_after(active.get_untracked(), &key) else {
                    return;
                };
                active.set(line);
                open.set(true);
            }
        }
        // Échap ne ferme que la liste, pas l'assistant.
        event.prevent_default();
        event.stop_propagation();
    };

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

    view! {
        <label for="ai-provider" class="sr-only">{t!("Fournisseur d'IA", "AI provider")}</label>
        <button
            id="ai-provider"
            node_ref=button_ref
            type="button"
            class="ai-provider"
            class:by-mouse=move || by_mouse.get()
            role="combobox"
            aria-haspopup="listbox"
            aria-controls=LIST_ID
            aria-expanded=move || open.get().to_string()
            aria-activedescendant=move || open.get().then(|| option_id(active.get()))
            disabled=move || busy.get()
            // Safari ne donne pas le focus à un bouton cliqué : on s'en charge partout.
            on:mousedown=move |event| {
                event.prevent_default();
                by_mouse.set(true);
            }
            on:click=move |_| {
                if open.get_untracked() {
                    open.set(false);
                    return;
                }
                if let Some(button) = button_ref.get_untracked() {
                    let _ = button.focus();
                }
                show();
            }
            on:blur=move |_| {
                open.set(false);
                by_mouse.set(false);
            }
            on:keydown=on_key_down
        >
            {move || provider_logo(provider.get())}
            {move || provider.get().label()}
            <svg class="ai-provider-arrow" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M6 9.5l6 6 6-6" />
            </svg>
        </button>
        {move || {
            open.get().then(|| view! {
                // Le bouton garde le focus : cliquer dans la liste ne la ferme pas trop tôt.
                <ul
                    id=LIST_ID
                    class="ai-provider-list"
                    role="listbox"
                    aria-label=t!("Fournisseur d'IA", "AI provider")
                    on:mousedown=|event| event.prevent_default()
                >
                    {AiProvider::ALL
                        .into_iter()
                        .enumerate()
                        .map(|(index, option)| {
                            view! {
                                <li
                                    id=option_id(index)
                                    class="ai-provider-option"
                                    class:active=move || active.get() == index
                                    role="option"
                                    aria-selected=move || (provider.get() == option).to_string()
                                    on:mousemove=move |_| {
                                        if active.get_untracked() != index {
                                            active.set(index);
                                        }
                                    }
                                    on:click=move |_| pick(index)
                                >
                                    {provider_logo(option)}
                                    <span class="ai-provider-name">{option.label()}</span>
                                    <span class="ai-provider-detail">{move || detail(option)}</span>
                                    <svg class="ai-provider-check" viewBox="0 0 24 24" aria-hidden="true">
                                        <path d="M5 12.5l4.5 4.5L19 7.5" />
                                    </svg>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            })
        }}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_after(from: AiProvider, key: &str) -> Option<&'static str> {
        line_after(index_of(from), key).map(|line| AiProvider::ALL[line].label())
    }

    #[test]
    fn arrows_stop_at_both_ends() {
        assert_eq!(name_after(AiProvider::Claude, "ArrowDown"), Some("ChatGPT"));
        assert_eq!(name_after(AiProvider::Claude, "ArrowUp"), Some("Claude"));
        assert_eq!(name_after(AiProvider::Ollama, "ArrowDown"), Some("Ollama"));
        assert_eq!(name_after(AiProvider::Ollama, "ArrowUp"), Some("Kimi"));
        assert_eq!(name_after(AiProvider::Gemini, "Home"), Some("Claude"));
        assert_eq!(name_after(AiProvider::Gemini, "End"), Some("Ollama"));
    }

    #[test]
    fn a_letter_goes_to_the_next_name_it_starts() {
        assert_eq!(name_after(AiProvider::Claude, "c"), Some("ChatGPT"));
        assert_eq!(name_after(AiProvider::Openai, "c"), Some("Claude"));
        assert_eq!(name_after(AiProvider::Claude, "D"), Some("DeepSeek"));
        assert_eq!(name_after(AiProvider::Mistral, "m"), Some("Mistral"));
        assert_eq!(name_after(AiProvider::Claude, "z"), None);
        assert_eq!(name_after(AiProvider::Claude, "é"), None);
    }

    #[test]
    fn other_keys_do_nothing() {
        for key in ["Tab", "Shift", "Escape", "F5", "ArrowLeft"] {
            assert_eq!(line_after(0, key), None, "{key}");
        }
    }
}
