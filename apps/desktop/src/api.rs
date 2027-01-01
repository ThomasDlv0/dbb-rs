//! Appels vers la partie native de l'app (les commandes Tauri).
//!
//! Hors de l'app, dans un simple navigateur (pratique pour travailler sur l'interface),
//! Tauri n'existe pas : les appels utilisent alors des fiches d'exemple en mémoire, et un
//! bandeau « mode démo » le signale.

use dbb_types::{
    t, tf, AiApp, AiProvider, AiReply, AiRequest, Draft, Entry, EntryInput, EntryKind, GlassShape,
    GlassState, GlassStyle, ImportReport, Kinds, KnownEntry, Lang, Leaving, MicrophonePage,
    OllamaModel, SavedEntry, SearchHit, Settings, Source, SourceKind, SourceText, SyncStatus,
    TerminalOpened, TrashedEntry, UpdateStatus, VoiceStatus, VoiceUpdate,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::{sources, util};

/// Le « modèle » qui répond en mode démo.
pub const DEMO_MODEL: &str = "demo";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;

    /// Avec un contenu binaire et des en-têtes, sans passer par du JSON.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke_raw(
        command: &str,
        content: &JsValue,
        options: &JsValue,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(
        event: &str,
        handler: &Closure<dyn FnMut(JsValue)>,
    ) -> Result<JsValue, JsValue>;

    /// Un fil direct avec l'app native : ce qui arrive par lui n'est que pour cette fenêtre.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"])]
    type Channel;
    #[wasm_bindgen(constructor, js_namespace = ["window", "__TAURI__", "core"])]
    fn new() -> Channel;
    #[wasm_bindgen(method, setter)]
    fn set_onmessage(this: &Channel, handler: &Closure<dyn FnMut(JsValue)>);
}

/// Vrai quand l'interface tourne dans l'app de bureau.
pub fn in_app() -> bool {
    js_sys::Reflect::has(&util::window(), &JsValue::from_str("__TAURI__")).unwrap_or(false)
}

/// Appelle `callback` chaque fois que l'app affiche la barre de recherche.
pub fn on_palette_shown(callback: impl Fn() + 'static) {
    listen("palette-shown", move |_| callback());
}

/// Appelle `callback` chaque fois que la barre de recherche se cache.
pub fn on_palette_hidden(callback: impl Fn() + 'static) {
    listen("palette-hidden", move |_| callback());
}

/// Les Réglages déjà ouverts doivent afficher un autre onglet (`ai`, `updates`…).
pub fn on_settings_tab(callback: impl Fn(String) + 'static) {
    listen("settings-tab", move |event| {
        let tab = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .ok()
            .and_then(|payload| payload.as_string());
        if let Some(tab) = tab {
            callback(tab);
        }
    });
}

/// La synchronisation a changé d'état (échange en cours, terminé, erreur).
pub fn on_sync_status(callback: impl Fn(SyncStatus) + 'static) {
    listen("sync-status", move |event| {
        let status = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .ok()
            .and_then(|payload| serde_wasm_bindgen::from_value::<SyncStatus>(payload).ok());
        if let Some(status) = status {
            callback(status);
        }
    });
}

/// L'effet verre a changé dans les Réglages (activé, coupé, autre verre).
pub fn on_glass_changed(callback: impl Fn(GlassState) + 'static) {
    listen("glass-changed", move |event| {
        let state = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .ok()
            .and_then(|payload| serde_wasm_bindgen::from_value::<GlassState>(payload).ok());
        if let Some(state) = state {
            callback(state);
        }
    });
}

/// Un type de fiche a été renommé, ou son modèle a changé, dans les Réglages.
pub fn on_kinds_changed(callback: impl Fn(Kinds) + 'static) {
    listen("kinds-changed", move |event| {
        let kinds = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .ok()
            .and_then(|payload| serde_wasm_bindgen::from_value::<Kinds>(payload).ok());
        if let Some(kinds) = kinds {
            callback(kinds);
        }
    });
}

/// La langue a changé dans les Réglages : `callback` reçoit les paramètres à mettre dans
/// l'adresse de la fenêtre avant de la recharger (sa langue et son apparence du moment).
pub fn on_language_changed(callback: impl Fn(String) + 'static) {
    listen("language-changed", move |event| {
        let params = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .ok()
            .and_then(|payload| payload.as_string());
        if let Some(params) = params {
            callback(params);
        }
    });
}

/// Les sources d'une fiche ont changé, ici ou sur un autre ordinateur.
pub fn on_sources_changed(callback: impl Fn() + 'static) {
    listen("sources-changed", move |_| callback());
}

/// La dictée a été activée ou coupée dans les Réglages, ou son modèle avance.
pub fn on_voice_status(callback: impl Fn(VoiceStatus) + 'static) {
    listen("voice-status", move |event| {
        let status = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .ok()
            .and_then(|payload| serde_wasm_bindgen::from_value::<VoiceStatus>(payload).ok());
        if let Some(status) = status {
            callback(status);
        }
    });
}

/// On ferme la fenêtre, ou DBB, alors que la fiche n'est pas enregistrée : à la page de demander
/// quoi en faire.
pub fn on_unsaved_question(callback: impl Fn(Leaving) + 'static) {
    listen("unsaved-question", move |event| {
        let leaving = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .ok()
            .and_then(|payload| serde_wasm_bindgen::from_value::<Leaving>(payload).ok());
        callback(leaving.unwrap_or(Leaving::Close));
    });
}

/// Des fiches sont arrivées d'un autre ordinateur, ou sont allées à la corbeille ou en sont
/// sorties.
pub fn on_entries_changed(callback: impl Fn() + 'static) {
    listen("entries-changed", move |_| callback());
}

/// Écoute un événement envoyé par l'app native.
fn listen(event: &'static str, callback: impl Fn(JsValue) + 'static) {
    if !in_app() {
        return;
    }
    let handler = Closure::<dyn FnMut(JsValue)>::new(callback);
    wasm_bindgen_futures::spawn_local(async move {
        let _ = tauri_listen(event, &handler).await;
        // L'écoute dure toute la vie de la fenêtre : on ne libère jamais ce gestionnaire.
        handler.forget();
    });
}

async fn call<A: Serialize, R: DeserializeOwned>(command: &str, args: &A) -> Result<R, String> {
    let args = args
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|err| err.to_string())?;
    let value = tauri_invoke(command, args).await.map_err(error_text)?;
    serde_wasm_bindgen::from_value(value).map_err(|err| err.to_string())
}

