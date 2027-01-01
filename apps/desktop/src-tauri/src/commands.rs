//! Les commandes appelées par l'interface.
//!
//! Elles sont toutes asynchrones : Tauri les exécute alors hors du fil principal, ce qui
//! est obligatoire sous Windows pour celles qui créent des fenêtres.

use dbb_types::{
    t, AiApp, AiProvider, AiReply, AiRequest, Draft, Entry, EntryInput, EntryKind, GlassShape,
    GlassStyle, ImportReport, Kinds, KnownEntry, Lang, MicrophonePage, OllamaModel, SavedEntry,
    SearchHit, Settings, Source, SourceText, SyncStatus, TerminalOpened, TrashedEntry,
    UpdateStatus, VoiceStatus,
};
use percent_encoding::percent_decode_str;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::sources::SOURCES_EVENT;
use crate::state::AppState;
use crate::{
    ai, appearance, connector, drafts, export, glass, import, kinds, language, shortcut, sources,
    sync, terminal, tray, unsaved, updater, voice, windows,
};

type CommandResult<T> = Result<T, String>;

/// Combien de fiches proches d'une demande sont montrées à l'IA : quelques dizaines de tokens
/// chacune.
const KNOWN_ENTRIES: usize = 5;

fn message(err: impl std::fmt::Display) -> String {
    err.to_string()
}

#[tauri::command]
pub async fn search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
    favorites: Option<bool>,
) -> CommandResult<Vec<SearchHit>> {
    let limit = limit.unwrap_or(50).clamp(1, 1000) as usize;
    let hits = match favorites {
        Some(true) => state.store()?.search_favorites(&query, limit),
        _ => state.store()?.search(&query, limit),
    }
    .map_err(message)?;
    // En développement, trace les recherches : utile pour vérifier que l'interface répond.
    #[cfg(debug_assertions)]
    eprintln!("[dbb] recherche « {query} » : {} résultat(s)", hits.len());
    Ok(hits)
}

/// Les fiches les plus proches d'une demande faite à l'IA, cherchées sur cet ordinateur.
#[tauri::command]
pub async fn similar_entries(
    state: State<'_, AppState>,
    text: String,
) -> CommandResult<Vec<KnownEntry>> {
    let entries = state.store()?.similar(&text, KNOWN_ENTRIES);
    Ok(entries
        .map_err(message)?
        .iter()
        .map(KnownEntry::of)
        .collect())
}

#[tauri::command]
pub async fn get_entry(state: State<'_, AppState>, id: String) -> CommandResult<Option<Entry>> {
    state.store()?.get(&id).map_err(message)
}

/// Enregistre une fiche. `seen` : sa date de modification quand elle a été ouverte.
#[tauri::command]
pub async fn save_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    input: EntryInput,
    seen: Option<i64>,
) -> CommandResult<SavedEntry> {
    let entry = state.store()?.save_seen(input, seen).map_err(message)?;
    // Le menu de l'icône affiche le nombre de fiches.
    tray::refresh(&app);
    sync::request(&app);
    Ok(entry)
}

#[tauri::command]
pub async fn delete_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<()> {
    state.store()?.delete(&id).map_err(message)?;
    entries_changed(&app);
    Ok(())
}

/// Les fiches supprimées qu'on peut encore restaurer.
#[tauri::command]
pub async fn list_trash(state: State<'_, AppState>) -> CommandResult<Vec<TrashedEntry>> {
    state.store()?.trash().map_err(message)
}

/// Sort une fiche de la corbeille.
#[tauri::command]
pub async fn restore_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<()> {
    state.store()?.restore(&id).map_err(message)?;
    entries_changed(&app);
    Ok(())
}

/// Efface pour de bon les fiches de la corbeille, avec leurs fichiers.
#[tauri::command]
pub async fn empty_trash(app: AppHandle, state: State<'_, AppState>) -> CommandResult<()> {
    state.store()?.empty_trash().map_err(message)?;
    entries_changed(&app);
    blocking(move || {
        sources::clean(&app);
        Ok(())
    })
    .await
}

