//! La zone de message de l'assistant : le texte, les fichiers joints, le micro et l'envoi.
//!
//! Sur une ligne, les boutons encadrent le texte. Quand on dicte, ou que le texte est plus long,
//! il prend toute la largeur et les boutons passent dessous, avec l'onde de la voix entre eux.

use dbb_types::{t, tf, AiAttachment};
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, HtmlTextAreaElement};

use crate::dictation::{Dictation, Phase, Place};
use crate::wave::wave;
use crate::{attachments, util};

/// Les boutons ronds, et l'espace entre eux et le texte, en pixels : comme dans la feuille de
/// style.
const BUTTON: f64 = 34.0;
const GAP: f64 = 4.0;

/// Les signaux de la zone de message.
#[derive(Clone, Copy)]
pub struct Message {
    pub text: RwSignal<String>,
    pub area: NodeRef<html::Textarea>,
    /// L'IA répond : on peut écrire la suite, pas l'envoyer.
    pub busy: RwSignal<bool>,
    pub files: RwSignal<Vec<AiAttachment>>,
    pub files_error: RwSignal<Option<String>>,
    pub dictation: Dictation,
    /// La largeur du panneau : le texte se replie autrement quand elle change.
    pub width: RwSignal<f64>,
}

/// `submit` envoie le message, en terminant d'abord la dictée en cours. `stop` arrête l'IA : pendant
/// qu'elle répond, le bouton d'envoi devient celui-là.
pub fn composer(
    message: Message,
    placeholder: impl Fn() -> &'static str + Copy + Send + Sync + 'static,
    submit: impl Fn() + Copy + Send + Sync + 'static,
    stop: impl Fn() + Copy + Send + Sync + 'static,
    attach: impl Fn(Vec<web_sys::File>) + Copy + Send + Sync + 'static,
    remove_file: impl Fn(usize) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let Message {
        text,
        area,
        busy,
        files,
        files_error,
        dictation,
        width,
    } = message;
    let row = NodeRef::<html::Div>::new();
    let file_input = NodeRef::<html::Input>::new();
    let dictating = move || dictation.is_on();

    // Plus d'une ligne : décidé en mesurant le texte, pas la page, car la page en dépend.
    let long = RwSignal::new(false);
    let tall = Memo::new(move |_| dictating() || (dictation.available() && long.get()));

    // La hauteur suit le texte. Pendant une dictée, elle change en douceur.
    Effect::new(move |was_dictating: Option<bool>| {
        text.track();
        width.track();
        placeholder();
        tall.track();
        dictation.said.track();
        let now = dictating();
        let gently = now || was_dictating == Some(true);
        request_animation_frame(move || {
            let (Some(row), Some(area)) = (row.get_untracked(), area.get_untracked()) else {
                return;
            };
            long.set(text.with_untracked(|text| !fits_between_buttons(&row, &area, text)));
            fit_height(&area);
            if gently {
                glide(&row);
            }
        });
        now
    });

    // Une capture d'écran collée dans le champ devient un fichier joint.
    let on_paste = move |event: ev::ClipboardEvent| {
        let pasted = attachments::files(
            event
                .clipboard_data()
                .and_then(|clipboard| clipboard.files()),
        );
        if !pasted.is_empty() {
            event.prevent_default();
            attach(pasted);
        }
    };
    let on_key_down = move |event: ev::KeyboardEvent| {
        if event.is_composing() {
            return;
        }
        let primary = util::primary_modifier(&event);
        let plain = !event.shift_key() && !event.alt_key();
        if event.key() == "Enter" && plain && !primary {
            event.prevent_default();
            submit();
        } else if primary && plain && util::shortcut_key(&event) == "z" && dictation.take_back() {
            event.prevent_default();
        }
    };
    let toggle = move |_| {
        dictation.toggle(selection(area));
    };
    let nothing_to_send = move || {
        let said = dictating() && !dictation.said.with(|said| said.is_empty());
        text.with(|text| text.trim().is_empty()) && files.with(Vec::is_empty) && !said
    };
    let mic_label = move || {
        if dictating() {
            t!("Arrêter la dictée", "Stop dictating").to_string()
        } else {
            t!("Dicter", "Dictate").to_string()
        }
    };
    let mic_title = move || {
        if dictating() {
            tf!("{label} (Échap)", "{label} (Esc)", label = mic_label())
        } else {
            let keys = if util::is_mac() {
                "⌘⇧M"
            } else {
                "Ctrl+Shift+M"
            };
            format!("{} ({keys})", mic_label())
        }
    };

    view! {
        <div class="ai-composer">
            {move || files_error.get().map(|message| view! { <p class="ai-files-error" role="alert">{message}</p> })}
            {move || dictation.notice.get().map(|notice| view! {
                <p class="ai-voice-notice" class:serious=notice.serious role="alert">
                    <span>{notice.text}</span>
                    {notice.action.map(|action| view! {
                        <button type="button" class="button small" on:click=move |_| dictation.act(action)>
                            {action.label()}
                        </button>
                    })}
                </p>
            })}
            {move || {
                let pending = files.get();
                (!pending.is_empty()).then(|| view! {
                    <ul class="ai-files" aria-label=t!(
                        "Fichiers joints au prochain message",
                        "Files attached to the next message"
                    )>
                        {pending
                            .into_iter()
                            .enumerate()
                            .map(|(index, file)| attachments::chip(file, Some(index), remove_file))
                            .collect_view()}
                    </ul>
                })
            }}
            <div
                class="ai-composer-row"
                class:tall=tall
                class:with-mic=move || dictation.available()
                class:dictating=dictating
                class:finishing=move || dictation.phase.get() == Phase::Finishing
                class:slow=move || dictation.slow.get()
                node_ref=row
                on:transitionend=move |event: ev::TransitionEvent| {
                    // Celles des boutons passent aussi par ici.
                    if event.property_name() == "height" {
                        if let Some(row) = row.get_untracked() {
                            let _ = HtmlElement::style(&row).remove_property("height");
                        }
                    }
                }
            >
                <button
                    type="button"
                    class="ai-round ai-attach"
                    aria-label=t!("Joindre des fichiers", "Attach files")
                    title=t!(
                        "Joindre une image, un PDF ou un fichier texte (ou glisse-les sur la fenêtre)",
                        "Attach an image, a PDF or a text file (or drag them onto the window)"
                    )
                    disabled=move || busy.get()
                    on:click=move |_| {
                        if let Some(input) = file_input.get_untracked() {
                            input.click();
                        }
                    }
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M12 5v14M5 12h14" />
                    </svg>
                </button>
                <input
                    type="file"
                    class="sr-only"
                    multiple
                    accept=attachments::ACCEPT
                    tabindex="-1"
                    aria-hidden="true"
                    node_ref=file_input
                    on:change=move |event| attach(attachments::take_input_files(&event))
                />
                <label for="ai-prompt" class="sr-only">{t!("Message pour l'IA", "Message to the AI")}</label>
                // Pendant une dictée, il garde le clavier, mais c'est le texte en direct qu'on voit.
                <textarea
                    id="ai-prompt"
                    node_ref=area
                    class="ai-prompt"
                    rows="1"
                    spellcheck="false"
                    placeholder=placeholder
                    readonly=dictating
                    prop:value=move || text.get()
                    on:input=move |event| text.set(event_target_value(&event))
                    on:keydown=on_key_down
                    on:paste=on_paste
                ></textarea>
                <Show when=dictating>
                    {live_text(dictation)}
                    {wave(Signal::derive(dictating), dictation.levels)}
                </Show>
                <Show when=move || dictation.available() || dictating()>
                    <button
                        type="button"
                        class="ai-round ai-mic"
                        aria-label=mic_label
                        title=mic_title
                        disabled=move || dictation.phase.get() == Phase::Finishing
                        // Le message garde le curseur : la dictée ira là où il est.
                        on:mousedown=|event: ev::MouseEvent| event.prevent_default()
                        on:click=toggle
                    >
                        <svg class="ai-mic-start" viewBox="0 0 24 24" aria-hidden="true">
                            <rect x="9" y="3" width="6" height="11" rx="3" />
                            <path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3" />
                        </svg>
                        <svg class="ai-mic-stop" viewBox="0 0 24 24" aria-hidden="true">
                            <rect x="6.5" y="6.5" width="11" height="11" rx="2.5" />
                        </svg>
                    </button>
                </Show>
                <button
                    type="button"
                    class="ai-round ai-send"
                    class:stop=move || busy.get()
                    aria-label=move || if busy.get() {
                        t!("Arrêter l'IA", "Stop the AI")
                    } else {
                        t!("Envoyer", "Send")
                    }
                    title=move || if busy.get() {
                        t!("Arrêter l'IA (Échap)", "Stop the AI (Esc)")
                    } else {
                        t!("Envoyer", "Send")
                    }
                    disabled=move || !busy.get() && nothing_to_send()
                    on:click=move |_| if busy.get_untracked() { stop() } else { submit() }
                >
                    <svg class="ai-send-arrow" viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M12 19V5" />
                        <path d="M6 11l6-6 6 6" />
                    </svg>
                    <svg class="ai-send-stop" viewBox="0 0 24 24" aria-hidden="true">
                        <rect x="7" y="7" width="10" height="10" rx="2" />
                    </svg>
                </button>
            </div>
            <p class="sr-only" role="status">
                {move || (dictation.phase.get() == Phase::Listening).then(|| t!(
                    "Le micro écoute.",
                    "The microphone is listening."
                ))}
            </p>
        </div>
    }
}

