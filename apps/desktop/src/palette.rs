//! La barre de recherche : on tape, les fiches s'affichent avec un aperçu, Entrée copie la
//! commande de la fiche sélectionnée.

use std::time::Duration;

use dbb_types::{Entry, GlassShape, SearchHit};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use crate::markdown::{self, ClickAction};
use crate::{api, util};

const RESULT_LIMIT: u32 = 50;

#[component]
pub fn Palette() -> impl IntoView {
    let query = RwSignal::new(String::new());
    let hits = RwSignal::new(Vec::<SearchHit>::new());
    let selected = RwSignal::new(0usize);
    let preview = RwSignal::new(None::<Entry>);
    let rendered = RwSignal::new(markdown::Rendered::default());
    let searched = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let toast = RwSignal::new(None::<String>);
    let input_ref = NodeRef::<leptos::html::Input>::new();
    // Numéros de requête : une réponse arrivée après une plus récente est ignorée.
    let search_version = StoredValue::new(0u64);
    let preview_version = StoredValue::new(0u64);

    let run_search = move || {
        let text = query.get_untracked();
        search_version.update_value(|version| *version += 1);
        let version = search_version.get_value();
        spawn_local(async move {
            let result = api::search(&text, RESULT_LIMIT).await;
            if search_version.get_value() != version {
                return;
            }
            match result {
                Ok(list) => {
                    hits.set(list);
                    selected.set(0);
                    error.set(None);
                }
                Err(err) => error.set(Some(err)),
            }
            searched.set(true);
        });
    };

    // Nouvelle recherche à chaque frappe : la base locale répond en quelques millisecondes.
    Effect::new(move |_| {
        query.track();
        run_search();
    });

    // Aperçu de la fiche sélectionnée.
    Effect::new(move |_| {
        let id = hits.with(|list| list.get(selected.get()).map(|hit| hit.id.clone()));
        preview_version.update_value(|version| *version += 1);
        let version = preview_version.get_value();
        let Some(id) = id else {
            preview.set(None);
            rendered.set(markdown::Rendered::default());
            return;
        };
        spawn_local(async move {
            let entry = api::get_entry(&id).await.ok().flatten();
            if preview_version.get_value() != version {
                return;
            }
            rendered.set(
                entry
                    .as_ref()
                    .map(|entry| markdown::render(&entry.body))
                    .unwrap_or_default(),
            );
            preview.set(entry);
        });
    });

    // Garde la ligne sélectionnée visible quand on se déplace au clavier.
    Effect::new(move |_| {
        let index = selected.get();
        hits.track();
        request_animation_frame(move || {
            if let Some(row) = util::document().get_element_by_id(&format!("result-{index}")) {
                let options = web_sys::ScrollIntoViewOptions::new();
                options.set_block(web_sys::ScrollLogicalPosition::Nearest);
                row.scroll_into_view_with_scroll_into_view_options(&options);
            }
        });
    });

    let notify = move |message: &str| {
        toast.set(Some(message.to_string()));
        set_timeout(move || toast.set(None), Duration::from_millis(1800));
    };

    let copy = move |text: String| {
        spawn_local(async move {
            match api::copy_text(&text).await {
                Ok(()) => notify("Copié dans le presse-papiers"),
                Err(err) => error.set(Some(err)),
            }
        });
    };

    let new_entry = move |title: Option<String>| {
        spawn_local(async move {
            let title = title
                .map(|title| title.trim().to_string())
                .filter(|title| !title.is_empty());
            if let Err(err) = api::open_editor(None, title.as_deref()).await {
                error.set(Some(err));
            }
        });
    };

    // Entrée : copie le premier bloc de code de la fiche et ferme la barre.
    // Si la fiche n'a pas de code, ou avec Cmd/Ctrl, elle s'ouvre dans l'éditeur.
    // Sans résultat, Entrée crée une fiche avec le texte tapé comme titre.
    let activate = move |edit: bool| {
        let Some(hit) = hits.with_untracked(|list| list.get(selected.get_untracked()).cloned())
        else {
            new_entry(Some(query.get_untracked()));
            return;
        };
        spawn_local(async move {
            if !edit {
                let entry = match preview.get_untracked().filter(|entry| entry.id == hit.id) {
                    Some(entry) => Some(entry),
                    None => api::get_entry(&hit.id).await.ok().flatten(),
                };
                let first_code = entry
                    .and_then(|entry| markdown::render(&entry.body).code_blocks.into_iter().next());
                if let Some(code) = first_code {
                    match api::copy_text(&code).await {
                        Ok(()) => {
                            let _ = api::hide_palette().await;
                            notify("Commande copiée");
                        }
                        Err(err) => error.set(Some(err)),
                    }
                    return;
                }
            }
            if let Err(err) = api::open_editor(Some(&hit.id), None).await {
                error.set(Some(err));
            }
        });
    };

    let _ = window_event_listener(ev::keydown, move |event| {
        if event.is_composing() {
            return;
        }
        let primary = util::primary_modifier(&event);
        match event.key().as_str() {
            "ArrowDown" => {
                event.prevent_default();
                let count = hits.with_untracked(Vec::len);
                if count > 0 {
                    selected.update(|index| *index = (*index + 1).min(count - 1));
                }
            }
            "ArrowUp" => {
                event.prevent_default();
                selected.update(|index| *index = index.saturating_sub(1));
            }
            "Enter" => {
                event.prevent_default();
                activate(primary);
            }
            "Escape" => {
                event.prevent_default();
                if query.with_untracked(String::is_empty) {
                    spawn_local(async {
                        let _ = api::hide_palette().await;
                    });
                } else {
                    query.set(String::new());
                }
            }
            "n" | "N" if primary => {
                event.prevent_default();
                new_entry(None);
            }
            "," if primary => {
                event.prevent_default();
                spawn_local(async {
                    let _ = api::open_settings(None).await;
                });
            }
            _ => {}
        }
    });

    // Chaque fois que l'app affiche la barre : curseur dans le champ, texte sélectionné et
    // résultats à jour (une fiche a pu être ajoutée ou modifiée entre-temps).
    // À chaque apparition, la barre arrive avec une petite animation.
    let appear = RwSignal::new(true);
    api::on_palette_shown(move || {
        if let Some(input) = input_ref.get_untracked() {
            let _ = input.focus();
            input.select();
        }
        run_search();
        appear.set(false);
        request_animation_frame(move || appear.set(true));
    });
    // Des fiches arrivent d'un autre ordinateur : les résultats se mettent à jour.
    api::on_entries_changed(run_search);

    // Le vrai verre de macOS suit la forme de la capsule et du panneau : mesurés une fois
    // la page affichée, puis à chaque changement de taille ou de réglage du verre.
    request_animation_frame(report_glass);
    let _ = window_event_listener(ev::resize, |_| report_glass());
    api::on_glass_changed(|_| request_animation_frame(report_glass));

    // Revenir sur la fenêtre remet aussi le curseur dans le champ.
    let _ = window_event_listener(ev::focus, move |_| {
        if let Some(input) = input_ref.get_untracked() {
            let _ = input.focus();
        }
    });

    Effect::new(move |_| {
        if let Some(input) = input_ref.get() {
            let _ = input.focus();
        }
    });

    let on_preview_click = move |event: ev::MouseEvent| {
        match markdown::click_action(&event) {
            Some(ClickAction::Copy(index)) => {
                if let Some(code) =
                    rendered.with_untracked(|rendered| rendered.code_blocks.get(index).cloned())
                {
                    copy(code);
                }
            }
            Some(ClickAction::OpenLink(url)) => spawn_local(async move {
                if let Err(err) = api::open_url(&url).await {
                    error.set(Some(err));
                }
            }),
            None => {}
        }
        if let Some(input) = input_ref.get_untracked() {
            let _ = input.focus();
        }
    };

    let mod_key = util::mod_key();
    // Ce que fait Entrée, affiché dans les aides en bas.
    let enter_label = move || {
        if hits.with(Vec::is_empty) {
            " créer la fiche"
        } else if rendered.with(|rendered| !rendered.code_blocks.is_empty()) {
            " copier la commande"
        } else {
            " ouvrir"
        }
    };

    view! {
        <main class="palette" class:appear=move || appear.get()>
            {(!api::in_app()).then(demo_banner)}
            <div class="search-bar" data-glass="">
                <svg class="search-icon" viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="11" cy="11" r="7" />
                    <path d="m20 20-4.2-4.2" />
                </svg>
                <label for="search" class="sr-only">"Rechercher dans tes fiches"</label>
                <input
                    id="search"
                    node_ref=input_ref
                    class="search-input"
                    type="text"
                    role="combobox"
                    aria-expanded="true"
                    aria-controls="results"
                    aria-autocomplete="list"
                    aria-activedescendant=move || {
                        hits.with(|list| (!list.is_empty()).then(|| format!("result-{}", selected.get())))
                    }
                    autocomplete="off"
                    spellcheck="false"
                    placeholder="Rechercher une note, une solution, une commande…"
                    prop:value=move || query.get()
                    on:input=move |event| query.set(event_target_value(&event))
                />
                <button
                    type="button"
                    class="icon-button"
                    title=format!("Nouvelle fiche ({mod_key} N)")
                    aria-label="Nouvelle fiche"
                    on:click=move |_| new_entry(None)
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M12 5v14M5 12h14" />
                    </svg>
                </button>
                <button
                    type="button"
                    class="icon-button"
                    title=format!("Réglages ({mod_key} ,)")
                    aria-label="Réglages"
                    on:click=move |_| {
                        spawn_local(async {
                            let _ = api::open_settings(None).await;
                        })
                    }
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
                        <circle cx="15" cy="7" r="2" />
                        <circle cx="9" cy="17" r="2" />
                    </svg>
                </button>
            </div>

            <div class="palette-panel" data-glass="">
            {move || error.get().map(|message| view! { <p class="error-banner" role="alert">{message}</p> })}

            {move || {
                let empty = searched.get() && hits.with(Vec::is_empty);
                if empty {
                    empty_state(query.get(), mod_key, new_entry).into_any()
                } else {
                    view! {
                        <div class="palette-body">
                            <ul id="results" class="results" role="listbox" aria-label="Résultats">
                                {move || {
                                    hits.get()
                                        .into_iter()
                                        .enumerate()
                                        .map(|(index, hit)| result_row(index, hit, selected, activate))
                                        .collect_view()
                                }}
                            </ul>
                            <section class="preview" aria-label="Aperçu de la fiche" on:click=on_preview_click>
                                {move || preview.get().map(|entry| preview_view(entry, rendered))}
                            </section>
                        </div>
                    }
                    .into_any()
                }
            }}

            <footer class="hints">
                <span><kbd>"↑"</kbd><kbd>"↓"</kbd>" naviguer"</span>
                <span>
                    <kbd>"↵"</kbd>
                    {enter_label}
                </span>
                <span><kbd>{mod_key}</kbd><kbd>"↵"</kbd>" modifier"</span>
                <span><kbd>{mod_key}</kbd><kbd>"N"</kbd>" nouvelle fiche"</span>
                <span><kbd>{mod_key}</kbd><kbd>","</kbd>" réglages"</span>
                <span><kbd>"Échap"</kbd>" fermer"</span>
            </footer>
            </div>
            <div class="toast" role="status" aria-live="polite">{move || toast.get()}</div>
        </main>
    }
}

