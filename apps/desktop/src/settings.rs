//! La fenêtre Réglages, en onglets : Général (raccourci clavier, démarrage), Apparence
//! (le verre, sur Mac), Fiches (noms et modèles des types, dossier des fiches), Assistant IA,
//! Synchronisation et Mises à jour.

use std::future::Future;
use std::time::Duration;

use dbb_types::{
    t, tf, AiModel, AiProvider, EntryKind, GlassStyle, ImportReport, Kinds, Lang, OllamaModel,
    Settings, SyncStatus, UpdateStatus, VoiceStatus, DEFAULT_GLASS_TINT, KIND_LABEL_MAX,
    KIND_SHORT_LABEL_MAX, SHORTCUT_PRESETS,
};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use crate::connector_card::{connector_card, OtherAis};
use crate::kind_switch::kind_switch;
use crate::kinds::{color_style, original_color};
use crate::language_picker::{self, come_back, language_picker};
use crate::logos::provider_logo;
use crate::trash_card::{trash_card, Trash};
use crate::voice_card::voice_card;
use crate::{api, language, util};

/// Les onglets de la fenêtre.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    General,
    Appearance,
    Entries,
    Ai,
    Sync,
    Updates,
}

impl Tab {
    /// Les onglets, dans l'ordre.
    const ALL: [Tab; 6] = [
        Tab::General,
        Tab::Appearance,
        Tab::Entries,
        Tab::Ai,
        Tab::Sync,
        Tab::Updates,
    ];