fn error_text(err: JsValue) -> String {
    err.as_string()
        .unwrap_or_else(|| t!("Erreur inattendue.", "Unexpected error.").to_string())
}

#[derive(Serialize)]
struct NoArgs {}

// ---------------------------------------------------------------------------------------
// Sources d'une fiche
// ---------------------------------------------------------------------------------------

#[derive(Serialize)]
struct SourceId<'a> {
    id: &'a str,
}

pub async fn list_sources(entry: &str) -> Result<Vec<Source>, String> {
    if !in_app() {
        return Ok(demo::sources(entry));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        entry: &'a str,
    }
    call("list_sources", &Args { entry }).await
}

/// Joint un fichier à une fiche enregistrée. Son contenu va droit du disque à l'app native.
pub async fn add_source(entry: &str, file: &web_sys::File) -> Result<Source, String> {
    if !in_app() {
        return sources::hold(file).inspect(|source| demo::add_source(entry, source));
    }
    let content = JsFuture::from(file.array_buffer()).await.map_err(|_| {
        tf!(
            "Impossible de lire « {name} ».",
            "Couldn't read “{name}”.",
            name = file.name()
        )
    })?;
    let headers = js_sys::Object::new();
    for (name, value) in [("x-entry", entry.to_string()), ("x-name", file.name())] {
        let value = js_sys::encode_uri_component(&value);
        let _ = js_sys::Reflect::set(&headers, &name.into(), &value);
    }
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"headers".into(), &headers);
    let content = js_sys::Uint8Array::new(&content);
    let value = tauri_invoke_raw("add_source", &content, &options)
        .await
        .map_err(error_text)?;
    serde_wasm_bindgen::from_value(value).map_err(|err| err.to_string())
}

pub async fn remove_source(id: &str) -> Result<(), String> {
    if !in_app() {
        demo::remove_source(id);
        return Ok(());
    }
    call("remove_source", &SourceId { id }).await
}

/// Adresse en mémoire du contenu d'une source, pour l'afficher. À libérer ensuite.
pub async fn source_url(source: &Source, media_type: &str) -> Result<String, String> {
    let unreadable = |_| {
        t!(
            "Impossible d'afficher ce fichier.",
            "Couldn't show this file."
        )
        .to_string()
    };
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(media_type);
    let content: JsValue = match sources::held(&source.id) {
        Some(file) => file.into(),
        None if !in_app() => {
            return Err(t!(
                "Fichier indisponible en mode démo.",
                "File not available in demo mode."
            )
            .into())
        }
        None => {
            let args = SourceId { id: &source.id }
                .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
                .map_err(|err| err.to_string())?;
            tauri_invoke("source_bytes", args)
                .await
                .map_err(error_text)?
        }
    };
    let parts = js_sys::Array::of1(&content);
    let blob =
        web_sys::Blob::new_with_blob_sequence_and_options(&parts, &options).map_err(unreadable)?;
    web_sys::Url::create_object_url_with_blob(&blob).map_err(unreadable)
}

pub async fn source_text(source: &Source) -> Result<SourceText, String> {
    if let Some(file) = sources::held(&source.id) {
        if SourceKind::of(&source.name) != SourceKind::Text {
            return Err(t!(
                "L'aperçu de ce document sera là une fois la fiche enregistrée.",
                "This document can be previewed once the note is saved."
            )
            .into());
        }
        let text = JsFuture::from(file.text())
            .await
            .ok()
            .and_then(|text| text.as_string())
            .ok_or(t!(
                "Impossible de lire ce fichier.",
                "Couldn't read this file."
            ))?;
        let markdown = source.name.to_lowercase().ends_with(".md");
        return Ok(SourceText { text, markdown });
    }
    call("source_text", &SourceId { id: &source.id }).await
}

/// Ouvre une source avec son app.
pub async fn open_source(id: &str) -> Result<(), String> {
    on_disk(id)?;
    call("open_source", &SourceId { id }).await
}

/// Montre une source dans le Finder ou l'Explorateur.
pub async fn reveal_source(id: &str) -> Result<(), String> {
    on_disk(id)?;
    call("reveal_source", &SourceId { id }).await
}

fn on_disk(id: &str) -> Result<(), String> {
    if !in_app() {
        return Err(t!(
            "En mode démo, les fichiers restent dans la page.",
            "In demo mode, files stay in the page."
        )
        .into());
    }
    match sources::held(id) {
        Some(_) => Err(t!("Enregistre d'abord la fiche.", "Save the note first.").into()),
        None => Ok(()),
    }
}

/// Agrandit la barre de recherche pendant un aperçu, ou lui rend sa taille.
pub async fn enlarge_palette(large: bool) {
    if !in_app() {
        return;
    }
    #[derive(Serialize)]
    struct Args {
        large: bool,
    }
    let _: Result<(), String> = call("enlarge_palette", &Args { large }).await;
}

/// Cherche dans toutes les fiches, ou seulement dans les favoris.
pub async fn search(query: &str, limit: u32, favorites: bool) -> Result<Vec<SearchHit>, String> {
    if !in_app() {
        return Ok(demo::search(query, favorites));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
        limit: u32,
        favorites: bool,
    }
    let args = Args {
        query,
        limit,
        favorites,
    };
    call("search", &args).await
}

/// Met ou retire l'étoile d'une fiche.
pub async fn set_favorite(id: &str, favorite: bool) -> Result<(), String> {
    if !in_app() {
        demo::set_favorite(id, favorite);
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        id: &'a str,
        favorite: bool,
    }
    call("set_favorite", &Args { id, favorite }).await
}

/// La fiche vient d'être consultée : sans texte tapé, elle sera proposée en premier.
pub async fn mark_consulted(id: &str) -> Result<(), String> {
    if !in_app() {
        // Le mode démo n'a pas de propositions : ses fiches restent triées par date.
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        id: &'a str,
    }
    call("mark_consulted", &Args { id }).await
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

/// Enregistre une fiche. `seen` : sa date de modification quand on l'a ouverte. Si elle a changé
/// depuis, rien n'est enregistré et la nouvelle version revient.
pub async fn save_entry(input: &EntryInput, seen: Option<i64>) -> Result<SavedEntry, String> {
    if !in_app() {
        return demo::save(input, seen);
    }
    #[derive(Serialize)]
    struct Args<'a> {
        input: &'a EntryInput,
        seen: Option<i64>,
    }
    call("save_entry", &Args { input, seen }).await
}