/// Demande où écrire l'export, puis y met toutes les fiches. Renvoie leur nombre, ou rien si on a
/// annulé. `name` : le nom de fichier proposé.
#[tauri::command]
pub async fn export_entries(
    app: AppHandle,
    window: WebviewWindow,
    name: String,
) -> CommandResult<Option<usize>> {
    blocking(move || {
        let dialog = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_file_name(sources::safe_name(&name))
            .add_filter("ZIP", &["zip"]);
        let Some(path) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let path = path.into_path().map_err(message)?;
        let count = export::run(&app.state::<AppState>(), &path)?;
        // Montré dans son dossier : on voit où il est. Sans faire attendre le message : sous Windows,
        // l'Explorateur met parfois des secondes à s'ouvrir.
        std::thread::spawn(move || app.opener().reveal_item_in_dir(&path));
        Ok(Some(count))
    })
    .await
}

/// Demande quel export relire, puis remet ses fiches. Renvoie ce qu'il a donné, ou rien si on a annulé.
#[tauri::command]
pub async fn import_entries(
    app: AppHandle,
    window: WebviewWindow,
) -> CommandResult<Option<ImportReport>> {
    blocking(move || {
        let dialog = app.dialog().file();
        let dialog = dialog.set_parent(&window).add_filter("ZIP", &["zip"]);
        let Some(path) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let path = path.into_path().map_err(message)?;
        let report = import::run(&app.state::<AppState>(), &path)?;
        if report.imported > 0 {
            entries_changed(&app);
            let _ = app.emit(SOURCES_EVENT, ());
        }
        Ok(Some(report))
    })
    .await
}

/// Des fiches ont été supprimées, restaurées ou importées : les fenêtres, le menu et le serveur
/// l'apprennent.
fn entries_changed(app: &AppHandle) {
    let _ = app.emit(sync::ENTRIES_EVENT, ());
    tray::refresh(app);
    sync::request(app);
}

/// Met ou retire l'étoile d'une fiche.
#[tauri::command]
pub async fn set_favorite(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    favorite: bool,
) -> CommandResult<()> {
    let saved = state.store()?.set_favorite(&id, favorite);
    saved.map_err(message)?;
    sync::request(&app);
    Ok(())
}

/// La fiche vient d'être consultée : elle passe en tête des propositions. Rien à synchroniser,
/// chaque ordinateur a les siennes.
#[tauri::command]
pub async fn mark_consulted(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    #[cfg(debug_assertions)]
    eprintln!("[dbb] fiche consultée : {id}");
    state.store()?.mark_consulted(&id).map_err(message)
}

#[tauri::command]
pub async fn open_editor(
    app: AppHandle,
    id: Option<String>,
    title: Option<String>,
) -> CommandResult<()> {
    windows::open_editor(&app, id, title).map_err(message)
}

/// Ouvre une fiche à la place de la nouvelle fiche qui appelle, restée vide.
#[tauri::command]
pub async fn replace_editor(
    app: AppHandle,
    window: WebviewWindow,
    id: String,
) -> CommandResult<()> {
    windows::open_editor(&app, Some(id), None).map_err(message)?;
    // Sans passer par `close`, qui ramènerait à la barre de recherche.
    window.destroy().map_err(message)
}

#[tauri::command]
pub async fn open_settings(
    app: AppHandle,
    window: WebviewWindow,
    tab: Option<String>,
) -> CommandResult<()> {
    let from_entry = windows::is_editor(&window);
    windows::open_settings(&app, tab.as_deref(), from_entry).map_err(message)
}

#[tauri::command]
pub async fn hide_palette(app: AppHandle) -> CommandResult<()> {
    windows::hide_palette(&app);
    Ok(())
}

/// Ferme la fenêtre qui appelle la commande (éditeur ou réglages). Sa page a déjà posé la question
/// si son texte n'était pas enregistré.
#[tauri::command]
pub async fn close_window(app: AppHandle, window: WebviewWindow) -> CommandResult<()> {
    drafts::forget(&app, window.label());
    window.close().map_err(message)
}

/// Le texte de la fiche est à enregistrer, ou ne l'est plus. Pas asynchrone : deux appels qui se
/// suivent passent ainsi dans l'ordre.
#[tauri::command]
pub fn set_unsaved(app: AppHandle, window: WebviewWindow, unsaved: bool) {
    if unsaved {
        unsaved::set(&app, window.label(), true);
    } else {
        drafts::forget(&app, window.label());
    }
}

