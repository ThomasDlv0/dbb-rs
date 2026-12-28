//! La langue de l'interface.
//!
//! L'app la donne dans l'adresse de chaque fenêtre (`lang=en`), pour qu'elle soit connue avant
//! le premier affichage. Dans un navigateur (mode démo), c'est `?lang=en`, le choix fait dans les
//! Réglages, ou la langue du navigateur.

use dbb_types::{set_lang, t, Lang};
use leptos::prelude::*;

use crate::flags::flag;
use crate::menu::Choice;
use crate::util;

/// Où le mode démo retient la langue choisie.
pub const DEMO_KEY: &str = "dbb.language";

/// Le choix des Réglages : une langue, ou celle du système.
impl Choice for Option<Lang> {
    fn name(self) -> &'static str {
        self.map_or(t!("Automatique", "Automatic"), Lang::name)
    }

    fn icon(self) -> AnyView {
        flag(self)
    }

    fn lang(self) -> Option<&'static str> {
        self.map(Lang::as_str)
    }
}

/// Met la page dans sa langue. À faire avant de l'afficher.
pub fn apply() {
    let lang = util::window_param("lang")
        .or_else(|| util::local_get(DEMO_KEY).filter(|_| !crate::api::in_app()))
        .and_then(|value| Lang::parse(&value))
        .unwrap_or_else(of_browser);
    set_lang(lang);
    // Pour les lecteurs d'écran, la césure et le correcteur orthographique.
    if let Some(root) = util::document().document_element() {
        let _ = root.set_attribute("lang", lang.as_str());
    }
}

/// La langue de DBB d'après celles du navigateur.
fn of_browser() -> Lang {
    let languages = util::window().navigator().languages();
    Lang::preferred(languages.iter().filter_map(|language| language.as_string()))
}

/// Recharge la fenêtre à cette adresse (`/palette?lang=en`) : le reste de la page est refait dans
/// la nouvelle langue.
pub fn reload_at(address: &str) {
    let location = util::window().location();
    let _ = location.set_hash(address);
    let _ = location.reload();
}
