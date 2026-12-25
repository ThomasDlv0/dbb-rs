//! Interface de DBB, écrite en Rust avec Leptos et compilée en WebAssembly.
//!
//! Toutes les fenêtres chargent la même page ; le fragment de l'URL choisit l'écran :
//! `#/palette` (barre de recherche), `#/editor` (fiche) ou `#/settings` (réglages).

mod api;
mod app;
mod attachments;
mod diff;
mod editor;
mod glass;
mod highlight;
mod kind_switch;
mod kinds;
mod logos;
mod markdown;
mod palette;
mod provider_menu;
mod settings;
mod sources;
mod sparkle;
mod util;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