/// Garde le texte en cours de côté, au cas où DBB s'arrêterait d'un coup.
#[tauri::command]
pub async fn keep_draft(app: AppHandle, window: WebviewWindow, draft: Draft) -> CommandResult<()> {
    blocking(move || drafts::keep(&app, window.label(), &draft).map_err(message)).await
}

/// Le texte que cette fenêtre avait quand DBB s'est arrêté, s'il n'était pas enregistré.
#[tauri::command]
pub async fn get_draft(app: AppHandle, window: WebviewWindow) -> CommandResult<Option<Draft>> {
    Ok(drafts::read(&app, window.label()))
}

/// La page demande quoi faire du texte pas enregistré.
#[tauri::command]
pub async fn unsaved_question_shown(app: AppHandle, window: WebviewWindow) -> CommandResult<()> {
    unsaved::question_shown(&app, window.label());
    Ok(())
}

/// On a répondu qu'on préfère rester : DBB ne quitte pas.
#[tauri::command]
pub async fn stay_open(app: AppHandle) -> CommandResult<()> {
    unsaved::stay(&app);
    Ok(())
}

#[tauri::command]
pub async fn copy_text(app: AppHandle, text: String) -> CommandResult<()> {
    app.clipboard().write_text(text).map_err(message)
}

/// Les sources (fichiers joints) d'une fiche.
#[tauri::command]
pub async fn list_sources(app: AppHandle, entry: String) -> CommandResult<Vec<Source>> {
    blocking(move || sources::list(&app, &entry)).await
}

/// Joint un fichier à une fiche. Le contenu arrive tel quel, pas en JSON : la fiche et le nom
/// du fichier sont dans les en-têtes.
#[tauri::command]
pub async fn add_source(app: AppHandle, request: Request<'_>) -> CommandResult<Source> {
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(|value| percent_decode_str(value).decode_utf8_lossy().into_owned())
            .ok_or_else(|| t!("Fichier illisible.", "This file can't be read.").to_string())
    };
    let (entry, name) = (header("x-entry")?, header("x-name")?);
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(t!("Fichier illisible.", "This file can't be read.").into());
    };
    let bytes = bytes.clone();
    blocking(move || {
        let source = sources::add(&app, &entry, &name, &bytes)?;
        sources_changed(&app);
        Ok(source)
    })
    .await
}

#[tauri::command]
pub async fn remove_source(app: AppHandle, id: String) -> CommandResult<()> {
    blocking(move || {
        sources::remove(&app, &id)?;
        sources_changed(&app);
        Ok(())
    })
    .await
}

/// Le contenu d'une image ou d'un PDF, pour son aperçu.
#[tauri::command]
pub async fn source_bytes(app: AppHandle, id: String) -> CommandResult<Response> {
    blocking(move || sources::bytes(&app, &id))
        .await
        .map(Response::new)
}

/// Le texte d'un document ou d'un fichier texte, pour son aperçu.
#[tauri::command]
pub async fn source_text(app: AppHandle, id: String) -> CommandResult<SourceText> {
    blocking(move || sources::text(&app, &id)).await
}

/// Ouvre une source avec son app (Aperçu, Word…).
#[tauri::command]
pub async fn open_source(app: AppHandle, id: String) -> CommandResult<()> {
    blocking(move || sources::open(&app, &id)).await
}

/// Montre une source dans le Finder ou l'Explorateur.
#[tauri::command]
pub async fn reveal_source(app: AppHandle, id: String) -> CommandResult<()> {
    blocking(move || sources::reveal(&app, &id)).await
}

/// Agrandit la barre de recherche le temps d'un aperçu, puis lui rend sa taille.
#[tauri::command]
pub async fn enlarge_palette(app: AppHandle, large: bool) -> CommandResult<()> {
    windows::enlarge_palette(&app, large);
    Ok(())
}

/// Lire, écrire ou convertir un gros fichier ne doit pas retenir les autres commandes.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(message)?
}

/// Prévient les fenêtres, et envoie le changement au serveur.
fn sources_changed(app: &AppHandle) {
    let _ = app.emit(SOURCES_EVENT, ());
    sync::request(app);
}