/// Le message pendant une dictée : le texte autour, et ce qui est dit, qui s'écrit au milieu.
fn live_text(dictation: Dictation) -> impl IntoView {
    let live = NodeRef::<html::Div>::new();
    let said = dictation.said;
    let empty = move || said.with(|said| said.is_empty());
    // Les derniers mots restent visibles.
    Effect::new(move |_| {
        said.track();
        request_animation_frame(move || {
            // La dictée a pu finir entre-temps, et cette zone avec elle.
            if let Some(live) = live.try_get_untracked().flatten() {
                live.set_scroll_top(live.scroll_height());
            }
        });
    });
    let waiting = move || match dictation.phase.get() {
        Phase::Listening => t!("Je t'écoute…", "Listening…"),
        Phase::Opening if dictation.slow.get() => {
            t!("Ouverture du micro…", "Opening the microphone…")
        }
        Phase::Finishing if dictation.slow.get() => t!("Écriture…", "Writing…"),
        _ => "\u{200b}",
    };
    // Le texte autour, écarté de ce qui est montré au milieu.
    let around = move |side: fn(&Place, &str) -> String| {
        let shown = if empty() {
            waiting().to_string()
        } else {
            said.with(|said| said.text())
        };
        dictation.place.with(|place| side(place, &shown))
    };

    view! {
        <div
            class="ai-live"
            node_ref=live
            aria-hidden="true"
            // Toucher le texte, c'est vouloir le corriger : le micro laisse la place.
            on:pointerdown=move |event| {
                event.prevent_default();
                dictation.stop();
            }
        >
            {move || around(|place, said| format!("{}{}", place.before, place.space_before(said)))}
            <span class="ai-said" class:paused=move || dictation.paused.get()>
                {move || empty().then(waiting)}
                <For
                    each=move || said.get().all()
                    key=|piece| piece.clone()
                    children=move |piece| {
                        let text = piece.text.clone();
                        view! {
                            <span class:fresh=move || said.with(|said| said.is_last(&piece))>{text}</span>
                        }
                    }
                />
            </span>
            {move || around(|place, said| format!("{}{}", place.space_after(said), place.after))}
        </div>
    }
}

