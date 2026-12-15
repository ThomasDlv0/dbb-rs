//! DBB, app de bureau : une barre de recherche ouverte par un raccourci global,
//! une fenêtre d'édition des fiches et une icône dans la barre des menus.

// Pas de fenêtre de console sous Windows en version finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod shortcut;
mod state;
mod tray;
mod windows;

use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::ShortcutState;

/// Argument ajouté quand le système lance DBB à l'ouverture de session :
/// l'app démarre alors sans afficher la barre de recherche.
const HIDDEN_ARG: &str = "--hidden";

fn main() {
    tauri::Builder::default()
        // Une seule instance : relancer DBB ouvre simplement la barre de recherche.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::show_palette(app);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        windows::toggle_palette(app);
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
        .setup(|app| {
            // Sur Mac, DBB vit dans la barre des menus, sans icône dans le Dock.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let store = dbb_store::Store::open(data_dir.join("dbb.sqlite3"))?;
            app.manage(state::AppState::new(store, data_dir));

            windows::create_palette(app.handle())?;
            tray::create(app.handle())?;
            shortcut::register_saved(app.handle());

            if !std::env::args().any(|arg| arg == HIDDEN_ARG) {
                windows::show_palette(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::get_entry,
            commands::save_entry,
            commands::delete_entry,
            commands::open_editor,
            commands::open_settings,
            commands::hide_palette,
            commands::close_window,
            commands::copy_text,
            commands::open_url,
            commands::get_settings,
            commands::set_shortcut,
            commands::set_autostart,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer DBB")
        .run(|_app, event| {
            // Fermer les fenêtres ne quitte pas DBB : on quitte depuis l'icône du menu.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}