/// Écrit une commande de fiche dans le terminal du système, sans la lancer.
#[tauri::command]
pub async fn open_terminal(app: AppHandle, command: String) -> CommandResult<TerminalOpened> {
    // La première fois, macOS demande l'accord : la commande attend la réponse.
    blocking(move || terminal::open(&app, &command)).await
}

/// Ouvre un lien d'une fiche dans le navigateur. Seuls les liens web et e-mail sont permis.
#[tauri::command]
pub async fn open_url(app: AppHandle, url: String) -> CommandResult<()> {
    let lower = url.to_ascii_lowercase();
    let allowed = ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme));
    if !allowed {
        return Err(t!(
            "Seuls les liens web et e-mail peuvent être ouverts.",
            "Only web and email links can be opened."
        )
        .into());
    }
    app.opener().open_url(url, None::<&str>).map_err(message)
}

#[tauri::command]
pub async fn get_settings(app: AppHandle, state: State<'_, AppState>) -> CommandResult<Settings> {
    Ok(current_settings(&app, &state))
}

#[tauri::command]
pub async fn set_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    shortcut: String,
    label: Option<String>,
) -> CommandResult<Settings> {
    let result = shortcut::change(&app, &shortcut, label.as_deref());
    tray::refresh(&app);
    result?;
    Ok(current_settings(&app, &state))
}

#[tauri::command]
pub async fn set_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> CommandResult<Settings> {
    let autolaunch = app.autolaunch();
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(message)?;
    tray::refresh(&app);
    Ok(current_settings(&app, &state))
}

/// Change la langue de DBB (`None` : celle du système). Les fenêtres se rechargent ensuite.
#[tauri::command]
pub async fn set_language(
    app: AppHandle,
    state: State<'_, AppState>,
    language: Option<Lang>,
) -> CommandResult<Settings> {
    language::change(&app, &state, language)?;
    Ok(current_settings(&app, &state))
}

/// Choisit le fournisseur utilisé par le bouton IA.
#[tauri::command]
pub async fn ai_set_provider(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: AiProvider,
) -> CommandResult<Settings> {
    ai::set_provider(&state, provider)?;
    Ok(current_settings(&app, &state))
}

/// Range une clé d'API dans le trousseau du système.
#[tauri::command]
pub async fn ai_save_key(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: AiProvider,
    key: String,
) -> CommandResult<Settings> {
    ai::save_key(&state, provider, &key)?;
    Ok(current_settings(&app, &state))
}

#[tauri::command]
pub async fn ai_remove_key(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: AiProvider,
) -> CommandResult<Settings> {
    ai::remove_key(&state, provider)?;
    Ok(current_settings(&app, &state))
}

#[tauri::command]
pub async fn ai_set_model(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: AiProvider,
    model: String,
) -> CommandResult<Settings> {
    ai::set_model(&state, provider, &model)?;
    Ok(current_settings(&app, &state))
}

