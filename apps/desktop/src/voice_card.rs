//! La carte « Dictée » des Réglages. L'activer télécharge un modèle, une seule fois ; la carte
//! montre où il en est, puis laisse choisir la langue parlée.

use dbb_types::{lang, t, tf, Lang, VoiceModel, VoiceStatus, VOICE_MODEL_SIZE as MODEL_SIZE};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::flags::flag;
use crate::language_picker::language_picker;

/// Assez de temps pour que la vitesse mesurée ait un sens.
const MEASURED_AFTER_MS: f64 = 3000.0;

/// Ce que la carte montre du modèle. L'avancement change quatre fois par seconde : il ne doit pas
/// refaire la page, ou un clic sur « Annuler » pourrait se perdre.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// Rien n'est encore téléchargé.
    Missing,
    /// Le téléchargement n'a pas abouti : l'erreur dit tout.
    Stopped,
    Downloading,
    Checking,
    InUse,
    /// La dictée est coupée, mais le modèle est toujours là.
    Kept,
}

/// `status` appartient à la page : il continue de suivre le téléchargement quand on change
/// d'onglet.
pub fn voice_card(status: RwSignal<Option<VoiceStatus>>) -> impl IntoView {
    // Ce que l'app n'a pas pu faire, quand ça ne vient pas du téléchargement.
    let refused = RwSignal::new(None::<String>);
    let choosing_language = RwSignal::new(false);
    let change_language = NodeRef::<leptos::html::Button>::new();

    let apply = move |result: Result<VoiceStatus, String>| match result {
        Ok(next) => {
            refused.set(None);
            status.set(Some(next));
        }
        Err(err) => {
            refused.set(Some(err));
            // L'interrupteur revient à sa place.
            status.update(|_| {});
        }
    };
    let set_on = move |on: bool| spawn_local(async move { apply(api::voice_set_on(on).await) });
    let delete = move |_| spawn_local(async move { apply(api::voice_delete_model().await) });
    let choose_language = move |language: Option<Lang>, _by_keyboard: bool| {
        // Les cases se referment, et le clavier revient au bouton qui les avait ouvertes.
        choosing_language.set(false);
        if let Some(button) = change_language.get_untracked() {
            let _ = button.focus();
        }
        spawn_local(async move { apply(api::voice_set_language(language).await) });
    };

    let read = move |what: fn(&VoiceStatus) -> bool| status.with(|s| s.as_ref().is_some_and(what));
    let on = move || read(|s| s.on);
    let supported = Memo::new(move |_| status.with(|s| s.as_ref().is_none_or(|s| s.supported)));
    let ready = Memo::new(move |_| read(VoiceStatus::ready));
    let shown = Memo::new(move |_| {
        status.with(|s| match s.as_ref().map(|s| (s.model, s.on)) {
            Some((VoiceModel::Downloading(_), _)) => Shown::Downloading,
            Some((VoiceModel::Checking, _)) => Shown::Checking,
            Some((VoiceModel::Ready, true)) => Shown::InUse,
            Some((VoiceModel::Ready, false)) => Shown::Kept,
            Some((VoiceModel::Missing, true)) => Shown::Stopped,
            _ => Shown::Missing,
        })
    });
    let done = move || {
        status.with(|s| match s.as_ref().map(|s| s.model) {
            Some(VoiceModel::Downloading(done)) => done,
            _ => 0,
        })
    };
    // Seul un téléchargement se reprend d'un clic.
    let error = move || {
        let stopped = || status.with(|s| s.as_ref().and_then(|s| s.error.clone()));
        refused
            .get()
            .map(|why| (why, false))
            .or_else(|| stopped().map(|why| (why, true)))
    };
    let spoken = move || status.with(|s| s.as_ref().and_then(|s| s.language));

    let progress = move || match shown.get() {
        Shown::Downloading => downloading(done, move || set_on(false)).into_any(),
        Shown::Checking => view! {
            <div class="sub-options">
                {progress_bar(|| 100, true)}
                <p class="help small">{t!("Vérification du modèle…", "Checking the model…")}</p>
            </div>
        }
        .into_any(),
        Shown::Stopped => ().into_any(),
        Shown::Missing => view! {
            <p class="help small" id="voice-help">{tf!(
                "L'activer télécharge un modèle de {size} Mo, une seule fois.",
                "Turning it on downloads a {size} MB model, only once.",
                size = megabytes(MODEL_SIZE)
            )}</p>
        }
        .into_any(),
        Shown::InUse => view! {
            <p class="help small" id="voice-help">{tf!(
                "Prête. Le modèle occupe {size} Mo sur ton ordinateur.",
                "Ready. The model takes up {size} MB on your computer.",
                size = megabytes(MODEL_SIZE)
            )}</p>
        }
        .into_any(),
        Shown::Kept => view! {
            <div class="option-row">
                <p class="help small" id="voice-help">{tf!(
                    "Le modèle reste sur ton ordinateur ({size} Mo), prêt à resservir.",
                    "The model stays on your computer ({size} MB), ready to be used again.",
                    size = megabytes(MODEL_SIZE)
                )}</p>
                <button type="button" class="button small" on:click=delete>{t!(
                    "Supprimer",
                    "Remove"
                )}</button>
            </div>
        }
        .into_any(),
    };

    let language = move || {
        let chosen = spoken();
        let name = chosen.unwrap_or_else(lang).name();
        view! {
            <div class="sub-options">
                <div class="option-row">
                    <span class="option-label" id="voice-language-title">{t!(
                        "Langue parlée",
                        "Spoken language"
                    )}</span>
                    <span class="voice-language" id="voice-language-help">
                        {flag(Some(chosen.unwrap_or_else(lang)))}
                        {name}
                        " "
                        {chosen.is_none().then(|| view! {
                            <span class="language-detail">{t!("celle de DBB", "same as DBB")}</span>
                        })}
                    </span>
                    <button
                        node_ref=change_language
                        type="button"
                        class="button small"
                        aria-expanded=move || choosing_language.get().to_string()
                        aria-controls="voice-language"
                        on:click=move |_| choosing_language.update(|open| *open = !*open)
                    >
                        {move || if choosing_language.get() { t!("Fermer", "Close") } else { t!("Changer", "Change") }}
                    </button>
                </div>
                <Show when=move || choosing_language.get()>
                    {language_picker(
                        "voice-language",
                        Signal::derive(move || Some(spoken())),
                        Signal::derive(|| Some(lang())),
                        choose_language,
                    )}
                </Show>
            </div>
        }
    };

    view! {
        <section class="card" aria-labelledby="voice-title">
            <h2 id="voice-title">{t!("Dictée", "Dictation")}</h2>
            <p class="help">
                {t!(
                    "Un micro apparaît dans la zone de message de l'IA : appuie dessus et parle, le texte s'écrit tout seul. Ta voix ne quitte pas ton ordinateur, et c'est gratuit.",
                    "A microphone appears in the AI message box: press it and speak, and the text writes itself. Your voice never leaves your computer, and it's free."
                )}
            </p>
            <label class="switch-row">
                <span>{t!("Dicter au micro", "Dictate with the microphone")}</span>
                <input
                    type="checkbox"
                    role="switch"
                    class="switch"
                    aria-describedby="voice-help"
                    disabled=move || !supported.get()
                    prop:checked=on
                    on:change=move |event: ev::Event| set_on(event_target_checked(&event))
                />
            </label>
            {move || error().map(|(message, download)| view! {
                <div class="option-row">
                    <p class="status error" role="alert">{message}</p>
                    {download.then(|| view! {
                        <button type="button" class="button small" on:click=move |_| set_on(true)>{t!(
                            "Réessayer",
                            "Try again"
                        )}</button>
                    })}
                </div>
            })}
            {move || if supported.get() {
                progress()
            } else {
                view! {
                    <p class="help small" id="voice-help">{t!(
                        "La dictée demande un processeur plus récent ou plus puissant que celui de cet ordinateur.",
                        "Dictation needs a newer or more powerful processor than the one in this computer."
                    )}</p>
                }
                .into_any()
            }}
            {move || ready.get().then(language)}
        </section>
    }
}

