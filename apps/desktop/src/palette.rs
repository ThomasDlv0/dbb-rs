//! La barre de recherche : on tape, les fiches s'affichent avec un aperçu, Entrée copie la
//! commande de la fiche sélectionnée. L'étoile d'une carte met sa fiche en favori, celle de
//! la barre n'affiche que les favoris. Sans rien taper, les dernières fiches consultées sont
//! proposées d'abord.

use std::collections::HashSet;
use std::time::Duration;

use dbb_types::{t, tf, Entry, Kinds, SearchHit, Source, TerminalOpened};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::kinds::color_style;
use crate::markdown::{self, ClickAction};
use crate::sources::{self, SourceStrip, SourceViewer};
use crate::{api, language, util};

const RESULT_LIMIT: u32 = 50;
/// Les favoris s'affichent tous : c'est une liste choisie, pas une recherche.
const FAVORITES_LIMIT: u32 = 1000;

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
    // Texte de la recherche affichée : tant qu'il ne change pas, la fiche sélectionnée le reste.
    let shown_text = StoredValue::new(String::new());
    // Sources de la fiche affichée, et celle ouverte en aperçu.
    let source_list = RwSignal::new(Vec::<Source>::new());
    let viewed = RwSignal::new(None::<String>);
    let viewing = Memo::new(move |_| viewed.with(Option::is_some));
    // Fiches de la liste qui ont une étoile. À part des résultats : un clic sur une étoile ne
    // redessine que les étoiles, et une fiche retirée des favoris reste là jusqu'à la
    // prochaine recherche, le temps de se raviser.
    let starred = RwSignal::new(HashSet::<String>::new());
    let saving_stars = StoredValue::new(HashSet::<String>::new());
    let favorites_only = RwSignal::new(false);
    // Le raccourci qui ouvre la barre, montré tant qu'il n'y a aucune fiche.
    let shortcut = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        let new_here = searched.get() && hits.with(Vec::is_empty) && query.with(String::is_empty);
        if !new_here || favorites_only.get() {
            return;
        }
        spawn_local(async move {
            if let Ok(settings) = api::get_settings().await {
                let label = settings.shortcut_label.as_deref();
                shortcut.set(Some(util::pretty_shortcut_labeled(
                    &settings.shortcut,
                    label,
                )));
            }
        });
    });

    let selected_id = move || {
        hits.with_untracked(|list| list.get(selected.get_untracked()).map(|hit| hit.id.clone()))
    };
    // Fiche consultée, à enregistrer avant la prochaine recherche : sans texte tapé, la liste
    // commence par les dernières consultées.
    let consulted = StoredValue::new(None::<String>);
    // La fiche qu'on regarde. Sans rien taper ni choisir, la première s'affiche d'office :
    // elle ne compte pas.
    let looked_at = move || {
        let untouched = query.with_untracked(String::is_empty)
            && !favorites_only.get_untracked()
            && selected.get_untracked() == 0;
        selected_id().filter(|_| !untouched)
    };
    // On se sert de cette fiche : elle est consultée, sans que la liste bouge sous la souris.
    let mark_used = move |id: String| {
        spawn_local(async move {
            let _ = api::mark_consulted(&id).await;
        });
    };

    let run_search = move || {
        let text = query.get_untracked();
        let favorites = favorites_only.get_untracked();
        let limit = if favorites {
            FAVORITES_LIMIT
        } else {
            RESULT_LIMIT
        };
        search_version.update_value(|version| *version += 1);
        let version = search_version.get_value();
        let consulted = consulted.try_update_value(Option::take).flatten();
        spawn_local(async move {
            if let Some(id) = consulted {
                let _ = api::mark_consulted(&id).await;
            }
            let result = api::search(&text, limit, favorites).await;
            if search_version.get_value() != version {
                return;
            }
            match result {
                Ok(list) => {
                    let stars = list.iter().filter(|hit| hit.favorite);
                    starred.set(stars.map(|hit| hit.id.clone()).collect());
                    // Même texte (barre rouverte, fiches synchronisées) : on retrouve la fiche
                    // sélectionnée, même si elle a changé de place. Sinon, ou si elle n'est
                    // plus là, c'est la première.
                    let kept = selected_id()
                        .filter(|_| shown_text.with_value(|shown| *shown == text))
                        .and_then(|id| list.iter().position(|hit| hit.id == id));
                    shown_text.set_value(text);
                    hits.set(list);
                    selected.set(kept.unwrap_or(0));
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
        favorites_only.track();
        run_search();
    });

    // Aperçu de la fiche sélectionnée.
    Effect::new(move |_| {
        let id = hits.with(|list| list.get(selected.get()).map(|hit| hit.id.clone()));
        preview_version.update_value(|version| *version += 1);
        let version = preview_version.get_value();
        // Une autre fiche : l'aperçu de source se ferme.
        let same = preview.with_untracked(|shown| shown.as_ref().map(|entry| entry.id.clone()));
        if same != id {
            viewed.set(None);
        }
        let Some(id) = id else {
            preview.set(None);
            rendered.set(markdown::Rendered::default());
            source_list.set(Vec::new());
            return;
        };
        spawn_local(async move {
            let entry = api::get_entry(&id).await.ok().flatten();
            let found = api::list_sources(&id).await.unwrap_or_default();
            if preview_version.get_value() != version {
                return;
            }
            source_list.set(found);
            rendered.set(
                entry
                    .as_ref()
                    .map(|entry| markdown::render_with_keys(&entry.body, util::mod_key()))
                    .unwrap_or_default(),
            );
            preview.set(entry);
        });
    });

    api::on_language_changed(|params| language::reload_at(&format!("/palette?{params}")));
    // Une source ajoutée, retirée, ou arrivée d'un autre ordinateur.
    api::on_sources_changed(move || {
        let Some(id) = preview.with_untracked(|shown| shown.as_ref().map(|entry| entry.id.clone()))
        else {
            return;
        };
        let version = preview_version.get_value();
        spawn_local(async move {
            let found = api::list_sources(&id).await.unwrap_or_default();
            if preview_version.get_value() == version {
                source_list.set(found);
            }
        });
    });
    // Pendant un aperçu, la barre s'agrandit ; ensuite, le curseur revient dans le champ.
    Effect::new(move |previous: Option<bool>| {
        let open = viewing.get();
        if previous.is_some_and(|previous| previous != open) {
            spawn_local(api::enlarge_palette(open));
            if let Some(input) = input_ref.get_untracked().filter(|_| !open) {
                let _ = input.focus();
            }
        }
        open
    });

    // Garde la ligne sélectionnée visible quand on se déplace au clavier.
    Effect::new(move |_| {
        hits.track();
        util::keep_visible(format!("result-{}", selected.get()));
    });

    // Le temps d'un message ne coupe pas celui qui l'a remplacé.
    let toasts = StoredValue::new(0u64);
    let notify = move |message: &str| {
        toast.set(Some(message.to_string()));
        toasts.update_value(|count| *count += 1);
        let this = toasts.get_value();
        let forget = move || {
            if toasts.get_value() == this {
                toast.set(None);
            }
        };
        set_timeout(forget, Duration::from_millis(1800));
    };

    let copy = move |text: String| {
        spawn_local(async move {
            match api::copy_text(&text).await {
                Ok(()) => notify(t!(
                    "Copié dans le presse-papiers",
                    "Copied to the clipboard"
                )),
                Err(err) => error.set(Some(err)),
            }
        });
    };

    // L'étoile change tout de suite, et revient si l'enregistrement échoue. Un deuxième clic
    // attend que le premier soit enregistré : ils ne peuvent pas se croiser.
    let toggle_star = move |id: String| {
        let free = saving_stars.try_update_value(|saving| saving.insert(id.clone()));
        if free != Some(true) {
            return;
        }
        let show = move |id: &str, star: bool| {
            starred.update(|starred| {
                if star {
                    starred.insert(id.to_string());
                } else {
                    starred.remove(id);
                }
            });
        };
        let star = !starred.with_untracked(|starred| starred.contains(&id));
        show(&id, star);
        spawn_local(async move {
            if let Err(err) = api::set_favorite(&id, star).await {
                show(&id, !star);
                error.set(Some(err));
            }
            saving_stars.update_value(|saving| {
                saving.remove(&id);
            });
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

    // Ce qu'on a tapé, si aucune fiche ne le contient exactement : de quoi en créer une.
    let missing = move || {
        let text = query.get().trim().to_string();
        let found = hits.with(|hits| hits.iter().any(|hit| !hit.close));
        (!text.is_empty() && !found && !favorites_only.get()).then_some(text)
    };

    // Copie un bloc de code de la fiche choisie et ferme la barre. Faux si elle ne l'a pas.
    let copy_block = move |hit: SearchHit, index: usize| async move {
        let entry = match preview.get_untracked().filter(|entry| entry.id == hit.id) {
            Some(entry) => Some(entry),
            None => api::get_entry(&hit.id).await.ok().flatten(),
        };
        let blocks = entry.map(|entry| markdown::render(&entry.body).code_blocks);
        let Some(code) = blocks.and_then(|blocks| blocks.into_iter().nth(index)) else {
            return false;
        };
        mark_used(hit.id);
        match api::copy_text(&code).await {
            Ok(()) => {
                let _ = api::hide_palette().await;
                notify(t!("Commande copiée", "Command copied"));
            }
            Err(err) => error.set(Some(err)),
        }
        true
    };
    let selected_hit =
        move || hits.with_untracked(|list| list.get(selected.get_untracked()).cloned());

    // Entrée : copie le premier bloc de code de la fiche et ferme la barre.
    // Si la fiche n'a pas de code, ou avec Cmd/Ctrl, elle s'ouvre dans l'éditeur.
    // Sans résultat, Entrée crée une fiche avec le texte tapé comme titre ; dans les favoris,
    // elle cherche d'abord dans toutes les fiches.
    let activate = move |edit: bool| {
        let Some(hit) = selected_hit() else {
            if favorites_only.get_untracked() {
                favorites_only.set(false);
            } else {
                new_entry(Some(query.get_untracked()));
            }
            return;
        };
        spawn_local(async move {
            if !edit && copy_block(hit.clone(), 0).await {
                return;
            }
            mark_used(hit.id.clone());
            if let Err(err) = api::open_editor(Some(&hit.id), None).await {
                error.set(Some(err));
            }
        });
    };

    let _ = window_event_listener(ev::keydown, move |event| {
        if event.is_composing() || sources::viewer_key(&event, source_list, viewed) {
            return;
        }
        let primary = util::primary_modifier(&event);
        // Dans l'aperçu ou sur un bouton, Entrée actionne ce bouton, pas la fiche choisie.
        if viewing.get_untracked()
            || (event.key() == "Enter" && !primary && util::on_button(&event))
        {
            return;
        }
        // ⌘ 2 copie le deuxième bloc de code, ⌘ 3 le troisième…
        if let Some(number) = util::digit(&event).filter(|_| primary) {
            event.prevent_default();
            if let Some(hit) = selected_hit().filter(|_| !event.repeat()) {
                spawn_local(async move {
                    copy_block(hit, number - 1).await;
                });
            }
            return;
        }
        match util::shortcut_key(&event).as_str() {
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
            // Encore enfoncée après avoir fermé une autre fenêtre : la recherche ne bouge pas.
            "Escape" if event.repeat() => event.prevent_default(),
            "Escape" => {
                event.prevent_default();
                // Effacer la recherche ou quitter les favoris, c'est quitter la fiche affichée.
                consulted.set_value(looked_at());
                if !query.with_untracked(String::is_empty) {
                    query.set(String::new());
                } else if favorites_only.get_untracked() {
                    favorites_only.set(false);
                } else {
                    spawn_local(async {
                        let _ = api::hide_palette().await;
                    });
                }
            }
            "n" if primary => {
                event.prevent_default();
                new_entry(untrack(missing));
            }
            "d" if primary => {
                event.prevent_default();
                if let Some(id) = selected_id().filter(|_| !event.repeat()) {
                    toggle_star(id);
                }
            }
            "f" if primary => {
                event.prevent_default();
                if !event.repeat() {
                    favorites_only.update(|only| *only = !*only);
                }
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
    // résultats à jour (une fiche a pu être ajoutée ou modifiée entre-temps). La recherche,
    // les favoris et la fiche sélectionnée restent comme on les a laissés.
    // À chaque apparition, la barre arrive avec une petite animation.
    let appear = RwSignal::new(true);
    api::on_palette_shown(move || {
        viewed.set(None);
        if let Some(input) = input_ref.get_untracked() {
            let _ = input.focus();
            input.select();
        }
        run_search();
        appear.set(false);
        request_animation_frame(move || appear.set(true));
    });
    // La barre se cache : la fiche affichée est consultée. La recherche repart tout de suite,
    // pour ne pas voir la liste changer d'ordre à la prochaine ouverture.
    api::on_palette_hidden(move || {
        consulted.set_value(looked_at());
        run_search();
    });
    // Des fiches arrivent d'un autre ordinateur : les résultats se mettent à jour.
    api::on_entries_changed(run_search);

    // Le vrai verre de macOS suit la forme de la capsule et du panneau.
    crate::glass::watch();
    // Noms des types de fiche, tels que choisis dans les Réglages.
    let kinds = crate::kinds::watch();

    // Revenir sur la fenêtre remet aussi le curseur dans le champ.
    let _ = window_event_listener(ev::focus, move |_| {
        if let Some(input) = input_ref
            .get_untracked()
            .filter(|_| !viewing.get_untracked())
        {
            let _ = input.focus();
        }
    });

    Effect::new(move |_| {
        if let Some(input) = input_ref.get() {
            let _ = input.focus();
        }
    });

    let on_preview_click = move |event: ev::MouseEvent| {
        let action = markdown::click_action(&event);
        if let Some(id) = selected_id().filter(|_| action.is_some()) {
            mark_used(id);
        }
        match action {
            Some(ClickAction::Copy(index)) => {
                if let Some(code) =
                    rendered.with_untracked(|rendered| rendered.code_blocks.get(index).cloned())
                {
                    copy(code);
                }
            }
            Some(ClickAction::OpenTerminal(index)) => {
                let command = rendered
                    .with_untracked(|rendered| rendered.commands.get(index).cloned().flatten());
                if let Some(command) = command {
                    spawn_local(async move {
                        // Écrite dans le terminal : il passe devant, rien d'autre à dire.
                        match api::open_terminal(&command).await {
                            Ok(TerminalOpened::Typed) => {}
                            Ok(TerminalOpened::Copied) => notify(t!(
                                "Terminal ouvert : colle la commande",
                                "Terminal open: paste the command"
                            )),
                            Err(err) => error.set(Some(err)),
                        }
                    });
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
            if favorites_only.get() {
                t!(" toutes les fiches", " all notes")
            } else {
                t!(" créer la fiche", " create the note")
            }
        } else if rendered.with(|rendered| !rendered.code_blocks.is_empty()) {
            t!(" copier la commande", " copy the command")
        } else {
            t!(" ouvrir", " open")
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
                <label for="search" class="sr-only">{t!(
                    "Rechercher dans tes fiches",
                    "Search your notes"
                )}</label>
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
                    placeholder=move || {
                        if favorites_only.get() {
                            t!("Rechercher dans tes favoris…", "Search your favorites…")
                        } else {
                            t!(
                                "Rechercher une note, une solution, une commande…",
                                "Search for a note, a fix, a command…"
                            )
                        }
                    }
                    prop:value=move || query.get()
                    on:input=move |event| query.set(event_target_value(&event))
                />
                <button
                    type="button"
                    class="icon-button favorites-button"
                    aria-pressed=move || favorites_only.get().to_string()
                    title=move || {
                        if favorites_only.get() {
                            tf!(
                                "Revenir à toutes les fiches ({mod_key} F)",
                                "Back to all notes ({mod_key} F)",
                                mod_key
                            )
                        } else {
                            tf!(
                                "Tes favoris ({mod_key} F)",
                                "Your favorites ({mod_key} F)",
                                mod_key
                            )
                        }
                    }
                    aria-label=t!("Favoris", "Favorites")
                    // Le curseur reste dans le champ : on peut taper tout de suite.
                    on:mousedown=|event| event.prevent_default()
                    on:click=move |_| favorites_only.update(|only| *only = !*only)
                >
                    {star_icon()}
                </button>
                <button
                    type="button"
                    class="icon-button"
                    title=tf!("Nouvelle fiche ({mod_key} N)", "New note ({mod_key} N)", mod_key)
                    aria-label=t!("Nouvelle fiche", "New note")
                    on:click=move |_| new_entry(None)
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M12 5v14M5 12h14" />
                    </svg>
                </button>
                <button
                    type="button"
                    class="icon-button"
                    title=tf!("Réglages ({mod_key} ,)", "Settings ({mod_key} ,)", mod_key)
                    aria-label=t!("Réglages", "Settings")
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

            <div class="palette-panel" data-glass="" class:viewing=move || viewing.get()>
            {move || error.get().map(|message| view! { <p class="error-banner" role="alert">{message}</p> })}

            {move || {
                let empty = searched.get() && hits.with(Vec::is_empty);
                if empty && favorites_only.get() {
                    no_favorite(query.get(), mod_key, favorites_only).into_any()
                } else if empty {
                    empty_state(query.get(), mod_key, shortcut, new_entry).into_any()
                } else {
                    view! {
                        <div class="palette-body">
                            <ul id="results" class="results" role="listbox" aria-label=t!(
                                "Résultats",
                                "Results"
                            )>
                                {move || {
                                    let hits = hits.get();
                                    // Les fiches proches viennent après les autres.
                                    let first_close = hits.iter().position(|hit| hit.close);
                                    hits.into_iter()
                                        .enumerate()
                                        .map(|(index, hit)| view! {
                                            {(first_close == Some(index)).then(|| view! {
                                                <li class="results-label" role="presentation">{t!(
                                                    "Fiches proches",
                                                    "Similar notes"
                                                )}</li>
                                            })}
                                            {result_row(index, hit, selected, kinds, starred, toggle_star, activate)}
                                        })
                                        .collect_view()
                                }}
                            </ul>
                            {move || missing().map(|text| {
                                let title = text.clone();
                                view! {
                                    <button
                                        type="button"
                                        class="results-create"
                                        on:mousedown=|event| event.prevent_default()
                                        on:click=move |_| new_entry(Some(title.clone()))
                                    >
                                        <span>{tf!("Créer « {text} »", "Create “{text}”", text)}</span>
                                        <kbd>{mod_key}" N"</kbd>
                                    </button>
                                }
                            })}
                            <div class="preview-pane">
                                <section class="preview" aria-label=t!(
                                    "Aperçu de la fiche",
                                    "Note preview"
                                ) on:click=on_preview_click>
                                    {move || preview.get().map(|entry| preview_view(entry, rendered, kinds))}
                                </section>
                                // Hors de la partie qui défile : toujours visible.
                                <Show when=move || source_list.with(|list| !list.is_empty())>
                                    <SourceStrip list=source_list viewed=viewed />
                                </Show>
                            </div>
                        </div>
                    }
                    .into_any()
                }
            }}

            <Show when=move || viewing.get()>
                <SourceViewer list=source_list viewed=viewed with_strip=true />
            </Show>

            <footer class="hints">
                <span><kbd>"↑"</kbd><kbd>"↓"</kbd>{t!(" naviguer", " navigate")}</span>
                <span>
                    <kbd>"↵"</kbd>
                    {enter_label}
                </span>
                <span><kbd>{mod_key}</kbd><kbd>"↵"</kbd>{t!(" modifier", " edit")}</span>
                <span><kbd>{mod_key}</kbd><kbd>"N"</kbd>{t!(" nouvelle fiche", " new note")}</span>
                <span><kbd>{mod_key}</kbd><kbd>","</kbd>{t!(" réglages", " settings")}</span>
                <span><kbd>{t!("Échap", "Esc")}</kbd>{t!(" fermer", " close")}</span>
            </footer>
            </div>
            <div class="toast" role="status" aria-live="polite">{move || toast.get()}</div>
        </main>
    }
}

fn demo_banner() -> impl IntoView {
    view! { <p class="demo-banner">{t!(
        "Mode démo : fiches d'exemple, rien n'est enregistré.",
        "Demo mode: sample notes, nothing is saved."
    )}</p> }
}

fn result_row(
    index: usize,
    hit: SearchHit,
    selected: RwSignal<usize>,
    kinds: RwSignal<Kinds>,
    starred: RwSignal<HashSet<String>>,
    toggle_star: impl Fn(String) + Copy + 'static,
    activate: impl Fn(bool) + Copy + 'static,
) -> impl IntoView {
    let snippet = util::highlight(&hit.snippet);
    let kind = hit.kind;
    let id = StoredValue::new(hit.id);
    let star = Memo::new(move |_| id.with_value(|id| starred.with(|starred| starred.contains(id))));
    view! {
        <li
            id=format!("result-{index}")
            class="result"
            role="option"
            class:starred=move || star.get()
            class:selected=move || selected.get() == index
            aria-selected=move || (selected.get() == index).to_string()
            on:mousedown=move |event| {
                event.prevent_default();
                selected.set(index);
            }
            on:dblclick=move |_| activate(true)
        >
            <div class="result-top">
                <span
                    class=format!("kind kind-{}", kind.as_str())
                    style=move || kinds.with(|kinds| color_style(kinds, kind))
                >
                    {move || kinds.with(|kinds| kinds.short_label(kind).to_string())}
                </span>
                <span class="result-title">{hit.title}</span>
                <Show when=move || star.get()>
                    <span class="sr-only">{t!(", en favori", ", favorite")}</span>
                </Show>
                // Au clavier, c'est ⌘/Ctrl + D : la touche Tab ne s'arrête pas sur chaque étoile.
                <button
                    type="button"
                    class="star-button"
                    class:on=move || star.get()
                    tabindex="-1"
                    aria-hidden="true"
                    title=move || if star.get() { t!(
                        "Retirer des favoris",
                        "Remove from favorites"
                    ) } else { t!("Ajouter aux favoris", "Add to favorites") }
                    // Ni sélection de la carte, ni ouverture de la fiche au double-clic.
                    on:mousedown=|event| {
                        event.prevent_default();
                        event.stop_propagation();
                    }
                    on:dblclick=|event| event.stop_propagation()
                    on:click=move |_| toggle_star(id.get_value())
                >
                    {star_icon()}
                </button>
            </div>
            <div class="result-snippet" inner_html=snippet></div>
        </li>
    }
}

fn star_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="m12 2.6 2.9 5.9 6.5.9-4.7 4.6 1.1 6.4-5.8-3-5.8 3 1.1-6.4L2.6 9.4l6.5-.9z" />
        </svg>
    }
}

fn preview_view(
    entry: Entry,
    rendered: RwSignal<markdown::Rendered>,
    kinds: RwSignal<Kinds>,
) -> impl IntoView {
    let kind = entry.kind;
    view! {
        <article class="preview-entry">
            <header class="preview-head">
                <h1 class="preview-title">{entry.title}</h1>
                <p class="preview-meta">
                    <span
                        class=format!("kind kind-{}", kind.as_str())
                        style=move || kinds.with(|kinds| color_style(kinds, kind))
                    >
                        {move || kinds.with(|kinds| kinds.label(kind).to_string())}
                    </span>
                    {entry.tags.into_iter().map(|tag| view! { <span class="tag">"#"{tag}</span> }).collect_view()}
                    <span class="time">{util::relative_time(entry.updated_at)}</span>
                </p>
            </header>
            <div class="markdown" inner_html=move || rendered.with(|rendered| rendered.html.clone())></div>
        </article>
    }
}

/// Aucun favori, ou aucun qui corresponde à la recherche.
fn no_favorite(
    query: String,
    mod_key: &'static str,
    favorites_only: RwSignal<bool>,
) -> impl IntoView {
    let query = query.trim().to_string();
    let (title, help, leave) = if query.is_empty() {
        (
            t!("Aucun favori pour l'instant", "No favorites yet").to_string(),
            tf!(
                "Clique sur l'étoile à droite d'une fiche, ou appuie sur {mod_key} D : tu la retrouveras ici.",
                "Click the star to the right of a note, or press {mod_key} D: you'll find it here.",
                mod_key
            ),
            t!("Voir toutes les fiches", "See all notes"),
        )
    } else {
        (
            tf!(
                "Aucun favori pour « {query} »",
                "No favorites for “{query}”",
                query
            ),
            t!(
                "Cette fiche existe peut-être, sans être dans tes favoris.",
                "The note may exist without being one of your favorites."
            )
            .to_string(),
            t!("Chercher dans toutes les fiches", "Search all notes"),
        )
    };
    view! {
        <div class="empty-state">
            <h1>{title}</h1>
            <p>{help}</p>
            <button type="button" class="button primary" on:click=move |_| favorites_only.set(false)>
                {leave} " " <kbd>"↵"</kbd>
            </button>
        </div>
    }
}

fn empty_state(
    query: String,
    mod_key: &'static str,
    shortcut: RwSignal<Option<String>>,
    new_entry: impl Fn(Option<String>) + Copy + 'static,
) -> impl IntoView {
    let query = query.trim().to_string();
    if query.is_empty() {
        view! {
            <div class="empty-state">
                <h1>{t!("Aucune fiche pour l'instant", "No notes yet")}</h1>
                <p>{t!(
                    "Ajoute ta première note, solution ou commande. Tu la retrouveras ici en tapant quelques lettres.",
                    "Add your first note, fix or command. You'll find it here by typing a few letters."
                )}</p>
                <button type="button" class="button primary" on:click=move |_| new_entry(None)>
                    {t!("Créer une fiche", "Create a note")} <kbd>{mod_key}" N"</kbd>
                </button>
                // Sans icône dans le Dock ni fenêtre, rien d'autre ne dit comment revenir.
                {move || shortcut.get().map(|shortcut| view! { <p>{tf!(
                    "{shortcut} rouvre cette barre depuis n'importe quelle app.",
                    "{shortcut} brings this bar back from any app.",
                    shortcut
                )}</p> })}
            </div>
        }
        .into_any()
    } else {
        let title = query.clone();
        view! {
            <div class="empty-state">
                <h1>{t!("Aucun résultat pour « ", "No results for “")}{query}{t!(" »", "”")}</h1>
                <p>{t!(
                    "Vérifie l'orthographe, ou crée une fiche avec ce titre.",
                    "Check the spelling, or create a note with this title."
                )}</p>
                <button type="button" class="button primary" on:click=move |_| new_entry(Some(title.clone()))>
                    {t!("Créer cette fiche", "Create this note")} <kbd>"↵"</kbd>
                </button>
            </div>
        }
        .into_any()
    }
}