    /// Nom utilisé dans l'adresse de la fenêtre (`#/settings?tab=ai`).
    fn id(self) -> &'static str {
        match self {
            Tab::General => "general",
            Tab::Appearance => "appearance",
            Tab::Entries => "entries",
            Tab::Ai => "ai",
            Tab::Sync => "sync",
            Tab::Updates => "updates",
        }
    }

    fn parse(name: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|tab| tab.id() == name)
    }

    /// Nom de l'onglet, court pour que tous tiennent sur une ligne. Sous Windows, la colonne
    /// de gauche a la place pour le nom complet.
    fn tab_name(self) -> &'static str {
        if util::platform() == "windows" {
            self.title()
        } else {
            self.label()
        }
    }

    fn label(self) -> &'static str {
        match self {
            Tab::General => t!("Général", "General"),
            Tab::Appearance => t!("Apparence", "Appearance"),
            Tab::Entries => t!("Fiches", "Notes"),
            Tab::Ai => t!("Assistant IA", "AI assistant"),
            Tab::Sync => t!("Synchro", "Sync"),
            Tab::Updates => t!("Mises à jour", "Updates"),
        }
    }

    /// Nom complet de la rubrique : titre de la page sous Windows, bulle d'aide ailleurs.
    fn title(self) -> &'static str {
        match self {
            Tab::Sync => t!("Synchronisation", "Sync"),
            other => other.label(),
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
            Tab::Appearance => view! {
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="12" cy="12" r="8.5" />
                    <path class="filled" d="M12 3.5a8.5 8.5 0 0 1 0 17z" />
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
            Tab::Ai => view! {
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" />
                    <path d="M18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z" />
                </svg>
            }
            .into_any(),
            Tab::Sync => view! {
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M19.5 10A7.5 7.5 0 0 0 6 6.6L4.5 8M4.5 14A7.5 7.5 0 0 0 18 17.4l1.5-1.4" />
                    <path d="M4.5 4v4h4M19.5 20v-4h-4" />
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

/// Le formulaire d'un type de fiche, dans l'onglet Fiches : son nom, son nom court, sa
/// couleur et son modèle. Les champs vivent ici pendant qu'on tape : une réponse arrivée en
/// retard ne les écrase pas. Ce qui est saisi est enregistré peu après la dernière touche.
#[derive(Clone, Copy)]
struct KindForm {
    settings: RwSignal<Option<Settings>>,
    status: RwSignal<Option<(bool, String)>>,
    /// Le type affiché.
    kind: RwSignal<EntryKind>,
    label: RwSignal<String>,
    /// Le nom court saisi. `None` : il suit le nom.
    short_label: RwSignal<Option<String>>,
    /// La couleur choisie. `None` : celle d'origine.
    color: RwSignal<Option<String>>,
    template: RwSignal<String>,
    /// Enregistrement prévu, le temps de finir de taper.
    pending: StoredValue<Option<TimeoutHandle>>,
}

impl KindForm {
    /// Délai après la dernière touche avant d'enregistrer.
    const SAVE_DELAY: Duration = Duration::from_millis(400);

    fn new(settings: RwSignal<Option<Settings>>, status: RwSignal<Option<(bool, String)>>) -> Self {
        let form = KindForm {
            settings,
            status,
            kind: RwSignal::new(EntryKind::default()),
            label: RwSignal::new(String::new()),
            short_label: RwSignal::new(None),
            color: RwSignal::new(None),
            template: RwSignal::new(String::new()),
            pending: StoredValue::new(None),
        };
        // Les champs se remplissent quand les réglages arrivent.
        Effect::new(move |filled: Option<bool>| {
            if filled == Some(true) {
                return true;
            }
            let loaded = settings.with(Option::is_some);
            if loaded {
                form.fill(form.saved().first());
            }
            loaded
        });
        form
    }

    /// Les types tels qu'enregistrés.
    fn saved(self) -> Kinds {
        self.settings
            .with_untracked(|settings| settings.as_ref().map(|s| s.kinds.clone()))
            .unwrap_or_default()
    }

    /// Affiche un type, avec ce qui est enregistré pour lui.
    fn fill(self, kind: EntryKind) {
        let saved = self.saved();
        self.kind.set(kind);
        self.label.set(saved.label(kind).to_string());
        self.short_label.set(saved.custom(kind).short_label.clone());
        self.color.set(saved.custom(kind).color.clone());
        self.template.set(saved.template(kind).to_string());
    }

    /// Les types tels qu'ils seront une fois la saisie enregistrée (suivi).
    fn preview(self) -> Kinds {
        let mut kinds = self
            .settings
            .with(|settings| settings.as_ref().map(|s| s.kinds.clone()))
            .unwrap_or_default();
        kinds.set(
            self.kind.get(),
            &self.label.get(),
            self.short_label.get().as_deref().unwrap_or_default(),
            &self.template.get(),
        );
        kinds.set_color(self.kind.get(), self.color.get().as_deref());
        kinds
    }

    /// Une touche a été tapée : on enregistre un peu plus tard.
    fn changed(self) {
        if let Some(handle) = self.pending.get_value() {
            handle.clear();
        }
        let handle = set_timeout_with_handle(
            move || {
                self.pending.set_value(None);
                spawn_local(self.save());
            },
            Self::SAVE_DELAY,
        );
        self.pending.set_value(handle.ok());
    }

    /// Enregistre tout de suite ce qui attendait (avant de changer de type, de quitter un
    /// champ ou de fermer la fenêtre). `None` s'il n'y avait rien à enregistrer.
    fn flush(self) -> Option<impl Future<Output = ()>> {
        self.pending
            .with_value(Option::is_some)
            .then(|| self.save())
    }

    /// Enregistre la saisie. Elle compte tout de suite dans cette fenêtre ; l'éditeur et la
    /// barre de recherche suivent dès que l'app l'a enregistrée.
    fn save(self) -> impl Future<Output = ()> {
        if let Some(handle) = self.pending.get_value() {
            handle.clear();
        }
        self.pending.set_value(None);
        let kind = self.kind.get_untracked();
        let label = self.label.get_untracked();
        let short_label = self.short_label.get_untracked().unwrap_or_default();
        let template = self.template.get_untracked();
        let color = self.color.get_untracked();
        self.settings.update(|settings| {
            if let Some(settings) = settings {
                settings.kinds.set(kind, &label, &short_label, &template);
                settings.kinds.set_color(kind, color.as_deref());
            }
        });
        let (settings, status) = (self.settings, self.status);
        async move {
            match api::set_kind(kind, &label, &short_label, &template, color.as_deref()).await {
                Ok(kinds) => settings.update(|settings| {
                    if let Some(settings) = settings {
                        settings.kinds = kinds;
                    }
                }),
                Err(err) => status.set(Some((true, err))),
            }
        }
    }

    /// Passe à un autre type, après avoir enregistré celui qu'on quitte.
    fn show(self, kind: EntryKind) {
        if self.kind.get_untracked() == kind {
            return;
        }
        if let Some(save) = self.flush() {
            spawn_local(save);
        }
        self.fill(kind);
    }

    /// Change l'ordre des types. Il compte tout de suite dans cette fenêtre, et revient en
    /// arrière si l'enregistrement échoue.
    fn reorder(self, order: Vec<EntryKind>) {
        let (settings, status) = (self.settings, self.status);
        let show = move |kinds: Kinds| {
            settings.update(|settings| {
                if let Some(settings) = settings {
                    settings.kinds = kinds;
                }
            });
        };
        let before = self.saved();
        let mut after = before.clone();
        after.set_order(&order);
        show(after);
        spawn_local(async move {
            match api::set_kind_order(&order).await {
                Ok(kinds) => {
                    let first = kinds.first();
                    let message = if first == before.first() {
                        t!("Ordre des types enregistré.", "Type order saved.").to_string()
                    } else {
                        tf!(
                            "Une nouvelle fiche commencera par « {kind} ».",
                            "A new note will start as “{kind}”.",
                            kind = kinds.label(first)
                        )
                    };
                    show(kinds);
                    status.set(Some((false, message)));
                }
                Err(err) => {
                    show(before);
                    status.set(Some((true, err)));
                }
            }
        });
    }

    /// Remet le type affiché comme à l'origine.
    fn reset(self) {
        if let Some(handle) = self.pending.get_value() {
            handle.clear();
        }
        self.pending.set_value(None);
        let kind = self.kind.get_untracked();
        let (settings, status) = (self.settings, self.status);
        spawn_local(async move {
            match api::reset_kind(kind).await {
                Ok(kinds) => {
                    settings.update(|settings| {
                        if let Some(settings) = settings {
                            settings.kinds = kinds;
                        }
                    });
                    self.fill(kind);
                    status.set(Some((
                        false,
                        tf!(
                            "« {kind} » est revenu comme à l'origine.",
                            "“{kind}” is back to how it was originally.",
                            kind = kind.label()
                        ),
                    )));
                }
                Err(err) => status.set(Some((true, err))),
            }
        });
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let settings = RwSignal::new(None::<Settings>);
    // Sur macOS 26 et plus, la fenêtre est posée sur le vrai verre.
    crate::glass::watch();
    // Dernier message affiché : (erreur ?, texte).
    let status = RwSignal::new(None::<(bool, String)>);
    // Onglet Fiches : le type de fiche qu'on renomme.
    let kind_form = KindForm::new(settings, status);
    let trash = Trash::new(settings, status);
    let other_ais = OtherAis::new();
    // Un export ou un import est en cours.
    let archiving = RwSignal::new(false);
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
                    let message = tf!(
                        "Raccourci enregistré : {shortcut}",
                        "Shortcut saved: {shortcut}",
                        shortcut = util::pretty_shortcut_labeled(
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
                hint.set(Some(tf!(
                    "{combo} est déjà utilisé par beaucoup d'apps (ou sert à taper des caractères). Ajoute une deuxième touche, par exemple {suggestion}.",
                    "{combo} is already used by many apps (or types a character). Add a second key, for example {suggestion}.",
                    combo,
                    suggestion
                )));
            }
            Combination::Modifiers(modifiers) => {
                held.set((!modifiers.is_empty()).then_some(modifiers));
                hint.set(None);
            }
            Combination::NeedsModifier(key) => {
                let modifiers = if mac {
                    t!("⌘, ⌃ ou ⌥", "⌘, ⌃ or ⌥")
                } else {
                    t!("Ctrl, Alt ou Win", "Ctrl, Alt or Win")
                };
                hint.set(Some(tf!(
                    "Ajoute {modifiers} à « {key} » : une touche seule bloquerait la frappe normale.",
                    "Add {modifiers} to “{key}”: a single key would block normal typing.",
                    modifiers,
                    key
                )));
            }
            Combination::Unsupported(key) => {
                hint.set(Some(tf!(
                    "« {key} » ne peut pas servir de raccourci : choisis une lettre, un chiffre, Espace, une flèche ou une touche F.",
                    "“{key}” can't be used as a shortcut: choose a letter, a digit, Space, an arrow or an F key.",
                    key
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
    // Sous Windows et Linux, le même réglage vu de l'autre côté : plus c'est transparent, moins
    // la page peint son fond.
    let transparency = move || 100 - glass_tint.get().min(100);
    let on_transparency = move |event: ev::Event| {
        if let Ok(value) = event_target_value(&event).parse::<u8>() {
            glass_tint.set(100 - value.min(100));
            save_glass_look();
        }
    };
    let toggle_blur = move |event: ev::Event| {
        choose_glass_style(if event_target_checked(&event) {
            GlassStyle::Regular
        } else {
            GlassStyle::Clear
        });
    };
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
    // Les macOS sans le vrai verre n'ont rien à régler.
    let glass_options = move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .is_some_and(|settings| settings.glass && (settings.glass_native || !mac))
        })
    };

    let toggle_autostart = move |event: ev::Event| {
        let enabled = event_target_checked(&event);
        spawn_local(async move {
            match api::set_autostart(enabled).await {
                Ok(saved) => {
                    settings.set(Some(saved));
                    let message = if enabled {
                        t!(
                            "DBB se lancera à l'ouverture de session.",
                            "DBB will open at login."
                        )
                    } else {
                        t!(
                            "Lancement automatique désactivé.",
                            "DBB will no longer open at login."
                        )
                    };
                    status.set(Some((false, message.into())));
                }
                Err(err) => status.set(Some((true, err))),
            }
        });
    };

    // Si la langue affichée change, la page se recharge, puis revient à ce choix. Au clavier, le
    // curseur le retrouve aussi.
    let from_keyboard = StoredValue::new(false);
    let choose_language = move |choice: Option<Lang>, by_keyboard: bool| {
        from_keyboard.set_value(by_keyboard);
        spawn_local(async move {
            match api::set_language(choice).await {
                Ok(saved) => settings.set(Some(saved)),
                Err(err) => status.set(Some((true, err))),
            }
        });
    };
    let chosen_language =
        Memo::new(move |_| settings.with(|settings| settings.as_ref().map(|s| s.language)));
    let system_language =
        Memo::new(move |_| settings.with(|settings| settings.as_ref().map(|s| s.system_language)));
    Effect::new(move |back: Option<bool>| {
        let asked = |param| util::window_param(param).as_deref() == Some("language");
        let by_keyboard = asked("focus");
        let wanted = by_keyboard || asked("show");
        if back == Some(true) || !wanted || settings.with(Option::is_none) {
            return back.unwrap_or_default();
        }
        request_animation_frame(move || come_back(by_keyboard));
        true
    });

    let open_folder = move |_| {
        spawn_local(async move {
            if let Err(err) = api::open_data_folder().await {
                status.set(Some((true, err)));
            }
        });
    };

    let export = move |_| {
        archiving.set(true);
        spawn_local(async move {
            let name = format!("DBB {}.zip", util::today());
            match api::export_entries(&name).await {
                Ok(None) => {}
                Ok(Some(count)) => status.set(Some((
                    false,
                    tf!(
                        "Export terminé : {entries}",
                        "Export finished: {entries}",
                        entries = entries_label(count as i64)
                    ),
                ))),
                Err(err) => status.set(Some((true, err))),
            }
            archiving.set(false);
        });
    };
    let import = move |_| {
        archiving.set(true);
        spawn_local(async move {
            match api::import_entries().await {
                Ok(None) => {}
                Ok(Some(report)) => status.set(Some((false, import_message(report)))),
                Err(err) => status.set(Some((true, err))),
            }
            archiving.set(false);
        });
    };

    // Échap annule l'enregistrement en cours, sinon ferme la fenêtre.
    let _ = window_event_listener(ev::keydown, move |event| {
        if event.key() != "Escape" {
            return;
        }
        // Sinon macOS renvoie la touche à la fenêtre qui prend le relais : la barre de recherche,
        // qui effacerait son texte.
        event.prevent_default();
        if recording.get_untracked() {
            cancel_recording();
        } else {
            // Un type de fiche en cours de saisie est enregistré avant de fermer.
            let save = kind_form.flush();
            spawn_local(async move {
                if let Some(save) = save {
                    save.await;
                }
                let _ = api::close_window().await;
            });
        }
    });

    let file_manager = if mac {
        t!("Afficher dans le Finder", "Show in Finder")
    } else {
        t!(
            "Afficher dans l'explorateur de fichiers",
            "Show in the file manager"
        )
    };
    let recorder_help = if mac {
        t!(
            "Appuie sur la combinaison voulue, par exemple ⌃ ⌥ K : une ou plusieurs touches ⌘, ⌃, ⌥ et ⇧ avec une lettre, un chiffre, Espace, une flèche ou une touche F. Ton raccourci actuel est en pause pendant ce temps. Échap pour annuler.",
            "Press the combination you want, for example ⌃ ⌥ K: one or more of the ⌘, ⌃, ⌥ and ⇧ keys with a letter, a digit, Space, an arrow or an F key. Your current shortcut is paused in the meantime. Esc to cancel."
        )
    } else {
        t!(
            "Appuie sur la combinaison voulue, par exemple Ctrl+Alt+K : une ou plusieurs touches Ctrl, Alt, Maj et Win avec une lettre, un chiffre, Espace, une flèche ou une touche F. Ton raccourci actuel est en pause pendant ce temps. Échap pour annuler.",
            "Press the combination you want, for example Ctrl+Alt+K: one or more of the Ctrl, Alt, Shift and Win keys with a letter, a digit, Space, an arrow or an F key. Your current shortcut is paused in the meantime. Esc to cancel."
        )
    };
    let reserved_note = if mac {
        t!(
            "Certaines combinaisons sont réservées par macOS, comme ⌘ Espace (Spotlight) ou ⌃ Espace (langue du clavier) : si rien ne s'affiche quand tu appuies, c'est que le système la garde pour lui.",
            "Some combinations are reserved by macOS, such as ⌘ Space (Spotlight) or ⌃ Space (keyboard language): if nothing shows up when you press one, the system is keeping it for itself."
        )
    } else {
        t!(
            "Certaines combinaisons sont réservées par le système, comme Win+L ou Ctrl+Alt+Suppr : si rien ne s'affiche quand tu appuies, c'est que le système la garde pour lui.",
            "Some combinations are reserved by the system, such as Win+L or Ctrl+Alt+Delete: if nothing shows up when you press one, the system is keeping it for itself."
        )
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

    // Dictée : l'état arrive au chargement, puis pendant que le modèle se télécharge.
    let voice = RwSignal::new(None::<VoiceStatus>);
    spawn_local(async move {
        if let Ok(loaded) = api::voice_status().await {
            voice.set(Some(loaded));
        }
    });
    api::on_voice_status(move |status| voice.set(Some(status)));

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
        // Le nouvel onglet s'affiche depuis son début, pas à la hauteur du précédent. C'est la
        // rubrique qui défile, ou toute la page sous Windows.
        for scroller in ["#tab-panel", ".settings"] {
            if let Ok(Some(element)) = util::document().query_selector(scroller) {
                element.set_scroll_top(0);
            }
        }
    };
    api::on_language_changed(move |params| {
        let tab = tab.get_untracked().id();
        let back = if from_keyboard.get_value() {
            "focus"
        } else {
            "show"
        };
        language::reload_at(&format!("/settings?tab={tab}&{back}=language&{params}"));
    });
    // Réglages rouverts depuis l'éditeur ou le menu alors qu'ils l'étaient déjà.
    api::on_settings_tab(move |name| {
        if let Some(next) = Tab::parse(&name) {
            show_tab(next);
        }
    });
    // Flèches gauche et droite, Début et Fin : d'un onglet à l'autre au clavier.
    let on_tab_key = move |event: ev::KeyboardEvent| {
        let tabs = Tab::ALL;
        let count = tabs.len();
        let index = tabs
            .iter()
            .position(|item| *item == tab.get_untracked())
            .unwrap_or(0);
        // Flèches gauche et droite en haut de la fenêtre, haut et bas dans la colonne de
        // gauche sous Windows.
        let next = match event.key().as_str() {
            "ArrowRight" | "ArrowDown" => tabs[(index + 1) % count],
            "ArrowLeft" | "ArrowUp" => tabs[(index + count - 1) % count],
            "Home" => tabs[0],
            "End" => tabs[count - 1],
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
                <h2 id="shortcut-title">{t!("Raccourci clavier", "Keyboard shortcut")}</h2>
                <p class="help">{t!(
                    "Il ouvre la barre de recherche depuis n'importe quelle app. Quand les Réglages ou des fiches sont ouverts, il les cache, puis les ramène. Le choix s'applique tout de suite.",
                    "It opens the search bar from any app. When Settings or notes are open, it hides them, then brings them back. Your choice applies right away."
                )}</p>
                <fieldset class="choices">
                    <legend class="sr-only">{t!("Choisir le raccourci", "Choose the shortcut")}</legend>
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
                                        {(index == 0).then(|| view! { <span class="badge">{t!(
                                            "par défaut",
                                            "default"
                                        )}</span> })}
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
                            {t!("Autre combinaison", "Another combination")}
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
                                    aria-label=t!("Nouvelle combinaison", "New combination")
                                    placeholder=t!("Appuie sur ta combinaison…", "Press your combination…")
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
                                    {t!("Utiliser", "Use")}
                                </button>
                                <button type="button" class="button" on:click=move |_| cancel_recording()>{t!(
                                    "Annuler",
                                    "Cancel"
                                )}</button>
                            </div>
                            <p class="recorder-hint" role="status" aria-live="polite">{move || hint.get()}</p>
                        </div>
                    })
                }}

                <p class="help small">{reserved_note}</p>
            </section>

            <section class="card" aria-labelledby="language-title">
                <h2 id="language-title">{t!("Langue", "Language")}</h2>
                <p class="help" id="language-help">
                    {t!(
                        "Automatique : celle de ton ordinateur. Tes fiches, elles, ne sont jamais traduites.",
                        "Automatic: the language of your computer. Your notes are never translated."
                    )}
                </p>
                {language_picker(
                    language_picker::DBB,
                    chosen_language.into(),
                    system_language.into(),
                    choose_language,
                )}
            </section>

            <section class="card" aria-labelledby="startup-title">
                <h2 id="startup-title">{t!("Démarrage", "Startup")}</h2>
                <label class="switch-row">
                    <span>{t!("Lancer DBB à l'ouverture de session", "Open DBB at login")}</span>
                    <input
                        type="checkbox"
                        role="switch"
                        class="switch"
                        prop:checked=move || settings.with(|s| s.as_ref().is_some_and(|s| s.autostart))
                        on:change=toggle_autostart
                    />
                </label>
            </section>
        }
    };

    // Windows et Linux : des fenêtres transparentes, et le flou là où le système en a un.
    let windows = util::platform() == "windows";
    let transparency_panel = move || {
        view! {
            <section class="card" aria-labelledby="look-title">
                <h2 id="look-title">{t!("Transparence", "Transparency")}</h2>
                <label class="switch-row">
                    <span>{t!("Fenêtres transparentes", "Transparent windows")}</span>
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
                    {t!(
                        "On voit ce qu'il y a derrière la barre de recherche, l'éditeur et les Réglages.",
                        "You can see what's behind the search bar, the editor and Settings."
                    )}
                </p>
                <Show when=glass_options>
                    <div class="sub-options">
                        <div class="option-row">
                            <label class="option-label" for="transparency">{t!(
                                "Transparence",
                                "Transparency"
                            )}</label>
                            <input
                                id="transparency"
                                class="range"
                                type="range"
                                min="0"
                                max="100"
                                step="5"
                                aria-describedby="transparency-help"
                                aria-valuetext=move || tf!(
                                    "{percent} %",
                                    "{percent}%",
                                    percent = transparency()
                                )
                                prop:value=move || transparency().to_string()
                                on:input=on_transparency
                                on:change=move |_| save_glass_look()
                            />
                            <output class="range-value" for="transparency">{move || tf!(
                                "{percent} %",
                                "{percent}%",
                                percent = transparency()
                            )}</output>
                        </div>
                        <p class="help small option-help" id="transparency-help">
                            {t!(
                                "À 0 %, le fond est plein. Baisse-la si le texte se lit mal.",
                                "At 0%, the background is solid. Lower it if the text is hard to read."
                            )}
                        </p>
                        {if windows {
                            view! {
                                <label class="switch-row">
                                    <span>{t!("Flou", "Blur")}</span>
                                    <input
                                        type="checkbox"
                                        role="switch"
                                        class="switch"
                                        aria-describedby="blur-help"
                                        prop:checked=move || glass_style.get() == GlassStyle::Regular
                                        on:change=toggle_blur
                                    />
                                </label>
                                <p class="help small option-help" id="blur-help">
                                    {t!(
                                        "Floute ce qu'il y a derrière. Windows en fixe la force, et l'arrête quand la fenêtre n'est pas au premier plan, en économie d'énergie, ou si « Effets de transparence » est coupé dans Paramètres → Personnalisation → Couleurs.",
                                        "Blurs what's behind. Windows sets how strong it is, and turns it off when the window is in the background, in battery saver, or if “Transparency effects” is off in Settings → Personalization → Colors."
                                    )}
                                </p>
                            }
                            .into_any()
                        } else {
                            view! {
                                <p class="help small option-help">
                                    {t!(
                                        "Sous Linux, le flou appartient au bureau (GNOME, KDE…) : une app ne peut pas l'activer elle-même.",
                                        "On Linux, blur belongs to the desktop (GNOME, KDE…): an app can't turn it on by itself."
                                    )}
                                </p>
                            }
                            .into_any()
                        }}
                        <button type="button" class="button small" on:click=preview_palette>
                            {t!("Voir la barre de recherche", "Show the search bar")}
                        </button>
                    </div>
                </Show>
            </section>
        }
    };
    let liquid_glass_panel = move || {
        view! {
            <section class="card" aria-labelledby="look-title">
                <h2 id="look-title">"Liquid Glass"</h2>
                <label class="switch-row">
                    <span>{t!("Fenêtres en verre", "Glass windows")}</span>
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
                    {t!(
                        "Le verre de macOS sous la barre de recherche, l'éditeur et les Réglages. Coupe-le si le texte te semble moins lisible.",
                        "The macOS glass under the search bar, the editor and Settings. Turn it off if the text seems harder to read."
                    )}
                </p>
                <Show when=glass_options>
                    <div class="sub-options">
                        <div class="option-row">
                            <span class="option-label" id="glass-style-label">{t!("Verre", "Glass")}</span>
                            <div class="segmented small" role="group" aria-labelledby="glass-style-label" aria-describedby="glass-style-help">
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
                        <p class="help small option-help" id="glass-style-help">
                            {move || match glass_style.get() {
                                GlassStyle::Regular => t!(
                                    "Dépoli : le texte reste lisible sur n'importe quel fond.",
                                    "Frosted: the text stays readable on any background."
                                ),
                                GlassStyle::Clear => t!(
                                    "Transparent : on voit nettement le bureau derrière.",
                                    "Clear: you can see the desktop sharply behind it."
                                ),
                            }}
                        </p>
                        <div class="option-row">
                            <label class="option-label" for="glass-tint">{t!("Teinte", "Tint")}</label>
                            <input
                                id="glass-tint"
                                class="range"
                                type="range"
                                min="0"
                                max="100"
                                step="5"
                                aria-describedby="glass-help"
                                aria-valuetext=move || tf!(
                                    "{percent} %",
                                    "{percent}%",
                                    percent = glass_tint.get()
                                )
                                prop:value=move || glass_tint.get().to_string()
                                on:input=on_glass_tint
                                on:change=move |_| save_glass_look()
                            />
                            <output class="range-value" for="glass-tint">{move || tf!(
                                "{percent} %",
                                "{percent}%",
                                percent = glass_tint.get()
                            )}</output>
                        </div>
                        <p class="help small option-help" id="glass-help">
                            {t!(
                                "Fonce le verre, ou l'éclaircit en thème clair : monte-la si le texte se lit mal.",
                                "Darkens the glass, or lightens it in the light theme: raise it if the text is hard to read."
                            )}
                        </p>
                        <button type="button" class="button small" on:click=preview_palette>
                            {t!("Voir la barre de recherche", "Show the search bar")}
                        </button>
                    </div>
                </Show>
            </section>
        }
    };

    let entries_panel = move || {
        view! {
            {kinds_section(kind_form)}

            <section class="card" aria-labelledby="data-title">
                <h2 id="data-title">{t!("Stockage", "Storage")}</h2>
                <p class="help">
                    {move || settings.with(|s| s.as_ref().map(|s| entries_label(s.entry_count)).unwrap_or_default())}
                    {t!(
                        " sur cet ordinateur, dans une base SQLite.",
                        " on this computer, in an SQLite database."
                    )}
                </p>
                <div class="row wrap">
                    <button type="button" class="button" on:click=open_folder>{file_manager}</button>
                    <button type="button" class="button" disabled=move || archiving.get() on:click=export>
                        {t!("Exporter mes fiches…", "Export my notes…")}
                    </button>
                    <button type="button" class="button" disabled=move || archiving.get() on:click=import>
                        {t!("Importer…", "Import…")}
                    </button>
                </div>
                <p class="help small">{t!(
                    "L'export est une archive ZIP : un fichier Markdown par fiche, que n'importe quel éditeur de texte ouvre, et les fichiers joints à côté. L'import remet les fiches qui manquent, sans toucher à celles que tu as modifiées depuis.",
                    "The export is a ZIP archive: one Markdown file per note, which any text editor can open, with the attached files beside them. The import brings back missing notes, and leaves alone the ones you've changed since."
                )}</p>
                {move || settings.get().map(|s| view! {
                    <p class="help small data-path">{t!(
                        "Emplacement : ",
                        "Location: "
                    )} <code>{s.data_dir}</code></p>
                })}
            </section>

            {trash_card(trash)}
        }
    };

    // Le fond de l'onglet actif glisse d'un onglet à l'autre : il prend la place et la
    // taille de l'onglet, mesurées après chaque changement (les noms n'ont pas tous la même
    // longueur, et la fenêtre peut être redimensionnée).
    let nav_ref = NodeRef::<leptos::html::Nav>::new();
    let indicator_ready = RwSignal::new(false);
    let place_indicator = move || {
        let Some(nav) = nav_ref.get_untracked() else {
            return;
        };
        let Some(active) = nav
            .query_selector(".tab.active")
            .ok()
            .flatten()
            .and_then(|active| active.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        // Des noms trop longs pour la fenêtre laissent la place aux icônes seules : leur longueur
        // change d'une langue à l'autre.
        let classes = nav.class_list();
        let _ = classes.remove_1("compact");
        if nav.scroll_width() > nav.client_width() {
            let _ = classes.add_1("compact");
        }
        let style = nav.style();
        for (name, value) in [
            ("--indicator-x", active.offset_left()),
            ("--indicator-y", active.offset_top()),
            ("--indicator-w", active.offset_width()),
            ("--indicator-h", active.offset_height()),
        ] {
            let _ = style.set_property(name, &format!("{value}px"));
        }
        // La première fois, il apparaît directement à sa place, sans glisser.
        if !indicator_ready.get_untracked() {
            request_animation_frame(move || indicator_ready.set(true));
        }
    };
    Effect::new(move |_| {
        tab.track();
        request_animation_frame(place_indicator);
    });
    let _ = window_event_listener(ev::resize, move |_| place_indicator());
    // L'apparence peut changer la place des onglets.
    api::on_glass_changed(move |_| {
        request_animation_frame(place_indicator);
    });

    view! {
        <main class="settings">
            {(!api::in_app()).then(|| view! { <p class="demo-banner">{t!(
                "Mode démo : rien n'est enregistré.",
                "Demo mode: nothing is saved."
            )}</p> })}
            <h1 class="sr-only">{t!("Réglages", "Settings")}</h1>

            // Sur Mac, la bande des rubriques sert aussi de barre de titre. Sur le vrai verre,
            // c'est une capsule, avec un panneau dessous, comme la barre de recherche.
            <div class="tabs-band" data-glass="top-stretch" data-tauri-drag-region=mac.then_some("")>
            <nav
                node_ref=nav_ref
                class="tabs"
                class:ready=indicator_ready
                role="tablist"
                aria-label=t!("Rubriques des réglages", "Settings sections")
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
                                title=item.title()
                                on:click=move |_| show_tab(item)
                            >
                                {item.icon()}
                                <span class="tab-label">{item.tab_name()}</span>
                                {move || {
                                    (item == Tab::Updates && update_available()).then(|| view! {
                                        <span class="tab-dot" aria-hidden="true"></span>
                                        <span class="sr-only">{t!(
                                            " (nouvelle version disponible)",
                                            " (new version available)"
                                        )}</span>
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
                <h2 class="page-title">{move || tab.get().title()}</h2>
                {move || match tab.get() {
                    Tab::General => general_panel().into_any(),
                    Tab::Appearance if mac => liquid_glass_panel().into_any(),
                    Tab::Appearance => transparency_panel().into_any(),
                    Tab::Entries => entries_panel().into_any(),
                    Tab::Ai => ai_section(settings, voice, other_ais, status).into_any(),
                    Tab::Sync => sync_section(sync).into_any(),
                    Tab::Updates => updates_section(update).into_any(),
                }}
            </div>

            <p class="status" class:error=move || status.with(|s| s.as_ref().is_some_and(|s| s.0)) role="status" aria-live="polite">
                {move || status.get().map(|(_, message)| message)}
            </p>
        </main>
    }
}

/// Noms, couleurs, modèles et ordre des trois types de fiche.
fn kinds_section(form: KindForm) -> impl IntoView {
    let shown = move || form.kind.get();
    let short_placeholder = move || form.preview().default_short_label(shown()).to_string();
    let customized = move || !form.preview().custom(shown()).is_empty();
    let order = Memo::new(move |_| {
        form.settings
            .with(|settings| settings.as_ref().map(|settings| settings.kinds.ordered()))
            .unwrap_or_else(|| Kinds::default().ordered())
    });
    let switch = kind_switch(
        order.into(),
        form.kind.into(),
        move |kind| form.preview().label(kind).to_string(),
        move |kind| form.show(kind),
        move |order| form.reorder(order),
    );

    view! {
        <section class="card" aria-labelledby="kinds-title">
            <h2 id="kinds-title">{t!("Types de fiche", "Note types")}</h2>
            <p class="help">
                {t!(
                    "Donne à chaque type le nom, la couleur et le modèle qui te parlent. Fais-les glisser pour changer leur ordre : le premier est choisi d'office pour une nouvelle fiche. Tes fiches déjà écrites ne changent pas.",
                    "Give each type the name, color and template that work for you. Drag them to change their order: a new note starts with the first one. The notes you've already written don't change."
                )}
            </p>
            {switch}

            <div class="kind-form">
                <label for="kind-label">{t!("Nom", "Name")}</label>
                <input
                    id="kind-label"
                    class="text-input"
                    type="text"
                    autocomplete="off"
                    maxlength=KIND_LABEL_MAX.to_string()
                    placeholder=move || shown().label()
                    prop:value=move || form.label.get()
                    on:input=move |event| {
                        form.label.set(event_target_value(&event));
                        form.changed();
                    }
                    on:blur=move |_| {
                        // Un nom vide reprend celui d'origine.
                        if form.label.with_untracked(|label| label.trim().is_empty()) {
                            form.label.set(form.kind.get_untracked().label().to_string());
                        }
                        if let Some(save) = form.flush() {
                            spawn_local(save);
                        }
                    }
                />

                <label for="kind-short">{t!("Nom court", "Short name")}</label>
                <div class="field">
                    <div class="kind-short">
                        <input
                            id="kind-short"
                            class="text-input short"
                            type="text"
                            autocomplete="off"
                            maxlength=KIND_SHORT_LABEL_MAX.to_string()
                            aria-describedby="kind-short-help"
                            placeholder=short_placeholder
                            prop:value=move || form.short_label.get().unwrap_or_else(short_placeholder)
                            on:input=move |event| {
                                form.short_label.set(Some(event_target_value(&event)));
                                form.changed();
                            }
                            on:blur=move |_| {
                                // Vide, il suit de nouveau le nom.
                                if form.short_label.with_untracked(|short| short.as_deref().is_some_and(|s| s.trim().is_empty())) {
                                    form.short_label.set(None);
                                }
                                if let Some(save) = form.flush() {
                                    spawn_local(save);
                                }
                            }
                        />
                        <input
                            type="color"
                            class="color-dot"
                            aria-label=t!("Couleur du nom court", "Color of the short name")
                            title=t!("Choisir la couleur", "Choose the color")
                            prop:value=move || form.color.get().unwrap_or_else(|| original_color(shown()))
                            on:input=move |event| {
                                form.color.set(Some(event_target_value(&event)));
                                form.changed();
                            }
                        />
                        <Show when=move || form.color.with(Option::is_some)>
                            <button
                                type="button"
                                class="link-button"
                                on:click=move |_| {
                                    form.color.set(None);
                                    form.changed();
                                }
                            >
                                {t!("Couleur d'origine", "Original color")}
                            </button>
                        </Show>
                    </div>
                    <p class="help small kind-preview" id="kind-short-help">
                        {t!("Dans les résultats de la recherche :", "In the search results:")}
                        <span
                            class=move || format!("kind kind-{}", shown().as_str())
                            style=move || color_style(&form.preview(), shown())
                        >
                            {move || form.preview().short_label(shown()).to_string()}
                        </span>
                    </p>
                </div>

                <label for="kind-template">{t!("Modèle", "Template")}</label>
                <div class="field">
                    <textarea
                        id="kind-template"
                        class="text-input template-input"
                        rows="9"
                        spellcheck="false"
                        aria-describedby="kind-template-help"
                        prop:value=move || form.template.get()
                        on:input=move |event| {
                            form.template.set(event_target_value(&event));
                            form.changed();
                        }
                        on:blur=move |_| {
                            if let Some(save) = form.flush() {
                                spawn_local(save);
                            }
                        }
                    ></textarea>
                    <p class="help small" id="kind-template-help">
                        {t!(
                            "Le texte de départ d'une nouvelle fiche, en Markdown. L'assistant IA suit aussi ce modèle.",
                            "The starting text of a new note, in Markdown. The AI assistant follows this template too."
                        )}
                    </p>
                </div>
            </div>

            <button type="button" class="button small" disabled=move || !customized() on:click=move |_| form.reset()>
                {t!("Rétablir l'original", "Restore the original")}
            </button>
        </section>
    }
}

/// « Import terminé : 12 fiches. Déjà là : 116 ».
fn import_message(report: ImportReport) -> String {
    let ImportReport {
        imported,
        kept,
        unreadable,
    } = report;
    let mut parts = Vec::new();
    if imported == 0 && kept > 0 {
        parts.push(
            t!(
                "Rien de nouveau : tout est déjà là",
                "Nothing new: everything is already here"
            )
            .to_string(),
        );
    } else {
        parts.push(tf!(
            "Import terminé : {entries}",
            "Import finished: {entries}",
            entries = entries_label(imported as i64)
        ));
        if kept > 0 {
            parts.push(tf!("Déjà là : {kept}", "Already here: {kept}", kept));
        }
    }
    if unreadable > 0 {
        parts.push(tf!(
            "Illisibles : {unreadable}",
            "Unreadable: {unreadable}",
            unreadable
        ));
    }
    parts.join(". ")
}

fn entries_label(count: i64) -> String {
    match count {
        0 => t!("Aucune fiche", "No notes").to_string(),
        1 => t!("1 fiche", "1 note").to_string(),
        count => tf!("{count} fiches", "{count} notes", count),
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

/// Un modèle à choisir : son nom, une étiquette s'il y a lieu, et ce qu'il faut en savoir.
fn model_choice(
    id: String,
    checked: bool,
    name: String,
    badge: Option<&'static str>,
    detail: String,
    choose: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <div class="choice">
            <input
                type="radio"
                id=id.clone()
                name="model"
                prop:checked=checked
                on:change=move |_| choose()
            />
            <label for=id class="model-choice">
                <span class="model-line">
                    <span class="model-name">{name}</span>
                    {badge.map(|badge| view! { <span class="badge">{badge}</span> })}
                </span>
                <span class="model-detail">{detail}</span>
            </label>
        </div>
    }
}

/// Ce qu'il faut savoir d'un fournisseur avant de s'en servir.
fn provider_note(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Claude => t!(
            "Avec un abonnement Claude Max ou Ultra, des crédits API mensuels sont inclus : active-les dans les réglages de facturation de claude.ai.",
            "Claude Max and Ultra subscriptions include monthly API credits: turn them on in the billing settings on claude.ai."
        ),
        AiProvider::Openai => t!(
            "L'API d'OpenAI est facturée à part de l'abonnement ChatGPT : ajoute du crédit sur platform.openai.com.",
            "The OpenAI API is billed separately from the ChatGPT subscription: add credit on platform.openai.com."
        ),
        AiProvider::Gemini => t!(
            "Google propose un palier gratuit, limité, pour Gemini 4 Hydrogen et 3.5 Flash-Lite : tes textes peuvent alors servir à améliorer ses produits. Les coûts affichés sont ceux du palier payant.",
            "Google has a limited free tier for Gemini 4 Hydrogen and 3.5 Flash-Lite: your texts may then be used to improve its products. The costs shown are those of the paid tier."
        ),
        AiProvider::Mistral => t!(
            "L'API de Mistral demande du crédit, ou la facturation à l'usage : active-la sur console.mistral.ai.",
            "The Mistral API needs credit, or pay-as-you-go billing: turn it on at console.mistral.ai."
        ),
        AiProvider::Deepseek => t!(
            "Les coûts affichés ici sont ceux des heures pleines (du lundi au vendredi, de 1 h à 4 h et de 6 h à 10 h UTC) : le reste du temps, c'est moitié prix. Ajoute du crédit sur platform.deepseek.com.",
            "The costs shown here are for peak hours (Monday to Friday, 1 to 4 a.m. and 6 to 10 a.m. UTC): the rest of the time, it's half price. Add credit on platform.deepseek.com."
        ),
        AiProvider::Kimi => t!(
            "Kimi est l'IA de Moonshot AI. K3.1 Pro est plus récent que K3, et moins cher. Ajoute du crédit sur platform.kimi.ai.",
            "Kimi is Moonshot AI's assistant. K3.1 Pro is newer than K3, and cheaper. Add credit on platform.kimi.ai."
        ),
        AiProvider::Ollama => t!(
            "Les modèles tournent sur l'ordinateur où Ollama est installé. Plus un modèle est gros, mieux il suit les consignes, mais plus il lui faut de mémoire. Aucun ne lit les PDF.",
            "Models run on the computer where Ollama is installed. The bigger a model is, the better it follows instructions, but the more memory it needs. None of them can read PDFs."
        ),
    }
}

/// Section « Assistant IA » : le fournisseur, sa clé d'API (rangée dans le trousseau du
/// système) ou l'adresse d'Ollama, et le modèle.
fn ai_section(
    settings: RwSignal<Option<Settings>>,
    voice: RwSignal<Option<VoiceStatus>>,
    other_ais: OtherAis,
    status: RwSignal<Option<(bool, String)>>,
) -> impl IntoView {
    let key_input = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    // L'adresse d'Ollama en cours de saisie. `None` : celle des réglages.
    let url_input = RwSignal::new(None::<String>);
    // Les modèles installés dans Ollama. `None` : on les demande.
    let local_models = RwSignal::new(None::<Result<Vec<OllamaModel>, String>>);
    let ai = move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.ai.clone())
                .unwrap_or_default()
        })
    };
    let provider = move || ai().provider;
    let ai_untracked = move || {
        settings.with_untracked(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.ai.clone())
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
                Some(tf!(
                    "Le bouton IA utilise maintenant {provider}.",
                    "The AI button now uses {provider}.",
                    provider = chosen.label()
                )),
            );
        });
    };

    let save_key = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let key = key_input.get_untracked();
        let chosen = ai_untracked().provider;
        saving.set(true);
        spawn_local(async move {
            let result = api::ai_save_key(chosen, &key).await;
            if result.is_ok() {
                key_input.set(String::new());
            }
            report(
                result,
                Some(
                    t!(
                        "Clé enregistrée dans le trousseau du système.",
                        "Key saved in the system keychain."
                    )
                    .into(),
                ),
            );
            saving.set(false);
        });
    };

    let remove_key = move |_| {
        let chosen = ai_untracked().provider;
        spawn_local(async move {
            let result = api::ai_remove_key(chosen).await;
            report(
                result,
                Some(
                    t!(
                        "Clé supprimée du trousseau.",
                        "Key removed from the keychain."
                    )
                    .into(),
                ),
            );
        });
    };

    let choose_model = move |provider: AiProvider, id: String| {
        spawn_local(async move {
            let result = api::ai_set_model(provider, &id).await;
            report(
                result,
                Some(tf!(
                    "Modèle choisi : {model}.",
                    "Model selected: {model}.",
                    model = provider.model_name(&id)
                )),
            );
        });
    };

    let load_local_models = move || {
        local_models.set(None);
        spawn_local(async move {
            let found = api::ai_ollama_models().await;
            // Pas encore de modèle choisi, ou il n'est plus installé : le premier convient.
            let chosen = ai_untracked().get(AiProvider::Ollama).model.clone();
            let first = found
                .as_ref()
                .ok()
                .filter(|models| !models.iter().any(|model| model.name == chosen))
                .and_then(|models| models.first());
            if let Some(first) = first {
                if let Ok(saved) = api::ai_set_model(AiProvider::Ollama, &first.name).await {
                    settings.set(Some(saved));
                }
            }
            local_models.set(Some(found));
        });
    };
    let uses_ollama = Memo::new(move |_| provider() == AiProvider::Ollama);
    Effect::new(move |_| {
        if uses_ollama.get() {
            load_local_models();
        }
    });

    let connect = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let Some(url) = url_input.get_untracked() else {
            // La même adresse : on réessaie.
            load_local_models();
            return;
        };
        spawn_local(async move {
            let result = api::ai_set_ollama_url(&url).await;
            let connected = result.is_ok();
            report(result, None);
            if connected {
                url_input.set(None);
                load_local_models();
            }
        });
    };

    let open_keys_page = move |event: ev::MouseEvent| {
        event.prevent_default();
        let url = ai_untracked().provider.keys_url();
        spawn_local(async move {
            let _ = api::open_url(url).await;
        });
    };

    view! {
        <section class="card" aria-labelledby="ai-title">
            <h2 id="ai-title">{t!("Fournisseur", "Provider")}</h2>
            <p class="help">
                {t!(
                    "Le bouton IA de l'éditeur rédige ou modifie la fiche avec toi, et répond à tes questions. Chaque message part chez le fournisseur choisi, avec la fiche, et il est facturé à l'usage sur ta clé. Avec Ollama, l'IA tourne sur ton ordinateur : rien ne part, et c'est gratuit.",
                    "The AI button in the editor writes or edits the note with you, and answers your questions. Each message goes to the provider you choose, along with the note, and is billed to your key as you use it. With Ollama, the AI runs on your computer: nothing leaves it, and it's free."
                )}
            </p>
            <div class="segmented provider-switch" role="group" aria-label=t!(
                "Fournisseur d'IA",
                "AI provider"
            )>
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
                                {provider_logo(option)}
                                {option.label()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            {move || {
                let current = provider();
                let provider_settings = ai().get(current).clone();
                if !current.uses_key() {
                    view! {
                        <form class="row" on:submit=connect>
                            <label for="ollama-url" class="sr-only">{t!(
                                "Adresse d'Ollama",
                                "Ollama address"
                            )}</label>
                            <input
                                id="ollama-url"
                                class="text-input"
                                type="text"
                                autocomplete="off"
                                spellcheck="false"
                                prop:value=move || url_input.get().unwrap_or_else(|| ai().ollama_url)
                                on:input=move |event| url_input.set(Some(event_target_value(&event)))
                            />
                            <button type="submit" class="button">{t!("Se connecter", "Connect")}</button>
                        </form>
                        {move || match local_models.get() {
                            None => view! { <p class="help small">{t!(
                                "Connexion à Ollama…",
                                "Connecting to Ollama…"
                            )}</p> }.into_any(),
                            Some(Ok(_)) => view! {
                                <p class="key-status"><span class="badge ok">{t!(
                                    "Ollama répond",
                                    "Ollama is running"
                                )}</span></p>
                            }
                                .into_any(),
                            Some(Err(err)) => view! {
                                <p class="status error" role="alert">{err}</p>
                                <p class="help small">
                                    {t!("Installe-le depuis ", "Install it from ")}
                                    <a href=current.keys_url() on:click=open_keys_page>{current.keys_site()}</a>
                                    {t!(
                                        ", lance-le, puis clique sur « Se connecter ».",
                                        ", start it, then click “Connect”."
                                    )}
                                </p>
                            }
                                .into_any(),
                        }}
                    }
                        .into_any()
                } else if provider_settings.has_key {
                    view! {
                        <div class="key-status">
                            <span class="badge ok">{tf!(
                                "Clé {company} enregistrée",
                                "{company} key saved",
                                company = current.company()
                            )}</span>
                            <code>{format!("{}…{}", current.key_prefix(), provider_settings.key_hint.unwrap_or_default())}</code>
                            <button type="button" class="button small" on:click=remove_key>{t!(
                                "Supprimer",
                                "Remove"
                            )}</button>
                        </div>
                    }
                        .into_any()
                } else {
                    let example = match current.key_prefix() {
                        "" => String::new(),
                        prefix => tf!(" : {prefix}…", ": {prefix}…", prefix),
                    };
                    view! {
                        <form class="row" on:submit=save_key>
                            <label for="api-key" class="sr-only">{tf!(
                                "Clé d'API {company}",
                                "{company} API key",
                                company = current.company()
                            )}</label>
                            <input
                                id="api-key"
                                class="text-input"
                                type="password"
                                autocomplete="off"
                                spellcheck="false"
                                placeholder=tf!(
                                    "Clé d'API {company}{example}",
                                    "{company} API key{example}",
                                    company = current.company(),
                                    example
                                )
                                prop:value=move || key_input.get()
                                on:input=move |event| key_input.set(event_target_value(&event))
                            />
                            <button
                                type="submit"
                                class="button primary"
                                disabled=move || saving.get() || key_input.with(|key| key.trim().is_empty())
                            >
                                {t!("Enregistrer la clé", "Save the key")}
                            </button>
                        </form>
                        <p class="help small">
                            {t!("Crée une clé sur ", "Create a key on ")}
                            <a href=current.keys_url() on:click=open_keys_page>{current.keys_site()}</a>
                            "."
                        </p>
                    }
                        .into_any()
                }
            }}

        </section>

        <section class="card" aria-labelledby="model-title">
            <h2 id="model-title">{t!("Modèle", "Model")}</h2>
            <fieldset class="choices models">
                <legend class="sr-only">{t!("Modèle", "Model")}</legend>
                {move || {
                    let current = provider();
                    let chosen = ai().get(current).model.clone();
                    if current.uses_key() {
                        return AiModel::of(current)
                            .enumerate()
                            .map(|(index, model)| {
                                let mut detail = tf!(
                                    "{description} · environ {cost} par message",
                                    "{description} · about {cost} per message",
                                    description = model.description.get(),
                                    cost = util::typical_draft_cost(&model)
                                );
                                if let Some(limits) = model.limits() {
                                    detail.push_str(&format!(" · {limits}"));
                                }
                                model_choice(
                                    format!("model-{}-{index}", current.as_str()),
                                    chosen == model.id,
                                    model.name.to_string(),
                                    (model.id == current.default_model()).then_some(t!(
                                        "recommandé",
                                        "recommended"
                                    )),
                                    detail,
                                    move || choose_model(current, model.id.to_string()),
                                )
                            })
                            .collect_view()
                            .into_any();
                    }
                    match local_models.get() {
                        Some(Ok(models)) if models.is_empty() => view! {
                            <p class="help small">
                                {t!(
                                    "Aucun modèle installé. Dans un terminal, lance par exemple ",
                                    "No model installed. In a terminal, run for example "
                                )}
                                <code>"ollama pull gemma4"</code>
                                {t!(", puis clique sur « Se connecter ».", ", then click “Connect”.")}
                            </p>
                        }
                            .into_any(),
                        Some(Ok(models)) => models
                            .into_iter()
                            .enumerate()
                            .map(|(index, model)| {
                                let size = match model.parameters.as_str() {
                                    "" => String::new(),
                                    parameters => format!("{parameters} · "),
                                };
                                let reads = if model.images { t!(
                                    "lit les images",
                                    "reads images"
                                ) } else { t!("texte seulement", "text only") };
                                model_choice(
                                    format!("model-ollama-{index}"),
                                    chosen == model.name,
                                    current.model_name(&model.name),
                                    None,
                                    tf!(
                                        "{size}{reads} · gratuit",
                                        "{size}{reads} · free",
                                        size,
                                        reads
                                    ),
                                    move || choose_model(AiProvider::Ollama, model.name.clone()),
                                )
                            })
                            .collect_view()
                            .into_any(),
                        _ => view! { <p class="help small">{t!(
                            "Tes modèles installés apparaîtront ici.",
                            "Your installed models will show up here."
                        )}</p> }.into_any(),
                    }
                }}
            </fieldset>
            <p class="help small">{move || provider_note(provider())}</p>
        </section>

        {voice_card(voice)}
        {connector_card(other_ais)}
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
            Some(update) if update.installing => t!(
                "Téléchargement et installation en cours : DBB va redémarrer.",
                "Downloading and installing: DBB is about to restart."
            )
            .to_string(),
            Some(update) => match &update.available {
                Some(version) => tf!(
                    "La version {version} est disponible. Tu as la {current}.",
                    "Version {version} is available. You have {current}.",
                    version,
                    current = update.current
                ),
                None if update.checked_at.is_some() => {
                    tf!(
                        "DBB est à jour (version {version}).",
                        "DBB is up to date (version {version}).",
                        version = update.current
                    )
                }
                None => tf!(
                    "Version {version} installée.",
                    "Version {version} installed.",
                    version = update.current
                ),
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
        t!(
            "sur son icône dans la barre des menus",
            "on its icon in the menu bar"
        )
    } else {
        t!(
            "sur son icône dans la zone de notification",
            "on its icon in the system tray"
        )
    };

    view! {
        <section class="card" aria-labelledby="updates-title">
            <h2 id="updates-title">{t!("Version", "Version")}</h2>
            <p class="help">
                {t!(
                    "DBB vérifie au démarrage puis toutes les 6 heures s'il existe une nouvelle version. ",
                    "DBB checks for a new version at startup, then every 6 hours. "
                )}
                {t!(
                    "Quand c'est le cas, une pastille orange apparaît ",
                    "When there is one, an orange dot appears "
                )} {where_icon} "."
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
                            {t!("Installer et redémarrer", "Install and restart")}
                        </button>
                    }
                        .into_any()
                } else {
                    view! {
                        <button type="button" class="button" disabled=move || busy.get() on:click=check>
                            {move || if busy.get() { t!(
                                "Recherche…",
                                "Checking…"
                            ) } else { t!("Rechercher une mise à jour", "Check for updates") }}
                        </button>
                    }
                        .into_any()
                }
            }}
        </section>
    }
}

