//! L'éditeur de fiche : titre, type, tags, contenu en Markdown avec aperçu, et un
//! assistant IA dans un panneau à droite, dont on règle la largeur en
//! faisant glisser le séparateur. L'IA rédige ou modifie la fiche ; ce qu'elle a écrit est
//! surligné jusqu'à ce qu'on le garde ou l'annule.

use std::time::Duration;

use dbb_types::{
    merge_entries, parse_tags, t, tf, AiAttachment, AiMessage, AiModel, AiProvider, AiRequest,
    AiRole, AiSettings, Draft, Entry, EntryInput, EntryKind, Kinds, KnownEntry, Leaving,
    SavedEntry, Source, TerminalOpened, Text,
};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use crate::composer::{self, composer, Message};
use crate::dictation::Dictation;
use crate::kinds::color_style;
use crate::leaving::leaving_question;
use crate::markdown::{self, ClickAction};
use crate::provider_menu::provider_menu;
use crate::sources::{self, Editing, SendFile, SourceStrip, SourceViewer};
use crate::sparkle::sparkle;
use crate::{api, attachments, diff, indent, language, util};

/// Largeur du panneau IA : par défaut, minimale et maximale, en pixels.
const PANEL_DEFAULT: f64 = 380.0;
const PANEL_MIN: f64 = 300.0;
const PANEL_MAX: f64 = 720.0;
/// Place laissée au texte de la fiche quand on élargit le panneau.
const TEXT_MIN: f64 = 320.0;
/// La largeur choisie est retenue sur cet ordinateur.
const PANEL_WIDTH_KEY: &str = "dbb.ai-panel-width";
/// Pendant qu'on écrit, le brouillon est mis à jour à ce rythme.
const DRAFT_EVERY: Duration = Duration::from_secs(2);
/// Pas du séparateur au clavier (flèches gauche et droite).
const PANEL_STEP: f64 = 24.0;

#[derive(Clone, PartialEq)]
struct Status {
    message: String,
    is_error: bool,
}

impl Status {
    fn ok(message: &str) -> Self {
        Self {
            message: message.to_string(),
            is_error: false,
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            is_error: true,
        }
    }
}

/// La fiche juste avant que l'IA, ou quelqu'un d'autre, n'y écrive : sert à surligner ce qui a
/// été ajouté et à tout annuler.
#[derive(Clone, PartialEq)]
struct Before {
    title: String,
    kind: EntryKind,
    tags: String,
    body: String,
}

/// Ce qui vient d'être ajouté à la fiche, à garder ou à annuler.
#[derive(Clone, Copy, PartialEq)]
enum Added {
    /// Par l'IA.
    ByAi,
    /// Ailleurs, pendant qu'on écrivait ici : sur un autre ordinateur, ou par une IA branchée.
    Elsewhere,
}

/// Une fiche, telle qu'on l'enregistrerait.
fn content(entry: &Entry) -> EntryInput {
    EntryInput {
        id: Some(entry.id.clone()),
        kind: entry.kind,
        title: entry.title.clone(),
        body: entry.body.clone(),
        tags: entry.tags.clone(),
    }
}

/// Un message de la conversation avec l'IA, tel qu'affiché dans le panneau.
#[derive(Clone, PartialEq)]
struct ChatMessage {
    /// Identifiant d'affichage : seuls les nouveaux messages s'animent.
    id: u64,
    role: AiRole,
    text: String,
    /// Fichiers joints à un message de l'utilisateur.
    attachments: Vec<AiAttachment>,
    /// Sous une réponse de l'IA : le modèle et le coût.
    meta: Option<String>,
    /// La réponse a modifié la fiche.
    changed: bool,
    /// La fiche demandée existe déjà : la voici.
    existing: Option<KnownEntry>,
    /// Erreur affichée dans la conversation, jamais renvoyée à l'IA.
    error: bool,
}

impl ChatMessage {
    fn user(text: String, attachments: Vec<AiAttachment>) -> Self {
        Self {
            id: 0,
            role: AiRole::User,
            text,
            attachments,
            meta: None,
            changed: false,
            existing: None,
            error: false,
        }
    }

    fn error(text: String) -> Self {
        Self {
            id: 0,
            role: AiRole::Assistant,
            text,
            attachments: Vec::new(),
            meta: None,
            changed: false,
            existing: None,
            error: true,
        }
    }
}

