//! Appels vers la partie native de l'app (les commandes Tauri).
//!
//! Hors de l'app, dans un simple navigateur (pratique pour travailler sur l'interface),
//! Tauri n'existe pas : les appels utilisent alors des fiches d'exemple en mémoire, et un
//! bandeau « mode démo » le signale.

use dbb_types::{Entry, EntryInput, SearchHit, Settings};
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::util;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

/// Vrai quand l'interface tourne dans l'app de bureau.
pub fn in_app() -> bool {
    js_sys::Reflect::has(&util::window(), &JsValue::from_str("__TAURI__")).unwrap_or(false)
}

async fn call<A: Serialize, R: DeserializeOwned>(command: &str, args: &A) -> Result<R, String> {
    let args = args
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|err| err.to_string())?;
    let value = tauri_invoke(command, args).await.map_err(|err| {
        err.as_string()
            .unwrap_or_else(|| "Erreur inattendue.".to_string())
    })?;
    serde_wasm_bindgen::from_value(value).map_err(|err| err.to_string())
}

#[derive(Serialize)]
struct NoArgs {}

pub async fn search(query: &str, limit: u32) -> Result<Vec<SearchHit>, String> {
    if !in_app() {
        return Ok(demo::search(query));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
        limit: u32,
    }
    call("search", &Args { query, limit }).await
}

pub async fn get_entry(id: &str) -> Result<Option<Entry>, String> {
    if !in_app() {
        return Ok(demo::get(id));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        id: &'a str,
    }
    call("get_entry", &Args { id }).await
}

pub async fn save_entry(input: &EntryInput) -> Result<Entry, String> {
    if !in_app() {
        return demo::save(input);
    }
    #[derive(Serialize)]
    struct Args<'a> {
        input: &'a EntryInput,
    }
    call("save_entry", &Args { input }).await
}

pub async fn delete_entry(id: &str) -> Result<(), String> {
    if !in_app() {
        demo::delete(id);
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        id: &'a str,
    }
    call("delete_entry", &Args { id }).await
}

/// Ouvre une fiche dans l'éditeur, ou une nouvelle fiche (avec un titre déjà rempli).
pub async fn open_editor(id: Option<&str>, title: Option<&str>) -> Result<(), String> {
    if !in_app() {
        let param = match (id, title) {
            (Some(id), _) => format!("?id={}", js_sys::encode_uri_component(id)),
            (None, Some(title)) => format!("?title={}", js_sys::encode_uri_component(title)),
            (None, None) => String::new(),
        };
        demo::go_to(&format!("/editor{param}"));
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        id: Option<&'a str>,
        title: Option<&'a str>,
    }
    call("open_editor", &Args { id, title }).await
}

pub async fn open_settings() -> Result<(), String> {
    if !in_app() {
        demo::go_to("/settings");
        return Ok(());
    }
    call("open_settings", &NoArgs {}).await
}

pub async fn hide_palette() -> Result<(), String> {
    if !in_app() {
        return Ok(());
    }
    call("hide_palette", &NoArgs {}).await
}

/// Ferme la fenêtre courante (éditeur ou réglages).
pub async fn close_window() -> Result<(), String> {
    if !in_app() {
        demo::go_to("/palette");
        return Ok(());
    }
    call("close_window", &NoArgs {}).await
}

pub async fn copy_text(text: &str) -> Result<(), String> {
    if !in_app() {
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        text: &'a str,
    }
    call("copy_text", &Args { text }).await
}

pub async fn open_url(url: &str) -> Result<(), String> {
    if !in_app() {
        let _ = util::window().open_with_url_and_target(url, "_blank");
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        url: &'a str,
    }
    call("open_url", &Args { url }).await
}

pub async fn get_settings() -> Result<Settings, String> {
    if !in_app() {
        return Ok(demo::settings());
    }
    call("get_settings", &NoArgs {}).await
}

pub async fn set_shortcut(shortcut: &str) -> Result<Settings, String> {
    if !in_app() {
        return Ok(Settings {
            shortcut: shortcut.to_string(),
            ..demo::settings()
        });
    }
    #[derive(Serialize)]
    struct Args<'a> {
        shortcut: &'a str,
    }
    call("set_shortcut", &Args { shortcut }).await
}

pub async fn set_autostart(enabled: bool) -> Result<Settings, String> {
    if !in_app() {
        return Ok(Settings {
            autostart: enabled,
            ..demo::settings()
        });
    }
    #[derive(Serialize)]
    struct Args {
        enabled: bool,
    }
    call("set_autostart", &Args { enabled }).await
}

/// Données d'exemple pour le mode démo (interface ouverte dans un navigateur).
mod demo {
    use std::cell::RefCell;

    use dbb_types::{
        normalize_tags, Entry, EntryInput, EntryKind, SearchHit, Settings, DEFAULT_SHORTCUT,
    };

    use crate::util;

    thread_local! {
        static ENTRIES: RefCell<Vec<Entry>> = RefCell::new(samples());
    }

