//! Les commandes appelées par l'interface.
//!
//! Elles sont toutes asynchrones : Tauri les exécute alors hors du fil principal, ce qui
//! est obligatoire sous Windows pour celles qui créent des fenêtres.

use dbb_types::{Entry, EntryInput, SearchHit, Settings};
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

use crate::state::AppState;
use crate::{shortcut, windows};

type CommandResult<T> = Result<T, String>;

fn message(err: impl std::fmt::Display) -> String {
    err.to_string()
}

#[tauri::command]
pub async fn search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
) -> CommandResult<Vec<SearchHit>> {
    let limit = limit.unwrap_or(50).clamp(1, 200) as usize;
    let hits = state.store()?.search(&query, limit).map_err(message)?;
    // En développement, trace les recherches : utile pour vérifier que l'interface répond.
    #[cfg(debug_assertions)]
    eprintln!("[dbb] recherche « {query} » : {} résultat(s)", hits.len());
    Ok(hits)
}

#[tauri::command]
pub async fn get_entry(state: State<'_, AppState>, id: String) -> CommandResult<Option<Entry>> {
    state.store()?.get(&id).map_err(message)
}

#[tauri::command]
pub async fn save_entry(state: State<'_, AppState>, input: EntryInput) -> CommandResult<Entry> {
    state.store()?.save(input).map_err(message)
}

#[tauri::command]
pub async fn delete_entry(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.store()?.delete(&id).map_err(message)
}

#[tauri::command]
pub async fn open_editor(
    app: AppHandle,
    id: Option<String>,
    title: Option<String>,
) -> CommandResult<()> {
    windows::hide_palette(&app);
    windows::open_editor(&app, id, title).map_err(message)
}

#[tauri::command]
pub async fn open_settings(app: AppHandle) -> CommandResult<()> {
    windows::hide_palette(&app);
    windows::open_settings(&app).map_err(message)
}

#[tauri::command]
pub async fn hide_palette(app: AppHandle) -> CommandResult<()> {
    windows::hide_palette(&app);
    Ok(())
}

/// Ferme la fenêtre qui appelle la commande (éditeur ou réglages).
#[tauri::command]
pub async fn close_window(window: WebviewWindow) -> CommandResult<()> {
    window.close().map_err(message)
}

#[tauri::command]
pub async fn copy_text(app: AppHandle, text: String) -> CommandResult<()> {
    app.clipboard().write_text(text).map_err(message)
}

/// Ouvre un lien d'une fiche dans le navigateur. Seuls les liens web et e-mail sont permis.
#[tauri::command]
pub async fn open_url(app: AppHandle, url: String) -> CommandResult<()> {
    let allowed = ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme));
    if !allowed {
        return Err("Seuls les liens web et e-mail peuvent être ouverts.".into());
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
) -> CommandResult<Settings> {
    shortcut::change(&app, &shortcut)?;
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
    Ok(current_settings(&app, &state))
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
    }
}
