//! La corbeille, dans Réglages → Fiches : les fiches supprimées depuis moins d'un mois, et de quoi
//! les restaurer.

use std::time::Duration;

use dbb_types::{t, tf, Kinds, Settings, TrashedEntry, TRASH_DAYS};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::kinds::color_style;
use crate::{api, util};

/// Ce que la page sait de la corbeille. À créer avec la page, pas avec l'onglet : les événements de
/// l'app et les minuteries durent plus longtemps que lui.
#[derive(Clone, Copy)]
pub struct Trash {
    /// `None` : pas encore lue.
    entries: RwSignal<Option<Vec<TrashedEntry>>>,
    /// Vider demande deux clics : le premier pose la question.
    confirming: RwSignal<bool>,
    settings: RwSignal<Option<Settings>>,
    status: RwSignal<Option<(bool, String)>>,
}

impl Trash {
    pub fn new(
        settings: RwSignal<Option<Settings>>,
        status: RwSignal<Option<(bool, String)>>,
    ) -> Self {
        let trash = Trash {
            entries: RwSignal::new(None),
            confirming: RwSignal::new(false),
            settings,
            status,
        };
        trash.load();
        api::on_entries_changed(move || trash.load());
        trash
    }

    /// Relit la corbeille, et le nombre de fiches qui va avec.
    fn load(self) {
        spawn_local(async move {
            if let Ok(entries) = api::list_trash().await {
                self.entries.set(Some(entries));
            }
            if let Ok(loaded) = api::get_settings().await {
                self.settings.update(|settings| {
                    if let Some(settings) = settings {
                        settings.entry_count = loaded.entry_count;
                    }
                });
            }
        });
    }

    fn restore(self, entry: TrashedEntry) {
        spawn_local(async move {
            self.status
                .set(Some(match api::restore_entry(&entry.id).await {
                    Ok(()) => (
                        false,
                        tf!(
                            "« {title} » est restaurée",
                            "“{title}” is back",
                            title = entry.title
                        ),
                    ),
                    Err(err) => (true, err),
                }));
            self.load();
        });
    }

    fn empty(self) {
        if !self.confirming.get_untracked() {
            self.confirming.set(true);
            set_timeout(move || self.confirming.set(false), Duration::from_secs(4));
            return;
        }
        self.confirming.set(false);
        spawn_local(async move {
            self.status.set(Some(match api::empty_trash().await {
                Ok(()) => (false, t!("Corbeille vidée", "Trash emptied").to_string()),
                Err(err) => (true, err),
            }));
            self.load();
        });
    }
}

pub fn trash_card(trash: Trash) -> impl IntoView {
    let kinds = move || {
        let settings = trash
            .settings
            .with(|settings| settings.as_ref().map(|s| s.kinds.clone()));
        settings.unwrap_or_default()
    };
    let is_empty = move || {
        trash
            .entries
            .with(|entries| entries.as_ref().is_some_and(Vec::is_empty))
    };
    let has_some = move || {
        trash
            .entries
            .with(|entries| entries.as_ref().is_some_and(|e| !e.is_empty()))
    };
    view! {
        <section class="card" aria-labelledby="trash-title">
            <h2 id="trash-title">{t!("Corbeille", "Trash")}</h2>
            <p class="help">{tf!(
                "Une fiche supprimée reste ici {days} jours, avec ses fichiers joints. Ensuite, elle est effacée pour de bon.",
                "A deleted note stays here for {days} days, with its attached files. After that, it's erased for good.",
                days = TRASH_DAYS
            )}</p>
            <Show when=is_empty>
                <p class="help trash-empty">{t!("La corbeille est vide.", "The trash is empty.")}</p>
            </Show>
            <Show when=has_some>
                <ul class="trash-list">
                    <For
                        each=move || trash.entries.get().unwrap_or_default()
                        key=|entry| (entry.id.clone(), entry.deleted_at)
                        children=move |entry| trash_row(trash, entry, kinds)
                    />
                </ul>
                <button type="button" class="button small danger" on:click=move |_| trash.empty()>
                    {move || if trash.confirming.get() {
                        t!("Tout effacer pour de bon ?", "Erase everything for good?")
                    } else {
                        t!("Vider la corbeille", "Empty the trash")
                    }}
                </button>
            </Show>
        </section>
    }
}

fn trash_row(
    trash: Trash,
    entry: TrashedEntry,
    kinds: impl Fn() -> Kinds + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let kind = entry.kind;
    let when = util::relative_time(entry.deleted_at);
    let label = tf!(
        "Restaurer « {title} »",
        "Restore “{title}”",
        title = entry.title
    );
    view! {
        <li class="trash-row">
            <span
                class=format!("kind kind-{}", kind.as_str())
                style=move || color_style(&kinds(), kind)
            >
                {move || kinds().short_label(kind).to_string()}
            </span>
            <span class="trash-text">
                <span class="trash-title">{entry.title.clone()}</span>
                <span class="trash-detail">{when}" · "{entry.snippet.clone()}</span>
            </span>
            <button
                type="button"
                class="button small"
                aria-label=label
                on:click=move |_| trash.restore(entry.clone())
            >
                {t!("Restaurer", "Restore")}
            </button>
        </li>
    }
}
