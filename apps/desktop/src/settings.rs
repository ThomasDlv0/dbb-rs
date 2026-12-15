//! La fenêtre Réglages : raccourci clavier, lancement au démarrage, infos.

use dbb_types::Settings;
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::{api, util};

#[component]
pub fn SettingsPage() -> impl IntoView {
    let settings = RwSignal::new(None::<Settings>);
    let draft = RwSignal::new(String::new());
    let status = RwSignal::new(None::<(bool, String)>);

    spawn_local(async move {
        match api::get_settings().await {
            Ok(loaded) => {
                draft.set(loaded.shortcut.clone());
                settings.set(Some(loaded));
            }
            Err(err) => status.set(Some((true, err))),
        }
    });

    let capture = move |event: ev::KeyboardEvent| {
        // Tab reste libre pour naviguer au clavier, Échap pour fermer.
        if matches!(event.key().as_str(), "Tab" | "Escape") {
            return;
        }
        event.prevent_default();
        if let Some(accelerator) = accelerator_from_event(&event) {
            draft.set(accelerator);
        }
    };

    let changed = move || settings.with(|s| s.as_ref().is_some_and(|s| s.shortcut != draft.get()));

    let save_shortcut = move |_| {
        let accelerator = draft.get_untracked();
        spawn_local(async move {
            match api::set_shortcut(&accelerator).await {
                Ok(saved) => {
                    settings.set(Some(saved));
                    status.set(Some((false, "Raccourci enregistré.".into())));
                }
                Err(err) => status.set(Some((true, err))),
            }
        });
    };

    let toggle_autostart = move |event: ev::Event| {
        let enabled = event_target_checked(&event);
        spawn_local(async move {
            match api::set_autostart(enabled).await {
                Ok(saved) => {
                    settings.set(Some(saved));
                    let message = if enabled {
                        "DBB se lancera à l'ouverture de session."
                    } else {
                        "Lancement automatique désactivé."
                    };
                    status.set(Some((false, message.into())));
                }
                Err(err) => status.set(Some((true, err))),
            }
        });
    };

    let _ = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" {
            spawn_local(async {
                let _ = api::close_window().await;
            });
        }
    });

    view! {
        <main class="settings">
            {(!api::in_app()).then(|| view! { <p class="demo-banner">"Mode démo : rien n'est enregistré."</p> })}
            <h1>"Réglages"</h1>

            <section class="card" aria-labelledby="shortcut-title">
                <h2 id="shortcut-title">"Raccourci clavier"</h2>
                <p class="help" id="shortcut-help">
                    "Il ouvre la barre de recherche depuis n'importe quelle app. Clique dans le champ, puis appuie sur la combinaison voulue."
                </p>
                <div class="row">
                    <label for="shortcut" class="sr-only">"Raccourci"</label>
                    <input
                        id="shortcut"
                        class="shortcut-input"
                        type="text"
                        readonly=true
                        aria-describedby="shortcut-help"
                        prop:value=move || util::pretty_shortcut(&draft.get())
                        on:keydown=capture
                    />
                    <button type="button" class="button primary" disabled=move || !changed() on:click=save_shortcut>
                        "Enregistrer"
                    </button>
                </div>
            </section>

            <section class="card" aria-labelledby="startup-title">
                <h2 id="startup-title">"Démarrage"</h2>
                <label class="checkbox">
                    <input
                        type="checkbox"
                        prop:checked=move || settings.with(|s| s.as_ref().is_some_and(|s| s.autostart))
                        on:change=toggle_autostart
                    />
                    "Lancer DBB à l'ouverture de session"
                </label>
            </section>

            <section class="card" aria-labelledby="sync-title">
                <h2 id="sync-title">"Synchronisation"</h2>
                <p class="help">
                    "Bientôt : connecte DBB à ton serveur pour retrouver tes fiches sur tous tes ordinateurs, et laisse Claude les enrichir."
                </p>
            </section>

            <p class="status" class:error=move || status.with(|s| s.as_ref().is_some_and(|s| s.0)) role="status" aria-live="polite">
                {move || status.get().map(|(_, message)| message)}
            </p>

            <footer class="about">
                {move || settings.get().map(|s| view! {
                    <p>"Fiches enregistrées dans " <code>{s.data_dir}</code></p>
                    <p>"DBB version " {s.version}</p>
                })}
            </footer>
        </main>
    }
}

/// Transforme une combinaison de touches en raccourci compris par l'app
/// (`Alt+Space`, `Control+Shift+K`…). Renvoie `None` tant que la combinaison est incomplète.
fn accelerator_from_event(event: &web_sys::KeyboardEvent) -> Option<String> {
    let code = event.code();
    let key = match code.as_str() {
        "ShiftLeft" | "ShiftRight" | "ControlLeft" | "ControlRight" | "AltLeft" | "AltRight"
        | "MetaLeft" | "MetaRight" | "" => return None,
        letter if letter.starts_with("Key") => letter[3..].to_string(),
        digit if digit.starts_with("Digit") => digit[5..].to_string(),
        function if function.starts_with('F') && function[1..].parse::<u8>().is_ok() => {
            function.to_string()
        }
        "Space" | "Enter" | "Backquote" | "Minus" | "Equal" | "BracketLeft" | "BracketRight"
        | "Backslash" | "Semicolon" | "Quote" | "Comma" | "Period" | "Slash" => code.clone(),
        _ => return None,
    };
    let mut parts: Vec<&str> = Vec::new();
    if event.ctrl_key() {
        parts.push("Control");
    }
    if event.alt_key() {
        parts.push("Alt");
    }
    if event.shift_key() {
        parts.push("Shift");
    }
    if event.meta_key() {
        parts.push(if util::is_mac() { "Command" } else { "Super" });
    }
    // Une touche seule n'est acceptée que pour F1…F24.
    if parts.is_empty() && !key.starts_with('F') {
        return None;
    }
    parts.push(&key);
    Some(parts.join("+"))
}