fn demo_banner() -> impl IntoView {
    view! { <p class="demo-banner">"Mode démo : fiches d'exemple, rien n'est enregistré."</p> }
}

/// Envoie à l'app native la forme des pièces marquées `data-glass` (la capsule du champ, le
/// panneau des résultats) : elle pose le vrai verre de macOS juste dessous. Sans ce verre,
/// aucune pièce.
fn report_glass() {
    let shapes = if util::has_root_class("glass-native") {
        measure_glass()
    } else {
        Vec::new()
    };
    spawn_local(async move { api::set_palette_glass(&shapes).await });
}

fn measure_glass() -> Vec<GlassShape> {
    let Ok(nodes) = util::document().query_selector_all("[data-glass]") else {
        return Vec::new();
    };
    (0..nodes.length())
        .filter_map(|index| nodes.item(index))
        .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
        .map(|element| {
            let rect = element.get_bounding_client_rect();
            let radius = util::window()
                .get_computed_style(&element)
                .ok()
                .flatten()
                .and_then(|style| style.get_property_value("border-top-left-radius").ok())
                .and_then(|value| value.trim().trim_end_matches("px").parse::<f64>().ok())
                .unwrap_or(0.0);
            GlassShape {
                x: rect.x(),
                y: rect.y(),
                width: rect.width(),
                height: rect.height(),
                radius,
            }
        })
        .collect()
}