/// Le téléchargement en cours. La vitesse se mesure depuis que cette partie s'affiche.
fn downloading(
    done: impl Fn() -> u64 + Copy + Send + Sync + 'static,
    cancel: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let (began, before) = (js_sys::Date::now(), untrack(done));
    let advance = move || {
        let done = done();
        let so_far = tf!(
            "{done} Mo sur {size}",
            "{done} of {size} MB",
            done = megabytes(done),
            size = megabytes(MODEL_SIZE)
        );
        let elapsed = js_sys::Date::now() - began;
        let left = (elapsed >= MEASURED_AFTER_MS)
            .then(|| time_left(done, before, elapsed / 1000.0))
            .flatten();
        match left {
            Some(left) => format!("{so_far} · {left}"),
            None => so_far,
        }
    };
    view! {
        <div class="sub-options">
            {progress_bar(move || (done() * 100 / MODEL_SIZE).min(100), false)}
            <div class="option-row">
                <p class="help small">{advance}</p>
                <button type="button" class="button small" on:click=move |_| cancel()>{t!(
                    "Annuler",
                    "Cancel"
                )}</button>
            </div>
            <p class="help small option-help">{t!(
                "Tu peux fermer cette fenêtre, le téléchargement continue.",
                "You can close this window, the download will go on."
            )}</p>
        </div>
    }
}

fn progress_bar(
    percent: impl Fn() -> u64 + Copy + Send + Sync + 'static,
    waiting: bool,
) -> impl IntoView {
    view! {
        <div
            class="progress"
            class:waiting=waiting
            role="progressbar"
            aria-label=t!("Téléchargement du modèle", "Downloading the model")
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow=move || percent().to_string()
        >
            <span style=move || format!("width: {}%", percent())></span>
        </div>
    }
}

fn megabytes(bytes: u64) -> u64 {
    bytes / 1_000_000
}

/// Le temps qu'il reste, d'après la vitesse depuis le début. `None` si rien n'avance.
fn time_left(done: u64, before: u64, elapsed: f64) -> Option<String> {
    let speed = done.saturating_sub(before) as f64 / elapsed;
    if speed < 1.0 {
        return None;
    }
    let seconds = MODEL_SIZE.saturating_sub(done) as f64 / speed;
    Some(if seconds < 60.0 {
        t!("moins d'une minute", "less than a minute").to_string()
    } else {
        tf!(
            "encore {count} min",
            "{count} min left",
            count = (seconds / 60.0).ceil() as u64
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_follows_the_speed() {
        let mb = 1_000_000;
        // 100 Mo en dix secondes : il en reste 385, donc un peu moins de quarante secondes.
        assert_eq!(
            time_left(100 * mb, 0, 10.0).as_deref(),
            Some("moins d'une minute")
        );
        // Repris à 300 Mo : seuls les 10 derniers comptent dans la vitesse.
        assert_eq!(
            time_left(310 * mb, 300 * mb, 10.0).as_deref(),
            Some("encore 3 min")
        );
        assert_eq!(time_left(300 * mb, 300 * mb, 10.0), None);
    }
}
