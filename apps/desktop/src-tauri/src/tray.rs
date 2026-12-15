//! L'icône de DBB dans la barre des menus (Mac) ou la zone de notification (Windows, Linux).

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::AppHandle;

use crate::windows;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let search = MenuItem::with_id(app, "search", "Rechercher…", true, None::<&str>)?;
    let new_entry = MenuItem::with_id(app, "new", "Nouvelle fiche", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Réglages…", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter DBB", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&search, &new_entry, &settings, &separator, &quit])?;

    let builder = TrayIconBuilder::with_id("dbb")
        .tooltip("DBB")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "search" => windows::show_palette(app),
            "new" => {
                let _ = windows::open_editor(app, None, None);
            }
            "settings" => {
                let _ = windows::open_settings(app);
            }
            "quit" => app.exit(0),
            _ => {}
        });

    // Sur Mac, une icône « modèle » monochrome que le système adapte au thème clair ou sombre.
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(tauri::include_image!("icons/tray-template.png"));
    #[cfg(not(target_os = "macos"))]
    let builder = match app.default_window_icon() {
        Some(icon) => builder.icon(icon.clone()),
        None => builder,
    };

    builder.build(app)?;
    Ok(())
}
