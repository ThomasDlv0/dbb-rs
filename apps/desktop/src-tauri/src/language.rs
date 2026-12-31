//! La langue de DBB : celle du système, sauf si on en choisit une dans Réglages → Général.
//!
//! Elle est connue avant la création des fenêtres, qui la reçoivent dans leur adresse. Quand elle
//! change, le menu de l'icône est réécrit et chaque page se recharge.

use dbb_types::{lang, set_lang, Lang};
use tauri::{AppHandle, Emitter};

use crate::state::AppState;
use crate::{sync, tray, updater, windows};

const SETTING: &str = "language";
/// Événement envoyé aux fenêtres, avec les paramètres à mettre dans leur adresse avant de se
/// recharger.
const EVENT: &str = "language-changed";

/// La langue que donne le système, d'après l'ordre de préférence de la personne.
pub fn of_system() -> Lang {
    Lang::preferred(sys_locale::get_locales())
}

/// La langue choisie dans les réglages. `None` : celle du système.
pub fn chosen(state: &AppState) -> Option<Lang> {
    let saved = state.store().ok()?.setting(SETTING).ok().flatten()?;
    Lang::parse(&saved)
}

/// Met DBB dans sa langue, au démarrage.
pub fn start(state: &AppState) {
    set_lang(chosen(state).unwrap_or_else(of_system));
}

/// Change la langue (`None` : celle du système), tout de suite et partout.
pub fn change(app: &AppHandle, state: &AppState, choice: Option<Lang>) -> Result<(), String> {
    state
        .store()?
        .set_setting(SETTING, choice.map_or("", Lang::as_str))
        .map_err(|err| err.to_string())?;
    let next = choice.unwrap_or_else(of_system);
    if next == lang() {
        return Ok(());
    }
    set_lang(next);
    tray::translate(app);
    windows::translate(app);
    // Une erreur affichée dans les Réglages est écrite dans l'ancienne langue : on réessaie.
    sync::request(app);
    updater::retry(app);
    let _ = app.emit(EVENT, windows::page_params(app));
    Ok(())
}