/// Le champ grandit avec le texte, jusqu'à une hauteur maximale fixée en CSS.
pub fn fit_height(area: &HtmlTextAreaElement) {
    // `style` désigne aussi une méthode de Leptos : on appelle celle du DOM.
    let style = HtmlElement::style(area);
    let _ = style.set_property("height", "auto");
    let _ = style.set_property("height", &format!("{}px", area.scroll_height()));
}

/// Passe doucement de la hauteur affichée à celle que demande le contenu. La feuille de style
/// anime `height`, qu'on retire à l'arrivée.
fn glide(row: &HtmlElement) {
    if util::reduced_motion() {
        return;
    }
    let style = HtmlElement::style(row);
    let from = row.offset_height();
    let _ = style.set_property("transition", "none");
    let _ = style.remove_property("height");
    let to = row.offset_height();
    if from != to {
        let _ = style.set_property("height", &format!("{from}px"));
        // Lire la hauteur fait prendre en compte ce point de départ.
        row.offset_height();
    }
    let _ = style.remove_property("transition");
    if from != to {
        let _ = style.set_property("height", &format!("{to}px"));
    }
}

/// Le texte tient-il sur une ligne, entre les trois boutons ?
fn fits_between_buttons(row: &HtmlElement, area: &HtmlTextAreaElement, text: &str) -> bool {
    let room = f64::from(row.client_width()) - 3.0 * (BUTTON + GAP);
    !text.contains('\n') && width_of(area, text).is_none_or(|width| width <= room)
}

/// La largeur de ce texte sur une seule ligne, dans la police du champ.
fn width_of(area: &HtmlTextAreaElement, text: &str) -> Option<f64> {
    let style = util::window().get_computed_style(area).ok()??;
    let of = |name| style.get_property_value(name).unwrap_or_default();
    let ink = util::document()
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    ink.set_font(&format!("{} {}", of("font-size"), of("font-family")));
    Some(ink.measure_text(text).ok()?.width())
}

/// Ce qui est sélectionné dans le champ, ou le curseur.
pub fn selection(area: NodeRef<html::Textarea>) -> (u32, u32) {
    let Some(area) = area.get_untracked() else {
        return (0, 0);
    };
    let end = area.value().encode_utf16().count() as u32;
    let at = |position: Result<Option<u32>, _>| position.ok().flatten().unwrap_or(end);
    (at(area.selection_start()), at(area.selection_end()))
}

/// Rend le clavier au champ, avec le curseur à cet endroit.
pub fn select(area: NodeRef<html::Textarea>, (from, to): (u32, u32)) {
    request_animation_frame(move || {
        if let Some(area) = area.get_untracked() {
            let _ = area.focus();
            let _ = area.set_selection_range(from, to);
        }
    });
}