/// Change l'adresse du serveur Ollama (vide : celle d'origine).
#[tauri::command]
pub async fn ai_set_ollama_url(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> CommandResult<Settings> {
    ai::set_ollama_url(&state, &url)?;
    Ok(current_settings(&app, &state))
}

/// Les modèles installés dans Ollama.
#[tauri::command]
pub async fn ai_ollama_models(state: State<'_, AppState>) -> CommandResult<Vec<OllamaModel>> {
    ai::ollama_models(&state).await
}

/// Envoie un message à l'assistant IA de l'éditeur, qui modifie la fiche ou répond. Rien si on l'a
/// arrêté entre-temps.
#[tauri::command]
pub async fn ai_chat(
    app: AppHandle,
    window: WebviewWindow,
    request: AiRequest,
) -> CommandResult<Option<AiReply>> {
    ai::ask(&app, window.label(), request).await
}

/// Arrête l'IA qui répond à cette fenêtre.
#[tauri::command]
pub async fn ai_stop(app: AppHandle, window: WebviewWindow) -> CommandResult<()> {
    ai::stop(&app, window.label());
    Ok(())
}

/// Met le raccourci global en pause pendant l'enregistrement d'un nouveau.
#[tauri::command]
pub async fn suspend_shortcut(app: AppHandle) -> CommandResult<()> {
    shortcut::suspend(&app);
    Ok(())
}

/// Réactive le raccourci global après un enregistrement annulé.
#[tauri::command]
pub async fn resume_shortcut(app: AppHandle) -> CommandResult<()> {
    shortcut::resume(&app);
    Ok(())
}

/// Les apps d'IA installées, à qui on peut ouvrir les fiches. Pas asynchrone : macOS ne répond à cette
/// question que sur le fil principal.
#[tauri::command]
pub fn ai_apps() -> Vec<AiApp> {
    connector::apps()
}

/// Ouvre les fiches à une app d'IA. Renvoie ce qu'il reste à faire.
#[tauri::command]
pub async fn connect_ai_app(app: AppHandle, which: AiApp) -> CommandResult<String> {
    blocking(move || connector::connect(&app, which)).await
}

/// Montre la base de fiches dans le Finder (ou l'explorateur de fichiers).
#[tauri::command]
pub async fn open_data_folder(app: AppHandle, state: State<'_, AppState>) -> CommandResult<()> {
    app.opener()
        .reveal_item_in_dir(state.data_dir.join("dbb.sqlite3"))
        .map_err(message)
}

/// Active ou coupe l'effet Liquid Glass (macOS).
#[tauri::command]
pub async fn set_glass(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> CommandResult<Settings> {
    appearance::set_glass(&app, enabled)?;
    Ok(current_settings(&app, &state))
}

/// Règle le verre de la barre de recherche : dépoli ou transparent, et sa teinte (0 à 100).
#[tauri::command]
pub async fn set_glass_look(
    app: AppHandle,
    state: State<'_, AppState>,
    style: GlassStyle,
    tint: u8,
) -> CommandResult<Settings> {
    appearance::set_glass_look(&app, style, tint)?;
    Ok(current_settings(&app, &state))
}

/// Les noms et modèles des types de fiche, pour l'éditeur et la barre de recherche.
#[tauri::command]
pub async fn get_kinds(state: State<'_, AppState>) -> CommandResult<Kinds> {
    Ok(kinds::load(&state))
}

/// Renomme un type de fiche, change son nom court, son modèle ou sa couleur.
#[tauri::command]
pub async fn set_kind(
    app: AppHandle,
    kind: EntryKind,
    label: String,
    short_label: String,
    template: String,
    color: Option<String>,
) -> CommandResult<Kinds> {
    kinds::set(
        &app,
        kind,
        &label,
        &short_label,
        &template,
        color.as_deref(),
    )
}

/// Change l'ordre des types de fiche : le premier est celui d'une nouvelle fiche.
#[tauri::command]
pub async fn set_kind_order(app: AppHandle, order: Vec<EntryKind>) -> CommandResult<Kinds> {
    kinds::set_order(&app, &order)
}

/// Remet un type de fiche comme à l'origine.
#[tauri::command]
pub async fn reset_kind(app: AppHandle, kind: EntryKind) -> CommandResult<Kinds> {
    kinds::reset(&app, kind)
}

/// Une page envoie la forme de ses pièces de verre : le vrai verre de macOS est posé dessous.
#[tauri::command]
pub async fn window_glass(window: WebviewWindow, shapes: Vec<GlassShape>) -> CommandResult<()> {
    // En développement, trace les pièces reçues : utile pour régler le verre.
    #[cfg(debug_assertions)]
    eprintln!("[dbb] verre de « {} » : {shapes:?}", window.label());
    glass::set_shapes(&window, shapes);
    Ok(())
}

/// Affiche la barre de recherche (depuis les Réglages, pour voir le verre).
#[tauri::command]
pub async fn show_palette(app: AppHandle) -> CommandResult<()> {
    windows::show_palette(&app);
    Ok(())
}

/// Où en est la synchronisation avec le serveur.
#[tauri::command]
pub async fn sync_status(app: AppHandle) -> CommandResult<SyncStatus> {
    Ok(sync::status(&app))
}

/// Connecte cet ordinateur à un compte du serveur DBB.
#[tauri::command]
pub async fn sync_login(
    app: AppHandle,
    server: String,
    username: String,
    password: String,
) -> CommandResult<SyncStatus> {
    sync::login(&app, &server, &username, &password).await
}

/// Déconnecte cet ordinateur du serveur ; ses fiches restent ici.
#[tauri::command]
pub async fn sync_logout(app: AppHandle) -> CommandResult<SyncStatus> {
    Ok(sync::logout(&app).await)
}

/// Synchronise tout de suite.
#[tauri::command]
pub async fn sync_now(app: AppHandle) -> CommandResult<SyncStatus> {
    sync::request(&app);
    Ok(sync::status(&app))
}

/// Où en sont les mises à jour (version installée, version disponible).
#[tauri::command]
pub async fn update_status(app: AppHandle) -> CommandResult<UpdateStatus> {
    Ok(updater::status(&app))
}

/// Cherche tout de suite une nouvelle version.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> CommandResult<UpdateStatus> {
    Ok(updater::check(&app).await)
}

/// Installe la nouvelle version puis relance DBB.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> CommandResult<()> {
    updater::install(&app).await
}