#[component]
pub fn Editor(id: Option<String>, title: Option<String>) -> impl IntoView {
    let is_new = id.is_none();
    let entry_id = RwSignal::new(id.clone());
    let title_text = RwSignal::new(title.unwrap_or_default());
    let kind = RwSignal::new(EntryKind::default());
    let tags = RwSignal::new(String::new());
    let body = RwSignal::new(if is_new {
        EntryKind::default().template().to_string()
    } else {
        String::new()
    });
    // Une nouvelle fiche aussi attend un instant : un brouillon l'attend peut-être.
    let loading = RwSignal::new(true);
    let preview = RwSignal::new(false);
    let dirty = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let status = RwSignal::new(None::<Status>);
    let confirm_delete = RwSignal::new(false);
    // On ferme alors que le texte n'est pas enregistré : que veut-on en faire ?
    let question = RwSignal::new(None::<Leaving>);
    // La version de la fiche d'où l'on est parti : la dernière lue ou enregistrée.
    let known = StoredValue::new(None::<Entry>);
    // Supprimée depuis cette fenêtre : plus rien à suivre.
    let deleted = StoredValue::new(false);
    // Compte les modifications, pour savoir si on a retapé pendant un enregistrement.
    let edits = StoredValue::new(0u64);
    // On a choisi le type de cette nouvelle fiche.
    let kind_chosen = StoredValue::new(false);
    let title_ref = NodeRef::<leptos::html::Input>::new();
    let body_ref = NodeRef::<leptos::html::Textarea>::new();

    // Assistant IA : une petite conversation, gardée tant que la fiche est ouverte.
    let ai_open = RwSignal::new(false);
    let ai_prompt = RwSignal::new(String::new());
    let ai_busy = RwSignal::new(false);
    // On a arrêté l'IA, peut-être avant même que la demande ne parte.
    let ai_stopped = StoredValue::new(false);
    let ai_settings = RwSignal::new(None::<AiSettings>);
    let ai_messages = RwSignal::new(Vec::<ChatMessage>::new());
    let next_message = StoredValue::new(0u64);
    let before = RwSignal::new(None::<Before>);
    let added = RwSignal::new(None::<(Added, String)>);
    // Vrai un court instant après une modification de l'IA : ses lignes s'illuminent.
    let ai_flash = RwSignal::new(false);
    let prompt_ref = NodeRef::<leptos::html::Textarea>::new();
    let chat_ref = NodeRef::<leptos::html::Div>::new();
    let backdrop_ref = NodeRef::<leptos::html::Div>::new();
    let toggle_ref = NodeRef::<leptos::html::Button>::new();
    let panel_ref = NodeRef::<leptos::html::Aside>::new();
    // Fichiers joints au prochain message, et le dernier problème rencontré en les lisant.
    let ai_files = RwSignal::new(Vec::<AiAttachment>::new());
    let ai_files_error = RwSignal::new(None::<String>);
    // Des fichiers glissés au-dessus de la fenêtre.
    let dropping = RwSignal::new(false);
    // Au-dessus du panneau IA, ils vont à la conversation ; ailleurs, aux sources.
    let dropping_on_ai = RwSignal::new(false);
    let drag_depth = StoredValue::new(0i32);

    // Sources de la fiche, et celle ouverte en aperçu.
    let source_list = RwSignal::new(Vec::<Source>::new());
    let viewed = RwSignal::new(None::<String>);
    let adding = RwSignal::new(0usize);

    // Largeur du panneau, réglée en faisant glisser le séparateur.
    let main_ref = NodeRef::<leptos::html::Div>::new();
    let panel_width = RwSignal::new(
        util::local_get(PANEL_WIDTH_KEY)
            .and_then(|width| width.parse::<f64>().ok())
            .unwrap_or(PANEL_DEFAULT)
            .clamp(PANEL_MIN, PANEL_MAX),
    );
    let resizing = RwSignal::new(false);
    let drag_start = StoredValue::new(None::<(f64, f64)>);
    // Sur macOS 26 et plus, la fenêtre est posée sur le vrai verre.
    crate::glass::watch();

    // Noms et modèles des types de fiche, tels que choisis dans les Réglages.
    let kinds = crate::kinds::watch();
    // Fiche neuve : son type est le premier des réglages tant qu'on n'a touché à rien, et son
    // contenu suit le modèle de ce type tant qu'on ne l'a pas modifié.
    Effect::new(move |previous: Option<Kinds>| {
        let current = kinds.get();
        if let Some(previous) = previous.filter(|_| entry_id.with_untracked(Option::is_none)) {
            let shown = kind.get_untracked();
            let next = if dirty.get_untracked() || kind_chosen.get_value() {
                shown
            } else {
                current.first()
            };
            if body.with_untracked(|body| body == previous.template(shown)) {
                body.set(current.template(next).to_string());
            }
            kind.set(next);
        }
        current
    });

    // Curseur dans le titre s'il est vide, sinon dans le contenu.
    Effect::new(move |_| {
        if loading.get() {
            return;
        }
        if title_text.with_untracked(String::is_empty) {
            if let Some(input) = title_ref.get() {
                let _ = input.focus();
            }
        } else if let Some(area) = body_ref.get_untracked() {
            let _ = area.focus();
        }
    });

    // La fiche telle qu'elle est à l'écran.
    let current = move || EntryInput {
        id: entry_id.get_untracked(),
        kind: kind.get_untracked(),
        title: title_text.get_untracked(),
        body: body.get_untracked(),
        tags: parse_tags(&tags.get_untracked()),
    };
    // Le brouillon : rien à voir à l'écran, mais une coupure de courant n'emporte pas le texte.
    let draft_due = StoredValue::new(false);
    let keep_draft = move || {
        if draft_due.get_value() {
            return;
        }
        draft_due.set_value(true);
        let keep = move || {
            draft_due.set_value(false);
            if dirty.get_untracked() {
                let draft = Draft {
                    entry: current(),
                    base: known.get_value(),
                };
                spawn_local(async move { api::keep_draft(&draft).await });
            }
        };
        set_timeout(keep, DRAFT_EVERY);
    };
    // Ce qui est à l'écran diffère de ce qui est enregistré. Une nouvelle fiche où il n'y a que son
    // modèle n'a rien à perdre, même si on a changé de type.
    let differs = move || {
        let written = tags.with_untracked(|tags| parse_tags(tags));
        known.with_value(|known| match known {
            Some(known) => {
                kind.get_untracked() != known.kind
                    || title_text.with_untracked(|title| *title != known.title)
                    || body.with_untracked(|body| *body != known.body)
                    || written != known.tags
            }
            None => {
                let blank = body.with_untracked(|body| {
                    body.trim().is_empty()
                        || kinds
                            .with_untracked(|kinds| body == kinds.template(kind.get_untracked()))
                });
                !blank
                    || !written.is_empty()
                    || !title_text.with_untracked(|title| title.trim().is_empty())
                    || !source_list.with_untracked(Vec::is_empty)
            }
        })
    };
    let mark_dirty = move || {
        edits.update_value(|count| *count += 1);
        let unsaved = differs();
        if dirty.get_untracked() != unsaved {
            dirty.set(unsaved);
        }
        if unsaved {
            keep_draft();
        }
    };
    // L'app native ne ferme pas une fenêtre dont le texte n'est pas enregistré.
    Effect::new(move |previous: Option<bool>| {
        let unsaved = dirty.get();
        if unsaved != previous.unwrap_or(false) {
            spawn_local(api::set_unsaved(unsaved));
        }
        unsaved
    });

    let show_status = move |next: Status| {
        status.set(Some(next.clone()));
        if !next.is_error {
            set_timeout(
                move || {
                    if status.get_untracked().as_ref() == Some(&next) {
                        status.set(None);
                    }
                },
                Duration::from_millis(2500),
            );
        }
    };

    let clear_error = move || {
        if status.with_untracked(|status| status.as_ref().is_some_and(|status| status.is_error)) {
            status.set(None);
        }
    };

    let change_kind = move |new_kind: EntryKind| {
        let old_kind = kind.get_untracked();
        if old_kind == new_kind {
            return;
        }
        // Le modèle suit le type tant que le contenu n'a pas été modifié.
        let current = body.get_untracked();
        let (old_template, new_template) = kinds.with_untracked(|kinds| {
            (
                kinds.template(old_kind).to_string(),
                kinds.template(new_kind).to_string(),
            )
        });
        if current.trim().is_empty() || current == old_template {
            body.set(new_template);
        }
        kind.set(new_kind);
        kind_chosen.set_value(true);
        mark_dirty();
    };

    // Garder ce qui a été ajouté : on retire le surlignage.
    let accept = move || {
        before.set(None);
        added.set(None);
    };

    let snapshot = move || Before {
        title: title_text.get_untracked(),
        kind: kind.get_untracked(),
        tags: tags.get_untracked(),
        body: body.get_untracked(),
    };
    let show = move |entry: EntryInput| {
        title_text.set(entry.title);
        kind.set(entry.kind);
        tags.set(entry.tags.join(", "));
        body.set(entry.body);
    };

    // La fiche a changé ailleurs. Sans texte en cours ici, on montre la nouvelle
    // version. Sinon, les deux sont réunies, et ce qui vient d'ailleurs est surligné.
    //
    // Renvoie vrai s'il y a quelque chose à relire. `at_save` : on s'apprêtait à enregistrer.
    let take_in = move |theirs: Entry, at_save: bool| {
        let base = known.get_value().as_ref().map(content).unwrap_or_default();
        let (ours, theirs_now) = (current(), content(&theirs));
        known.set_value(Some(theirs));
        if !dirty.get_untracked() || ours == theirs_now {
            show(theirs_now);
            dirty.set(false);
            show_status(Status::ok(t!(
                "Modifiée ailleurs : voici la dernière version",
                "Changed elsewhere: this is the latest version"
            )));
            return false;
        }
        let (merged, text) = merge_entries(&base, &ours, &theirs_now, true);
        if merged == ours {
            return false;
        }
        if before.with_untracked(Option::is_none) {
            before.set(Some(snapshot()));
        }
        let summary = if at_save {
            t!(
                "Pas encore enregistrée : elle a aussi changé ailleurs",
                "Not saved yet: it also changed elsewhere"
            )
        } else {
            t!(
                "Réunie avec ce qui a été écrit ailleurs",
                "Combined with what was written elsewhere"
            )
        };
        added.set(Some((Added::Elsewhere, summary.to_string())));
        // Le curseur reste dans la même phrase, même si des lignes arrivent au-dessus.
        let writing = body_ref.get_untracked().is_some_and(|area| {
            let active = util::document().active_element();
            active.is_some_and(|active| active.is_same_node(Some(&area)))
        });
        let (from, to) = composer::selection(body_ref);
        show(merged);
        mark_dirty();
        if writing {
            let follow = |at: u32| text.follow(&ours.body, at as usize) as u32;
            composer::select(body_ref, (follow(from), follow(to)));
        }
        true
    };
    let in_trash = move || {
        show_status(Status::error(t!(
            "Cette fiche est dans la corbeille. L'enregistrer l'en fera sortir.",
            "This note is in the trash. Saving it will bring it back."
        )));
    };

    // La fiche, et le texte qu'on y écrivait si DBB s'est arrêté avant de l'enregistrer.
    spawn_local(async move {
        let stored = match &id {
            Some(id) => api::get_entry(id).await,
            None => Ok(None),
        };
        let draft = api::get_draft().await;
        if let Some(Draft { entry, base }) = draft {
            entry_id.set(entry.id.clone());
            known.set_value(base);
            show(entry);
            mark_dirty();
            status.set(Some(Status::ok(t!(
                "Ton texte est revenu. Il n'est pas encore enregistré.",
                "Your text is back. It isn't saved yet."
            ))));
            let seen = known.with_value(|known| known.as_ref().map(|known| known.updated_at));
            match stored {
                Ok(Some(entry)) if Some(entry.updated_at) != seen => {
                    take_in(entry, false);
                }
                Ok(None) if seen.is_some() => in_trash(),
                _ => {}
            }
        } else if id.is_some() {
            match stored {
                Ok(Some(entry)) => {
                    known.set_value(Some(entry.clone()));
                    show(content(&entry));
                }
                Ok(None) => status.set(Some(Status::error(t!(
                    "Cette fiche n'existe plus.",
                    "This note no longer exists."
                )))),
                Err(err) => status.set(Some(Status::error(err))),
            }
        }
        loading.set(false);
    });

    api::on_entries_changed(move || {
        let Some(id) = entry_id.get_untracked() else {
            return;
        };
        if saving.get_untracked() || loading.get_untracked() || deleted.get_value() {
            return;
        }
        spawn_local(async move {
            let Ok(found) = api::get_entry(&id).await else {
                return;
            };
            if saving.get_untracked() || deleted.get_value() {
                return;
            }
            match found {
                Some(entry) => {
                    let seen = known.with_value(|known| known.as_ref().map(|k| k.updated_at));
                    if seen != Some(entry.updated_at) {
                        take_in(entry, false);
                    }
                }
                None => in_trash(),
            }
        });
    });

    // La liste des sources enregistrées. Celles d'une fiche neuve attendent dans la page.
    let refresh_sources = move || {
        let Some(id) = entry_id.get_untracked() else {
            return;
        };
        spawn_local(async move {
            if let Ok(found) = api::list_sources(&id).await {
                source_list.set(found);
            }
        });
    };
    refresh_sources();
    api::on_sources_changed(move || {
        // Pendant un ajout, la liste se met à jour à la fin.
        if adding.get_untracked() == 0 {
            refresh_sources();
        }
    });
    let attach_sources = move |files: Vec<SendFile>| {
        if files.is_empty() {
            return;
        }
        adding.update(|count| *count += 1);
        clear_error();
        spawn_local(async move {
            let mut problem = None;
            for file in files {
                let held = entry_id.with_untracked(Option::is_none);
                let added = match entry_id.get_untracked() {
                    Some(id) => api::add_source(&id, &file.0).await,
                    None => sources::hold(&file.0),
                };
                match added {
                    Ok(source) => source_list.update(|list| list.push(source)),
                    Err(err) => problem = Some(err),
                }
                if held {
                    mark_dirty();
                }
            }
            adding.update(|count| *count -= 1);
            refresh_sources();
            if let Some(err) = problem {
                show_status(Status::error(err));
            }
        });
    };
    let remove_source = move |id: String| {
        if viewed.with_untracked(|viewed| viewed.as_deref() == Some(&*id)) {
            viewed.set(None);
        }
        if entry_id.with_untracked(Option::is_none) {
            sources::release(&id);
            source_list.update(|list| list.retain(|source| source.id != id));
            mark_dirty();
            return;
        }
        spawn_local(async move {
            match api::remove_source(&id).await {
                Ok(()) => refresh_sources(),
                Err(err) => show_status(Status::error(err)),
            }
        });
    };
    let source_editing = Editing {
        add: Callback::new(attach_sources),
        remove: Callback::new(remove_source),
        adding,
    };
    // La langue a changé dans les Réglages : la fiche se rouvre dans la nouvelle. Pas si on y
    // perdait quelque chose : elle garde alors l'ancienne jusqu'à sa fermeture.
    api::on_language_changed(move |params| {
        let in_use = dirty.get_untracked()
            || saving.get_untracked()
            || adding.get_untracked() > 0
            || ai_busy.get_untracked()
            || !ai_messages.with_untracked(Vec::is_empty)
            || !ai_prompt.with_untracked(String::is_empty)
            || !ai_files.with_untracked(Vec::is_empty);
        if in_use {
            return;
        }
        let encode = |text: &str| String::from(js_sys::encode_uri_component(text));
        let shown = match entry_id.get_untracked() {
            Some(id) => format!("id={}", encode(&id)),
            None => format!("title={}", encode(&title_text.get_untracked())),
        };
        language::reload_at(&format!("/editor?{shown}&{params}"));
    });
    // Une capture d'écran ou un fichier collé dans le texte devient une source.
    let on_paste_source = move |event: ev::ClipboardEvent| {
        let Some(data) = event.clipboard_data() else {
            return;
        };
        let files = attachments::files(data.files());
        // Word et Excel copient aussi une image du texte : c'est le texte qu'on veut.
        let has_text = data
            .get_data("text/plain")
            .is_ok_and(|text| !text.is_empty());
        if !files.is_empty() && !has_text {
            event.prevent_default();
            attach_sources(SendFile::all(files));
        }
    };

    let save = move |close_after: bool| {
        if saving.get_untracked() || loading.get_untracked() {
            return;
        }
        // Une nouvelle fiche, une fois enregistrée, laisse la place à la barre de recherche.
        let close_after = close_after || is_new;
        saving.set(true);
        let seen = move || known.with_value(|known| known.as_ref().map(|known| known.updated_at));
        // Une question restée sans suite : rien ne se ferme.
        let stay = move || {
            if question.get_untracked().is_some() {
                question.set(None);
                spawn_local(api::stay_open());
            }
        };
        spawn_local(async move {
            let mut edits_at_save = edits.get_value();
            let mut saved = api::save_entry(&current(), seen()).await;
            // Elle a changé ailleurs, mais rien de plus que ce qui est déjà ici : on enregistre.
            while let Ok(SavedEntry::Changed(entry)) = &saved {
                if take_in(entry.clone(), true) {
                    break;
                }
                edits_at_save = edits.get_value();
                saved = api::save_entry(&current(), seen()).await;
            }
            match saved {
                Ok(SavedEntry::Saved(entry)) => {
                    known.set_value(Some(entry.clone()));
                    entry_id.set(Some(entry.id.clone()));
                    if edits.get_value() == edits_at_save {
                        dirty.set(false);
                    }
                    // Enregistrer, c'est garder ce qui a été ajouté.
                    accept();
                    // Les fichiers joints avant le premier enregistrement.
                    let mut problem = None;
                    for source in source_list.get_untracked() {
                        let Some(file) = sources::held(&source.id).filter(|_| api::in_app()) else {
                            continue;
                        };
                        match api::add_source(&entry.id, &file).await {
                            Ok(_) => sources::release(&source.id),
                            Err(err) => problem = Some(err),
                        }
                    }
                    viewed.set(None);
                    refresh_sources();
                    if let Some(err) = problem {
                        stay();
                        show_status(Status::error(err));
                    } else if close_after {
                        let _ = api::close_window().await;
                    } else {
                        question.set(None);
                        show_status(Status::ok(t!("Fiche enregistrée", "Note saved")));
                    }
                }
                // Rien n'est enregistré : on relit d'abord ce qui vient d'ailleurs.
                Ok(SavedEntry::Changed(_)) => stay(),
                Err(err) => {
                    stay();
                    show_status(Status::error(err));
                    // Sans titre, c'est lui qu'on attend.
                    if title_text.with_untracked(|title| title.trim().is_empty()) {
                        if let Some(title) = title_ref.get_untracked() {
                            let _ = title.focus();
                        }
                    }
                }
            }
            saving.set(false);
        });
    };

    let delete = move || {
        let Some(id) = entry_id.get_untracked() else {
            return;
        };
        if !confirm_delete.get_untracked() {
            confirm_delete.set(true);
            show_status(Status::ok(t!(
                "Elle ira dans la corbeille : Réglages → Fiches",
                "It will go to the trash: Settings → Notes"
            )));
            set_timeout(move || confirm_delete.set(false), Duration::from_secs(4));
            return;
        }
        deleted.set_value(true);
        spawn_local(async move {
            match api::delete_entry(&id).await {
                Ok(()) => {
                    let _ = api::close_window().await;
                }
                Err(err) => {
                    deleted.set_value(false);
                    show_status(Status::error(err));
                }
            }
        });
    };

    let leave = move || {
        spawn_local(async {
            let _ = api::close_window().await;
        });
    };
    let close = move || {
        if dirty.get_untracked() {
            question.set(Some(Leaving::Close));
        } else {
            leave();
        }
    };
    // Le bouton de la fenêtre, « Quitter DBB » et les mises à jour passent par l'app native, qui
    // attend la réponse.
    api::on_unsaved_question(move |leaving| {
        if dirty.get_untracked() {
            question.set(Some(leaving));
            spawn_local(api::unsaved_question_shown());
        } else {
            leave();
        }
    });
    let stay = move || {
        question.set(None);
        spawn_local(api::stay_open());
        if let Some(area) = body_ref.get_untracked() {
            let _ = area.focus();
        }
    };

    // La fiche a-t-elle déjà du contenu à compléter (autre que le modèle vide) ?
    let has_content = move || {
        !title_text.with_untracked(|title| title.trim().is_empty())
            || body.with_untracked(|body| {
                !body.trim().is_empty()
                    && kinds.with_untracked(|kinds| body != kinds.template(kind.get_untracked()))
            })
    };
    // La même chose, suivie : les suggestions du panneau en dépendent.
    let content_present = Memo::new(move |_| {
        !title_text.with(|title| title.trim().is_empty())
            || body.with(|body| {
                !body.trim().is_empty() && kinds.with(|kinds| body != kinds.template(kind.get()))
            })
    });

    // Première demande d'une fiche à écrire de zéro : elle existe peut-être déjà.
    let from_scratch = Memo::new(move |_| {
        let blank = body.with(|body| {
            body.trim().is_empty() || kinds.with(|kinds| body == kinds.template(kind.get()))
        });
        is_new && blank && entry_id.with(Option::is_none) && ai_messages.with(Vec::is_empty)
    });

    let focus_prompt = move || {
        request_animation_frame(move || {
            if let Some(area) = prompt_ref.get_untracked() {
                composer::fit_height(&area);
                let _ = area.focus();
            }
        });
    };

    let push_message = move |mut message: ChatMessage| {
        next_message.update_value(|id| *id += 1);
        message.id = next_message.get_value();
        ai_messages.update(|messages| messages.push(message));
    };

    let open_ai = move || {
        ai_open.set(true);
        spawn_local(async move {
            if let Ok(settings) = api::get_settings().await {
                ai_settings.set(Some(settings.ai));
            }
        });
        focus_prompt();
    };

    let switch_provider = move |provider: AiProvider| {
        spawn_local(async move {
            match api::ai_set_provider(provider).await {
                Ok(settings) => ai_settings.set(Some(settings.ai)),
                Err(err) => push_message(ChatMessage::error(err)),
            }
        });
    };

    // `check_existing` : si la fiche est à écrire de zéro, l'IA dit d'abord si elle existe déjà.
    // Pas avec un fichier joint : son sujet est dans le fichier, pas dans la demande.
    let ask = move |check_existing: bool| {
        let text = ai_prompt.get_untracked().trim().to_string();
        let files = ai_files.get_untracked();
        if ai_busy.get_untracked() || (text.is_empty() && files.is_empty()) {
            return;
        }
        let subject = (check_existing && files.is_empty() && from_scratch.get_untracked())
            .then(|| format!("{}\n{text}", title_text.get_untracked()));
        let sent = current();
        push_message(ChatMessage::user(text.clone(), files.clone()));
        ai_prompt.set(String::new());
        ai_files.set(Vec::new());
        ai_files_error.set(None);
        focus_prompt();
        let mut request = AiRequest {
            messages: ai_messages.with_untracked(|messages| {
                messages
                    .iter()
                    .filter(|message| !message.error)
                    .map(|message| AiMessage {
                        role: message.role,
                        text: message.text.clone(),
                        attachments: message.attachments.clone(),
                    })
                    .collect()
            }),
            current: has_content().then(|| EntryInput {
                id: None,
                ..sent.clone()
            }),
            known: Vec::new(),
        };
        ai_busy.set(true);
        ai_stopped.set_value(false);
        spawn_local(async move {
            if let Some(subject) = subject {
                // La recherche a échoué : l'IA écrit la fiche, sans comparer.
                request.known = api::similar_entries(&subject).await.unwrap_or_default();
            }
            let reply = if ai_stopped.get_value() {
                Ok(None)
            } else {
                api::ai_chat(&request).await
            };
            match reply {
                // Arrêtée : le message revient dans le champ, prêt à être corrigé. Ce qu'on a tapé
                // pendant qu'elle écrivait reste à la suite.
                Ok(None) => {
                    ai_messages.update(|messages| {
                        let last = messages.iter().rposition(|m| m.role == AiRole::User);
                        if let Some(last) = last {
                            messages.remove(last);
                        }
                    });
                    ai_prompt.update(|typed| {
                        let typed_since = std::mem::replace(typed, text);
                        if !typed_since.trim().is_empty() {
                            typed.push('\n');
                            typed.push_str(&typed_since);
                        }
                    });
                    ai_files.update(|pending| {
                        pending.splice(0..0, files);
                    });
                }
                Ok(Some(reply)) => {
                    let (model, by) = if reply.model == api::DEMO_MODEL {
                        (
                            t!("Mode démo", "Demo mode").to_string(),
                            t!("le mode démo", "demo mode").to_string(),
                        )
                    } else {
                        let name = reply.provider.model_name(&reply.model);
                        (name.clone(), name)
                    };
                    let cost = if reply.provider.uses_key() {
                        util::format_cost(reply.cost_usd)
                    } else {
                        t!("gratuit", "free").to_string()
                    };
                    let changed = reply.entry.is_some();
                    if let Some(entry) = reply.entry {
                        // Plusieurs modifications d'affilée : on compare toujours avec la
                        // fiche d'avant la première, pour surligner tout ce que l'IA a écrit.
                        if before.with_untracked(Option::is_none) {
                            before.set(Some(snapshot()));
                        }
                        let now = current();
                        let by_ai = EntryInput {
                            id: now.id.clone(),
                            kind: entry.kind,
                            title: entry.title,
                            body: entry.body,
                            tags: entry.tags,
                        };
                        // Ce qu'on a écrit pendant que l'IA répondait reste, à côté de ses ajouts.
                        show(if now == sent {
                            by_ai
                        } else {
                            merge_entries(&sent, &now, &by_ai, false).0
                        });
                        mark_dirty();
                        preview.set(false);
                        status.set(None);
                        let summary = tf!("Fiche modifiée par {by}", "Note edited by {by}", by);
                        added.set(Some((Added::ByAi, summary)));
                        // Les lignes écrites par l'IA s'illuminent un instant.
                        ai_flash.set(false);
                        request_animation_frame(move || ai_flash.set(true));
                        set_timeout(move || ai_flash.set(false), Duration::from_millis(900));
                    }
                    push_message(ChatMessage {
                        id: 0,
                        role: AiRole::Assistant,
                        text: reply.reply,
                        attachments: Vec::new(),
                        meta: Some(format!("{model} · {cost}")),
                        changed,
                        existing: reply.existing,
                        error: false,
                    });
                }
                Err(err) => push_message(ChatMessage::error(err)),
            }
            ai_busy.set(false);
            if ai_open.get_untracked() {
                focus_prompt();
            }
        });
    };

    let send = move || ask(true);
    let stop_ai = move || {
        ai_stopped.set_value(true);
        spawn_local(api::ai_stop());
    };

    let dictation = Dictation::new(
        ai_prompt,
        Callback::new(move |selection| composer::select(prompt_ref, selection)),
        Callback::new(move |()| send()),
    );
    // Envoyer en pleine dictée termine d'abord le texte.
    let submit = move || {
        if !dictation.stop_and_send() {
            send();
        }
    };

    let close_ai = move || {
        // Si le curseur était dans le panneau, il revient sur le bouton IA.
        let focus_inside = panel_ref.get_untracked().is_some_and(|panel| {
            util::document()
                .active_element()
                .is_some_and(|active| panel.contains(Some(&active)))
        });
        // Le micro ne reste pas ouvert derrière un panneau fermé. Ce qui a été dit reste.
        dictation.stop();
        ai_open.set(false);
        if focus_inside {
            if let Some(button) = toggle_ref.get_untracked() {
                let _ = button.focus();
            }
        }
    };

    let toggle_ai = move || {
        if ai_open.get_untracked() {
            close_ai();
        } else {
            open_ai();
        }
    };

    // Renvoie le dernier message, après une erreur ou pour créer la fiche quand même.
    let resend = move |check_existing: bool| {
        if ai_busy.get_untracked() {
            return;
        }
        let last = ai_messages.with_untracked(|messages| {
            messages
                .iter()
                .rev()
                .find(|message| message.role == AiRole::User)
                .map(|message| (message.text.clone(), message.attachments.clone()))
        });
        let Some((text, files)) = last else {
            return;
        };
        ai_messages.update(|messages| {
            while messages
                .last()
                .is_some_and(|message| message.error || message.existing.is_some())
            {
                messages.pop();
            }
            if messages
                .last()
                .is_some_and(|message| message.role == AiRole::User)
            {
                messages.pop();
            }
        });
        ai_prompt.set(text);
        ai_files.set(files);
        ask(check_existing);
    };
    let retry = move || resend(true);
    let create_anyway = move || resend(false);

    // Une nouvelle fiche à laquelle on n'a pas touché laisse la place à celle qui existe.
    let open_existing = move |id: String| {
        let untouched = !dirty.get_untracked();
        spawn_local(async move {
            let opened = if untouched {
                api::replace_editor(&id).await
            } else {
                api::open_editor(Some(&id), None).await
            };
            if let Err(err) = opened {
                push_message(ChatMessage::error(err));
            }
        });
    };

    let new_conversation = move || {
        if !ai_busy.get_untracked() {
            ai_messages.set(Vec::new());
            ai_files.set(Vec::new());
            ai_files_error.set(None);
            focus_prompt();
        }
    };

    // Joint des fichiers au prochain message (bouton +, glisser-déposer, capture collée) :
    // chacun est lu puis vérifié ; un fichier refusé n'empêche pas les autres.
    let add_files = move |files: Vec<web_sys::File>| {
        if files.is_empty() {
            return;
        }
        if !ai_open.get_untracked() {
            open_ai();
        }
        ai_files_error.set(None);
        spawn_local(async move {
            for file in files {
                let result = match attachments::read(file).await {
                    Ok(file) => ai_messages
                        .with_untracked(|messages| {
                            ai_files.with_untracked(|pending| {
                                let already: Vec<&AiAttachment> = messages
                                    .iter()
                                    .flat_map(|message| message.attachments.iter())
                                    .chain(pending.iter())
                                    .collect();
                                attachments::check_room(&already, &file)
                            })
                        })
                        .map(|()| file),
                    Err(err) => Err(err),
                };
                match result {
                    Ok(file) => ai_files.update(|pending| pending.push(file)),
                    Err(err) => ai_files_error.set(Some(err)),
                }
            }
            focus_prompt();
        });
    };
    let remove_file = move |index: usize| {
        ai_files.update(|pending| {
            if index < pending.len() {
                pending.remove(index);
            }
        });
        ai_files_error.set(None);
    };

    // Des fichiers glissés sur le panneau IA vont à la conversation ; partout ailleurs, ils
    // deviennent des sources de la fiche.
    let over_ai = move |event: &ev::DragEvent| {
        event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .and_then(|element| element.closest(".ai-panel").ok().flatten())
            .is_some()
    };
    let on_drag_enter = move |event: ev::DragEvent| {
        if attachments::carries_files(&event) {
            event.prevent_default();
            drag_depth.update_value(|depth| *depth += 1);
            dropping.set(true);
        }
    };
    let on_drag_over = move |event: ev::DragEvent| {
        if attachments::carries_files(&event) {
            event.prevent_default();
            let on_ai = over_ai(&event);
            if dropping_on_ai.get_untracked() != on_ai {
                dropping_on_ai.set(on_ai);
            }
        }
    };
    let on_drag_leave = move |_: ev::DragEvent| {
        drag_depth.update_value(|depth| *depth -= 1);
        if drag_depth.get_value() <= 0 {
            drag_depth.set_value(0);
            dropping.set(false);
        }
    };
    let on_drop = move |event: ev::DragEvent| {
        drag_depth.set_value(0);
        dropping.set(false);
        if attachments::carries_files(&event) {
            event.prevent_default();
            let files =
                attachments::files(event.data_transfer().and_then(|transfer| transfer.files()));
            if over_ai(&event) {
                add_files(files);
            } else {
                attach_sources(SendFile::all(files));
            }
        }
    };

    // La conversation reste calée sur le dernier message.
    Effect::new(move |_| {
        ai_open.track();
        ai_messages.track();
        ai_busy.track();
        request_animation_frame(move || {
            if let Some(chat) = chat_ref.get_untracked() {
                chat.set_scroll_top(chat.scroll_height());
            }
        });
    });

    // Annuler : la fiche revient à son état d'avant.
    let undo = move || {
        if let Some(before) = before.get_untracked() {
            title_text.set(before.title);
            kind.set(before.kind);
            tags.set(before.tags);
            body.set(before.body);
            mark_dirty();
        }
        let by_ai = added.with_untracked(|added| matches!(added, Some((Added::ByAi, _))));
        accept();
        show_status(Status::ok(if by_ai {
            t!("Modifications de l'IA annulées", "AI changes undone")
        } else {
            t!("Ta version est revenue", "Your version is back")
        }));
    };

    // Lignes écrites par l'IA, recalculées à chaque frappe tant qu'on ne les a pas gardées.
    let changed = Memo::new(move |_| {
        before.with(|before| {
            before
                .as_ref()
                .map(|before| body.with(|current| diff::changed_lines(&before.body, current)))
        })
    });
    let title_touched = move || {
        before.with(|before| {
            before
                .as_ref()
                .is_some_and(|before| title_text.with(|title| title.trim() != before.title.trim()))
        })
    };
    let tags_touched = move || {
        before.with(|before| {
            before.as_ref().is_some_and(|before| {
                tags.with(|tags| parse_tags(tags) != parse_tags(&before.tags))
            })
        })
    };

    // Le fond surligné défile avec le texte.
    let sync_backdrop = move || {
        if let (Some(area), Some(backdrop)) =
            (body_ref.get_untracked(), backdrop_ref.get_untracked())
        {
            backdrop.set_scroll_top(area.scroll_top());
        }
    };
    Effect::new(move |_| {
        changed.track();
        request_animation_frame(sync_backdrop);
    });

    // ---------------------------------------------------------------------------------
    // Séparateur entre la fiche et le panneau IA
    // ---------------------------------------------------------------------------------

    // Le texte garde toujours de la place, même dans une fenêtre étroite.
    let clamp_width = move |width: f64| {
        let total = main_ref
            .get_untracked()
            .map(|main| main.client_width() as f64)
            .unwrap_or(1080.0);
        let max = (total - TEXT_MIN).clamp(PANEL_MIN, PANEL_MAX);
        width.clamp(PANEL_MIN, max)
    };
    let remember_width = move || {
        util::local_set(
            PANEL_WIDTH_KEY,
            &panel_width.get_untracked().round().to_string(),
        );
    };
    let on_split_down = move |event: ev::PointerEvent| {
        if event.button() != 0 {
            return;
        }
        event.prevent_default();
        if let Some(handle) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        {
            let _ = handle.set_pointer_capture(event.pointer_id());
        }
        drag_start.set_value(Some((event.client_x() as f64, panel_width.get_untracked())));
        resizing.set(true);
    };
    let on_split_move = move |event: ev::PointerEvent| {
        if let Some((start_x, start_width)) = drag_start.get_value() {
            // Vers la gauche, le panneau s'élargit.
            panel_width.set(clamp_width(start_width + start_x - event.client_x() as f64));
        }
    };
    let on_split_up = move |_: ev::PointerEvent| {
        if drag_start.get_value().is_some() {
            drag_start.set_value(None);
            resizing.set(false);
            remember_width();
        }
    };
    let on_split_key = move |event: ev::KeyboardEvent| {
        let width = panel_width.get_untracked();
        let next = match event.key().as_str() {
            "ArrowLeft" => width + PANEL_STEP,
            "ArrowRight" => width - PANEL_STEP,
            "Home" => PANEL_MIN,
            "End" => PANEL_MAX,
            _ => return,
        };
        event.prevent_default();
        panel_width.set(clamp_width(next));
        remember_width();
    };
    let on_split_reset = move |_| {
        panel_width.set(clamp_width(PANEL_DEFAULT));
        remember_width();
    };
    // Fenêtre rétrécie : le panneau laisse toujours de la place au texte.
    let _ = window_event_listener(ev::resize, move |_| {
        if ai_open.get_untracked() {
            panel_width.set(clamp_width(panel_width.get_untracked()));
        }
    });

    let _ = window_event_listener(ev::keydown, move |event| {
        if sources::viewer_key(&event, source_list, viewed) {
            return;
        }
        // La question a ses propres touches.
        if event.is_composing() || question.get_untracked().is_some() {
            return;
        }
        let primary = util::primary_modifier(&event);
        let key = util::shortcut_key(&event);
        // Tant que le panneau IA est ouvert, ⌘↵ envoie le message et Échap le ferme.
        if ai_open.get_untracked() {
            if primary && key == "Enter" {
                event.prevent_default();
                submit();
                return;
            }
            if key == "Escape" {
                event.prevent_default();
                // En pleine dictée, ou pendant que l'IA écrit, Échap ne fait que l'arrêter.
                if !dictation.stop() {
                    if ai_busy.get_untracked() {
                        stop_ai();
                    } else {
                        close_ai();
                    }
                }
                return;
            }
        }
        if primary && event.shift_key() && key == "m" && dictation.can_toggle() {
            event.prevent_default();
            if !ai_open.get_untracked() {
                open_ai();
            }
            dictation.toggle(composer::selection(prompt_ref));
        } else if primary && key == "j" {
            event.prevent_default();
            toggle_ai();
        } else if primary && key == "s" {
            event.prevent_default();
            save(false);
        } else if primary && key == "Enter" {
            event.prevent_default();
            save(true);
        } else if primary && key == "p" {
            event.prevent_default();
            preview.update(|shown| *shown = !*shown);
        } else if key == "Escape" {
            event.prevent_default();
            close();
        }
    });

    let on_text_key = move |event: ev::KeyboardEvent| {
        let other = event.ctrl_key() || event.alt_key() || event.meta_key();
        if event.key() != "Tab" || other || event.is_composing() {
            return;
        }
        let moved = body_ref
            .get_untracked()
            .is_some_and(|area| indent::on_tab(&area, event.shift_key()));
        if moved {
            event.prevent_default();
        }
    };

    let on_preview_click = move |event: ev::MouseEvent| match markdown::click_action(&event) {
        Some(ClickAction::Copy(index)) => {
            let code =
                body.with_untracked(|body| markdown::render(body).code_blocks.get(index).cloned());
            if let Some(code) = code {
                spawn_local(async move {
                    match api::copy_text(&code).await {
                        Ok(()) => show_status(Status::ok(t!(
                            "Copié dans le presse-papiers",
                            "Copied to the clipboard"
                        ))),
                        Err(err) => show_status(Status::error(err)),
                    }
                });
            }
        }
        Some(ClickAction::OpenTerminal(index)) => {
            let command = body.with_untracked(|body| {
                markdown::render(body)
                    .commands
                    .get(index)
                    .cloned()
                    .flatten()
            });
            if let Some(command) = command {
                spawn_local(async move {
                    let status = match api::open_terminal(&command).await {
                        Ok(TerminalOpened::Typed) => Status::ok(t!(
                            "Commande écrite dans le terminal : Entrée pour la lancer",
                            "Command typed in the terminal: press Enter to run it"
                        )),
                        Ok(TerminalOpened::Copied) => Status::ok(t!(
                            "Terminal ouvert : colle la commande",
                            "Terminal open: paste the command"
                        )),
                        Err(err) => Status::error(err),
                    };
                    show_status(status);
                });
            }
        }
        Some(ClickAction::OpenLink(url)) => spawn_local(async move {
            if let Err(err) = api::open_url(&url).await {
                show_status(Status::error(err));
            }
        }),
        None => {}
    };

    let mod_key = util::mod_key();
    let chat = AiChat {
        message: Message {
            text: ai_prompt,
            area: prompt_ref,
            busy: ai_busy,
            files: ai_files,
            files_error: ai_files_error,
            dictation,
            width: panel_width,
        },
        settings: ai_settings,
        messages: ai_messages,
        chat_ref,
        content_present,
        from_scratch,
        kinds,
    };
    let actions = AiActions {
        send,
        submit,
        stop: stop_ai,
        retry,
        create_anyway,
        open_existing,
        new_conversation,
        switch_provider,
        close: close_ai,
        attach: add_files,
        remove_file,
    };

    view! {
        <main
            class="editor"
            class:ai-flash=move || ai_flash.get()
            aria-busy=move || loading.get().to_string()
            on:dragenter=on_drag_enter
            on:dragover=on_drag_over
            on:dragleave=on_drag_leave
            on:drop=on_drop
        >
            {move || dropping.get().then(|| view! {
                <div class="drop-hint" aria-hidden="true">
                    <p>
                        {move || if dropping_on_ai.get() {
                            t!(
                                "Dépose tes fichiers : ils seront joints à la conversation avec l'IA",
                                "Drop your files: they'll be attached to the conversation with the AI"
                            )
                        } else {
                            t!(
                                "Dépose tes fichiers : ils seront ajoutés aux sources de la fiche",
                                "Drop your files: they'll be added to the note's sources"
                            )
                        }}
                    </p>
                </div>
            })}
            // Sur Mac : la bande du haut (titre, boutons de la fenêtre), par laquelle on déplace
            // la fenêtre, et le contenu dessous. Sur le vrai verre, ce sont une capsule et un
            // panneau qui flottent, comme la barre de recherche.
            <div class="glass-capsule" data-glass="top-stretch" data-tauri-drag-region></div>
            <div class="glass-panel" data-glass="fill" aria-hidden="true"></div>
            {(!api::in_app()).then(|| view! { <p class="demo-banner">{t!(
                "Mode démo : rien n'est enregistré.",
                "Demo mode: nothing is saved."
            )}</p> })}
            <header class="editor-head">
                <label for="title" class="sr-only">{t!("Titre de la fiche", "Note title")}</label>
                <input
                    id="title"
                    node_ref=title_ref
                    class="title-input"
                    class:ai-touched=title_touched
                    type="text"
                    placeholder=t!("Titre de la fiche", "Note title")
                    autocomplete="off"
                    // Sinon macOS change les guillemets et les tirets d'une commande.
                    spellcheck="false"
                    prop:value=move || title_text.get()
                    on:input=move |event| {
                        title_text.set(event_target_value(&event));
                        clear_error();
                        mark_dirty();
                    }
                />
                <div class="editor-meta">
                    <fieldset class="segmented">
                        <legend class="sr-only">{t!("Type de fiche", "Note type")}</legend>
                        <For each=move || kinds.with(Kinds::ordered) key=|option| *option let:option>
                            <button
                                type="button"
                                class="segment"
                                class:active=move || kind.get() == option
                                aria-pressed=move || (kind.get() == option).to_string()
                                on:click=move |_| change_kind(option)
                            >
                                {move || kinds.with(|kinds| kinds.label(option).to_string())}
                            </button>
                        </For>
                    </fieldset>
                    <div class="tags-field">
                        <label for="tags">{t!("Tags", "Tags")}</label>
                        <input
                            id="tags"
                            class:ai-touched=tags_touched
                            type="text"
                            placeholder=t!("docker, réseau, linux", "docker, network, linux")
                            autocomplete="off"
                            spellcheck="false"
                            autocapitalize="none"
                            prop:value=move || tags.get()
                            on:input=move |event| {
                                tags.set(event_target_value(&event));
                                mark_dirty();
                            }
                        />
                    </div>
                </div>
            </header>

            <div class="editor-toolbar">
                <div class="segmented small" role="group" aria-label=t!("Mode d'affichage", "Display mode")>
                    <button
                        type="button"
                        class="segment"
                        class:active=move || !preview.get()
                        aria-pressed=move || (!preview.get()).to_string()
                        on:click=move |_| preview.set(false)
                    >
                        {t!("Écrire", "Write")}
                    </button>
                    <button
                        type="button"
                        class="segment"
                        class:active=move || preview.get()
                        aria-pressed=move || preview.get().to_string()
                        on:click=move |_| preview.set(true)
                    >
                        {t!("Aperçu", "Preview")}
                    </button>
                </div>
                <p class="hint">{t!(
                    "Markdown : ## Titre · **gras** · `code` · ```bloc de code``` · - liste",
                    "Markdown: ## Heading · **bold** · `code` · ```code block``` · - list"
                )}</p>
                <button
                    type="button"
                    node_ref=toggle_ref
                    class="ai-toggle"
                    class:open=move || ai_open.get()
                    class:busy=move || ai_busy.get()
                    aria-expanded=move || ai_open.get().to_string()
                    aria-controls="ai-panel"
                    title=tf!("Assistant IA ({mod_key} J)", "AI assistant ({mod_key} J)", mod_key)
                    on:click=move |_| toggle_ai()
                >
                    {sparkle("", ai_busy)}
                    <span>{t!("IA", "AI")}</span>
                    <kbd>{mod_key}" J"</kbd>
                </button>
            </div>

            <div
                class="editor-main"
                node_ref=main_ref
                class:ai-open=move || ai_open.get()
                class:resizing=move || resizing.get()
                style=move || format!("--ai-width: {}px", panel_width.get())
            >
                <div class="editor-body" class:viewing=move || viewed.with(Option::is_some)>
                    <div class="editor-text">
                    {move || {
                        if preview.get() {
                            let html = body.with(|body| markdown::render(body).html);
                            view! { <div class="markdown editor-preview" inner_html=html on:click=on_preview_click></div> }
                                .into_any()
                        } else {
                            view! {
                                <div class="body-wrap">
                                    {move || {
                                        changed.get().map(|marks| {
                                            let lines: Vec<String> = body.with(|text| text.split('\n').map(str::to_string).collect());
                                            view! {
                                                <div class="body-backdrop" node_ref=backdrop_ref aria-hidden="true">
                                                    {lines
                                                        .into_iter()
                                                        .zip(marks)
                                                        .map(|(line, by_ai)| {
                                                            let text = if line.is_empty() { "\u{200b}".to_string() } else { line };
                                                            view! { <div class="backdrop-line" class:ai=by_ai>{text}</div> }
                                                        })
                                                        .collect_view()}
                                                </div>
                                            }
                                        })
                                    }}
                                    <textarea
                                        node_ref=body_ref
                                        class="body-input"
                                        class:with-backdrop=move || changed.with(Option::is_some)
                                        aria-label=t!(
                                            "Contenu de la fiche, en Markdown",
                                            "Note content, in Markdown"
                                        )
                                        spellcheck="false"
                                        prop:value=move || body.get()
                                        on:scroll=move |_| sync_backdrop()
                                        on:keydown=on_text_key
                                        on:paste=on_paste_source
                                        on:input=move |event| {
                                            body.set(event_target_value(&event));
                                            mark_dirty();
                                        }
                                    ></textarea>
                                </div>
                            }
                                .into_any()
                        }
                    }}
                    </div>
                    <Show when=move || viewed.with(Option::is_some)>
                        <SourceViewer list=source_list viewed=viewed />
                    </Show>
                    <SourceStrip list=source_list viewed=viewed editing=source_editing />
                </div>

                <div
                    class="ai-splitter"
                    role="separator"
                    aria-orientation="vertical"
                    aria-label=t!("Largeur de l'assistant IA", "Width of the AI assistant")
                    aria-controls="ai-panel"
                    aria-valuemin=PANEL_MIN
                    aria-valuemax=PANEL_MAX
                    aria-valuenow=move || panel_width.get().round()
                    title=t!(
                        "Faire glisser pour régler la largeur (double-clic : largeur par défaut)",
                        "Drag to set the width (double-click: default width)"
                    )
                    tabindex=move || if ai_open.get() { "0" } else { "-1" }
                    on:pointerdown=on_split_down
                    on:pointermove=on_split_move
                    on:pointerup=on_split_up
                    on:pointercancel=on_split_up
                    on:keydown=on_split_key
                    on:dblclick=on_split_reset
                ></div>

                <aside
                    id="ai-panel"
                    node_ref=panel_ref
                    class="ai-panel"
                    class:busy=move || ai_busy.get()
                    aria-label=t!("Assistant IA", "AI assistant")
                    aria-hidden=move || (!ai_open.get()).to_string()
                    inert=move || !ai_open.get()
                >
                    // Largeur fixe : le contenu glisse sans se recomposer pendant l'ouverture.
                    <div class="ai-panel-inner">{ai_panel(chat, actions)}</div>
                </aside>
            </div>

            <footer class="editor-foot">
                {move || match added.get() {
                    Some((_, summary)) => view! {
                        <div class="ai-review" role="status">
                            <span class="ai-review-mark" aria-hidden="true"></span>
                            <span class="ai-review-text">{summary}{t!(
                                " · ajouts surlignés",
                                " · additions highlighted"
                            )}</span>
                            <button type="button" class="button small" on:click=move |_| undo()>{t!(
                                "Annuler",
                                "Undo"
                            )}</button>
                            <button type="button" class="button small" on:click=move |_| accept()>{t!(
                                "Garder",
                                "Keep"
                            )}</button>
                        </div>
                    }
                        .into_any(),
                    None => view! {
                        <p class="status" class:error=move || status.with(|s| s.as_ref().is_some_and(|s| s.is_error)) role="status" aria-live="polite">
                            {move || status.get().map(|status| status.message)}
                        </p>
                    }
                        .into_any(),
                }}
                <div class="actions">
                    {move || {
                        entry_id.get().is_some().then(|| view! {
                            <button type="button" class="button danger" on:click=move |_| delete()>
                                {move || if confirm_delete.get() { t!(
                                    "Confirmer la suppression",
                                    "Confirm deletion"
                                ) } else { t!("Supprimer", "Delete") }}
                            </button>
                        })
                    }}
                    <button type="button" class="button" on:click=move |_| close()>{t!(
                        "Fermer",
                        "Close"
                    )}</button>
                    <button type="button" class="button primary" disabled=move || saving.get() on:click=move |_| save(false)>
                        {t!("Enregistrer", "Save")} <kbd>{mod_key}" S"</kbd>
                    </button>
                </div>
            </footer>

            {move || question.get().map(|leaving| leaving_question(
                leaving,
                saving,
                move || save(true),
                leave,
                stay,
            ))}
        </main>
    }
}

