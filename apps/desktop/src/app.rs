//! Choix de l'écran selon l'URL de la fenêtre.

use leptos::prelude::*;

use crate::editor::Editor;
use crate::palette::Palette;
use crate::settings::SettingsPage;
use crate::util;

enum Route {
    Palette,
    Editor {
        id: Option<String>,
        title: Option<String>,
    },
    Settings,
}

fn current_route() -> Route {
    let hash = util::window().location().hash().unwrap_or_default();
    let path = hash.trim_start_matches('#').trim_start_matches('/');
    let (page, query) = path.split_once('?').unwrap_or((path, ""));
    match page {
        "editor" => Route::Editor {
            id: util::query_param(query, "id"),
            title: util::query_param(query, "title"),
        },
        "settings" => Route::Settings,
        _ => Route::Palette,
    }
}

#[component]
pub fn App() -> impl IntoView {
    util::tag_platform();
    util::apply_appearance();
    match current_route() {
        Route::Palette => {
            util::add_root_class("route-palette");
            view! { <Palette /> }.into_any()
        }
        Route::Editor { id, title } => {
            util::add_root_class("route-editor");
            view! { <Editor id=id title=title /> }.into_any()
        }
        Route::Settings => {
            util::add_root_class("route-settings");
            view! { <SettingsPage /> }.into_any()
        }
    }
}
