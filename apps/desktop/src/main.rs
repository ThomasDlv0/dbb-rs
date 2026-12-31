//! Interface de DBB, écrite en Rust avec Leptos et compilée en WebAssembly.
//!
//! Toutes les fenêtres chargent la même page ; le fragment de l'URL choisit l'écran :
//! `#/palette` (barre de recherche), `#/editor` (fiche) ou `#/settings` (réglages).

mod api;
mod app;
mod attachments;
mod composer;
mod dictation;
mod diff;
mod editor;
mod flags;
mod glass;
mod highlight;
mod kind_switch;
mod kinds;
mod language;
mod language_picker;
mod logos;
mod markdown;
mod menu;
mod palette;
mod provider_menu;
mod settings;
mod sources;
mod sparkle;
mod util;
mod voice_card;
mod wave;

fn main() {
    console_error_panic_hook::set_once();
    language::apply();
    leptos::mount::mount_to_body(app::App);
}
