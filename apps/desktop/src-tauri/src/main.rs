//! DBB, app de bureau : une barre de recherche ouverte par un raccourci global,
//! une fenêtre d'édition des fiches et une icône dans la barre des menus.

// Pas de fenêtre de console sous Windows en version finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod appearance;
mod commands;
mod glass;
mod kinds;
mod language;
mod office;
mod secrets;
mod server_messages;
mod shortcut;
mod sources;
mod state;
mod sync;
mod terminal;
mod tray;
mod updater;
mod voice;
mod windows;

use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::ShortcutState;

/// Argument ajouté quand le système lance DBB à l'ouverture de session :
/// l'app démarre alors sans afficher la barre de recherche.
const HIDDEN_ARG: &str = "--hidden";
/// `dbb --settings` ouvre directement les réglages.
const SETTINGS_ARG: &str = "--settings";
/// `dbb --new` ouvre directement une nouvelle fiche.
const NEW_ARG: &str = "--new";

/// Ouvre la fenêtre demandée par les arguments de la ligne de commande.
fn open_requested_window(app: &tauri::AppHandle, args: &[String]) -> tauri::Result<()> {
    if args.iter().any(|arg| arg == SETTINGS_ARG) {
        windows::open_settings(app, None, false)
    } else if args.iter().any(|arg| arg == NEW_ARG) {
        windows::open_editor(app, None, None)
    } else if !args.iter().any(|arg| arg == HIDDEN_ARG) {
        windows::show_palette(app);
        Ok(())
    } else {
        Ok(())
    }
}

fn main() {
    tauri::Builder::default()
        // Une seule instance : relancer DBB ouvre la barre de recherche (ou les réglages
        // avec `--settings`, une nouvelle fiche avec `--new`) dans l'app déjà lancée.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|arg| arg == SETTINGS_ARG || arg == NEW_ARG) {
                windows::show_palette(app);
            } else if let Err(err) = open_requested_window(app, &args) {
                eprintln!("DBB : {err}");
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        windows::toggle(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Sur Mac, DBB vit dans la barre des menus, sans icône dans le Dock.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let store = dbb_store::Store::open(data_dir.join("dbb.sqlite3"))?;
            app.manage(state::AppState::new(store, data_dir));
            // Avant les fenêtres et le menu, qui s'écrivent dans cette langue.
            language::start(&app.state::<state::AppState>());

            windows::create_palette(app.handle())?;
            shortcut::register_saved(app.handle());
            tray::create(app.handle())?;
            updater::start(app.handle());
            sync::start(app.handle());
            voice::start(app.handle());

            let args: Vec<String> = std::env::args().collect();
            open_requested_window(app.handle(), &args)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::similar_entries,
            commands::get_entry,
            commands::save_entry,
            commands::delete_entry,
            commands::set_favorite,
            commands::mark_consulted,
            commands::open_editor,
            commands::replace_editor,
            commands::open_settings,
            commands::hide_palette,
            commands::close_window,
            commands::copy_text,
            commands::open_url,
            commands::open_terminal,
            commands::list_sources,
            commands::add_source,
            commands::remove_source,
            commands::source_bytes,
            commands::source_text,
            commands::open_source,
            commands::reveal_source,
            commands::enlarge_palette,
            commands::get_settings,
            commands::set_shortcut,
            commands::set_autostart,
            commands::set_language,
            commands::open_data_folder,
            commands::suspend_shortcut,
            commands::resume_shortcut,
            commands::ai_set_provider,
            commands::ai_save_key,
            commands::ai_remove_key,
            commands::ai_set_model,
            commands::ai_set_ollama_url,
            commands::ai_ollama_models,
            commands::ai_chat,
            commands::update_status,
            commands::check_for_update,
            commands::install_update,
            commands::sync_status,
            commands::sync_login,
            commands::sync_logout,
            commands::sync_now,
            commands::set_glass,
            commands::set_glass_look,
            commands::window_glass,
            commands::show_palette,
            commands::get_kinds,
            commands::set_kind,
            commands::set_kind_order,
            commands::reset_kind,
            commands::voice_status,
            commands::voice_set_on,
            commands::voice_set_language,
            commands::voice_delete_model,
            commands::voice_start,
            commands::voice_stop,
            commands::voice_retry,
            commands::voice_cancel,
            commands::voice_system_settings,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer DBB")
        .run(|app, event| match event {
            // Fermer les fenêtres ne quitte pas DBB : on quitte depuis l'icône du menu.
            RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::Focused(focused),
                ..
            } => windows::note_focus(app, &label, focused),
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::Destroyed,
                ..
            } => voice::cancel(app, &label),
            _ => {}
        });
}
