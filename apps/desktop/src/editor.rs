//! L'éditeur de fiche : titre, type, tags, contenu en Markdown avec aperçu, et un bouton
//! IA qui ouvre une petite conversation avec Claude ou ChatGPT. L'IA rédige ou modifie la
//! fiche, et ce qu'elle a écrit est surligné jusqu'à ce qu'on le garde ou l'annule.

use std::time::Duration;

use dbb_types::{
    parse_tags, AiMessage, AiModel, AiProvider, AiRequest, AiRole, AiSettings, EntryInput,
    EntryKind,
};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::markdown::{self, ClickAction};
use crate::{api, diff, util};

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

/// La fiche juste avant le passage de l'IA : sert à surligner ce qu'elle a écrit et à
/// tout annuler.
#[derive(Clone, PartialEq)]
struct BeforeAi {
    title: String,
    kind: EntryKind,
    tags: String,
    body: String,
}

/// Un message de la conversation avec l'IA, tel qu'affiché dans la bulle.
#[derive(Clone, PartialEq)]
struct ChatMessage {
    role: AiRole,
    text: String,
    /// Sous une réponse de l'IA : le modèle et le coût.
    meta: Option<String>,
    /// La réponse a modifié la fiche.
    changed: bool,
    /// Erreur affichée dans la conversation, jamais renvoyée à l'IA.
    error: bool,
}

impl ChatMessage {
    fn user(text: String) -> Self {
        Self {
            role: AiRole::User,
            text,
            meta: None,
            changed: false,
            error: false,
        }
    }

