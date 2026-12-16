//! La fenêtre Réglages, en onglets : Général (raccourci clavier, démarrage), Assistant IA,
//! Fiches et Mises à jour.

use dbb_types::{
    AiModel, AiProvider, GlassStyle, Settings, SyncStatus, UpdateStatus, DEFAULT_GLASS_TINT,
    SHORTCUT_PRESETS,
};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use crate::{api, util};

/// Les onglets de la fenêtre.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    General,
    Ai,
    Entries,
    Updates,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::General, Tab::Ai, Tab::Entries, Tab::Updates];

    /// Nom utilisé dans l'adresse de la fenêtre (`#/settings?tab=ai`).
    fn id(self) -> &'static str {
        match self {
            Tab::General => "general",
            Tab::Ai => "ai",
            Tab::Entries => "entries",
            Tab::Updates => "updates",
        }
    }

    fn parse(name: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|tab| tab.id() == name)
    }

    fn label(self) -> &'static str {
        match self {
            Tab::General => "Général",
            Tab::Ai => "Assistant IA",
            Tab::Entries => "Fiches",
            Tab::Updates => "Mises à jour",
        }
    }

    fn icon(self) -> impl IntoView {
        match self {
            Tab::General => view! {
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
                    <circle cx="15" cy="7" r="2" />
                    <circle cx="9" cy="17" r="2" />
                </svg>
            }
            .into_any(),
            Tab::Ai => view! {
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" />
                    <path d="M18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z" />
                </svg>
            }
            .into_any(),
            Tab::Entries => view! {
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M7 3h7l4 4v14H7z" />
                    <path d="M14 3v4h4M10 12h5M10 16h5" />
                </svg>
            }
            .into_any(),
            Tab::Updates => view! {
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="12" cy="12" r="9" />
                    <path d="M12 7.5v8M8.5 12.5 12 16l3.5-3.5" />
                </svg>
            }
            .into_any(),
        }
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let settings = RwSignal::new(None::<Settings>);
    // Sur macOS 26 et plus, la fenêtre est posée sur le vrai verre.
    crate::glass::watch();
    // Dernier message affiché : (erreur ?, texte).
    let status = RwSignal::new(None::<(bool, String)>);
    // Enregistrement d'un raccourci personnalisé : en cours ?, combinaison captée,
    // touches de modification tenues en ce moment, conseil affiché sous le champ.
    let recording = RwSignal::new(false);
    // (raccourci, nom de la touche tel qu'écrit sur le clavier de l'utilisateur)
    let captured = RwSignal::new(None::<(String, Option<String>)>);
    let held = RwSignal::new(None::<String>);
    let hint = RwSignal::new(None::<String>);
    let capture_ref = NodeRef::<leptos::html::Input>::new();
    let mac = util::is_mac();

    spawn_local(async move {
        match api::get_settings().await {
            Ok(loaded) => settings.set(Some(loaded)),
            Err(err) => status.set(Some((true, err))),
        }
    });

    let current_shortcut = move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.shortcut.clone())
                .unwrap_or_default()
        })
    };
    let is_current = move |accelerator: &str| {
        dbb_types::same_shortcut(accelerator, &current_shortcut(), util::is_mac())
    };
    let is_preset = move || SHORTCUT_PRESETS.iter().any(|preset| is_current(preset));

    let reset_recorder = move || {
        captured.set(None);
        held.set(None);
        hint.set(None);
    };

    let apply_shortcut = move |accelerator: String, label: Option<String>| {
        spawn_local(async move {
            match api::set_shortcut(&accelerator, label.as_deref()).await {
                Ok(saved) => {
                    let message = format!(
                        "Raccourci enregistré : {}",
                        util::pretty_shortcut_labeled(
                            &saved.shortcut,
                            saved.shortcut_label.as_deref()
                        )
                    );
                    settings.set(Some(saved));
                    recording.set(false);
                    reset_recorder();
                    status.set(Some((false, message)));
                }
                Err(err) => {
                    // Les boutons radio reviennent sur le raccourci réellement actif.
                    settings.update(|_| {});
                    status.set(Some((true, err)));
                }
            }
        });
    };

    let start_recording = move || {
        reset_recorder();
        status.set(None);
        recording.set(true);
        request_animation_frame(move || {
            if let Some(input) = capture_ref.get_untracked() {
                let _ = input.focus();
            }
        });
    };

    let cancel_recording = move || {
        recording.set(false);
        reset_recorder();
        // Les boutons radio reviennent sur le raccourci actif, qui est réactivé.
        settings.update(|_| {});
        spawn_local(api::resume_shortcut());
    };

    let on_key_down = move |event: ev::KeyboardEvent| {
        match event.key().as_str() {
            // Tab reste libre pour naviguer au clavier.
            "Tab" => return,
            "Escape" => {
                event.prevent_default();
                event.stop_propagation();
                cancel_recording();
                return;
            }
            _ => event.prevent_default(),
        }
        match read_combination(&event) {
            Combination::Complete { accelerator, label } => {
                captured.set(Some((accelerator, label)));
                held.set(None);
                hint.set(None);
            }
            Combination::TooCommon { combo, suggestion } => {
                hint.set(Some(format!(
                    "{combo} est déjà utilisé par beaucoup d'apps (ou sert à taper des caractères). Ajoute une deuxième touche, par exemple {suggestion}."
                )));
            }
            Combination::Modifiers(modifiers) => {
                held.set((!modifiers.is_empty()).then_some(modifiers));
                hint.set(None);
            }
            Combination::NeedsModifier(key) => {
                let modifiers = if mac {
                    "⌘, ⌃ ou ⌥"
                } else {
                    "Ctrl, Alt ou Win"
                };
                hint.set(Some(format!("Ajoute {modifiers} à « {key} » : une touche seule bloquerait la frappe normale.")));
            }
            Combination::Unsupported(key) => {
                hint.set(Some(format!(
                    "« {key} » ne peut pas servir de raccourci : choisis une lettre, un chiffre, Espace, une flèche ou une touche F."
                )));
            }
        }
    };

    // Quand on relâche les touches de modification sans finir la combinaison.
    let on_key_up = move |event: ev::KeyboardEvent| {
        if !(event.ctrl_key() || event.alt_key() || event.shift_key() || event.meta_key()) {
            held.set(None);
        }
    };

    let toggle_glass = move |event: ev::Event| {
        let enabled = event_target_checked(&event);
        spawn_local(async move {
            match api::set_glass(enabled).await {
                Ok(saved) => settings.set(Some(saved)),
                Err(err) => status.set(Some((true, err))),
            }
        });
    };

    // Verre de la barre de recherche. Les valeurs vivent ici pendant qu'on règle : le
    // curseur ne saute pas si une réponse arrive en retard.
    let glass_style = RwSignal::new(GlassStyle::default());
    let glass_tint = RwSignal::new(DEFAULT_GLASS_TINT);
    Effect::new(move |loaded: Option<bool>| {
        if loaded == Some(true) {
            return true;
        }
        settings.with(|settings| {
            settings.as_ref().is_some_and(|settings| {
                glass_style.set(settings.glass_style);
                glass_tint.set(settings.glass_tint);
                true
            })
        })
    });
    let save_glass_look = move || {
        let (style, tint) = (glass_style.get_untracked(), glass_tint.get_untracked());
        spawn_local(async move {
            if let Err(err) = api::set_glass_look(style, tint).await {
                status.set(Some((true, err)));
            }
        });
    };
    let choose_glass_style = move |style: GlassStyle| {
        glass_style.set(style);
        save_glass_look();
    };
    // Appliqué tout de suite pendant qu'on fait glisser, puis une dernière fois au lâcher.
    let on_glass_tint = move |event: ev::Event| {
        let tint = event_target_value(&event)
            .parse::<u8>()
            .map_or(DEFAULT_GLASS_TINT, |tint| tint.min(100));
        glass_tint.set(tint);
        save_glass_look();
    };
    let preview_palette = move |_| {
        spawn_local(async {
            let _ = api::show_palette().await;
        });
    };
    let glass_options = move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .is_some_and(|settings| settings.glass && settings.glass_native)
        })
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

    let open_folder = move |_| {
        spawn_local(async move {
            if let Err(err) = api::open_data_folder().await {
                status.set(Some((true, err)));
            }
        });
    };

    // Échap annule l'enregistrement en cours, sinon ferme la fenêtre.
    let _ = window_event_listener(ev::keydown, move |event| {
        if event.key() != "Escape" {
            return;
        }
        if recording.get_untracked() {
            cancel_recording();
        } else {
            spawn_local(async {
                let _ = api::close_window().await;
            });
        }
    });

    let file_manager = if mac {
        "Afficher dans le Finder"
    } else {
        "Afficher dans l'explorateur de fichiers"
    };
    let recorder_help = if mac {
        "Appuie sur la combinaison voulue, par exemple ⌃ ⌥ K : une ou plusieurs touches ⌘, ⌃, ⌥ et ⇧ avec une lettre, un chiffre, Espace, une flèche ou une touche F. Ton raccourci actuel est en pause pendant ce temps. Échap pour annuler."
    } else {
        "Appuie sur la combinaison voulue, par exemple Ctrl+Alt+K : une ou plusieurs touches Ctrl, Alt, Maj et Win avec une lettre, un chiffre, Espace, une flèche ou une touche F. Ton raccourci actuel est en pause pendant ce temps. Échap pour annuler."
    };
    let reserved_note = if mac {
        "Certaines combinaisons sont réservées par macOS, comme ⌘ Espace (Spotlight) ou ⌃ Espace (langue du clavier) : si rien ne s'affiche quand tu appuies, c'est que le système la garde pour lui."
    } else {
        "Certaines combinaisons sont réservées par le système, comme Win+L ou Ctrl+Alt+Suppr : si rien ne s'affiche quand tu appuies, c'est que le système la garde pour lui."
    };

    let recorder_value = move || {
        captured
            .get()
            .map(|(accelerator, label)| {
                util::pretty_shortcut_labeled(&accelerator, label.as_deref())
            })
            .or_else(|| {
                held.get()
                    .map(|modifiers| format!("{} …", util::pretty_shortcut(&modifiers)))
            })
            .unwrap_or_default()
    };

    // Onglet affiché : celui demandé dans l'adresse (`?tab=ai`), sinon Général.
    let tab = RwSignal::new(
        util::window()
            .location()
            .hash()
            .ok()
            .and_then(|hash| {
                hash.split_once('?')
                    .and_then(|(_, query)| util::query_param(query, "tab"))
            })
            .and_then(|name| Tab::parse(&name))
            .unwrap_or(Tab::General),
    );
    let update = RwSignal::new(None::<UpdateStatus>);
    spawn_local(async move {
        if let Ok(loaded) = api::update_status().await {
            update.set(Some(loaded));
        }
    });
    // Synchronisation : l'état arrive au chargement, puis à chaque échange avec le serveur.
    let sync = RwSignal::new(None::<SyncStatus>);
    spawn_local(async move {
        if let Ok(loaded) = api::sync_status().await {
            sync.set(Some(loaded));
        }
    });
    api::on_sync_status(move |status| {
        sync.set(Some(status));
        // Le nombre de fiches a pu changer.
        spawn_local(async move {
            if let Ok(loaded) = api::get_settings().await {
                settings.set(Some(loaded));
            }
        });
    });

    let update_available = move || {
        update.with(|update| {
            update
                .as_ref()
                .is_some_and(|update| update.available.is_some())
        })
    };

    let show_tab = move |next: Tab| {
        if tab.get_untracked() == next {
            return;
        }
        if recording.get_untracked() {
            cancel_recording();
        }
        status.set(None);
        tab.set(next);
        // Le nouvel onglet s'affiche depuis son début, pas à la hauteur du précédent (la page
        // défile, ou seulement la rubrique quand elle est posée sur le vrai verre).
        util::window().scroll_to_with_x_and_y(0.0, 0.0);
        if let Some(panel) = util::document().get_element_by_id("tab-panel") {
            panel.set_scroll_top(0);
        }
    };
    // Réglages rouverts depuis l'éditeur ou le menu alors qu'ils l'étaient déjà.
    api::on_settings_tab(move |name| {
        if let Some(next) = Tab::parse(&name) {
            show_tab(next);
        }
    });
    // Flèches gauche et droite, Début et Fin : d'un onglet à l'autre au clavier.
    let on_tab_key = move |event: ev::KeyboardEvent| {
        let count = Tab::ALL.len();
        let index = Tab::ALL
            .iter()
            .position(|item| *item == tab.get_untracked())
            .unwrap_or(0);
        let next = match event.key().as_str() {
            "ArrowRight" => Tab::ALL[(index + 1) % count],
            "ArrowLeft" => Tab::ALL[(index + count - 1) % count],
            "Home" => Tab::ALL[0],
            "End" => Tab::ALL[count - 1],
            _ => return,
        };
        event.prevent_default();
        show_tab(next);
        if let Some(button) = util::document()
            .get_element_by_id(&format!("tab-{}", next.id()))
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = button.focus();
        }
    };

    let general_panel = move || {
        view! {
            <section class="card" aria-labelledby="shortcut-title">
                <h2 id="shortcut-title">"Raccourci clavier"</h2>
                <p class="help">"Il ouvre la barre de recherche depuis n'importe quelle app. Le choix s'applique tout de suite."</p>
                <fieldset class="choices">
                    <legend class="sr-only">"Choisir le raccourci"</legend>
                    {SHORTCUT_PRESETS
                        .into_iter()
                        .enumerate()
                        .map(|(index, preset)| {
                            let id = format!("shortcut-{index}");
                            view! {
                                <div class="choice">
                                    <input
                                        type="radio"
                                        id=id.clone()
                                        name="shortcut"
                                        prop:checked=move || !recording.get() && is_current(preset)
                                        on:change=move |_| apply_shortcut(preset.to_string(), None)
                                    />
                                    <label for=id>
                                        <kbd class="shortcut">{util::pretty_shortcut(preset)}</kbd>
                                        {(index == 0).then(|| view! { <span class="badge">"par défaut"</span> })}
                                    </label>
                                </div>
                            }
                        })
                        .collect_view()}
                    <div class="choice">
                        <input
                            type="radio"
                            id="shortcut-custom"
                            name="shortcut"
                            prop:checked=move || recording.get() || !is_preset()
                            on:change=move |_| start_recording()
                        />
                        <label for="shortcut-custom">
                            "Autre combinaison"
                            {move || {
                                (!recording.get() && !is_preset())
                                    .then(|| {
                                        let label = settings.with(|s| s.as_ref().and_then(|s| s.shortcut_label.clone()));
                                        view! { <kbd class="shortcut">{util::pretty_shortcut_labeled(&current_shortcut(), label.as_deref())}</kbd> }
                                    })
                            }}
                        </label>
                    </div>
                </fieldset>

                {move || {
                    recording.get().then(|| view! {
                        <div class="recorder">
                            <p class="help" id="recorder-help">{recorder_help}</p>
                            <div class="row">
                                <input
                                    node_ref=capture_ref
                                    class="shortcut-input listening"
                                    type="text"
                                    readonly=true
                                    aria-describedby="recorder-help"
                                    aria-label="Nouvelle combinaison"
                                    placeholder="Appuie sur ta combinaison…"
                                    prop:value=recorder_value
                                    on:keydown=on_key_down
                                    on:keyup=on_key_up
                                    on:focus=move |_| spawn_local(api::suspend_shortcut())
                                    on:blur=move |_| spawn_local(api::resume_shortcut())
                                />
                                <button
                                    type="button"
                                    class="button primary"
                                    disabled=move || captured.with(Option::is_none)
                                    on:click=move |_| {
                                        if let Some((accelerator, label)) = captured.get_untracked() {
                                            apply_shortcut(accelerator, label);
                                        }
                                    }
                                >
                                    "Utiliser"
                                </button>
                                <button type="button" class="button" on:click=move |_| cancel_recording()>"Annuler"</button>
                            </div>
                            <p class="recorder-hint" role="status" aria-live="polite">{move || hint.get()}</p>
                        </div>
                    })
                }}

                <p class="help small">{reserved_note}</p>
            </section>

            <section class="card" aria-labelledby="startup-title">
                <h2 id="startup-title">"Démarrage"</h2>
                <label class="switch-row">
                    <span>"Lancer DBB à l'ouverture de session"</span>
                    <input
                        type="checkbox"
                        role="switch"
                        class="switch"
                        prop:checked=move || settings.with(|s| s.as_ref().is_some_and(|s| s.autostart))
                        on:change=toggle_autostart
                    />
                </label>
            </section>

            {mac.then(|| view! {
                <section class="card" aria-labelledby="look-title">
                    <h2 id="look-title">"Apparence"</h2>
                    <label class="switch-row">
                        <span>"Effet Liquid Glass"</span>
                        <input
                            type="checkbox"
                            role="switch"
                            class="switch"
                            aria-describedby="look-help"
                            prop:checked=move || settings.with(|s| s.as_ref().is_some_and(|s| s.glass))
                            on:change=toggle_glass
                        />
                    </label>
                    <p class="help small" id="look-help">
                        "Fenêtres translucides, avec le verre de macOS. Coupe-le si tu trouves le texte moins lisible."
                    </p>
                    <Show when=glass_options>
                        <div class="glass-options">
                            <div class="option-row">
                                <span class="option-label" id="glass-style-label">"Verre des fenêtres"</span>
                                <div class="segmented small" role="group" aria-labelledby="glass-style-label">
                                    {GlassStyle::ALL
                                        .into_iter()
                                        .map(|option| {
                                            view! {
                                                <button
                                                    type="button"
                                                    class="segment"
                                                    class:active=move || glass_style.get() == option
                                                    aria-pressed=move || (glass_style.get() == option).to_string()
                                                    on:click=move |_| choose_glass_style(option)
                                                >
                                                    {option.label()}
                                                </button>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            </div>
                            <div class="option-row">
                                <label class="option-label" for="glass-tint">"Teinte"</label>
                                <input
                                    id="glass-tint"
                                    class="range"
                                    type="range"
                                    min="0"
                                    max="100"
                                    step="5"
                                    aria-describedby="glass-help"
                                    aria-valuetext=move || format!("{} %", glass_tint.get())
                                    prop:value=move || glass_tint.get().to_string()
                                    on:input=on_glass_tint
                                    on:change=move |_| save_glass_look()
                                />
                                <output class="range-value" for="glass-tint">{move || format!("{} %", glass_tint.get())}</output>
                            </div>
                            <p class="help small" id="glass-help">
                                "Le verre de la barre de recherche, de l'éditeur et des Réglages. Dépoli : le texte reste lisible sur n'importe quel fond. Transparent : on voit nettement le bureau. La teinte fonce le verre (l'éclaircit en thème clair) : monte-la si le texte se lit mal."
                            </p>
                            <button type="button" class="button small" on:click=preview_palette>
                                "Voir la barre de recherche"
                            </button>
                        </div>
                    </Show>
                </section>
            })}
        }
    };

    let entries_panel = move || {
        view! {
            <section class="card" aria-labelledby="data-title">
                <h2 id="data-title">"Tes fiches"</h2>
                <p class="help">
                    {move || settings.with(|s| s.as_ref().map(|s| entries_label(s.entry_count)).unwrap_or_default())}
                    " sur cet ordinateur, dans une base SQLite."
                </p>
                <button type="button" class="button" on:click=open_folder>{file_manager}</button>
                {move || settings.get().map(|s| view! {
                    <p class="help small data-path">"Emplacement : " <code>{s.data_dir}</code></p>
                })}
            </section>

            {sync_section(sync)}
        }
    };

    view! {
        <main class="settings">
            {(!api::in_app()).then(|| view! { <p class="demo-banner">"Mode démo : rien n'est enregistré."</p> })}
            <h1 class="sr-only">"Réglages"</h1>

            // Sur Mac, la bande des rubriques sert aussi de barre de titre. Sur le vrai verre,
            // c'est une capsule, avec un panneau dessous, comme la barre de recherche.
            <div class="tabs-band" data-glass="top-stretch" data-tauri-drag-region=mac.then_some("")>
            <nav
                class="tabs"
                role="tablist"
                aria-label="Rubriques des réglages"
                style=move || format!("--tab-index: {}", Tab::ALL.iter().position(|item| *item == tab.get()).unwrap_or(0))
                data-tauri-drag-region=mac.then_some("")
                on:keydown=on_tab_key
            >
                <span class="tab-indicator" aria-hidden="true"></span>
                {Tab::ALL
                    .into_iter()
                    .map(|item| {
                        view! {
                            <button
                                type="button"
                                role="tab"
                                id=format!("tab-{}", item.id())
                                class="tab"
                                class:active=move || tab.get() == item
                                aria-selected=move || (tab.get() == item).to_string()
                                aria-controls="tab-panel"
                                tabindex=move || if tab.get() == item { "0" } else { "-1" }
                                on:click=move |_| show_tab(item)
                            >
                                {item.icon()}
                                <span>{item.label()}</span>
                                {move || {
                                    (item == Tab::Updates && update_available()).then(|| view! {
                                        <span class="tab-dot" aria-hidden="true"></span>
                                        <span class="sr-only">" (nouvelle version disponible)"</span>
                                    })
                                }}
                            </button>
                        }
                    })
                    .collect_view()}
            </nav>
            </div>
            <div class="glass-panel" data-glass="fill" aria-hidden="true"></div>

            <div
                id="tab-panel"
                class="tab-panel"
                role="tabpanel"
                aria-labelledby=move || format!("tab-{}", tab.get().id())
            >
                // Titre de la rubrique : affiché sous Windows, comme dans les Paramètres.
                <h2 class="page-title">{move || tab.get().label()}</h2>
                {move || match tab.get() {
                    Tab::General => general_panel().into_any(),
                    Tab::Ai => ai_section(settings, status).into_any(),
                    Tab::Entries => entries_panel().into_any(),
                    Tab::Updates => updates_section(update).into_any(),
                }}
            </div>

            <p class="status" class:error=move || status.with(|s| s.as_ref().is_some_and(|s| s.0)) role="status" aria-live="polite">
                {move || status.get().map(|(_, message)| message)}
            </p>
        </main>
    }
}

fn entries_label(count: i64) -> String {
    match count {
        0 => "Aucune fiche".to_string(),
        1 => "1 fiche".to_string(),
        count => format!("{count} fiches"),
    }
}

/// Ce que donne une touche pressée dans l'enregistreur.
enum Combination {
    /// Raccourci complet, au format compris par l'app (`Control+Alt+K`), avec le nom de la
    /// touche tel qu'il est écrit sur le clavier (sur un clavier AZERTY, `KeyZ` est un « W »).
    Complete {
        accelerator: String,
        label: Option<String>,
    },
    /// Seulement des touches de modification pour l'instant (`Command+Shift`).
    Modifiers(String),
    /// Une touche valable, mais sans ⌘/⌃/⌥ (ou Ctrl/Alt/Win) : refusée.
    NeedsModifier(String),
    /// Une seule touche de modification avec une lettre (⌘ W, ⌥ E…) : déjà prise partout.
    TooCommon { combo: String, suggestion: String },
    /// Une touche qui ne peut pas servir de raccourci.
    Unsupported(String),
}

/// Nom de la touche tel qu'il est écrit sur le clavier (lettres, chiffres, ponctuation).
/// Sur Mac, ⌥ change le caractère produit : on ne peut alors pas s'y fier.
fn keyboard_label(event: &web_sys::KeyboardEvent, mac: bool) -> Option<String> {
    if mac && event.alt_key() {
        return None;
    }
    let key = event.key();
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_whitespace() && !c.is_control() => {
            Some(c.to_uppercase().collect())
        }
        _ => None,
    }
}

/// Lit la combinaison en cours. La touche est identifiée par sa position sur le clavier
/// (`event.code`), comme le fait le système pour les raccourcis globaux.
fn read_combination(event: &web_sys::KeyboardEvent) -> Combination {
    let mac = util::is_mac();
    let mut modifiers: Vec<&str> = Vec::new();
    if event.ctrl_key() {
        modifiers.push("Control");
    }
    if event.alt_key() {
        modifiers.push("Alt");
    }
    if event.shift_key() {
        modifiers.push("Shift");
    }
    if event.meta_key() {
        modifiers.push(if mac { "Command" } else { "Super" });
    }

    let code = event.code();
    let key = match code.as_str() {
        "ShiftLeft" | "ShiftRight" | "ControlLeft" | "ControlRight" | "AltLeft" | "AltRight"
        | "MetaLeft" | "MetaRight" | "OSLeft" | "OSRight" | "CapsLock" | "Fn" | "" => {
            return Combination::Modifiers(modifiers.join("+"));
        }
        letter if letter.starts_with("Key") => letter[3..].to_string(),
        digit if digit.starts_with("Digit") => digit[5..].to_string(),
        function if function.starts_with('F') && function[1..].parse::<u8>().is_ok() => {
            function.to_string()
        }
        "Space" | "Enter" | "Backquote" | "Minus" | "Equal" | "BracketLeft" | "BracketRight"
        | "Backslash" | "Semicolon" | "Quote" | "Comma" | "Period" | "Slash" | "ArrowUp"
        | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Home" | "End" | "PageUp" | "PageDown" => {
            code.clone()
        }
        _ => {
            let key = event.key();
            let shown = if key.chars().count() <= 12 && !key.trim().is_empty() {
                key
            } else {
                code
            };
            return Combination::Unsupported(shown);
        }
    };

    let is_function_key = key.starts_with('F') && key.len() > 1;
    // Lettres, chiffres et ponctuation : leur nom dépend de la disposition du clavier.
    let is_character_key = code.starts_with("Key")
        || code.starts_with("Digit")
        || matches!(
            code.as_str(),
            "Backquote"
                | "Minus"
                | "Equal"
                | "BracketLeft"
                | "BracketRight"
                | "Backslash"
                | "Semicolon"
                | "Quote"
                | "Comma"
                | "Period"
                | "Slash"
        );
    let label = if is_character_key {
        keyboard_label(event, mac)
    } else {
        None
    };
    let shown_key = label.clone().unwrap_or_else(|| util::pretty_shortcut(&key));

    // Maj seule ne suffit pas : Maj+K bloquerait la frappe des majuscules partout.
    let has_strong_modifier = event.ctrl_key() || event.alt_key() || event.meta_key();
    if !has_strong_modifier && !is_function_key {
        return Combination::NeedsModifier(shown_key);
    }

    let mut accelerator_parts = modifiers.clone();
    accelerator_parts.push(&key);
    let accelerator = accelerator_parts.join("+");

    // ⌘ W, Ctrl+C, ⌥ E… : une seule touche de modification avec une lettre est déjà
    // utilisée par presque toutes les apps, ou sert à taper un caractère spécial.
    if is_character_key && modifiers.len() < 2 {
        let extra = if !event.shift_key() {
            "Shift"
        } else if !event.alt_key() {
            "Alt"
        } else {
            "Control"
        };
        let suggestion = format!("{extra}+{accelerator}");
        return Combination::TooCommon {
            combo: util::pretty_shortcut_labeled(&accelerator, label.as_deref()),
            suggestion: util::pretty_shortcut_labeled(&suggestion, label.as_deref()),
        };
    }
    Combination::Complete { accelerator, label }
}

/// Section « Assistant IA » : fournisseur (Claude ou ChatGPT), clé d'API (rangée dans le
/// trousseau du système) et modèle.
fn ai_section(
    settings: RwSignal<Option<Settings>>,
    status: RwSignal<Option<(bool, String)>>,
) -> impl IntoView {
    let key_input = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let ai = move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.ai.clone())
                .unwrap_or_default()
        })
    };
    let provider = move || ai().provider;
    let provider_untracked = move || {
        settings.with_untracked(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.ai.provider)
                .unwrap_or_default()
        })
    };

    let report = move |result: Result<Settings, String>, message: Option<String>| match result {
        Ok(saved) => {
            settings.set(Some(saved));
            status.set(message.map(|message| (false, message)));
        }
        Err(err) => {
            settings.update(|_| {});
            status.set(Some((true, err)));
        }
    };

    let choose_provider = move |chosen: AiProvider| {
        key_input.set(String::new());
        spawn_local(async move {
            let result = api::ai_set_provider(chosen).await;
            report(
                result,
                Some(format!(
                    "Le bouton IA utilise maintenant {}.",
                    chosen.label()
                )),
            );
        });
    };

    let save_key = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let key = key_input.get_untracked();
        let chosen = provider_untracked();
        saving.set(true);
        spawn_local(async move {
            let result = api::ai_save_key(chosen, &key).await;
            if result.is_ok() {
                key_input.set(String::new());
            }
            report(
                result,
                Some("Clé enregistrée dans le trousseau du système.".into()),
            );
            saving.set(false);
        });
    };

    let remove_key = move |_| {
        let chosen = provider_untracked();
        spawn_local(async move {
            let result = api::ai_remove_key(chosen).await;
            report(result, Some("Clé supprimée du trousseau.".into()));
        });
    };

    let choose_model = move |model: AiModel| {
        spawn_local(async move {
            let result = api::ai_set_model(model.provider, model.id).await;
            report(result, Some(format!("Modèle choisi : {}.", model.name)));
        });
    };

    let open_keys_page = move |event: ev::MouseEvent| {
        event.prevent_default();
        let url = provider_untracked().keys_url();
        spawn_local(async move {
            let _ = api::open_url(url).await;
        });
    };

    view! {
        <section class="card" aria-labelledby="ai-title">
            <h2 id="ai-title">"Assistant IA"</h2>
            <p class="help">
                "Dans l'éditeur, le bouton IA ouvre une petite conversation : l'IA rédige ou modifie la fiche et surligne ce qu'elle a écrit, ou répond à tes questions. Chaque message est envoyé au fournisseur choisi, avec la fiche et la fin de la conversation, et facturé à l'usage avec ta clé."
            </p>
            <div class="segmented provider-switch" role="group" aria-label="Fournisseur d'IA">
                {AiProvider::ALL
                    .into_iter()
                    .map(|option| {
                        view! {
                            <button
                                type="button"
                                class="segment"
                                class:active=move || provider() == option
                                aria-pressed=move || (provider() == option).to_string()
                                on:click=move |_| choose_provider(option)
                            >
                                {option.label()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            {move || {
                let current = provider();
                let provider_settings = ai().get(current).clone();
                if provider_settings.has_key {
                    view! {
                        <div class="key-status">
                            <span class="badge ok">{format!("Clé {} enregistrée", current.company())}</span>
                            <code>{format!("{}…{}", current.key_prefix(), provider_settings.key_hint.unwrap_or_default())}</code>
                            <button type="button" class="button small" on:click=remove_key>"Supprimer"</button>
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <form class="row" on:submit=save_key>
                            <label for="api-key" class="sr-only">{format!("Clé d'API {}", current.company())}</label>
                            <input
                                id="api-key"
                                class="text-input"
                                type="password"
                                autocomplete="off"
                                spellcheck="false"
                                placeholder=format!("Clé d'API {} : {}…", current.company(), current.key_prefix())
                                prop:value=move || key_input.get()
                                on:input=move |event| key_input.set(event_target_value(&event))
                            />
                            <button
                                type="submit"
                                class="button primary"
                                disabled=move || saving.get() || key_input.with(|key| key.trim().is_empty())
                            >
                                "Enregistrer la clé"
                            </button>
                        </form>
                        <p class="help small">
                            "Crée une clé sur "
                            <a href=current.keys_url() on:click=open_keys_page>{current.keys_url().trim_start_matches("https://").split('/').next().unwrap_or_default().to_string()}</a>
                            "."
                        </p>
                    }
                        .into_any()
                }
            }}

            <fieldset class="choices models">
                <legend class="choices-title">"Modèle"</legend>
                {move || {
                    let current = provider();
                    let chosen = ai().get(current).model.clone();
                    AiModel::of(current)
                        .enumerate()
                        .map(|(index, model)| {
                            let id = format!("model-{}-{index}", current.as_str());
                            let checked = chosen == model.id;
                            view! {
                                <div class="choice">
                                    <input
                                        type="radio"
                                        id=id.clone()
                                        name="model"
                                        prop:checked=checked
                                        on:change=move |_| choose_model(model)
                                    />
                                    <label for=id class="model-choice">
                                        <span class="model-line">
                                            <span class="model-name">{model.name}</span>
                                            {(model.id == current.default_model()).then(|| view! { <span class="badge">"recommandé"</span> })}
                                        </span>
                                        <span class="model-detail">
                                            {format!("{} · environ {} par message", model.description, util::typical_draft_cost(&model))}
                                        </span>
                                    </label>
                                </div>
                            }
                        })
                        .collect_view()
                }}
            </fieldset>
            <p class="help small">
                {move || match provider() {
                    AiProvider::Claude => "Avec un abonnement Claude Max ou Ultra, des crédits API mensuels sont inclus : active-les dans les réglages de facturation de claude.ai.",
                    AiProvider::Openai => "L'API d'OpenAI est facturée à part de l'abonnement ChatGPT : ajoute du crédit sur platform.openai.com.",
                }}
            </p>
        </section>
    }
}

/// Version installée et mises à jour.
fn updates_section(update: RwSignal<Option<UpdateStatus>>) -> impl IntoView {
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let check = move |_| {
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            match api::check_for_update().await {
                Ok(loaded) => update.set(Some(loaded)),
                Err(err) => error.set(Some(err)),
            }
            busy.set(false);
        });
    };
    let install = move |_| {
        busy.set(true);
        error.set(None);
        update.update(|update| {
            if let Some(update) = update {
                update.installing = true;
            }
        });
        spawn_local(async move {
            // En cas de succès, DBB redémarre : on ne revient ici qu'en cas d'erreur.
            if let Err(err) = api::install_update().await {
                error.set(Some(err));
                if let Ok(loaded) = api::update_status().await {
                    update.set(Some(loaded));
                }
            }
            busy.set(false);
        });
    };

    let summary = move || {
        update.with(|update| match update {
            None => String::new(),
            Some(update) if update.installing => {
                "Téléchargement et installation en cours : DBB va redémarrer.".to_string()
            }
            Some(update) => match &update.available {
                Some(version) => format!(
                    "La version {version} est disponible. Tu as la {}.",
                    update.current
                ),
                None if update.checked_at.is_some() => {
                    format!("DBB est à jour (version {}).", update.current)
                }
                None => format!("Version {} installée.", update.current),
            },
        })
    };
    let failure = move || {
        error
            .get()
            .or_else(|| update.with(|update| update.as_ref().and_then(|u| u.error.clone())))
    };
    let available = move || {
        update.with(|update| {
            update
                .as_ref()
                .is_some_and(|update| update.available.is_some())
        })
    };
    let where_icon = if util::is_mac() {
        "sur son icône dans la barre des menus"
    } else {
        "sur son icône dans la zone de notification"
    };

    view! {
        <section class="card" aria-labelledby="updates-title">
            <h2 id="updates-title">"Mises à jour"</h2>
            <p class="help">
                "DBB vérifie au démarrage puis toutes les 6 heures s'il existe une nouvelle version. "
                "Quand c'est le cas, une pastille orange apparaît " {where_icon} "."
            </p>
            <p class="update-summary" role="status" aria-live="polite">
                {move || available().then(|| view! { <span class="update-dot" aria-hidden="true"></span> })}
                {summary}
            </p>
            {move || failure().map(|message| view! { <p class="update-error" role="alert">{message}</p> })}
            {move || {
                if available() {
                    view! {
                        <button type="button" class="button primary" disabled=move || busy.get() on:click=install>
                            "Installer et redémarrer"
                        </button>
                    }
                        .into_any()
                } else {
                    view! {
                        <button type="button" class="button" disabled=move || busy.get() on:click=check>
                            {move || if busy.get() { "Recherche…" } else { "Rechercher une mise à jour" }}
                        </button>
                    }
                        .into_any()
                }
            }}
        </section>
    }
}

/// Connexion au serveur DBB et état de la synchronisation.
fn sync_section(sync: RwSignal<Option<SyncStatus>>) -> impl IntoView {
    let server = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    // L'adresse du dernier serveur utilisé est déjà remplie.
    Effect::new(move |_| {
        let known = sync.with(|sync| sync.as_ref().and_then(|sync| sync.server.clone()));
        if let Some(known) = known {
            if server.with_untracked(String::is_empty) {
                server.set(known);
            }
        }
    });

    let connected =
        move || sync.with(|sync| sync.as_ref().is_some_and(|sync| sync.username.is_some()));

    let connect = move |event: ev::SubmitEvent| {
        event.prevent_default();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let (address, account, secret) = (
            server.get_untracked(),
            username.get_untracked(),
            password.get_untracked(),
        );
        spawn_local(async move {
            match api::sync_login(&address, &account, &secret).await {
                Ok(status) => {
                    password.set(String::new());
                    sync.set(Some(status));
                }
                Err(err) => error.set(Some(err)),
            }
            busy.set(false);
        });
    };
    let disconnect = move |_| {
        spawn_local(async move {
            if let Ok(status) = api::sync_logout().await {
                sync.set(Some(status));
            }
        });
    };
    let sync_now = move |_| {
        spawn_local(async move {
            if let Ok(status) = api::sync_now().await {
                sync.set(Some(status));
            }
        });
    };

    let host = move || {
        sync.with(|sync| {
            sync.as_ref()
                .and_then(|sync| sync.server.clone())
                .map(|server| {
                    server
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .to_string()
                })
                .unwrap_or_default()
        })
    };
    let account = move || {
        sync.with(|sync| {
            sync.as_ref()
                .and_then(|sync| sync.username.clone())
                .unwrap_or_default()
        })
    };
    let state_line = move || {
        sync.with(|sync| {
            let Some(sync) = sync else {
                return String::new();
            };
            if sync.syncing {
                return "Synchronisation en cours…".to_string();
            }
            let mut line = match sync.last_sync {
                Some(at) => format!("Synchronisé {}", util::relative_time(at)),
                None => "Pas encore synchronisé".to_string(),
            };
            match sync.pending {
                0 => {}
                1 => line.push_str(" · 1 fiche à envoyer"),
                count => line.push_str(&format!(" · {count} fiches à envoyer")),
            }
            line
        })
    };
    let sync_error = move || {
        error
            .get()
            .or_else(|| sync.with(|sync| sync.as_ref().and_then(|sync| sync.error.clone())))
    };
    let syncing = move || sync.with(|sync| sync.as_ref().is_some_and(|sync| sync.syncing));

    view! {
        <section class="card" aria-labelledby="sync-title">
            <h2 id="sync-title">"Synchronisation"</h2>
            {move || {
                if connected() {
                    view! {
                        <p class="help">
                            "Connecté à " <strong>{host}</strong> " avec le compte " <strong>{account}</strong> "."
                        </p>
                        <p class="sync-line" role="status" aria-live="polite">
                            <span class="sync-dot" class:busy=syncing class:failed=move || sync_error().is_some() aria-hidden="true"></span>
                            {state_line}
                        </p>
                        {move || sync_error().map(|message| view! { <p class="update-error" role="alert">{message}</p> })}
                        <div class="row">
                            <button type="button" class="button" disabled=syncing on:click=sync_now>"Synchroniser maintenant"</button>
                            <button type="button" class="button" on:click=disconnect>"Se déconnecter"</button>
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <p class="help">
                            "Retrouve tes fiches sur tous tes ordinateurs. Ton compte est créé sur le serveur par son administrateur."
                        </p>
                        <form class="sync-form" on:submit=connect>
                            <label for="sync-server">"Adresse du serveur"</label>
                            <input
                                id="sync-server"
                                class="text-input"
                                type="text"
                                inputmode="url"
                                placeholder="https://dbb.exemple.fr"
                                autocomplete="url"
                                spellcheck="false"
                                autocapitalize="none"
                                prop:value=move || server.get()
                                on:input=move |event| server.set(event_target_value(&event))
                            />
                            <label for="sync-username">"Identifiant"</label>
                            <input
                                id="sync-username"
                                class="text-input"
                                type="text"
                                autocomplete="username"
                                spellcheck="false"
                                autocapitalize="none"
                                prop:value=move || username.get()
                                on:input=move |event| username.set(event_target_value(&event))
                            />
                            <label for="sync-password">"Mot de passe"</label>
                            <input
                                id="sync-password"
                                class="text-input"
                                type="password"
                                autocomplete="current-password"
                                prop:value=move || password.get()
                                on:input=move |event| password.set(event_target_value(&event))
                            />
                            {move || sync_error().map(|message| view! { <p class="update-error" role="alert">{message}</p> })}
                            <div class="row">
                                <button type="submit" class="button primary" disabled=move || busy.get()>
                                    {move || if busy.get() { "Connexion…" } else { "Se connecter" }}
                                </button>
                            </div>
                        </form>
                        <p class="help small">
                            "Les fiches de cet ordinateur partiront sur ton compte, et celles de tes autres ordinateurs arriveront ici. "
                            "Sans connexion, DBB marche comme avant, hors ligne."
                        </p>
                    }
                        .into_any()
                }
            }}
        </section>
    }
}
