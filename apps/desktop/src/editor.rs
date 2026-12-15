//! L'éditeur de fiche : titre, type, tags, contenu en Markdown avec aperçu, et un bouton
//! IA (Claude ou ChatGPT) qui rédige ou complète la fiche puis surligne ce qu'il a écrit.

use std::time::Duration;

use dbb_types::{parse_tags, AiModel, AiProvider, AiRequest, AiSettings, EntryInput, EntryKind};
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

    // Bouton IA.
    let ai_open = RwSignal::new(false);
    let ai_prompt = RwSignal::new(String::new());
    let ai_busy = RwSignal::new(false);
    let ai_error = RwSignal::new(None::<String>);
    let ai_settings = RwSignal::new(None::<AiSettings>);
    let before_ai = RwSignal::new(None::<BeforeAi>);
    let ai_summary = RwSignal::new(None::<String>);
    let prompt_ref = NodeRef::<leptos::html::Textarea>::new();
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

    let toggle_ai = move || {
        if ai_open.get_untracked() {
            if !ai_busy.get_untracked() {
                ai_open.set(false);
            }
            return;
        }
        ai_error.set(None);
        ai_open.set(true);
        spawn_local(async move {
            if let Ok(settings) = api::get_settings().await {
                ai_settings.set(Some(settings.ai));
            }
        });
        request_animation_frame(move || {
            if let Some(area) = prompt_ref.get_untracked() {
                let _ = area.focus();
            }
        });
    };

    let switch_provider = move |provider: AiProvider| {
        spawn_local(async move {
            match api::ai_set_provider(provider).await {
                Ok(settings) => ai_settings.set(Some(settings.ai)),
                Err(err) => ai_error.set(Some(err)),
            }
        });
    };

    let generate = move || {
        if ai_busy.get_untracked() {
            return;
        }
        let snapshot = BeforeAi {
            title: title_text.get_untracked(),
            kind: kind.get_untracked(),
            tags: tags.get_untracked(),
            body: body.get_untracked(),
        };
        let request = AiRequest {
            source: ai_prompt.get_untracked(),
            instruction: String::new(),
            current: has_content().then(|| EntryInput {
                id: None,
                kind: snapshot.kind,
                title: snapshot.title.clone(),
                body: snapshot.body.clone(),
                tags: parse_tags(&snapshot.tags),
            }),
        };
        ai_busy.set(true);
        ai_error.set(None);
        spawn_local(async move {
            match api::ai_draft(&request).await {
                Ok(draft) => {
                    // Plusieurs passages de l'IA d'affilée : on compare toujours avec la
                    // fiche d'avant le premier, pour surligner tout ce qu'elle a écrit.
                    if before_ai.with_untracked(Option::is_none) {
                        before_ai.set(Some(snapshot));
                    }
                    title_text.set(draft.title);
                    kind.set(draft.kind);
                    tags.set(draft.tags.join(", "));
                    body.set(draft.body);
                    mark_dirty();
                    preview.set(false);
                    ai_prompt.set(String::new());
                    ai_open.set(false);
                    status.set(None);
                    let model = if draft.model == "démo" {
                        "le mode démo".to_string()
                    } else {
                        AiModel::find(draft.provider, &draft.model).name.to_string()
                    };
                    ai_summary.set(Some(format!(
                        "Écrit par {model} · {}",
                        util::format_cost(draft.cost_usd)
                    )));
                }
                Err(err) => ai_error.set(Some(err)),
            }
            ai_busy.set(false);
        });
    };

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
        // Tant que la bulle IA est ouverte, ⌘↵ rédige et Échap la ferme.
        if ai_open.get_untracked() {
            if primary && key == "Enter" {
                event.prevent_default();
                generate();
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
    let popover = AiPopover {
        prompt: ai_prompt,
        busy: ai_busy,
        error: ai_error,
        settings: ai_settings,
        prompt_ref,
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
                    {move || ai_open.get().then(|| ai_popover(popover, has_content(), mod_key, generate, switch_provider))}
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

/// Les signaux de la bulle IA.
#[derive(Clone, Copy)]
struct AiPopover {
    prompt: RwSignal<String>,
    busy: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    settings: RwSignal<Option<AiSettings>>,
    prompt_ref: NodeRef<leptos::html::Textarea>,
}

/// La petite bulle qui s'ouvre sous le bouton IA.
fn ai_popover(
    signals: AiPopover,
    has_content: bool,
    mod_key: &'static str,
    generate: impl Fn() + Copy + 'static,
    switch_provider: impl Fn(AiProvider) + Copy + 'static,
) -> impl IntoView {
    let AiPopover {
        prompt,
        busy,
        error,
        settings,
        prompt_ref,
    } = signals;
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
            let _ = api::open_settings().await;
        })
    };
    let placeholder = if has_content {
        "Dis ce qu'il faut faire (« ajoute la cause », « plus court »…) ou colle des notes à intégrer"
    } else {
        "Colle tes notes, un message d'erreur, la sortie d'une commande… ou décris la fiche à écrire"
    };

    view! {
        <div id="ai-popover" class="ai-popover" role="dialog" aria-label="Écrire avec l'IA" aria-busy=move || busy.get().to_string()>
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
                <span class="ai-model">{model_line}</span>
            </div>
            {move || {
                missing_key().then(|| view! {
                    <p class="ai-warning">
                        {format!("Ajoute ta clé d'API {} dans les Réglages.", provider().label())}
                        <button type="button" class="button small" on:click=open_settings>"Réglages"</button>
                    </p>
                })
            }}
            <label for="ai-prompt" class="sr-only">"Ce que l'IA doit écrire"</label>
            <textarea
                id="ai-prompt"
                node_ref=prompt_ref
                class="ai-prompt"
                rows="4"
                spellcheck="false"
                placeholder=placeholder
                prop:value=move || prompt.get()
                on:input=move |event| prompt.set(event_target_value(&event))
                disabled=move || busy.get()
            ></textarea>
            <p class="ai-error" role="alert">{move || error.get()}</p>
            <div class="ai-popover-foot">
                <span class="ai-privacy">
                    {move || format!("Envoyé à {} : n'y mets pas de secrets.", provider().company())}
                </span>
                <button type="button" class="button small primary" disabled=move || busy.get() on:click=move |_| generate()>
                    {move || if busy.get() { "Rédaction…" } else { "Rédiger" }}
                    <kbd>{mod_key}" ↵"</kbd>
                </button>
            </div>
        </div>
    }
}