/// Les signaux de la conversation avec l'IA.
#[derive(Clone, Copy)]
struct AiChat {
    /// Le prochain message.
    message: Message,
    settings: RwSignal<Option<AiSettings>>,
    messages: RwSignal<Vec<ChatMessage>>,
    chat_ref: NodeRef<leptos::html::Div>,
    content_present: Memo<bool>,
    /// La prochaine demande sera comparée aux fiches existantes.
    from_scratch: Memo<bool>,
    kinds: RwSignal<Kinds>,
}

/// Ce que les boutons du panneau déclenchent.
#[derive(Clone, Copy)]
struct AiActions<Send, Submit, Stop, Retry, Create, Open, Reset, Switch, Close, Attach, Remove> {
    send: Send,
    /// Envoie aussi, en terminant d'abord la dictée en cours.
    submit: Submit,
    /// Arrête l'IA avant sa réponse.
    stop: Stop,
    retry: Retry,
    create_anyway: Create,
    open_existing: Open,
    new_conversation: Reset,
    switch_provider: Switch,
    close: Close,
    attach: Attach,
    remove_file: Remove,
}

/// Une suggestion du panneau vide : envoyée telle quelle, ou à compléter.
struct Suggestion {
    label: Text,
    text: Text,
    send: bool,
}

