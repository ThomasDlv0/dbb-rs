//! L'icône de DBB dans la barre des menus (Mac) ou la zone de notification (Windows, Linux),
//! avec un menu qui donne accès aux réglages principaux sans ouvrir de fenêtre. Quand une
//! mise à jour est disponible, une pastille orange s'affiche sur l'icône et le menu propose
//! de l'installer.

use std::sync::atomic::{AtomicBool, Ordering};

use dbb_types::{pretty_shortcut, pretty_shortcut_labeled, t, tf, Leaving, SHORTCUT_PRESETS};
use tauri::menu::{
    CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::Shortcut;
use tauri_plugin_opener::OpenerExt;

use crate::state::AppState;
use crate::{shortcut, unsaved, updater, windows};

const MAC: bool = cfg!(target_os = "macos");
const TRAY_ID: &str = "dbb";
/// Orange de la pastille « mise à jour » (orange système d'Apple).
const BADGE_ORANGE: [u8; 3] = [0xFF, 0x95, 0x00];
/// Préfixe des identifiants des raccourcis proposés : `shortcut:Alt+Space`…
const PRESET_PREFIX: &str = "shortcut:";

/// Les éléments du menu : leurs textes changent avec la langue, et certains avec l'état de
/// l'app.
pub struct TrayMenu {
    menu: Menu<Wry>,
    search: MenuItem<Wry>,
    new_entry: MenuItem<Wry>,
    shortcut_menu: Submenu<Wry>,
    presets: Vec<(&'static str, CheckMenuItem<Wry>)>,
    custom: CheckMenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
    settings: MenuItem<Wry>,
    info: MenuItem<Wry>,
    data_folder: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    /// « Installer la mise à jour… », placé en tête du menu quand il y en a une.
    update: MenuItem<Wry>,
    update_separator: PredefinedMenuItem<Wry>,
    update_shown: AtomicBool,
}

/// Ce que l'icône du menu montre des mises à jour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateBadge {
    /// DBB est à jour.
    UpToDate,
    /// Une version plus récente attend d'être installée.
    Available(String),
    /// Téléchargement en cours, avec le pourcentage quand il est connu.
    Installing(Option<u8>),
}

impl From<Option<String>> for UpdateBadge {
    fn from(available: Option<String>) -> Self {
        available.map_or(Self::UpToDate, Self::Available)
    }
}

/// Le texte d'un élément du menu, dans la langue de l'app.
fn text(id: &str) -> String {
    let text = match id {
        "search" => t!("Rechercher…", "Search…"),
        "new" => t!("Nouvelle fiche", "New note"),
        "shortcuts" => t!("Raccourci clavier", "Keyboard shortcut"),
        "shortcut-custom" => t!("Personnaliser…", "Customize…"),
        "autostart" => t!("Lancer à l'ouverture de session", "Open at login"),
        "settings" => t!("Réglages…", "Settings…"),
        "data-folder" => t!("Afficher la base de fiches", "Show the notes database"),
        "quit" => t!("Quitter DBB", "Quit DBB"),
        "update" => t!("Installer la mise à jour…", "Install the update…"),
        other => {
            return other
                .strip_prefix(PRESET_PREFIX)
                .map_or_else(|| "DBB".into(), |shortcut| pretty_shortcut(shortcut, MAC));
        }
    };
    text.to_string()
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str| MenuItem::with_id(app, id, text(id), true, None::<&str>);
    let check_item =
        |id: &str| CheckMenuItem::with_id(app, id, text(id), true, false, None::<&str>);
    let search = item("search")?;
    let new_entry = item("new")?;

    // Sous-menu « Raccourci clavier » : les raccourcis proposés, puis un choix libre.
    let presets = SHORTCUT_PRESETS
        .iter()
        .map(|accelerator| {
            check_item(&format!("{PRESET_PREFIX}{accelerator}")).map(|item| (*accelerator, item))
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let custom = check_item("shortcut-custom")?;
    let shortcut_separator = PredefinedMenuItem::separator(app)?;
    let mut shortcut_items: Vec<&dyn IsMenuItem<Wry>> = presets
        .iter()
        .map(|(_, item)| item as &dyn IsMenuItem<Wry>)
        .collect();
    shortcut_items.push(&shortcut_separator);
    shortcut_items.push(&custom);
    let shortcut_menu =
        Submenu::with_id_and_items(app, "shortcuts", text("shortcuts"), true, &shortcut_items)?;

    let autostart = check_item("autostart")?;
    let settings = item("settings")?;
    let info = MenuItem::with_id(app, "info", text("info"), false, None::<&str>)?;
    let data_folder = item("data-folder")?;
    let quit = item("quit")?;
    let update = item("update")?;
    let update_separator = PredefinedMenuItem::separator(app)?;
    let separators = [
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
    ];

    let menu = Menu::with_items(
        app,
        &[
            &search,
            &new_entry,
            &separators[0],
            &shortcut_menu,
            &autostart,
            &settings,
            &separators[1],
            &info,
            &data_folder,
            &separators[2],
            &quit,
        ],
    )?;

    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("DBB")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(handle_menu_event);

    // Sur Mac, une icône « modèle » monochrome que le système adapte au thème clair ou sombre.
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(tauri::include_image!("icons/tray-template.png"));
    #[cfg(not(target_os = "macos"))]
    let builder = match app.default_window_icon() {
        Some(icon) => builder.icon(icon.clone()),
        None => builder,
    };
    builder.build(app)?;

    app.manage(TrayMenu {
        menu,
        search,
        new_entry,
        shortcut_menu,
        presets,
        custom,
        autostart,
        settings,
        info,
        data_folder,
        quit,
        update,
        update_separator,
        update_shown: AtomicBool::new(false),
    });
    refresh(app);
    Ok(())
}

/// La langue a changé : le menu est réécrit.
pub fn translate(app: &AppHandle) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    for item in [
        &menu.search,
        &menu.new_entry,
        &menu.settings,
        &menu.data_folder,
        &menu.quit,
    ] {
        let _ = item.set_text(text(item.id().as_ref()));
    }
    let _ = menu.shortcut_menu.set_text(text("shortcuts"));
    let _ = menu.autostart.set_text(text("autostart"));
    for (_, item) in &menu.presets {
        let _ = item.set_text(text(item.id().as_ref()));
    }
    refresh(app);
    show_update(app, updater::badge(app));
}

fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        "search" => windows::show_palette(app),
        "update" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                // L'erreur éventuelle est notée par `updater` et reste visible dans le menu
                // et les Réglages.
                let _ = updater::install(&app).await;
            });
        }
        "new" => {
            let _ = windows::open_editor(app, None, None);
        }
        "settings" => {
            let _ = windows::open_settings(app, None, false);
        }
        "shortcut-custom" => {
            let _ = windows::open_settings(app, Some("general"), false);
        }
        "autostart" => {
            let autolaunch = app.autolaunch();
            let enable = !autolaunch.is_enabled().unwrap_or(false);
            let result = if enable {
                autolaunch.enable()
            } else {
                autolaunch.disable()
            };
            if let Err(err) = result {
                eprintln!("DBB : impossible de modifier le lancement au démarrage : {err}");
            }
        }
        "data-folder" => {
            let database = app.state::<AppState>().data_dir.join("dbb.sqlite3");
            if let Err(err) = app.opener().reveal_item_in_dir(database) {
                eprintln!("DBB : impossible d'afficher la base de fiches : {err}");
            }
        }
        "quit" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if unsaved::settled(&app, Leaving::Quit).await {
                    app.exit(0);
                }
            });
        }
        other => {
            if let Some(accelerator) = other.strip_prefix(PRESET_PREFIX) {
                if let Err(err) = shortcut::change(app, accelerator, None) {
                    eprintln!("DBB : {err}");
                }
            }
        }
    }
    refresh(app);
}