/// Dit à l'app native si le texte de cette fenêtre est à enregistrer.
pub async fn set_unsaved(unsaved: bool) {
    if !in_app() {
        return;
    }
    #[derive(Serialize)]
    struct Args {
        unsaved: bool,
    }
    let _: Result<(), String> = call("set_unsaved", &Args { unsaved }).await;
}

/// Garde le texte en cours de côté, au cas où DBB s'arrêterait d'un coup.
pub async fn keep_draft(draft: &Draft) {
    if !in_app() {
        return;
    }
    #[derive(Serialize)]
    struct Args<'a> {
        draft: &'a Draft,
    }
    let _: Result<(), String> = call("keep_draft", &Args { draft }).await;
}

/// Le texte que cette fenêtre avait quand DBB s'est arrêté, s'il n'était pas enregistré.
pub async fn get_draft() -> Option<Draft> {
    if !in_app() {
        return None;
    }
    call("get_draft", &NoArgs {}).await.ok().flatten()
}

/// La page a bien posé la question.
pub async fn unsaved_question_shown() {
    if in_app() {
        let _: Result<(), String> = call("unsaved_question_shown", &NoArgs {}).await;
    }
}

/// On préfère rester : DBB ne quitte pas.
pub async fn stay_open() {
    if in_app() {
        let _: Result<(), String> = call("stay_open", &NoArgs {}).await;
    }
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

/// Les fiches supprimées qu'on peut encore restaurer.
pub async fn list_trash() -> Result<Vec<TrashedEntry>, String> {
    if !in_app() {
        return Ok(demo::trash());
    }
    call("list_trash", &NoArgs {}).await
}

/// Sort une fiche de la corbeille.
pub async fn restore_entry(id: &str) -> Result<(), String> {
    if !in_app() {
        demo::restore(id);
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        id: &'a str,
    }
    call("restore_entry", &Args { id }).await
}

/// Efface pour de bon les fiches de la corbeille.
pub async fn empty_trash() -> Result<(), String> {
    if !in_app() {
        demo::empty_trash();
        return Ok(());
    }
    call("empty_trash", &NoArgs {}).await
}

/// Demande où écrire l'export, puis y met toutes les fiches. Renvoie leur nombre, ou rien si on a
/// annulé.
pub async fn export_entries(name: &str) -> Result<Option<usize>, String> {
    if !in_app() {
        return Err(t!(
            "Le mode démo n'exporte rien.",
            "Demo mode doesn't export anything."
        )
        .to_string());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        name: &'a str,
    }
    call("export_entries", &Args { name }).await
}

/// Demande quel export relire, puis remet ses fiches. Renvoie ce qu'il a donné, ou rien si on a annulé.
pub async fn import_entries() -> Result<Option<ImportReport>, String> {
    if !in_app() {
        return Err(t!(
            "Le mode démo n'importe rien.",
            "Demo mode doesn't import anything."
        )
        .to_string());
    }
    call("import_entries", &NoArgs {}).await
}

/// Les apps d'IA qu'on peut brancher sur les fiches.
pub async fn ai_apps() -> Vec<AiApp> {
    if !in_app() {
        return AiApp::ALL.to_vec();
    }
    call("ai_apps", &NoArgs {}).await.unwrap_or_default()
}

/// Ouvre les fiches à cette app. Renvoie ce qu'il reste à faire.
pub async fn connect_ai_app(app: AiApp) -> Result<String, String> {
    if !in_app() {
        return Err(t!(
            "Le mode démo ne se branche à rien.",
            "Demo mode doesn't connect to anything."
        )
        .to_string());
    }
    #[derive(Serialize)]
    struct Args {
        which: AiApp,
    }
    call("connect_ai_app", &Args { which: app }).await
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

/// Ouvre une fiche à la place de cette fenêtre, une nouvelle fiche restée vide.
pub async fn replace_editor(id: &str) -> Result<(), String> {
    if !in_app() {
        return open_editor(Some(id), None).await;
    }
    #[derive(Serialize)]
    struct Args<'a> {
        id: &'a str,
    }
    call("replace_editor", &Args { id }).await
}

/// Les fiches les plus proches d'une demande faite à l'IA, cherchées sur cet ordinateur.
pub async fn similar_entries(text: &str) -> Result<Vec<KnownEntry>, String> {
    if !in_app() {
        return Ok(demo::similar(text));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        text: &'a str,
    }
    call("similar_entries", &Args { text }).await
}

/// Ouvre les Réglages, sur un onglet précis si besoin (`ai`, `updates`…).
pub async fn open_settings(tab: Option<&str>) -> Result<(), String> {
    if !in_app() {
        demo::go_to(&match tab {
            Some(tab) => format!("/settings?tab={tab}"),
            None => "/settings".to_string(),
        });
        return Ok(());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        tab: Option<&'a str>,
    }
    call("open_settings", &Args { tab }).await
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

/// Écrit une commande dans le terminal du système, sans la lancer.
pub async fn open_terminal(command: &str) -> Result<TerminalOpened, String> {
    if !in_app() {
        return Ok(TerminalOpened::Typed);
    }
    #[derive(Serialize)]
    struct Args<'a> {
        command: &'a str,
    }
    call("open_terminal", &Args { command }).await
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

/// Change le raccourci global. `label` : nom de la touche tel qu'écrit sur le clavier.
pub async fn set_shortcut(shortcut: &str, label: Option<&str>) -> Result<Settings, String> {
    if !in_app() {
        return Ok(Settings {
            shortcut: shortcut.to_string(),
            shortcut_label: label.map(str::to_string),
            ..demo::settings()
        });
    }
    #[derive(Serialize)]
    struct Args<'a> {
        shortcut: &'a str,
        label: Option<&'a str>,
    }
    call("set_shortcut", &Args { shortcut, label }).await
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

/// Change la langue de DBB (`None` : celle du système). Les fenêtres se rechargent ensuite.
pub async fn set_language(language: Option<Lang>) -> Result<Settings, String> {
    if !in_app() {
        demo::set_language(language);
        return Ok(demo::settings());
    }
    #[derive(Serialize)]
    struct Args {
        language: Option<Lang>,
    }
    call("set_language", &Args { language }).await
}

/// Met le raccourci global en pause (pendant l'enregistrement d'un nouveau).
pub async fn suspend_shortcut() {
    if in_app() {
        let _: Result<(), String> = call("suspend_shortcut", &NoArgs {}).await;
    }
}

/// Réactive le raccourci global mis en pause.
pub async fn resume_shortcut() {
    if in_app() {
        let _: Result<(), String> = call("resume_shortcut", &NoArgs {}).await;
    }
}

/// Montre la base de fiches dans le Finder (ou l'explorateur de fichiers).
pub async fn open_data_folder() -> Result<(), String> {
    if !in_app() {
        return Ok(());
    }
    call("open_data_folder", &NoArgs {}).await
}

/// Choisit le fournisseur utilisé par le bouton IA.
pub async fn ai_set_provider(provider: AiProvider) -> Result<Settings, String> {
    if !in_app() {
        return Ok(demo::update_ai(|ai| ai.provider = provider));
    }
    #[derive(Serialize)]
    struct Args {
        provider: AiProvider,
    }
    call("ai_set_provider", &Args { provider }).await
}

/// Range une clé d'API dans le trousseau du système.
pub async fn ai_save_key(provider: AiProvider, key: &str) -> Result<Settings, String> {
    if !in_app() {
        let hint: String = key
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        return Ok(demo::update_ai(|ai| {
            let settings = ai.get_mut(provider);
            settings.has_key = true;
            settings.key_hint = Some(hint);
        }));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        provider: AiProvider,
        key: &'a str,
    }
    call("ai_save_key", &Args { provider, key }).await
}

pub async fn ai_remove_key(provider: AiProvider) -> Result<Settings, String> {
    if !in_app() {
        return Ok(demo::update_ai(|ai| {
            let settings = ai.get_mut(provider);
            settings.has_key = false;
            settings.key_hint = None;
        }));
    }
    #[derive(Serialize)]
    struct Args {
        provider: AiProvider,
    }
    call("ai_remove_key", &Args { provider }).await
}

pub async fn ai_set_model(provider: AiProvider, model: &str) -> Result<Settings, String> {
    if !in_app() {
        let model = model.to_string();
        return Ok(demo::update_ai(move |ai| {
            ai.get_mut(provider).model = model
        }));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        provider: AiProvider,
        model: &'a str,
    }
    call("ai_set_model", &Args { provider, model }).await
}

/// Change l'adresse du serveur Ollama (vide : celle d'Ollama sur cet ordinateur).
pub async fn ai_set_ollama_url(url: &str) -> Result<Settings, String> {
    if !in_app() {
        let url = url.to_string();
        return Ok(demo::update_ai(move |ai| ai.ollama_url = url));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        url: &'a str,
    }
    call("ai_set_ollama_url", &Args { url }).await
}

/// Les modèles installés dans Ollama.
pub async fn ai_ollama_models() -> Result<Vec<OllamaModel>, String> {
    if !in_app() {
        return Ok(demo::ollama_models());
    }
    call("ai_ollama_models", &NoArgs {}).await
}

/// Envoie un message à l'assistant IA : il modifie la fiche ou répond. Rien si on l'a arrêté.
pub async fn ai_chat(request: &AiRequest) -> Result<Option<AiReply>, String> {
    if !in_app() {
        return Ok(demo::thinks().await.then(|| demo::chat(request)));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        request: &'a AiRequest,
    }
    call("ai_chat", &Args { request }).await
}

/// Arrête l'IA qui répond à cette fenêtre.
pub async fn ai_stop() {
    if !in_app() {
        demo::stop();
        return;
    }
    let _: Result<(), String> = call("ai_stop", &NoArgs {}).await;
}

/// Active ou coupe l'effet Liquid Glass (macOS).
pub async fn set_glass(enabled: bool) -> Result<Settings, String> {
    if !in_app() {
        let settings = demo::update_glass(|glass| glass.0 = enabled);
        demo::show_glass(&settings);
        return Ok(settings);
    }
    #[derive(Serialize)]
    struct Args {
        enabled: bool,
    }
    call("set_glass", &Args { enabled }).await
}

/// Les noms, couleurs et modèles des types de fiche, tels que la personne les a choisis.
pub async fn get_kinds() -> Result<Kinds, String> {
    if !in_app() {
        return Ok(demo::kinds());
    }
    #[derive(Serialize)]
    struct NoArgs {}
    call("get_kinds", &NoArgs {}).await
}

/// Change l'ordre des types de fiche. Renvoie les types à jour.
pub async fn set_kind_order(order: &[EntryKind]) -> Result<Kinds, String> {
    if !in_app() {
        return Ok(demo::update_kinds(|kinds| kinds.set_order(order)));
    }
    #[derive(Serialize)]
    struct Args<'a> {
        order: &'a [EntryKind],
    }
    call("set_kind_order", &Args { order }).await
}

/// Renomme un type de fiche, change son nom court, son modèle ou sa couleur. Renvoie les
/// types à jour.
pub async fn set_kind(
    kind: EntryKind,
    label: &str,
    short_label: &str,
    template: &str,
    color: Option<&str>,
) -> Result<Kinds, String> {
    if !in_app() {
        return Ok(demo::update_kinds(|kinds| {
            kinds.set(kind, label, short_label, template);
            kinds.set_color(kind, color);
        }));
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Args<'a> {
        kind: EntryKind,
        label: &'a str,
        short_label: &'a str,
        template: &'a str,
        color: Option<&'a str>,
    }
    call(
        "set_kind",
        &Args {
            kind,
            label,
            short_label,
            template,
            color,
        },
    )
    .await
}

/// Remet un type de fiche comme à l'origine. Renvoie les types à jour.
pub async fn reset_kind(kind: EntryKind) -> Result<Kinds, String> {
    if !in_app() {
        return Ok(demo::update_kinds(|kinds| kinds.reset(kind)));
    }
    #[derive(Serialize)]
    struct Args {
        kind: EntryKind,
    }
    call("reset_kind", &Args { kind }).await
}

/// Règle le verre de la barre de recherche : dépoli ou transparent, et sa teinte (0 à 100).
pub async fn set_glass_look(style: GlassStyle, tint: u8) -> Result<Settings, String> {
    if !in_app() {
        let settings = demo::update_glass(|glass| {
            glass.1 = style;
            glass.2 = tint;
        });
        demo::show_glass(&settings);
        return Ok(settings);
    }
    #[derive(Serialize)]
    struct Args {
        style: GlassStyle,
        tint: u8,
    }
    call("set_glass_look", &Args { style, tint }).await
}

/// Envoie la forme des pièces de verre de la fenêtre à l'app native, qui pose le vrai verre
/// de macOS dessous.
pub async fn set_window_glass(shapes: &[GlassShape]) {
    if !in_app() {
        return;
    }
    #[derive(Serialize)]
    struct Args<'a> {
        shapes: &'a [GlassShape],
    }
    let _: Result<(), String> = call("window_glass", &Args { shapes }).await;
}