    fn now() -> i64 {
        js_sys::Date::now() as i64
    }

    fn sample(
        id: &str,
        kind: EntryKind,
        title: &str,
        body: &str,
        tags: &[&str],
        minutes_ago: i64,
    ) -> Entry {
        let at = now() - minutes_ago * 60_000;
        Entry {
            id: id.into(),
            kind,
            title: title.into(),
            body: body.into(),
            tags: normalize_tags(tags),
            created_at: at,
            updated_at: at,
        }
    }

    fn samples() -> Vec<Entry> {
        vec![
            sample(
                "demo-1",
                EntryKind::Fix,
                "Nginx ne démarre pas : port 80 déjà utilisé",
                "## Problème\n\n`bind() to 0.0.0.0:80 failed (98: Address already in use)`\n\n## Cause\n\nApache tournait encore sur le serveur.\n\n## Solution\n\n```bash\nsudo lsof -i :80\nsudo systemctl disable --now apache2\nsudo systemctl restart nginx\n```\n",
                &["nginx", "linux"],
                35,
            ),
            sample(
                "demo-2",
                EntryKind::Snippet,
                "Lister tous les conteneurs Docker",
                "```bash\ndocker ps -a --format 'table {{.Names}}\\t{{.Status}}'\n```\n\n## À quoi ça sert\n\nVoir tous les conteneurs, même arrêtés, avec leur état.",
                &["docker"],
                60 * 26,
            ),
            sample(
                "demo-3",
                EntryKind::Note,
                "Cours réseau : le modèle OSI",
                "## Résumé\n\nLe modèle OSI découpe une communication réseau en **7 couches**.\n\n## Points clés\n\n- Couche 3, réseau : IP\n- Couche 4, transport : TCP et UDP\n- Couche 7, application : HTTP, DNS\n\nPlus d'infos sur [Wikipédia](https://fr.wikipedia.org/wiki/Mod%C3%A8le_OSI).",
                &["réseau", "cours"],
                60 * 24 * 4,
            ),
        ]
    }

    pub fn search(query: &str) -> Vec<SearchHit> {
        let words: Vec<String> = query
            .split_whitespace()
            .map(|word| word.trim_start_matches('#').to_lowercase())
            .filter(|word| !word.is_empty())
            .collect();
        ENTRIES.with(|entries| {
            let mut hits: Vec<SearchHit> = entries
                .borrow()
                .iter()
                .filter(|entry| {
                    let text = format!("{} {} {}", entry.title, entry.body, entry.tags.join(" "))
                        .to_lowercase();
                    words.iter().all(|word| text.contains(word.as_str()))
                })
                .map(|entry| SearchHit {
                    id: entry.id.clone(),
                    kind: entry.kind,
                    title: entry.title.clone(),
                    tags: entry.tags.clone(),
                    snippet: entry
                        .body
                        .lines()
                        .map(|line| line.trim().trim_start_matches('#').trim())
                        .filter(|line| !line.is_empty() && !line.starts_with("```"))
                        .take(2)
                        .map(|line| line.replace("**", "").replace('`', ""))
                        .collect::<Vec<_>>()
                        .join(" · "),
                    updated_at: entry.updated_at,
                })
                .collect();
            hits.sort_by_key(|hit| std::cmp::Reverse(hit.updated_at));
            hits
        })
    }

    pub fn get(id: &str) -> Option<Entry> {
        ENTRIES.with(|entries| {
            entries
                .borrow()
                .iter()
                .find(|entry| entry.id == id)
                .cloned()
        })
    }

    pub fn save(input: &EntryInput) -> Result<Entry, String> {
        if input.title.trim().is_empty() {
            return Err("Donne un titre à la fiche.".into());
        }
        ENTRIES.with(|entries| {
            let mut entries = entries.borrow_mut();
            let id = input
                .id
                .clone()
                .unwrap_or_else(|| format!("demo-{}", now()));
            let created_at = entries
                .iter()
                .find(|entry| entry.id == id)
                .map_or(now(), |entry| entry.created_at);
            entries.retain(|entry| entry.id != id);
            let entry = Entry {
                id,
                kind: input.kind,
                title: input.title.trim().to_string(),
                body: input.body.clone(),
                tags: normalize_tags(&input.tags),
                created_at,
                updated_at: now(),
            };
            entries.push(entry.clone());
            Ok(entry)
        })
    }

    pub fn delete(id: &str) {
        ENTRIES.with(|entries| entries.borrow_mut().retain(|entry| entry.id != id));
    }

    pub fn settings() -> Settings {
        Settings {
            shortcut: DEFAULT_SHORTCUT.to_string(),
            autostart: false,
            data_dir: "(mode démo, rien n'est enregistré)".to_string(),
            version: "démo".to_string(),
        }
    }

    /// En mode démo, une seule page : on change d'écran en rechargeant.
    pub fn go_to(hash: &str) {
        let location = util::window().location();
        let _ = location.set_hash(hash);
        let _ = location.reload();
    }
}