/// Met le menu à jour : raccourci coché, lancement au démarrage, nombre de fiches.
pub fn refresh(app: &AppHandle) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let state = app.state::<AppState>();
    let current = state
        .shortcut
        .lock()
        .map(|shortcut| shortcut.clone())
        .unwrap_or_default();
    let current_key = current.parse::<Shortcut>().ok();

    let mut is_preset = false;
    for (accelerator, item) in &menu.presets {
        let selected = current_key.is_some() && accelerator.parse::<Shortcut>().ok() == current_key;
        is_preset |= selected;
        let _ = item.set_checked(selected);
    }
    let _ = menu.custom.set_checked(!is_preset);
    let label = shortcut::label(&state);
    let _ = menu.custom.set_text(if is_preset {
        text("shortcut-custom")
    } else {
        tf!(
            "Autre : {shortcut}…",
            "Other: {shortcut}…",
            shortcut = pretty_shortcut_labeled(&current, label.as_deref(), MAC)
        )
    });
    // Le raccourci actif s'affiche à droite de « Rechercher… ». Seulement pour les
    // raccourcis proposés : le système afficherait les autres avec les lettres d'un
    // clavier QWERTY.
    let accelerator = is_preset.then_some(current.as_str());
    if menu.search.set_accelerator(accelerator).is_err() {
        let _ = menu.search.set_accelerator(None::<&str>);
    }

    let _ = menu
        .autostart
        .set_checked(app.autolaunch().is_enabled().unwrap_or(false));

    let count = state
        .store()
        .ok()
        .and_then(|store| store.count().ok())
        .unwrap_or(0);
    let _ = menu.info.set_text(tf!(
        "{notes} · version {version}",
        "{notes} · version {version}",
        notes = entries_label(count),
        version = app.package_info().version
    ));
}