/// Affiche la barre de recherche, pour voir le réglage du verre.
pub async fn show_palette() -> Result<(), String> {
    if !in_app() {
        demo::go_to("/palette");
        return Ok(());
    }
    call("show_palette", &NoArgs {}).await
}

/// Où en est la synchronisation avec le serveur.
pub async fn sync_status() -> Result<SyncStatus, String> {
    if !in_app() {
        return Ok(SyncStatus::default());
    }
    call("sync_status", &NoArgs {}).await
}

/// Connecte cet ordinateur à un compte du serveur DBB.
pub async fn sync_login(
    server: &str,
    username: &str,
    password: &str,
) -> Result<SyncStatus, String> {
    if !in_app() {
        return Err(t!(
            "Le mode démo ne se connecte à aucun serveur.",
            "Demo mode doesn't connect to any server."
        )
        .to_string());
    }
    #[derive(Serialize)]
    struct Args<'a> {
        server: &'a str,
        username: &'a str,
        password: &'a str,
    }
    call(
        "sync_login",
        &Args {
            server,
            username,
            password,
        },
    )
    .await
}

/// Déconnecte cet ordinateur du serveur ; ses fiches restent ici.
pub async fn sync_logout() -> Result<SyncStatus, String> {
    if !in_app() {
        return Ok(SyncStatus::default());
    }
    call("sync_logout", &NoArgs {}).await
}

