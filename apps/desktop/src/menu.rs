//! Un menu dessiné par l'app : chaque choix y a son logo ou son drapeau. La liste déroulante du
//! système n'affiche que du texte ; celle-ci répond aux mêmes touches.

use leptos::ev;
use leptos::prelude::*;

use crate::util;

/// Ce qu'un menu propose.
pub trait Choice: Copy + PartialEq + Send + Sync + 'static {
    fn name(self) -> &'static str;
    /// Son logo, ou son drapeau.
    fn icon(self) -> AnyView;
    /// La langue de son nom, si ce n'est pas celle de l'app.
    fn lang(self) -> Option<&'static str> {
        None
    }
}

/// La ligne où mène une touche depuis la ligne `from` : flèches, début, fin, ou la première
/// lettre d'un nom (la même lettre passe au suivant).
fn line_after<T: Choice>(choices: &[T], from: usize, key: &str) -> Option<usize> {
    let count = choices.len();
    let mut letters = key.chars();
    match key {
        "ArrowDown" => Some((from + 1).min(count - 1)),
        "ArrowUp" => Some(from.saturating_sub(1)),
        "Home" | "PageUp" => Some(0),
        "End" | "PageDown" => Some(count - 1),
        _ => {
            let letter = letters.next().filter(|_| letters.next().is_none())?;
            (1..=count).map(|step| (from + step) % count).find(|index| {
                let initial = choices[*index].name().chars().next();
                initial.is_some_and(|initial| initial.to_lowercase().eq(letter.to_lowercase()))
            })
        }
    }
}