pub fn entries_label(count: i64) -> String {
    match count {
        0 => t!("Aucune fiche", "No notes").to_string(),
        1 => t!("1 fiche", "1 note").to_string(),
        count => tf!("{count} fiches", "{count} notes", count),
    }
}

/// Affiche (ou retire) la mise à jour disponible : pastille orange sur l'icône, entrée en
/// tête du menu et bulle d'aide.
pub fn show_update(app: &AppHandle, badge: UpdateBadge) {
    #[cfg(debug_assertions)]
    eprintln!("[dbb] icône du menu, mise à jour : {badge:?}");
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let tray = app.tray_by_id(TRAY_ID);
    match &badge {
        UpdateBadge::UpToDate => {
            if let Some(tray) = &tray {
                let _ = tray.set_tooltip(Some("DBB"));
            }
        }
        UpdateBadge::Available(version) => {
            let _ = menu.update.set_text(tf!(
                "Installer la mise à jour {version}…",
                "Install update {version}…",
                version
            ));
            let _ = menu.update.set_enabled(true);
            if let Some(tray) = &tray {
                let _ = tray.set_tooltip(Some(tf!(
                    "DBB : version {version} disponible",
                    "DBB: version {version} available",
                    version
                )));
            }
        }
        UpdateBadge::Installing(percent) => {
            let _ = menu.update.set_text(match percent {
                Some(percent) => tf!(
                    "Téléchargement de la mise à jour… {percent}\u{202f}%",
                    "Downloading the update… {percent}%",
                    percent
                ),
                None => t!(
                    "Téléchargement de la mise à jour…",
                    "Downloading the update…"
                )
                .to_string(),
            });
            let _ = menu.update.set_enabled(false);
        }
    }

    let visible = badge != UpdateBadge::UpToDate;
    if menu.update_shown.swap(visible, Ordering::SeqCst) == visible {
        return;
    }
    if visible {
        let _ = menu.menu.insert(&menu.update_separator, 0);
        let _ = menu.menu.insert(&menu.update, 0);
    } else {
        let _ = menu.menu.remove(&menu.update);
        let _ = menu.menu.remove(&menu.update_separator);
    }
    if let Some(tray) = &tray {
        set_badge(app, tray, visible);
    }
}

/// Sur Mac, l'icône reste une image « modèle » que le système recolore selon la barre des
/// menus (claire ou sombre) : la pastille est posée par-dessus, en haut à droite, là où une
/// variante de l'icône se creuse pour elle.
#[cfg(target_os = "macos")]
fn set_badge(_app: &AppHandle, tray: &TrayIcon, visible: bool) {
    let icon = if visible {
        tauri::include_image!("icons/tray-template-badge.png")
    } else {
        tauri::include_image!("icons/tray-template.png")
    };
    if let Err(err) = tray.set_icon_templated(Some(icon)) {
        eprintln!("DBB : impossible de changer l'icône du menu : {err}");
    }
    let _ = tray.with_inner_tray_icon(move |inner| {
        if let Some(item) = inner.ns_status_item() {
            mac_badge::set(&item, visible);
        }
    });
}

/// Sous Windows et Linux, l'icône est en couleur : on dessine la pastille dedans.
#[cfg(not(target_os = "macos"))]
fn set_badge(app: &AppHandle, tray: &TrayIcon, visible: bool) {
    let Some(icon) = app.default_window_icon() else {
        return;
    };
    let icon = if visible {
        tauri::image::Image::new_owned(
            with_badge(icon.rgba(), icon.width(), icon.height()),
            icon.width(),
            icon.height(),
        )
    } else {
        icon.clone()
    };
    if let Err(err) = tray.set_icon(Some(icon)) {
        eprintln!("DBB : impossible de changer l'icône du menu : {err}");
    }
}

