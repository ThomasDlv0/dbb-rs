//! L'éditeur de fiche : titre, type, tags, et contenu en Markdown avec aperçu.

use std::time::Duration;

use dbb_types::{parse_tags, EntryInput, EntryKind};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::markdown::{self, ClickAction};
use crate::{api, util};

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
        } else if let Some(area) = body_ref.get() {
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

    let _ = window_event_listener(ev::keydown, move |event| {
        if event.is_composing() {
            return;
        }
        let primary = util::primary_modifier(&event);
        let key = event.key();
        if primary && key.eq_ignore_ascii_case("s") {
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

    view! {
        <main class="editor" aria-busy=move || loading.get().to_string()>
            {(!api::in_app()).then(|| view! { <p class="demo-banner">"Mode démo : rien n'est enregistré."</p> })}
            <header class="editor-head">
                <label for="title" class="sr-only">"Titre de la fiche"</label>
                <input
                    id="title"
                    node_ref=title_ref
                    class="title-input"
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
                            <textarea
                                node_ref=body_ref
                                class="body-input"
                                aria-label="Contenu de la fiche, en Markdown"
                                spellcheck="true"
                                prop:value=move || body.get()
                                on:input=move |event| {
                                    body.set(event_target_value(&event));
                                    mark_dirty();
                                }
                            ></textarea>
                        }
                            .into_any()
                    }
                }}
            </div>

            <footer class="editor-foot">
                <p class="status" class:error=move || status.with(|s| s.as_ref().is_some_and(|s| s.is_error)) role="status" aria-live="polite">
                    {move || status.get().map(|status| status.message)}
                </p>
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