/// Synchronise tout de suite.
pub async fn sync_now() -> Result<SyncStatus, String> {
    if !in_app() {
        return Ok(SyncStatus::default());
    }
    call("sync_now", &NoArgs {}).await
}

/// Où en sont les mises à jour de DBB.
pub async fn update_status() -> Result<UpdateStatus, String> {
    if !in_app() {
        return Ok(demo::update_status());
    }
    call("update_status", &NoArgs {}).await
}

/// Cherche tout de suite une nouvelle version.
pub async fn check_for_update() -> Result<UpdateStatus, String> {
    if !in_app() {
        return Ok(demo::update_status());
    }
    call("check_for_update", &NoArgs {}).await
}

/// Installe la nouvelle version ; DBB redémarre, l'appel ne revient qu'en cas d'erreur.
pub async fn install_update() -> Result<(), String> {
    if !in_app() {
        return Err(t!(
            "Le mode démo ne s'installe pas.",
            "Demo mode doesn't install anything."
        )
        .to_string());
    }
    call("install_update", &NoArgs {}).await
}

/// Données d'exemple pour le mode démo (interface ouverte dans un navigateur).
mod demo {
    use std::cell::{Cell, RefCell};

    use dbb_types::{
        excerpt, normalize_tags, t, tf, Entry, EntryInput, EntryKind, GlassStyle, Kinds, Lang,
        SavedEntry, SearchHit, Settings, Source, TrashedEntry, DEFAULT_GLASS_TINT,
        DEFAULT_SHORTCUT, DEFAULT_WINDOW_TINT,
    };

    use crate::{language, util};