/// Où en est la dictée : activée, modèle téléchargé ou non.
#[tauri::command]
pub async fn voice_status(app: AppHandle) -> CommandResult<VoiceStatus> {
    Ok(voice::status(&app))
}

/// Active la dictée, ou la coupe.
#[tauri::command]
pub async fn voice_set_on(app: AppHandle, on: bool) -> CommandResult<VoiceStatus> {
    voice::set_on(&app, on).await
}

/// Choisit la langue parlée (`None` : celle de DBB).
#[tauri::command]
pub async fn voice_set_language(
    app: AppHandle,
    language: Option<Lang>,
) -> CommandResult<VoiceStatus> {
    voice::set_language(&app, language)
}

/// Coupe la dictée et supprime son modèle.
#[tauri::command]
pub async fn voice_delete_model(app: AppHandle) -> CommandResult<VoiceStatus> {
    voice::delete_model(&app).await
}

// Les quatre commandes d'une dictée ne sont pas `async` : Tauri les exécute alors dans l'ordre où
// la page les demande. Un arrêt ne peut pas passer devant l'ouverture du micro, et se perdre.

/// Ouvre le micro pour cette fenêtre, qui reçoit la suite par `to`.
#[tauri::command]
pub fn voice_start(window: WebviewWindow, to: voice::Listener) -> CommandResult<()> {
    voice::open(window.app_handle(), window.label(), to)
}

/// Ferme le micro et termine le texte.
#[tauri::command]
pub fn voice_stop(window: WebviewWindow) -> CommandResult<()> {
    voice::stop(window.app_handle(), window.label());
    Ok(())
}

/// Relit la dictée que le moteur n'a pas pu finir.
#[tauri::command]
pub fn voice_retry(window: WebviewWindow, to: voice::Listener) -> CommandResult<()> {
    voice::retry(window.app_handle(), window.label(), to);
    Ok(())
}

/// Ferme le micro et oublie ce qui a été dit.
#[tauri::command]
pub fn voice_cancel(window: WebviewWindow) -> CommandResult<()> {
    voice::cancel(window.app_handle(), window.label());
    Ok(())
}

/// Ouvre la page du système où autoriser le micro, ou en choisir un autre.
#[tauri::command]
pub async fn voice_system_settings(app: AppHandle, page: MicrophonePage) -> CommandResult<()> {
    match voice::system_page(page) {
        Some(address) => app
            .opener()
            .open_url(address, None::<&str>)
            .map_err(message),
        None => Ok(()),
    }
}

fn current_settings(app: &AppHandle, state: &AppState) -> Settings {
    Settings {
        shortcut: state
            .shortcut
            .lock()
            .map(|shortcut| shortcut.clone())
            .unwrap_or_default(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        data_dir: state.data_dir.display().to_string(),
        version: app.package_info().version.to_string(),
        entry_count: state
            .store()
            .ok()
            .and_then(|store| store.count().ok())
            .unwrap_or(0),
        shortcut_label: shortcut::label(state),
        ai: ai::settings(state),
        glass: appearance::glass_enabled(app),
        glass_native: glass::available(),
        glass_style: appearance::glass_style(app),
        glass_tint: appearance::glass_tint(app),
        kinds: kinds::load(state),
        language: language::chosen(state),
        system_language: language::of_system(),
    }
}