    fn error(text: String) -> Self {
        Self {
            role: AiRole::Assistant,
            text,
            meta: None,
            changed: false,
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
    let loading = RwSignal::new(!is_new);
    let preview = RwSignal::new(false);
    let dirty = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let status = RwSignal::new(None::<Status>);
    let confirm_delete = RwSignal::new(false);
    let confirm_close = RwSignal::new(false);
    // Compte les modifications, pour savoir si on a retapé pendant un enregistrement.
    let edits = StoredValue::new(0u64);
    let title_ref = NodeRef::<leptos::html::Input>::new();
    let body_ref = NodeRef::<leptos::html::Textarea>::new();

    // Bouton IA : une petite conversation, gardée tant que la fiche est ouverte.
    let ai_open = RwSignal::new(false);
    let ai_prompt = RwSignal::new(String::new());
    let ai_busy = RwSignal::new(false);
    let ai_settings = RwSignal::new(None::<AiSettings>);
    let ai_messages = RwSignal::new(Vec::<ChatMessage>::new());
    let before_ai = RwSignal::new(None::<BeforeAi>);
    let ai_summary = RwSignal::new(None::<String>);
    let prompt_ref = NodeRef::<leptos::html::Textarea>::new();
    let chat_ref = NodeRef::<leptos::html::Div>::new();
    let backdrop_ref = NodeRef::<leptos::html::Div>::new();

    if let Some(id) = id {
        spawn_local(async move {
            match api::get_entry(&id).await {
                Ok(Some(entry)) => {
                    title_text.set(entry.title);
                    kind.set(entry.kind);
                    tags.set(entry.tags.join(", "));
                    body.set(entry.body);
                }
                Ok(None) => status.set(Some(Status::error("Cette fiche n'existe plus."))),
                Err(err) => status.set(Some(Status::error(err))),
            }
            loading.set(false);
        });
    }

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

    let mark_dirty = move || {
        edits.update_value(|count| *count += 1);
        dirty.set(true);
        confirm_close.set(false);
    };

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

    let change_kind = move |new_kind: EntryKind| {
        let old_kind = kind.get_untracked();
        if old_kind == new_kind {
            return;
        }
        // Le modèle suit le type tant que le contenu n'a pas été modifié.
        let current = body.get_untracked();
        if current.trim().is_empty() || current == old_kind.template() {
            body.set(new_kind.template().to_string());
        }
        kind.set(new_kind);
        mark_dirty();
    };

    // Garder ce que l'IA a écrit : on retire le surlignage.
    let accept_ai = move || {
        before_ai.set(None);
        ai_summary.set(None);
    };

    let save = move |close_after: bool| {
        if saving.get_untracked() || loading.get_untracked() {
            return;
        }
        saving.set(true);
        let edits_at_save = edits.get_value();
        let input = EntryInput {
            id: entry_id.get_untracked(),
            kind: kind.get_untracked(),
            title: title_text.get_untracked(),
            body: body.get_untracked(),
            tags: parse_tags(&tags.get_untracked()),
        };
        spawn_local(async move {
            match api::save_entry(&input).await {
                Ok(entry) => {
                    entry_id.set(Some(entry.id));
                    if edits.get_value() == edits_at_save {
                        dirty.set(false);
                    }
                    // Enregistrer, c'est garder ce que l'IA a écrit.
                    accept_ai();
                    if close_after {
                        let _ = api::close_window().await;
                    } else {
                        show_status(Status::ok("Fiche enregistrée"));
                    }
                }
                Err(err) => show_status(Status::error(err)),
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
            set_timeout(move || confirm_delete.set(false), Duration::from_secs(4));
            return;
        }
        spawn_local(async move {
            match api::delete_entry(&id).await {
                Ok(()) => {
                    let _ = api::close_window().await;
                }
                Err(err) => show_status(Status::error(err)),
            }
        });
    };

    let close = move || {
        if dirty.get_untracked() && !confirm_close.get_untracked() {
            confirm_close.set(true);
            show_status(Status::error(
                "Modifications non enregistrées. Appuie encore sur Échap pour fermer sans enregistrer.",
            ));
            return;
        }
        spawn_local(async {
            let _ = api::close_window().await;
        });
    };

    // La fiche a-t-elle déjà du contenu à compléter (autre que le modèle vide) ?
    let has_content = move || {
        !title_text.with_untracked(|title| title.trim().is_empty())
            || body.with_untracked(|body| {
                !body.trim().is_empty() && body != kind.get_untracked().template()
            })
    };

    let focus_prompt = move || {
        request_animation_frame(move || {
            if let Some(area) = prompt_ref.get_untracked() {
                fit_height(&area);
                let _ = area.focus();
            }
        });
    };

    let toggle_ai = move || {
        if ai_open.get_untracked() {
            // Une réponse en cours arrivera quand même dans la conversation.
            ai_open.set(false);
            return;
        }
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
                Err(err) => ai_messages.update(|messages| messages.push(ChatMessage::error(err))),
            }
        });
    };

    let send = move || {
        let text = ai_prompt.get_untracked().trim().to_string();
        if ai_busy.get_untracked() || text.is_empty() {
            return;
        }
        let snapshot = BeforeAi {
            title: title_text.get_untracked(),
            kind: kind.get_untracked(),
            tags: tags.get_untracked(),
            body: body.get_untracked(),
        };
        ai_messages.update(|messages| messages.push(ChatMessage::user(text)));
        ai_prompt.set(String::new());
        focus_prompt();
        let request = AiRequest {
            messages: ai_messages.with_untracked(|messages| {
                messages
                    .iter()
                    .filter(|message| !message.error)
                    .map(|message| AiMessage {
                        role: message.role,
                        text: message.text.clone(),
                    })
                    .collect()
            }),
            current: has_content().then(|| EntryInput {
                id: None,
                kind: snapshot.kind,
                title: snapshot.title.clone(),
                body: snapshot.body.clone(),
                tags: parse_tags(&snapshot.tags),
            }),
        };
        ai_busy.set(true);
        spawn_local(async move {
            match api::ai_chat(&request).await {
                Ok(reply) => {
                    let (model, by) = if reply.model == "démo" {
                        ("Mode démo".to_string(), "le mode démo".to_string())
                    } else {
                        let name = AiModel::find(reply.provider, &reply.model).name.to_string();
                        (name.clone(), name)
                    };
                    let changed = reply.entry.is_some();
                    if let Some(entry) = reply.entry {
                        // Plusieurs modifications d'affilée : on compare toujours avec la
                        // fiche d'avant la première, pour surligner tout ce que l'IA a écrit.
                        if before_ai.with_untracked(Option::is_none) {
                            before_ai.set(Some(snapshot));
                        }
                        title_text.set(entry.title);
                        kind.set(entry.kind);
                        tags.set(entry.tags.join(", "));
                        body.set(entry.body);
                        mark_dirty();
                        preview.set(false);
                        status.set(None);
                        ai_summary.set(Some(format!("Fiche modifiée par {by}")));
                    }
                    ai_messages.update(|messages| {
                        messages.push(ChatMessage {
                            role: AiRole::Assistant,
                            text: reply.reply,
                            meta: Some(format!("{model} · {}", util::format_cost(reply.cost_usd))),
                            changed,
                            error: false,
                        })
                    });
                }
                Err(err) => ai_messages.update(|messages| messages.push(ChatMessage::error(err))),
            }
            ai_busy.set(false);
            if ai_open.get_untracked() {
                focus_prompt();
            }
        });
    };

    // Renvoie le dernier message après une erreur.
    let retry = move || {
        if ai_busy.get_untracked() {
            return;
        }
        let last = ai_messages.with_untracked(|messages| {
            messages
                .iter()
                .rev()
                .find(|message| message.role == AiRole::User)
                .map(|message| message.text.clone())
        });
        let Some(text) = last else {
            return;
        };
        ai_messages.update(|messages| {
            while messages.last().is_some_and(|message| message.error) {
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
        send();
    };

    let new_conversation = move || {
        if !ai_busy.get_untracked() {
            ai_messages.set(Vec::new());
            focus_prompt();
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

    // Annuler : la fiche revient à son état d'avant l'IA.
    let undo_ai = move || {
        if let Some(before) = before_ai.get_untracked() {
            title_text.set(before.title);
            kind.set(before.kind);
            tags.set(before.tags);
            body.set(before.body);
            mark_dirty();
        }
        accept_ai();
        show_status(Status::ok("Modifications de l'IA annulées"));
    };

    // Lignes écrites par l'IA, recalculées à chaque frappe tant qu'on ne les a pas gardées.
    let changed = Memo::new(move |_| {
        before_ai.with(|before| {
            before
                .as_ref()
                .map(|before| body.with(|current| diff::changed_lines(&before.body, current)))
        })
    });
    let title_touched = move || {
        before_ai.with(|before| {
            before
                .as_ref()
                .is_some_and(|before| title_text.with(|title| title.trim() != before.title.trim()))
        })
    };
    let tags_touched = move || {
        before_ai.with(|before| {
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

    let _ = window_event_listener(ev::keydown, move |event| {
        if event.is_composing() {
            return;
        }
        let primary = util::primary_modifier(&event);
        let key = event.key();
        // Tant que la bulle IA est ouverte, ⌘↵ envoie le message et Échap la ferme.
        if ai_open.get_untracked() {
            if primary && key == "Enter" {
                event.prevent_default();
                send();
                return;
            }
            if key == "Escape" {
                event.prevent_default();
                toggle_ai();
                return;
            }
        }
        if primary && key.eq_ignore_ascii_case("j") {
            event.prevent_default();
            toggle_ai();
        } else if primary && key.eq_ignore_ascii_case("s") {
            event.prevent_default();
            save(false);
        } else if primary && key == "Enter" {
            event.prevent_default();
            save(true);
        } else if primary && key.eq_ignore_ascii_case("p") {
            event.prevent_default();
            preview.update(|shown| *shown = !*shown);
        } else if key == "Escape" {
            event.prevent_default();
            close();
        }
    });

    let on_preview_click = move |event: ev::MouseEvent| match markdown::click_action(&event) {
        Some(ClickAction::Copy(index)) => {
            let code =
                body.with_untracked(|body| markdown::render(body).code_blocks.get(index).cloned());
            if let Some(code) = code {
                spawn_local(async move {
                    match api::copy_text(&code).await {
                        Ok(()) => show_status(Status::ok("Copié dans le presse-papiers")),
                        Err(err) => show_status(Status::error(err)),
                    }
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
        prompt: ai_prompt,
        busy: ai_busy,
        settings: ai_settings,
        messages: ai_messages,
        prompt_ref,
        chat_ref,
    };
    let actions = AiActions {
        send,
        retry,
        new_conversation,
        switch_provider,
    };

    view! {
        <main class="editor" aria-busy=move || loading.get().to_string()>
            {(!api::in_app()).then(|| view! { <p class="demo-banner">"Mode démo : rien n'est enregistré."</p> })}
            <header class="editor-head">
                <label for="title" class="sr-only">"Titre de la fiche"</label>
                <input
                    id="title"
                    node_ref=title_ref
                    class="title-input"
                    class:ai-touched=title_touched
                    type="text"
                    placeholder="Titre de la fiche"
                    autocomplete="off"
                    prop:value=move || title_text.get()
                    on:input=move |event| {
                        title_text.set(event_target_value(&event));
                        mark_dirty();
                    }
                />
                <div class="editor-meta">
                    <fieldset class="segmented">
                        <legend class="sr-only">"Type de fiche"</legend>
                        {EntryKind::ALL
                            .into_iter()
                            .map(|option| {
                                view! {
                                    <button
                                        type="button"
                                        class="segment"
                                        class:active=move || kind.get() == option
                                        aria-pressed=move || (kind.get() == option).to_string()
                                        on:click=move |_| change_kind(option)
                                    >
                                        {option.label()}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </fieldset>
                    <div class="tags-field">
                        <label for="tags">"Tags"</label>
                        <input
                            id="tags"
                            class:ai-touched=tags_touched
                            type="text"
                            placeholder="docker, réseau, linux"
                            autocomplete="off"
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
                <div class="segmented small" role="group" aria-label="Mode d'affichage">
                    <button
                        type="button"
                        class="segment"
                        class:active=move || !preview.get()
                        aria-pressed=move || (!preview.get()).to_string()
                        on:click=move |_| preview.set(false)
                    >
                        "Écrire"
                    </button>
                    <button
                        type="button"
                        class="segment"
                        class:active=move || preview.get()
                        aria-pressed=move || preview.get().to_string()
                        on:click=move |_| preview.set(true)
                    >
                        "Aperçu"
                    </button>
                </div>
                <p class="hint">"Markdown : ## Titre · **gras** · `code` · ```bloc de code``` · - liste"</p>
            </div>

            <div class="editor-main">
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
                                    aria-label="Contenu de la fiche, en Markdown"
                                    spellcheck="false"
                                    prop:value=move || body.get()
                                    on:scroll=move |_| sync_backdrop()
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

                <div class="ai-corner">
                    <button
                        type="button"
                        class="ai-button"
                        class:active=move || ai_open.get()
                        class:busy=move || ai_busy.get()
                        aria-expanded=move || ai_open.get().to_string()
                        aria-controls="ai-popover"
                        title=format!("Écrire avec l'IA ({mod_key} J)")
                        on:click=move |_| toggle_ai()
                    >
                        <svg viewBox="0 0 24 24" aria-hidden="true">
                            <path d="M12 2.5l2 5.6 5.5 2-5.5 2-2 5.6-2-5.6-5.5-2 5.5-2z" />
                            <path d="M19 15l.9 2.3 2.3.9-2.3.9-.9 2.4-.9-2.4-2.3-.9 2.3-.9z" />
                        </svg>
                        "IA"
                    </button>
                    {move || ai_open.get().then(|| ai_popover(chat, actions, has_content()))}
                </div>
            </div>

            <footer class="editor-foot">
                {move || match ai_summary.get() {
                    Some(summary) => view! {
                        <div class="ai-review" role="status">
                            <span class="ai-review-mark" aria-hidden="true"></span>
                            <span class="ai-review-text">{summary}" · ajouts surlignés"</span>
                            <button type="button" class="button small" on:click=move |_| undo_ai()>"Annuler"</button>
                            <button type="button" class="button small" on:click=move |_| accept_ai()>"Garder"</button>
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
                                {move || if confirm_delete.get() { "Confirmer la suppression" } else { "Supprimer" }}
                            </button>
                        })
                    }}
                    <button type="button" class="button" on:click=move |_| close()>"Fermer"</button>
                    <button type="button" class="button primary" disabled=move || saving.get() on:click=move |_| save(false)>
                        "Enregistrer" <kbd>{mod_key}" S"</kbd>
                    </button>
                </div>
            </footer>
        </main>
    }
}

/// Les signaux de la conversation avec l'IA.
#[derive(Clone, Copy)]
struct AiChat {
    prompt: RwSignal<String>,
    busy: RwSignal<bool>,
    settings: RwSignal<Option<AiSettings>>,
    messages: RwSignal<Vec<ChatMessage>>,
    prompt_ref: NodeRef<leptos::html::Textarea>,
    chat_ref: NodeRef<leptos::html::Div>,
}

/// Ce que les boutons de la bulle déclenchent.
#[derive(Clone, Copy)]
struct AiActions<Send, Retry, Reset, Switch> {
    send: Send,
    retry: Retry,
    new_conversation: Reset,
    switch_provider: Switch,
}

/// La bulle qui s'ouvre sous le bouton IA : la conversation, puis le champ du message.
fn ai_popover(
    chat: AiChat,
    actions: AiActions<
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn() + Copy + Send + Sync + 'static,
        impl Fn(AiProvider) + Copy + Send + Sync + 'static,
    >,
    has_content: bool,
) -> impl IntoView {
    let AiChat {
        prompt,
        busy,
        settings,
        messages,
        prompt_ref,
        chat_ref,
    } = chat;
    let AiActions {
        send,
        retry,
        new_conversation,
        switch_provider,
    } = actions;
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
                let model = settings.current_model();
                format!("{} · ≈ {}", model.name, util::typical_draft_cost(&model))
            })
            .unwrap_or_default()
    };
    let missing_key = move || {
        api::in_app()
            && settings.with(|settings| {
                settings
                    .as_ref()
                    .is_some_and(|settings| !settings.get(settings.provider).has_key)
            })
    };
    let open_settings = move |_| {
        spawn_local(async {
            let _ = api::open_settings(Some("ai")).await;
        })
    };
    let placeholder = move || {
        if !messages.with(Vec::is_empty) {
            "Réponds, ou demande une autre modification…"
        } else if has_content {
            "Dis ce qu'il faut changer (« ajoute la cause », « plus court »…) ou pose une question"
        } else {
            "Colle tes notes ou un message d'erreur, ou décris la fiche à écrire"
        }
    };
    let keys_hint = if util::is_mac() {
        "↵ envoyer · ⇧↵ nouvelle ligne"
    } else {
        "Entrée : envoyer · Maj+Entrée : nouvelle ligne"
    };
    let on_key_down = move |event: ev::KeyboardEvent| {
        let plain_enter = event.key() == "Enter"
            && !event.shift_key()
            && !event.alt_key()
            && !util::primary_modifier(&event);
        if plain_enter && !event.is_composing() {
            event.prevent_default();
            send();
        }
    };

    view! {
        <div id="ai-popover" class="ai-popover" role="dialog" aria-label="Conversation avec l'IA">
            <div class="ai-popover-head">
                <div class="segmented tiny" role="group" aria-label="Fournisseur d'IA">
                    {AiProvider::ALL
                        .into_iter()
                        .map(|option| {
                            view! {
                                <button
                                    type="button"
                                    class="segment"
                                    class:active=move || provider() == option
                                    aria-pressed=move || (provider() == option).to_string()
                                    disabled=move || busy.get()
                                    on:click=move |_| switch_provider(option)
                                >
                                    {option.label()}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
                <span class="ai-model" title="Modèle choisi dans les Réglages, et coût estimé d'un message">{model_line}</span>
                <button
                    type="button"
                    class="icon-button"
                    title="Nouvelle conversation"
                    aria-label="Nouvelle conversation"
                    disabled=move || busy.get() || messages.with(Vec::is_empty)
                    on:click=move |_| new_conversation()
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3" />
                        <path d="M4.5 4.5v4h4" />
                    </svg>
                </button>
            </div>
            {move || {
                missing_key().then(|| view! {
                    <p class="ai-warning">
                        {format!("Ajoute ta clé d'API {} dans les Réglages.", provider().label())}
                        <button type="button" class="button small" on:click=open_settings>"Réglages"</button>
                    </p>
                })
            }}
            <div class="ai-chat" node_ref=chat_ref role="log" aria-label="Messages">
                {move || {
                    messages.with(Vec::is_empty).then(|| view! {
                        <p class="ai-empty">
                            "L'IA lit la fiche et garde le fil de la conversation tant qu'elle est ouverte. "
                            "Ce qu'elle modifie est surligné."
                        </p>
                    })
                }}
                {move || messages.get().into_iter().map(|message| chat_bubble(message, retry)).collect_view()}
                {move || {
                    busy.get().then(|| view! {
                        <div class="ai-msg assistant ai-typing" role="status">
                            <span class="sr-only">"L'IA écrit…"</span>
                            <i></i><i></i><i></i>
                        </div>
                    })
                }}
            </div>
            <div class="ai-compose">
                <label for="ai-prompt" class="sr-only">"Message pour l'IA"</label>
                <textarea
                    id="ai-prompt"
                    node_ref=prompt_ref
                    class="ai-prompt"
                    rows="1"
                    spellcheck="false"
                    placeholder=placeholder
                    prop:value=move || prompt.get()
                    on:input=move |event| {
                        prompt.set(event_target_value(&event));
                        if let Some(area) = prompt_ref.get_untracked() {
                            fit_height(&area);
                        }
                    }
                    on:keydown=on_key_down
                ></textarea>
                <button
                    type="button"
                    class="ai-send"
                    aria-label="Envoyer"
                    title="Envoyer"
                    disabled=move || busy.get() || prompt.with(|text| text.trim().is_empty())
                    on:click=move |_| send()
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M12 19V5" />
                        <path d="M6 11l6-6 6 6" />
                    </svg>
                </button>
            </div>
            <p class="ai-privacy">
                {move || format!("Envoyé à {} : n'y mets pas de secrets.", provider().company())}
                <span class="ai-keys">{keys_hint}</span>
            </p>
        </div>
    }
}

/// Un message de la conversation.
fn chat_bubble(
    message: ChatMessage,
    retry: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let ChatMessage {
        role,
        text,
        meta,
        changed,
        error,
    } = message;
    let from_user = role == AiRole::User;
    let text = if from_user { shortened(&text) } else { text };
    view! {
        <div class="ai-msg" class:user=from_user class:assistant=!from_user class:error=error>
            <span class="sr-only">{if from_user { "Toi : " } else { "IA : " }}</span>
            <p class="ai-msg-text">{text}</p>
            {meta.map(|meta| view! {
                <p class="ai-msg-meta">
                    {changed.then(|| view! { <span class="ai-changed">"Fiche modifiée"</span> " · " })}
                    {meta}
                </p>
            })}
            {error.then(|| view! {
                <button type="button" class="link-button" on:click=move |_| retry()>"Réessayer"</button>
            })}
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

/// Le champ du message grandit avec le texte, jusqu'à une hauteur maximale fixée en CSS.
fn fit_height(area: &web_sys::HtmlTextAreaElement) {
    // `style` désigne aussi une méthode de Leptos : on appelle celle du DOM.
    let style = web_sys::HtmlElement::style(area);
    let _ = style.set_property("height", "auto");
    let _ = style.set_property("height", &format!("{}px", area.scroll_height()));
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
}