    thread_local! {
        static ENTRIES: RefCell<Vec<Entry>> = RefCell::new(samples());
        static SOURCES: RefCell<Vec<(String, Source)>> = const { RefCell::new(Vec::new()) };
        /// Fiches supprimées du mode démo, et quand : la dernière à la fin.
        static TRASH: RefCell<Vec<(Entry, i64)>> = const { RefCell::new(Vec::new()) };
        /// L'IA du mode démo est en train de répondre.
        static THINKING: Cell<bool> = const { Cell::new(false) };
        /// Fiches favorites du mode démo, la dernière ajoutée à la fin.
        static FAVORITES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// Effet verre du mode démo : activé, verre, teinte.
        static GLASS: RefCell<(bool, GlassStyle, u8)> =
            RefCell::new((false, GlassStyle::Regular, if util::is_mac() {
                DEFAULT_GLASS_TINT
            } else {
                DEFAULT_WINDOW_TINT
            }));
        /// Types de fiche du mode démo, tels que renommés dans les Réglages.
        static KINDS: RefCell<Kinds> = RefCell::new(Kinds::default());
        static AI: RefCell<dbb_types::AiSettings> = RefCell::new(dbb_types::AiSettings {
            providers: dbb_types::AiProvider::ALL.map(|provider| dbb_types::ProviderSettings {
                model: provider.default_model().to_string(),
                ..Default::default()
            }),
            ollama_url: dbb_types::OLLAMA_URL.to_string(),
            ..Default::default()
        });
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
                t!(
                    "Nginx ne démarre pas : port 80 déjà utilisé",
                    "Nginx won't start: port 80 already in use"
                ),
                t!(
                    "## Problème\n\n`bind() to 0.0.0.0:80 failed (98: Address already in use)`\n\n## Cause\n\nApache tournait encore sur le serveur.\n\n## Solution\n\n```bash\nsudo lsof -i :80\nsudo systemctl disable --now apache2\nsudo systemctl restart nginx\n```\n",
                    "## Problem\n\n`bind() to 0.0.0.0:80 failed (98: Address already in use)`\n\n## Cause\n\nApache was still running on the server.\n\n## Fix\n\n```bash\nsudo lsof -i :80\nsudo systemctl disable --now apache2\nsudo systemctl restart nginx\n```\n"
                ),
                &["nginx", "linux"],
                35,
            ),
            sample(
                "demo-2",
                EntryKind::Snippet,
                t!("Lister tous les conteneurs Docker", "List all Docker containers"),
                t!(
                    "```bash\ndocker ps -a --format 'table {{.Names}}\\t{{.Status}}'\n```\n\n## À quoi ça sert\n\nVoir tous les conteneurs, même arrêtés, avec leur état.",
                    "```bash\ndocker ps -a --format 'table {{.Names}}\\t{{.Status}}'\n```\n\n## What it does\n\nShows every container, even stopped ones, with its status."
                ),
                &["docker"],
                60 * 26,
            ),
            sample(
                "demo-3",
                EntryKind::Note,
                t!("Cours réseau : le modèle OSI", "Networking course: the OSI model"),
                t!(
                    "## Résumé\n\nLe modèle OSI découpe une communication réseau en **7 couches**.\n\n## Points clés\n\n- Couche 3, réseau : IP\n- Couche 4, transport : TCP et UDP\n- Couche 7, application : HTTP, DNS\n\nPlus d'infos sur [Wikipédia](https://fr.wikipedia.org/wiki/Mod%C3%A8le_OSI).",
                    "## Summary\n\nThe OSI model splits network communication into **7 layers**.\n\n## Key points\n\n- Layer 3, network: IP\n- Layer 4, transport: TCP and UDP\n- Layer 7, application: HTTP, DNS\n\nMore on [Wikipedia](https://en.wikipedia.org/wiki/OSI_model)."
                ),
                &[t!("réseau", "network"), t!("cours", "course")],
                60 * 24 * 4,
            ),
        ]
    }

    pub fn set_favorite(id: &str, favorite: bool) {
        FAVORITES.with(|favorites| {
            let mut favorites = favorites.borrow_mut();
            favorites.retain(|known| known != id);
            if favorite {
                favorites.push(id.to_string());
            }
        });
    }

    pub fn search(query: &str, favorites_only: bool) -> Vec<SearchHit> {
        let favorites = FAVORITES.with(|favorites| favorites.borrow().clone());
        let rank = |id: &str| favorites.iter().position(|known| known == id);
        let words: Vec<String> = query
            .split_whitespace()
            .map(|word| word.trim_start_matches('#').to_lowercase())
            .filter(|word| !word.is_empty())
            .collect();
        // Comme la vraie recherche, mais sans les fautes de frappe : sans fiche qui ait tous les
        // mots, celles qui en ont un.
        let has = |entry: &Entry, all: bool| {
            let text = format!("{} {} {}", entry.title, entry.body, entry.tags.join(" "));
            let text = text.to_lowercase();
            if all {
                words.iter().all(|word| text.contains(word.as_str()))
            } else {
                words.iter().any(|word| text.contains(word.as_str()))
            }
        };
        ENTRIES.with(|entries| {
            let entries = entries.borrow();
            let close = !entries.iter().any(|entry| has(entry, true));
            let mut hits: Vec<SearchHit> = entries
                .iter()
                .filter(|entry| has(entry, !close))
                .map(|entry| SearchHit {
                    id: entry.id.clone(),
                    kind: entry.kind,
                    title: entry.title.clone(),
                    tags: entry.tags.clone(),
                    snippet: excerpt(&entry.body, ""),
                    updated_at: entry.updated_at,
                    favorite: rank(&entry.id).is_some(),
                    close,
                })
                .collect();
            if favorites_only {
                hits.retain(|hit| hit.favorite);
                hits.sort_by_key(|hit| std::cmp::Reverse(rank(&hit.id)));
            } else {
                hits.sort_by_key(|hit| std::cmp::Reverse(hit.updated_at));
            }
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

    pub fn save(input: &EntryInput, seen: Option<i64>) -> Result<SavedEntry, String> {
        if input.title.trim().is_empty() {
            return Err(t!("Donne un titre à la fiche.", "Give the note a title.").into());
        }
        let current = input.id.as_deref().and_then(get);
        if let Some(current) = current.filter(|entry| Some(entry.updated_at) != seen) {
            return Ok(SavedEntry::Changed(current));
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
            Ok(SavedEntry::Saved(entry))
        })
    }

    pub fn delete(id: &str) {
        if let Some(entry) = get(id) {
            TRASH.with(|trash| trash.borrow_mut().push((entry, now())));
        }
        ENTRIES.with(|entries| entries.borrow_mut().retain(|entry| entry.id != id));
    }

    pub fn trash() -> Vec<TrashedEntry> {
        TRASH.with(|trash| {
            let trash = trash.borrow();
            let show = |(entry, deleted_at): &(Entry, i64)| TrashedEntry {
                id: entry.id.clone(),
                kind: entry.kind,
                title: entry.title.clone(),
                snippet: excerpt(&entry.body, ""),
                deleted_at: *deleted_at,
            };
            trash.iter().rev().map(show).collect()
        })
    }

    pub fn restore(id: &str) {
        let found = TRASH.with(|trash| {
            let mut trash = trash.borrow_mut();
            let at = trash.iter().position(|(entry, _)| entry.id == id)?;
            Some(trash.remove(at).0)
        });
        if let Some(entry) = found {
            ENTRIES.with(|entries| entries.borrow_mut().push(entry));
        }
    }

    pub fn empty_trash() {
        TRASH.with(|trash| trash.borrow_mut().clear());
    }

    /// L'IA du mode démo réfléchit un instant. Faux si on l'a arrêtée entre-temps.
    pub async fn thinks() -> bool {
        THINKING.set(true);
        for _ in 0..10 {
            sleep(120).await;
            if !THINKING.get() {
                return false;
            }
        }
        THINKING.replace(false)
    }

    pub fn stop() {
        THINKING.set(false);
    }

    pub fn settings() -> Settings {
        Settings {
            shortcut: DEFAULT_SHORTCUT.to_string(),
            autostart: false,
            data_dir: t!(
                "(mode démo, rien n'est enregistré)",
                "(demo mode, nothing is saved)"
            )
            .to_string(),
            version: t!("démo", "demo").to_string(),
            entry_count: ENTRIES.with(|entries| entries.borrow().len() as i64),
            shortcut_label: None,
            ai: AI.with(|ai| ai.borrow().clone()),
            glass: GLASS.with(|glass| glass.borrow().0),
            // Dans le navigateur, sur Mac, les réglages du vrai verre restent visibles.
            glass_native: util::is_mac(),
            glass_style: GLASS.with(|glass| glass.borrow().1),
            glass_tint: GLASS.with(|glass| glass.borrow().2),
            kinds: kinds(),
            language: util::local_get(language::DEMO_KEY).and_then(|value| Lang::parse(&value)),
            system_language: language::of_browser(),
        }
    }

    /// La langue du mode démo est retenue par le navigateur ; la page se recharge avec elle.
    pub fn set_language(language: Option<Lang>) {
        util::local_set(language::DEMO_KEY, language.map_or("auto", Lang::as_str));
        // Un `?lang=en` dans l'adresse l'emporterait sur ce choix.
        let location = util::window().location();
        let search = location.search().unwrap_or_default();
        let others: Vec<&str> = search
            .split(['?', '&'])
            .filter(|param| !param.is_empty() && !param.starts_with("lang="))
            .collect();
        let _ = if search.contains("lang=") {
            location.set_search(&others.join("&"))
        } else {
            location.reload()
        };
    }

    pub fn kinds() -> Kinds {
        KINDS.with(|kinds| kinds.borrow().clone())
    }

    /// Modifie les types de fiche du mode démo et les renvoie à jour.
    pub fn update_kinds(change: impl FnOnce(&mut Kinds)) -> Kinds {
        KINDS.with(|kinds| change(&mut kinds.borrow_mut()));
        kinds()
    }

    /// Applique l'apparence à la page, comme l'app le ferait à toutes ses fenêtres.
    pub fn show_glass(settings: &Settings) {
        util::show_glass(dbb_types::GlassState {
            enabled: settings.glass,
            native: settings.glass_native,
            style: settings.glass_style,
            tint: settings.glass_tint,
        });
    }

    /// Modifie l'effet verre du mode démo et renvoie les réglages à jour.
    pub fn update_glass(change: impl FnOnce(&mut (bool, GlassStyle, u8))) -> Settings {
        GLASS.with(|glass| change(&mut glass.borrow_mut()));
        settings()
    }

    /// En mode démo, une mise à jour fictive est disponible, pour voir l'interface.
    pub fn update_status() -> dbb_types::UpdateStatus {
        dbb_types::UpdateStatus {
            current: "0.1.0".to_string(),
            available: Some("0.2.0".to_string()),
            checked_at: Some(0),
            ..Default::default()
        }
    }

    /// Modifie les réglages IA du mode démo et renvoie les réglages à jour.
    pub fn update_ai(change: impl FnOnce(&mut dbb_types::AiSettings)) -> Settings {
        AI.with(|ai| change(&mut ai.borrow_mut()));
        settings()
    }

    /// Des modèles locaux d'exemple, pour voir l'interface.
    pub fn ollama_models() -> Vec<dbb_types::OllamaModel> {
        [("gemma4:latest", "8.0B", true), ("qwen3:8b", "8.2B", false)]
            .map(|(name, parameters, images)| dbb_types::OllamaModel {
                name: name.to_string(),
                parameters: parameters.to_string(),
                images,
            })
            .to_vec()
    }

    /// Les fiches d'exemple dont le titre a un mot de la demande.
    pub fn similar(text: &str) -> Vec<dbb_types::KnownEntry> {
        let text = text.to_lowercase();
        let shares_a_word = |entry: &&Entry| {
            let title = entry.title.to_lowercase();
            title
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word.chars().count() > 3 && text.contains(word))
        };
        ENTRIES.with(|entries| {
            let entries = entries.borrow();
            let close = entries.iter().filter(shares_a_word);
            close.map(dbb_types::KnownEntry::of).collect()
        })
    }

    /// Réponse factice : en mode démo, rien n'est envoyé à l'IA. Une question reçoit une
    /// réponse sans toucher à la fiche ; le reste est ajouté à la fiche. Une demande proche
    /// d'une fiche d'exemple y renvoie.
    pub fn chat(request: &dbb_types::AiRequest) -> dbb_types::AiReply {
        let message = request
            .messages
            .last()
            .map(|message| message.text.trim().to_string())
            .unwrap_or_default();
        let provider = AI.with(|ai| ai.borrow().provider);
        let reply = |reply: &str, entry| dbb_types::AiReply {
            reply: reply.to_string(),
            entry,
            existing: None,
            provider,
            model: super::DEMO_MODEL.to_string(),
            input_tokens: 0,
            output_tokens: 0,
            cost_usd: 0.0,
        };
        if let Some(known) = request.known.first() {
            return dbb_types::AiReply {
                existing: Some(known.clone()),
                ..reply(
                    &tf!(
                        "Tu as déjà cette fiche : « {title} ».",
                        "You already have this note: “{title}”.",
                        title = known.title
                    ),
                    None,
                )
            };
        }
        if message.ends_with('?') {
            return reply(
                t!(
                    "Mode démo : dans l'app, l'IA répond ici à ta question, sans toucher à la fiche.",
                    "Demo mode: in the app, the AI answers your question here, without touching the note."
                ),
                None,
            );
        }
        let current = request.current.clone().unwrap_or_default();
        let title = if current.title.trim().is_empty() {
            message
                .lines()
                .next()
                .unwrap_or(t!("Fiche de démonstration", "Demo note"))
                .chars()
                .take(70)
                .collect()
        } else {
            current.title.clone()
        };
        let body = tf!(
            "{body}\n\n## Ajout de l'IA\n\n{message}\n",
            "{body}\n\n## Added by the AI\n\n{message}\n",
            body = current.body.trim(),
            message
        )
        .trim_start()
        .to_string();
        reply(
            t!(
                "Mode démo : j'ai ajouté ton message à la fin de la fiche. Dans l'app, l'IA la réécrit pour de vrai.",
                "Demo mode: I added your message at the end of the note. In the app, the AI really rewrites it."
            ),
            Some(dbb_types::AiEntry {
                kind: if current.title.trim().is_empty() { EntryKind::Fix } else { current.kind },
                title,
                tags: if current.tags.is_empty() { vec!["demo".to_string()] } else { current.tags },
                body,
            }),
        )
    }

    /// Attend un peu, pour voir l'indicateur « l'IA écrit » en mode démo.
    pub async fn sleep(milliseconds: i32) {
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            let _ = util::window()
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, milliseconds);
        });
        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    }

    /// Sources du mode démo, gardées dans la page. La fiche sur le modèle OSI en a déjà.
    pub fn sources(entry: &str) -> Vec<Source> {
        let osi = get(entry).is_some_and(|entry| entry.title.contains("OSI"));
        let first_time =
            SOURCES.with(|sources| !sources.borrow().iter().any(|(id, _)| id == entry));
        if osi && first_time {
            let schema = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 400" font-family="sans-serif" font-size="20"><rect width="640" height="400" fill="#f5f6f8"/><g fill="#4f46e5"><rect x="120" y="30" width="400" height="42" rx="8"/><rect x="120" y="80" width="400" height="42" rx="8" opacity=".9"/><rect x="120" y="130" width="400" height="42" rx="8" opacity=".8"/><rect x="120" y="180" width="400" height="42" rx="8" opacity=".75"/><rect x="120" y="230" width="400" height="42" rx="8" opacity=".7"/><rect x="120" y="280" width="400" height="42" rx="8" opacity=".65"/><rect x="120" y="330" width="400" height="42" rx="8" opacity=".6"/></g><g fill="#fff" text-anchor="middle"><text x="320" y="58">7 Application</text><text x="320" y="108">6 {presentation}</text><text x="320" y="158">5 Session</text><text x="320" y="208">4 Transport</text><text x="320" y="258">3 {network}</text><text x="320" y="308">2 {link}</text><text x="320" y="358">1 {physical}</text></g></svg>"##,
                presentation = t!("Présentation", "Presentation"),
                network = t!("Réseau", "Network"),
                link = t!("Liaison", "Data link"),
                physical = t!("Physique", "Physical"),
            );
            for (name, content) in [
                (t!("schéma-osi.svg", "osi-diagram.svg"), schema.as_str()),
                (t!(
                    "résumé.md",
                    "summary.md"
                ), t!(
                    "# À retenir\n\n- **TCP** : fiable, avec connexion\n- **UDP** : rapide, sans garantie\n\n```bash\nping -c 4 1.1.1.1\n```",
                    "# Remember\n\n- **TCP**: reliable, with a connection\n- **UDP**: fast, no guarantee\n\n```bash\nping -c 4 1.1.1.1\n```"
                )),
                ("capture-ping.log", "PING 1.1.1.1\n64 bytes: time=12 ms\nerror: Request timeout for icmp_seq 3"),
            ] {
                let parts = js_sys::Array::of1(&content.into());
                if let Ok(file) = web_sys::File::new_with_str_sequence(&parts, name) {
                    if let Ok(source) = crate::sources::hold(&file) {
                        add_source(entry, &source);
                    }
                }
            }
        }
        SOURCES.with(|sources| {
            let sources = sources.borrow();
            let mine = sources.iter().filter(|(id, _)| id == entry);
            mine.map(|(_, source)| source.clone()).collect()
        })
    }

    pub fn add_source(entry: &str, source: &Source) {
        SOURCES.with(|sources| {
            sources
                .borrow_mut()
                .push((entry.to_string(), source.clone()));
        });
    }

    pub fn remove_source(id: &str) {
        SOURCES.with(|sources| sources.borrow_mut().retain(|(_, source)| source.id != id));
        crate::sources::release(id);
    }

    /// En mode démo, une seule page : on change d'écran en rechargeant.
    pub fn go_to(hash: &str) {
        let location = util::window().location();
        let _ = location.set_hash(hash);
        let _ = location.reload();
    }
}

