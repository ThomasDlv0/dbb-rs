//! DBB, app de bureau : une barre de recherche ouverte par un raccourci global,
//! une fenêtre d'édition des fiches et une icône dans la barre des menus.

// Pas de fenêtre de console sous Windows en version finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod appearance;
mod commands;
mod connector;
mod drafts;
mod export;
mod glass;
mod import;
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
mod unsaved;
mod updater;
mod voice;
mod windows;

use dbb_types::{t, tf};
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_opener::OpenerExt;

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

/// Le menu de DBB sur Mac. Il ne se voit pas, puisque DBB n'est pas dans le Dock, mais ses raccourcis
/// servent dans toutes les fenêtres (⌘C, ⌘V, ⌘W…). C'est celui de Tauri, sauf « Quitter » : le sien
/// ferme DBB sur-le-champ, sans demander quoi faire d'un texte pas enregistré.
#[cfg(target_os = "macos")]
fn app_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};

    let menu = Menu::default(app)?;
    let items = menu.items()?;
    if let Some(app_items) = items.first().and_then(|item| item.as_submenu()) {
        if let Some(quit) = app_items.items()?.last() {
            app_items.remove(quit)?;
        }
        // Le menu de l'icône répond aussi à cet identifiant.
        app_items.append(&MenuItem::with_id(
            app,
            "quit",
            t!("Quitter DBB", "Quit DBB"),
            true,
            Some("CmdOrCtrl+Q"),
        )?)?;
    }
    Ok(menu)
}

/// Les fiches ne se lisent qu'avec le compte de la personne. Sous Linux, son dossier personnel est
/// parfois ouvert aux autres comptes de l'ordinateur.
fn keep_private(folder: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = folder;
}

/// La base ne s'ouvre pas (fichier abîmé, disque plein…) : DBB le dit, puis s'arrête. Sans ce message,
/// un double-clic sur son icône ne ferait rien du tout.
fn tell_unreadable(app: &tauri::AppHandle, err: &dbb_store::Error, database: std::path::PathBuf) {
    eprintln!("DBB : {err} ({})", database.display());
    dbb_types::set_lang(language::of_system());
    let message = tf!(
        "DBB n'arrive pas à ouvrir tes fiches ({err}).\n\nElles sont dans ce fichier : {path}\n\nSi tu les synchronises, renomme-le, relance DBB et reconnecte-toi : elles reviendront du serveur.",
        "DBB can't open your notes ({err}).\n\nThey are in this file: {path}\n\nIf you sync them, rename it, start DBB again and sign in: they'll come back from the server.",
        err,
        path = database.display()
    );
    let show = t!("Afficher la base de fiches", "Show the notes database");
    let quit = t!("Quitter DBB", "Quit DBB");
    let handle = app.clone();
    app.dialog()
        .message(message)
        .title("DBB")
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCancelCustom(
            show.into(),
            quit.into(),
        ))
        .show(move |show| {
            if show {
                let _ = handle.opener().reveal_item_in_dir(&database);
            }
            handle.exit(1);
        });
}

fn main() {
    let context = tauri::generate_context!();
    // Lancé par l'app d'une IA, DBB lui répond et ne montre rien. Avant tout le reste : ce n'est pas
    // une deuxième fenêtre de DBB.
    if std::env::args().any(|arg| arg == connector::ARG) {
        if let Err(err) = connector::run(&context.config().identifier) {
            eprintln!("DBB : {err}");
            std::process::exit(1);
        }
        return;
    }

    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(app_menu);
    builder
        // Une seule instance : relancer DBB ouvre la barre de recherche (ou les réglages
        // avec `--settings`, une nouvelle fiche avec `--new`) dans l'app déjà lancée.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // La base ne s'est pas ouverte : il n'y a rien à montrer d'autre que ce message.
            if app.try_state::<state::AppState>().is_none() {
                return;
            }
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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Sur Mac, DBB vit dans la barre des menus, sans icône dans le Dock.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            keep_private(&data_dir);
            let database = data_dir.join("dbb.sqlite3");
            let store = match dbb_store::Store::open(&database) {
                Ok(store) => store,
                Err(err) => {
                    tell_unreadable(app.handle(), &err, database);
                    return Ok(());
                }
            };
            app.manage(state::AppState::new(store, data_dir));
            app.manage(unsaved::Unsaved::default());
            app.manage(drafts::Drafts::default());
            app.manage(ai::Running::default());
            // Avant les fenêtres et le menu, qui s'écrivent dans cette langue.
            language::start(&app.state::<state::AppState>());

            windows::create_palette(app.handle())?;
            shortcut::register_saved(app.handle());
            tray::create(app.handle())?;
            updater::start(app.handle());
            sync::start(app.handle());
            voice::start(app.handle());

            let args: Vec<String> = std::env::args().collect();
            let asked = |wanted: &str| args.iter().any(|arg| arg == wanted);
            // Un texte pas enregistré revient à la place de la barre de recherche. Lancé avec
            // l'ordinateur, DBB ne montre rien : il attend le raccourci.
            let drafts = drafts::reopen(app.handle(), !asked(HIDDEN_ARG));
            if drafts == 0 || asked(SETTINGS_ARG) || asked(NEW_ARG) {
                open_requested_window(app.handle(), &args)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::similar_entries,
            commands::get_entry,
            commands::save_entry,
            commands::delete_entry,
            commands::list_trash,
            commands::restore_entry,
            commands::empty_trash,
            commands::export_entries,
            commands::import_entries,
            commands::set_favorite,
            commands::mark_consulted,
            commands::open_editor,
            commands::replace_editor,
            commands::open_settings,
            commands::hide_palette,
            commands::close_window,
            commands::set_unsaved,
            commands::unsaved_question_shown,
            commands::keep_draft,
            commands::get_draft,
            commands::stay_open,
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
            commands::ai_apps,
            commands::connect_ai_app,
            commands::suspend_shortcut,
            commands::resume_shortcut,
            commands::ai_set_provider,
            commands::ai_save_key,
            commands::ai_remove_key,
            commands::ai_set_model,
            commands::ai_set_ollama_url,
            commands::ai_ollama_models,
            commands::ai_chat,
            commands::ai_stop,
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
        .build(context)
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
            } => {
                voice::cancel(app, &label);
                ai::stop(app, &label);
                unsaved::set(app, &label, false);
                windows::give_keyboard_back(app);
            }
            _ => {}
        });
}