/// Ce qu'un serveur trop ancien ne sait pas garder. Les favoris sont venus après les sources.
fn kept_here(sync: &SyncStatus) -> Option<&'static str> {
    if sync.sources_unsupported {
        Some(t!(
            "Les favoris et les sources (fichiers joints aux fiches) restent sur cet ordinateur : ce serveur est trop ancien pour les garder. Ils partiront dès qu'il sera à jour.",
            "Favorites and sources (the files attached to notes) stay on this computer: this server is too old to keep them. They'll be sent as soon as it's up to date."
        ))
    } else if sync.favorites_unsupported {
        Some(t!(
            "Les favoris restent sur cet ordinateur : ce serveur est trop ancien pour les garder. Ils partiront dès qu'il sera à jour.",
            "Favorites stay on this computer: this server is too old to keep them. They'll be sent as soon as it's up to date."
        ))
    } else {
        None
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
                return t!("Synchronisation en cours…", "Syncing…").to_string();
            }
            let mut line = match sync.last_sync {
                Some(at) => tf!(
                    "Synchronisé {when}",
                    "Synced {when}",
                    when = util::relative_time(at)
                ),
                None => t!("Pas encore synchronisé", "Not synced yet").to_string(),
            };
            match sync.pending {
                0 => {}
                1 => line.push_str(t!(" · 1 fiche à envoyer", " · 1 note to send")),
                count => line.push_str(&tf!(
                    " · {count} fiches à envoyer",
                    " · {count} notes to send",
                    count
                )),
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
            <h2 id="sync-title">{t!("Serveur", "Server")}</h2>
            {move || {
                if connected() {
                    view! {
                        <p class="help">
                            {t!(
                                "Connecté à ",
                                "Connected to "
                            )} <strong>{host}</strong> {t!(
                                " avec le compte ",
                                " with the account "
                            )} <strong>{account}</strong> "."
                        </p>
                        <p class="sync-line" role="status" aria-live="polite">
                            <span class="sync-dot" class:busy=syncing class:failed=move || sync_error().is_some() aria-hidden="true"></span>
                            {state_line}
                        </p>
                        {move || sync_error().map(|message| view! { <p class="update-error" role="alert">{message}</p> })}
                        {move || sync.with(|sync| sync.as_ref().and_then(kept_here)).map(|message| view! {
                            <p class="help">{message}</p>
                        })}
                        <div class="row">
                            <button type="button" class="button" disabled=syncing on:click=sync_now>{t!(
                                "Synchroniser maintenant",
                                "Sync now"
                            )}</button>
                            <button type="button" class="button" on:click=disconnect>{t!(
                                "Se déconnecter",
                                "Sign out"
                            )}</button>
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <p class="help">
                            {t!(
                                "Retrouve tes fiches sur tous tes ordinateurs. Ton compte est créé sur le serveur par son administrateur.",
                                "Find your notes on all your computers. Your account is created on the server by its administrator."
                            )}
                        </p>
                        <form class="sync-form" on:submit=connect>
                            <label for="sync-server">{t!("Adresse du serveur", "Server address")}</label>
                            <input
                                id="sync-server"
                                class="text-input"
                                type="text"
                                inputmode="url"
                                placeholder=t!("https://dbb.exemple.fr", "https://dbb.example.com")
                                autocomplete="url"
                                spellcheck="false"
                                autocapitalize="none"
                                prop:value=move || server.get()
                                on:input=move |event| server.set(event_target_value(&event))
                            />
                            <label for="sync-username">{t!("Identifiant", "Username")}</label>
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
                            <label for="sync-password">{t!("Mot de passe", "Password")}</label>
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
                                    {move || if busy.get() { t!(
                                        "Connexion…",
                                        "Signing in…"
                                    ) } else { t!("Se connecter", "Sign in") }}
                                </button>
                            </div>
                        </form>
                        <p class="help small">
                            {t!(
                                "Les fiches de cet ordinateur partiront sur ton compte, et celles de tes autres ordinateurs arriveront ici. ",
                                "The notes on this computer will go to your account, and those on your other computers will come here. "
                            )}
                            {t!(
                                "Sans connexion, DBB marche comme avant, hors ligne.",
                                "Without an account, DBB works just as before, offline."
                            )}
                        </p>
                    }
                        .into_any()
                }
            }}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_says_what_it_did() {
        let message = |imported, kept, unreadable| {
            import_message(ImportReport {
                imported,
                kept,
                unreadable,
            })
        };
        assert_eq!(message(128, 0, 0), "Import terminé : 128 fiches");
        assert_eq!(message(1, 12, 0), "Import terminé : 1 fiche. Déjà là : 12");
        assert_eq!(message(0, 5, 0), "Rien de nouveau : tout est déjà là");
        assert_eq!(
            message(0, 0, 2),
            "Import terminé : Aucune fiche. Illisibles : 2"
        );
    }
}