/// Un bouton, et la liste qu'il ouvre. `detail` : ce qui suit un nom dans la liste, ou rien.
/// `choose` reçoit le nouveau choix, et s'il a été fait au clavier.
pub fn menu<T: Choice>(
    id: &'static str,
    label: &'static str,
    choices: Vec<T>,
    chosen: Signal<T>,
    disabled: Signal<bool>,
    detail: impl Fn(T) -> String + Copy + Send + Sync + 'static,
    choose: impl Fn(T, bool) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let choices = StoredValue::new(choices);
    let list_id = format!("{id}-list");
    let option_id = move |index: usize| format!("{id}-{index}");
    let button_ref = NodeRef::<leptos::html::Button>::new();
    let open = RwSignal::new(false);
    // La ligne que désignent les flèches ou la souris.
    let active = RwSignal::new(0_usize);
    // Ouvert à la souris : pas de cadre de focus autour du bouton.
    let by_mouse = RwSignal::new(false);

    let chosen_line = move || {
        let chosen = chosen.get_untracked();
        choices.with_value(|choices| choices.iter().position(|choice| *choice == chosen))
    };
    let show = move || {
        active.set(chosen_line().unwrap_or_default());
        open.set(true);
    };
    let pick = move |index: usize| {
        open.set(false);
        let choice = choices.with_value(|choices| choices[index]);
        if choice != chosen.get_untracked() {
            choose(choice, !by_mouse.get_untracked());
        }
    };
    // Le bouton se désactive pendant que l'IA écrit : la liste se ferme avec lui.
    Effect::new(move |_| {
        if disabled.get() {
            open.set(false);
        }
    });
    // Ouverte en bas de la fenêtre, la liste s'y montre en entier. Si elle est trop grande, elle
    // suit la ligne désignée.
    Effect::new(move |_| {
        if open.get() {
            util::keep_visible(format!("{id}-list"));
        }
    });
    Effect::new(move |_| {
        if open.get() {
            util::keep_visible(option_id(active.get()));
        }
    });

    let on_key_down = move |event: ev::KeyboardEvent| {
        by_mouse.set(false);
        // Ctrl+S, Ctrl+J… restent les raccourcis de la fenêtre.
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
                    active.set(chosen_line().unwrap_or_default());
                }
                let from = active.get_untracked();
                let Some(line) = choices.with_value(|choices| line_after(choices, from, &key))
                else {
                    return;
                };
                active.set(line);
                open.set(true);
            }
        }
        // Échap ne ferme que la liste, pas la fenêtre ni l'assistant.
        event.prevent_default();
        event.stop_propagation();
    };

    let list = {
        let list_id = list_id.clone();
        move || {
            let lines = choices.with_value(|choices| {
                choices
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, choice)| {
                        view! {
                            <li
                                id=option_id(index)
                                class="menu-option"
                                class:active=move || active.get() == index
                                role="option"
                                aria-selected=move || (chosen.get() == choice).to_string()
                                on:mousemove=move |_| {
                                    if active.get_untracked() != index {
                                        active.set(index);
                                    }
                                }
                                on:click=move |_| pick(index)
                            >
                                {choice.icon()}
                                <span class="menu-name" lang=choice.lang()>{choice.name()}</span>
                                <span class="menu-detail">{move || detail(choice)}</span>
                                <svg class="menu-check" viewBox="0 0 24 24" aria-hidden="true">
                                    <path d="M5 12.5l4.5 4.5L19 7.5" />
                                </svg>
                            </li>
                        }
                    })
                    .collect_view()
            });
            view! {
                // Le bouton garde le focus : cliquer dans la liste ne la ferme pas trop tôt.
                <ul
                    id=list_id.clone()
                    class="menu-list"
                    role="listbox"
                    aria-label=label
                    on:mousedown=|event| event.prevent_default()
                >
                    {lines}
                </ul>
            }
        }
    };

    view! {
        <div class="menu">
            <label for=id class="sr-only">{label}</label>
            <button
                id=id
                node_ref=button_ref
                type="button"
                class="menu-button"
                class:by-mouse=move || by_mouse.get()
                role="combobox"
                aria-haspopup="listbox"
                aria-controls=list_id
                aria-expanded=move || open.get().to_string()
                aria-activedescendant=move || open.get().then(|| option_id(active.get()))
                disabled=move || disabled.get()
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
                {move || chosen.get().icon()}
                <span lang=move || chosen.get().lang()>{move || chosen.get().name()}</span>
                <svg class="menu-arrow" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M6 9.5l6 6 6-6" />
                </svg>
            </button>
            {move || open.get().then(&list)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use dbb_types::{AiProvider, Lang};

    use super::*;

    fn name_after<T: Choice>(choices: &[T], from: T, key: &str) -> Option<&'static str> {
        let from = choices.iter().position(|choice| *choice == from)?;
        line_after(choices, from, key).map(|line| choices[line].name())
    }

    #[test]
    fn arrows_stop_at_both_ends() {
        let after = |from, key| name_after(&AiProvider::ALL, from, key);
        assert_eq!(after(AiProvider::Claude, "ArrowDown"), Some("ChatGPT"));
        assert_eq!(after(AiProvider::Claude, "ArrowUp"), Some("Claude"));
        assert_eq!(after(AiProvider::Ollama, "ArrowDown"), Some("Ollama"));
        assert_eq!(after(AiProvider::Ollama, "ArrowUp"), Some("Kimi"));
        assert_eq!(after(AiProvider::Gemini, "Home"), Some("Claude"));
        assert_eq!(after(AiProvider::Gemini, "End"), Some("Ollama"));
    }

    #[test]
    fn a_letter_goes_to_the_next_name_it_starts() {
        let after = |from, key| name_after(&AiProvider::ALL, from, key);
        assert_eq!(after(AiProvider::Claude, "c"), Some("ChatGPT"));
        assert_eq!(after(AiProvider::Openai, "c"), Some("Claude"));
        assert_eq!(after(AiProvider::Claude, "D"), Some("DeepSeek"));
        assert_eq!(after(AiProvider::Mistral, "m"), Some("Mistral"));
        assert_eq!(after(AiProvider::Claude, "z"), None);
        assert_eq!(after(AiProvider::Claude, "é"), None);
    }

    #[test]
    fn a_language_answers_to_the_letters_of_its_alphabet() {
        let languages = Lang::ALL.map(Some);
        let after = |from, key| name_after(&languages, Some(from), key);
        assert_eq!(after(Lang::Fr, "р"), Some("Русский"));
        assert_eq!(after(Lang::Ru, "У"), Some("Українська"));
        assert_eq!(after(Lang::Fr, "p"), Some("Polski"));
        assert_eq!(after(Lang::Pl, "p"), Some("Português"));
        assert_eq!(after(Lang::En, "e"), Some("Español"));
    }

    #[test]
    fn other_keys_do_nothing() {
        for key in ["Tab", "Shift", "Escape", "F5", "ArrowLeft"] {
            assert_eq!(line_after(&AiProvider::ALL, 0, key), None, "{key}");
        }
    }
}