fn result_row(
    index: usize,
    hit: SearchHit,
    selected: RwSignal<usize>,
    activate: impl Fn(bool) + Copy + 'static,
) -> impl IntoView {
    let snippet = util::highlight(&hit.snippet);
    let kind = hit.kind;
    view! {
        <li
            id=format!("result-{index}")
            class="result"
            role="option"
            class:selected=move || selected.get() == index
            aria-selected=move || (selected.get() == index).to_string()
            on:mousedown=move |event| {
                event.prevent_default();
                selected.set(index);
            }
            on:dblclick=move |_| activate(true)
        >
            <div class="result-top">
                <span class=format!("kind kind-{}", kind.as_str())>{kind.short_label()}</span>
                <span class="result-title">{hit.title}</span>
            </div>
            <div class="result-snippet" inner_html=snippet></div>
        </li>
    }
}

fn preview_view(entry: Entry, rendered: RwSignal<markdown::Rendered>) -> impl IntoView {
    let kind = entry.kind;
    view! {
        <article class="preview-entry">
            <header class="preview-head">
                <h1 class="preview-title">{entry.title}</h1>
                <p class="preview-meta">
                    <span class=format!("kind kind-{}", kind.as_str())>{kind.label()}</span>
                    {entry.tags.into_iter().map(|tag| view! { <span class="tag">"#"{tag}</span> }).collect_view()}
                    <span class="time">{util::relative_time(entry.updated_at)}</span>
                </p>
            </header>
            <div class="markdown" inner_html=move || rendered.with(|rendered| rendered.html.clone())></div>
        </article>
    }
}

fn empty_state(
    query: String,
    mod_key: &'static str,
    new_entry: impl Fn(Option<String>) + Copy + 'static,
) -> impl IntoView {
    let query = query.trim().to_string();
    if query.is_empty() {
        view! {
            <div class="empty-state">
                <h1>"Aucune fiche pour l'instant"</h1>
                <p>"Ajoute ta première note, solution ou commande. Tu la retrouveras ici en tapant quelques lettres."</p>
                <button type="button" class="button primary" on:click=move |_| new_entry(None)>
                    "Créer une fiche" <kbd>{mod_key}" N"</kbd>
                </button>
            </div>
        }
        .into_any()
    } else {
        let title = query.clone();
        view! {
            <div class="empty-state">
                <h1>"Aucun résultat pour « "{query}" »"</h1>
                <p>"Vérifie l'orthographe, ou crée une fiche avec ce titre."</p>
                <button type="button" class="button primary" on:click=move |_| new_entry(Some(title.clone()))>
                    "Créer cette fiche" <kbd>"↵"</kbd>
                </button>
            </div>
        }
        .into_any()
    }
}