const SUGGESTIONS_FOR_ENTRY: [Suggestion; 4] = [
    Suggestion {
        label: Text::new("Ajoute la cause", "Add the cause"),
        text: Text::new(
            "Ajoute la cause du problème.",
            "Add the cause of the problem.",
        ),
        send: true,
    },
    Suggestion {
        label: Text::new("Rends-la plus courte", "Make it shorter"),
        text: Text::new(
            "Rends la fiche plus courte, sans perdre d'information utile.",
            "Make the note shorter, without losing useful information.",
        ),
        send: true,
    },
    Suggestion {
        label: Text::new("Corrige les fautes", "Fix the typos"),
        text: Text::new(
            "Corrige les fautes d'orthographe et de grammaire.",
            "Fix the spelling and grammar mistakes.",
        ),
        send: true,
    },
    Suggestion {
        label: Text::new("Explique les commandes", "Explain the commands"),
        text: Text::new(
            "Explique en une phrase ce que fait chaque commande de la fiche.",
            "Explain in one sentence what each command in the note does.",
        ),
        send: true,
    },
];

const SUGGESTIONS_FOR_BLANK: [Suggestion; 3] = [
    Suggestion {
        label: Text::new("Un message d'erreur…", "An error message…"),
        text: Text::new(
            "Voici le message d'erreur : ",
            "Here is the error message: ",
        ),
        send: false,
    },
    Suggestion {
        label: Text::new("Une commande…", "A command…"),
        text: Text::new("Une fiche pour la commande ", "A note for the command "),
        send: false,
    },
    Suggestion {
        label: Text::new("Un cours à résumer…", "A lesson to summarize…"),
        text: Text::new("Résume ce cours : ", "Summarize this lesson: "),
        send: false,
    },
];