#[cfg(target_os = "macos")]
mod mac_badge {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSImage, NSImageView, NSStatusItem};
    use objc2_foundation::{NSData, NSPoint, NSRect, NSSize};

    /// Pastille orange de 12 pixels, affichée sur 6 points (net sur écran Retina).
    const DOT_PNG: &[u8] = include_bytes!("../icons/tray-badge.png");
    const DOT_SIZE: f64 = 6.0;
    /// Centre de la pastille par rapport au centre de l'icône (22 points de côté), vers la
    /// droite et vers le haut. Le creux de `tray-badge.svg` a le même centre.
    const OFFSET: f64 = 7.5;

    thread_local! {
        static BADGE: RefCell<Option<Retained<NSImageView>>> = const { RefCell::new(None) };
    }

    pub fn set(item: &NSStatusItem, visible: bool) {
        // AppKit ne se manipule que depuis le fil principal, où Tauri exécute ce code.
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(button) = item.button(mtm) else {
            return;
        };
        BADGE.with(|badge| {
            let mut badge = badge.borrow_mut();
            if badge.is_none() {
                if !visible {
                    return;
                }
                let Some(image) =
                    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(DOT_PNG))
                else {
                    return;
                };
                image.setSize(NSSize::new(DOT_SIZE, DOT_SIZE));
                let view = NSImageView::imageViewWithImage(&image, mtm);
                button.addSubview(&view);
                *badge = Some(view);
            }
            let Some(view) = badge.as_ref() else {
                return;
            };
            let bounds = button.bounds();
            let center_x = bounds.size.width / 2.0 + OFFSET;
            let center_y = if button.isFlipped() {
                bounds.size.height / 2.0 - OFFSET
            } else {
                bounds.size.height / 2.0 + OFFSET
            };
            view.setFrame(NSRect::new(
                NSPoint::new(center_x - DOT_SIZE / 2.0, center_y - DOT_SIZE / 2.0),
                NSSize::new(DOT_SIZE, DOT_SIZE),
            ));
            view.setHidden(!visible);
        });
    }
}

/// Dessine la pastille orange en haut à droite d'une icône RGBA, entourée d'un fin liseré
/// transparent qui la détache du dessin.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn with_badge(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut pixels = rgba.to_vec();
    let size = width.min(height) as f64;
    let radius = size * 0.22;
    let gap = size * 0.07;
    let margin = size * 0.02;
    let center_x = width as f64 - radius - margin;
    let center_y = radius + margin;
    for y in 0..height {
        for x in 0..width {
            let distance =
                ((x as f64 + 0.5 - center_x).powi(2) + (y as f64 + 0.5 - center_y).powi(2)).sqrt();
            // Couverture lissée : 1 au centre, 0 au-delà du bord, entre les deux sur 1 pixel.
            let clear = (radius + gap + 0.5 - distance).clamp(0.0, 1.0);
            let dot = (radius + 0.5 - distance).clamp(0.0, 1.0);
            if clear == 0.0 {
                continue;
            }
            let i = ((y * width + x) * 4) as usize;
            let below = pixels[i + 3] as f64 / 255.0 * (1.0 - clear);
            let alpha = dot + below * (1.0 - dot);
            for channel in 0..3 {
                let color = BADGE_ORANGE[channel] as f64 * dot
                    + pixels[i + channel] as f64 * below * (1.0 - dot);
                pixels[i + channel] = if alpha > 0.0 {
                    (color / alpha).round() as u8
                } else {
                    0
                };
            }
            pixels[i + 3] = (alpha * 255.0).round() as u8;
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * width + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    #[test]
    fn the_badge_is_an_orange_dot_in_the_top_right_corner() {
        let size = 64;
        let icon = vec![40u8; (size * size * 4) as usize];
        let badged = with_badge(&icon, size, size);
        // Centre de la pastille : orange, opaque.
        let center = (size as f64 - size as f64 * 0.24) as u32;
        let top = (size as f64 * 0.24) as u32;
        assert_eq!(pixel(&badged, size, center, top), [0xFF, 0x95, 0x00, 255]);
        // Juste au-delà de la pastille : le liseré transparent.
        let ring = center - (size as f64 * 0.22 + size as f64 * 0.04) as u32;
        assert_eq!(pixel(&badged, size, ring, top)[3], 0);
        // Le reste de l'icône ne bouge pas.
        assert_eq!(pixel(&badged, size, 5, size - 5), [40, 40, 40, 40]);
    }

    #[test]
    fn the_update_menu_follows_the_available_version() {
        assert_eq!(UpdateBadge::from(None), UpdateBadge::UpToDate);
        assert_eq!(
            UpdateBadge::from(Some("0.2.0".to_string())),
            UpdateBadge::Available("0.2.0".to_string())
        );
    }
}