// ---------------------------------------------------------------------------------------
// Dictée
// ---------------------------------------------------------------------------------------

/// Où en est la dictée. Hors de l'app, il n'y a pas de micro : elle n'est pas proposée.
pub async fn voice_status() -> Result<VoiceStatus, String> {
    if !in_app() {
        return Ok(VoiceStatus::default());
    }
    call("voice_status", &NoArgs {}).await
}

/// Active la dictée, en téléchargeant son modèle s'il manque, ou la coupe.
pub async fn voice_set_on(on: bool) -> Result<VoiceStatus, String> {
    #[derive(Serialize)]
    struct Args {
        on: bool,
    }
    call("voice_set_on", &Args { on }).await
}

/// Choisit la langue parlée (`None` : celle de DBB).
pub async fn voice_set_language(language: Option<Lang>) -> Result<VoiceStatus, String> {
    #[derive(Serialize)]
    struct Args {
        language: Option<Lang>,
    }
    call("voice_set_language", &Args { language }).await
}

/// Coupe la dictée et supprime son modèle.
pub async fn voice_delete_model() -> Result<VoiceStatus, String> {
    call("voice_delete_model", &NoArgs {}).await
}

/// Une dictée en cours : la garder, c'est entendre la suite.
pub struct VoiceLine {
    _heard: Closure<dyn FnMut(JsValue)>,
}