/// Le panneau de l'assistant : en-tête, conversation, puis le champ du message.
fn ai_panel(
    chat: AiChat,
    actions: AiActions<
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn(String) + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn(AiProvider) + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn(Vec<web_sys::File>) + Copy + Send + Sync + 'static,
        impl Fn(usize) + Copy + Send + Sync + 'static,
    >,
) -> impl IntoView {
    let AiChat {
        message,
        settings,
        messages,
        chat_ref,
        content_present,
        from_scratch,
        kinds,
    } = chat;
    let AiActions {
        send,
        submit,
        stop,
        retry,
        create_anyway,
        open_existing,
        new_conversation,
        switch_provider,
        close,
        attach,
        remove_file,
    } = actions;
    let (prompt, busy) = (message.text, message.busy);
    let mod_key = util::mod_key();
    let provider = move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.provider)
                .unwrap_or_default()
        })
    };
    let model_line = move || {
        settings
            .get()
            .map(|settings| {
                let provider = settings.provider;
                let id = &settings.get(provider).model;
                match AiModel::find(provider, id) {
                    Some(model) => {
                        format!("{} · ≈ {}", model.name, util::typical_draft_cost(&model))
                    }
                    None if id.is_empty() => String::new(),
                    None => tf!(
                        "{model} · gratuit",
                        "{model} · free",
                        model = provider.model_name(id)
                    ),
                }
            })
            .unwrap_or_default()
    };
    // Sans sa clé (ou son modèle local), un fournisseur ne peut pas répondre.
    let to_set_up = move |provider: AiProvider| {
        api::in_app()
            && settings.with(|settings| {
                settings
                    .as_ref()
                    .is_some_and(|settings| !settings.ready(provider))
            })
    };
    let note = move || {
        let ai = settings.get().unwrap_or_default();
        match ai.provider {
            AiProvider::Ollama if ai.ollama_is_local() => t!(
                "Traité sur ton ordinateur : rien ne part sur internet.",
                "Processed on your computer: nothing is sent over the internet."
            )
            .to_string(),
            AiProvider::Ollama => tf!(
                "Envoyé à ton serveur Ollama ({address}).",
                "Sent to your Ollama server ({address}).",
                address = ai.ollama_url
            ),
            provider => {
                let with = if from_scratch.get() {
                    t!(
                        ", avec un aperçu de tes fiches les plus proches",
                        ", with a glimpse of your most similar notes"
                    )
                } else {
                    ""
                };
                tf!(
                    "Envoyé à {company}{with} : n'y mets pas de secrets.",
                    "Sent to {company}{with}: don't include any secrets.",
                    company = provider.company(),
                    with
                )
            }
        }
    };
    let open_settings = move |_| {
        spawn_local(async {
            let _ = api::open_settings(Some("ai")).await;
        })
    };
    let placeholder = move || {
        if !messages.with(Vec::is_empty) {
            t!(
                "Réponds, ou demande une autre modification…",
                "Reply, or ask for another change…"
            )
        } else if content_present.get() {
            t!(
                "Dis ce qu'il faut changer, ou pose une question…",
                "Say what to change, or ask a question…"
            )
        } else {
            t!(
                "Colle tes notes ou un message d'erreur, ou décris la fiche…",
                "Paste your notes or an error message, or describe the note…"
            )
        }
    };
    let keys_hint = if util::is_mac() {
        t!("↵ envoyer · ⇧↵ nouvelle ligne", "↵ send · ⇧↵ new line")
    } else {
        t!(
            "Entrée : envoyer · Maj+Entrée : nouvelle ligne",
            "Enter: send · Shift+Enter: new line"
        )
    };
    let use_suggestion = move |suggestion: &'static Suggestion| {
        prompt.set(suggestion.text.get().to_string());
        if suggestion.send {
            send();
            return;
        }
        // À compléter : curseur à la fin du texte.
        request_animation_frame(move || {
            if let Some(area) = message.area.get_untracked() {
                composer::fit_height(&area);
            }
        });
        let end = suggestion.text.get().encode_utf16().count() as u32;
        composer::select(message.area, (end, end));
    };

    view! {
        <header class="ai-head">
            <h2 class="ai-title">
                {sparkle("", busy)}
                {t!("Assistant", "Assistant")}
            </h2>
            <div class="ai-head-actions">
                <button
                    type="button"
                    class="icon-button small"
                    title=t!("Nouvelle conversation", "New conversation")
                    aria-label=t!("Nouvelle conversation", "New conversation")
                    disabled=move || busy.get() || messages.with(Vec::is_empty)
                    on:click=move |_| new_conversation()
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3" />
                        <path d="M4.5 4.5v4h4" />
                    </svg>
                </button>
                <button
                    type="button"
                    class="icon-button small"
                    title=tf!("Fermer ({mod_key} J)", "Close ({mod_key} J)", mod_key)
                    aria-label=t!("Fermer l'assistant", "Close the assistant")
                    on:click=move |_| close()
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M6 6l12 12M18 6L6 18" />
                    </svg>
                </button>
            </div>
        </header>
        <div class="ai-subhead">
            {provider_menu(settings, busy, to_set_up, switch_provider)}
            <span class="ai-model" title=t!(
                "Modèle choisi dans les Réglages, et coût estimé d'un message",
                "The model chosen in Settings, and the estimated cost of a message"
            )>{model_line}</span>
        </div>
        <div class="ai-progress" aria-hidden="true"></div>
        {move || {
            let current = provider();
            to_set_up(current).then(|| view! {
                <p class="ai-warning">
                    {if current.uses_key() {
                        tf!(
                            "Ajoute ta clé d'API {provider} dans les Réglages.",
                            "Add your {provider} API key in Settings.",
                            provider = current.label()
                        )
                    } else {
                        t!(
                            "Choisis un modèle Ollama dans les Réglages.",
                            "Choose an Ollama model in Settings."
                        ).to_string()
                    }}
                    <button type="button" class="button small" on:click=open_settings>{t!(
                        "Réglages",
                        "Settings"
                    )}</button>
                </p>
            })
        }}
        <div class="ai-chat" node_ref=chat_ref role="log" aria-label=t!("Messages", "Messages")>
            {move || {
                messages.with(Vec::is_empty).then(|| {
                    let filled = content_present.get();
                    let suggestions: &'static [Suggestion] = if filled {
                        &SUGGESTIONS_FOR_ENTRY
                    } else {
                        &SUGGESTIONS_FOR_BLANK
                    };
                    view! {
                        <div class="ai-empty">
                            {sparkle("ai-empty-icon", busy)}
                            <p class="ai-empty-title">
                                {if filled { t!(
                                    "Que faut-il changer ?",
                                    "What should change?"
                                ) } else { t!("Que veux-tu noter ?", "What do you want to note down?") }}
                            </p>
                            <p class="ai-empty-text">
                                {t!(
                                    "L'IA lit la fiche et garde le fil de la conversation tant qu'elle est ouverte. Ce qu'elle modifie est surligné.",
                                    "The AI reads the note and follows the conversation as long as the note is open. What it changes is highlighted."
                                )}
                            </p>
                            <div class="ai-suggestions">
                                {suggestions
                                    .iter()
                                    .map(|suggestion| {
                                        view! {
                                            <button
                                                type="button"
                                                class="chip"
                                                disabled=move || busy.get() || message.dictation.is_on()
                                                on:click=move |_| use_suggestion(suggestion)
                                            >
                                                {suggestion.label.get()}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        </div>
                    }
                })
            }}
            <For
                each=move || messages.get()
                key=|message| message.id
                children=move |message| {
                    chat_bubble(message, messages, kinds, retry, create_anyway, open_existing)
                }
            />
            {move || {
                busy.get().then(|| view! {
                    <div class="ai-msg assistant ai-typing" role="status">
                        <span class="sr-only">{t!("L'IA écrit…", "The AI is writing…")}</span>
                        <i></i><i></i><i></i>
                    </div>
                })
            }}
        </div>
        {composer(message, placeholder, submit, stop, attach, remove_file)}
        <p class="ai-note">
            {note}
            <span>{keys_hint}</span>
        </p>
    }
}

/// Un message de la conversation.
fn chat_bubble(
    message: ChatMessage,
    messages: RwSignal<Vec<ChatMessage>>,
    kinds: RwSignal<Kinds>,
    retry: impl Fn() + Copy + Send + Sync + 'static,
    create_anyway: impl Fn() + Copy + Send + Sync + 'static,
    open_existing: impl Fn(String) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let id = message.id;
    let is_last = move || messages.with(|all| all.last().is_some_and(|last| last.id == id));
    let ChatMessage {
        role,
        text,
        attachments: files,
        meta,
        changed,
        existing,
        error,
        ..
    } = message;
    let from_user = role == AiRole::User;
    let text = match &existing {
        // Son titre est montré juste dessous.
        Some(_) => t!("Tu as déjà cette fiche :", "You already have this note:").to_string(),
        None if from_user => shortened(&text),
        None => text,
    };
    view! {
        <div class="ai-msg" class:user=from_user class:assistant=!from_user class:error=error>
            <span class="sr-only">{if from_user { t!("Toi : ", "You: ") } else { t!("IA : ", "AI: ") }}</span>
            {(!files.is_empty()).then(|| view! {
                <ul class="ai-files" aria-label=t!("Fichiers joints", "Attached files")>
                    {files.into_iter().map(|file| attachments::chip(file, None, |_| {})).collect_view()}
                </ul>
            })}
            {(!text.is_empty()).then(|| view! { <p class="ai-msg-text">{text}</p> })}
            {existing.map(|known| existing_entry(known, kinds, create_anyway, open_existing))}
            {meta.map(|meta| view! {
                <p class="ai-msg-meta">
                    {changed.then(|| view! { <span class="ai-changed">{t!(
                        "Fiche modifiée",
                        "Note edited"
                    )}</span> " · " })}
                    {meta}
                </p>
            })}
            // C'est le dernier message qui repart : pas de bouton sous une erreur plus ancienne.
            {move || (error && is_last()).then(|| view! {
                <button type="button" class="link-button" on:click=move |_| retry()>{t!(
                    "Réessayer",
                    "Try again"
                )}</button>
            })}
        </div>
    }
}

/// La fiche demandée, qui existe déjà : l'ouvrir, ou en créer une autre quand même.
fn existing_entry(
    known: KnownEntry,
    kinds: RwSignal<Kinds>,
    create_anyway: impl Fn() + Copy + Send + Sync + 'static,
    open_existing: impl Fn(String) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let KnownEntry {
        id, kind, title, ..
    } = known;
    view! {
        <p class="ai-existing">
            <span
                class=format!("kind kind-{}", kind.as_str())
                style=move || kinds.with(|kinds| color_style(kinds, kind))
            >
                {move || kinds.with(|kinds| kinds.short_label(kind).to_string())}
            </span>
            <span class="ai-existing-title">{title}</span>
        </p>
        <div class="ai-existing-actions">
            <button type="button" class="button small primary" on:click=move |_| open_existing(id.clone())>
                {t!("Ouvrir la fiche", "Open the note")}
            </button>
            <button type="button" class="button small ai-create-anyway" on:click=move |_| create_anyway()>
                {t!("Créer quand même", "Create it anyway")}
            </button>
        </div>
    }
}

/// Les longs textes collés (journaux, sorties de commande) sont abrégés dans la bulle ; ils
/// sont envoyés en entier.
fn shortened(text: &str) -> String {
    const MAX_LINES: usize = 10;
    const MAX_CHARS: usize = 600;
    let mut lines = text.lines();
    let mut shown: String = lines
        .by_ref()
        .take(MAX_LINES)
        .collect::<Vec<_>>()
        .join("\n");
    let mut cut = lines.next().is_some();
    if shown.chars().count() > MAX_CHARS {
        shown = shown.chars().take(MAX_CHARS).collect();
        cut = true;
    }
    if cut {
        shown.push_str(" […]");
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_pasted_text_is_shortened_in_the_bubble() {
        assert_eq!(shortened("ajoute la cause"), "ajoute la cause");
        let log: String = (1..=30).map(|i| format!("ligne {i}\n")).collect();
        let shown = shortened(&log);
        assert!(shown.starts_with("ligne 1\nligne 2"));
        assert!(shown.contains("ligne 10"));
        assert!(!shown.contains("ligne 11"));
        assert!(shown.ends_with(" […]"));
        assert!(shortened(&"x".repeat(2_000)).chars().count() < 610);
    }

    #[test]
    fn suggestions_either_send_or_wait_for_more_text() {
        for lang in dbb_types::Lang::ALL {
            dbb_types::with_lang(lang, || {
                assert!(SUGGESTIONS_FOR_ENTRY
                    .iter()
                    .all(|s| s.send && s.text.get().ends_with('.')));
                assert!(SUGGESTIONS_FOR_BLANK
                    .iter()
                    .all(|s| !s.send && s.text.get().ends_with(' ')));
            });
        }
    }
}