/// Ouvre le micro. `heard` reçoit ce qui se passe, `refused` est appelé si rien ne va commencer.
pub fn voice_start(
    heard: impl Fn(VoiceUpdate) + 'static,
    refused: impl Fn() + 'static,
) -> VoiceLine {
    voice_line("voice_start", heard, refused)
}

/// Relit la dictée que le moteur n'a pas pu finir.
pub fn voice_retry(
    heard: impl Fn(VoiceUpdate) + 'static,
    refused: impl Fn() + 'static,
) -> VoiceLine {
    voice_line("voice_retry", heard, refused)
}

fn voice_line(
    command: &'static str,
    heard: impl Fn(VoiceUpdate) + 'static,
    refused: impl Fn() + 'static,
) -> VoiceLine {
    let heard = Closure::<dyn FnMut(JsValue)>::new(move |update| {
        if let Ok(update) = serde_wasm_bindgen::from_value(update) {
            heard(update);
        }
    });
    let channel = Channel::new();
    channel.set_onmessage(&heard);
    let args = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("to"), &channel);
    wasm_bindgen_futures::spawn_local(async move {
        if tauri_invoke(command, args.into()).await.is_err() {
            refused();
        }
    });
    VoiceLine { _heard: heard }
}

/// Ferme le micro et termine le texte.
pub async fn voice_stop() {
    let _ = call::<_, ()>("voice_stop", &NoArgs {}).await;
}

/// Ferme le micro et oublie ce qui a été dit.
pub async fn voice_cancel() {
    if in_app() {
        let _ = call::<_, ()>("voice_cancel", &NoArgs {}).await;
    }
}

/// Ouvre la page du système où autoriser le micro, ou en choisir un autre.
pub async fn voice_system_settings(page: MicrophonePage) {
    #[derive(Serialize)]
    struct Args {
        page: MicrophonePage,
    }
    let _ = call::<_, ()>("voice_system_settings", &Args { page }).await;
}
