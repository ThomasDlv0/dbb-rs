//! Les noms, les couleurs, les modèles et l'ordre des types de fiche, que chacun adapte dans
//! Réglages → Fiches.
//! Ils restent sur cet ordinateur, avec les autres réglages : les fiches gardent
//! l'identifiant de leur type, donc la synchronisation n'en dépend pas.

use std::sync::Mutex;

use dbb_types::{EntryKind, Kinds};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

const SETTING: &str = "kinds";
/// Événement envoyé aux fenêtres quand un type change : l'éditeur et la barre de recherche
/// affichent aussitôt ses nouveaux noms et sa couleur.
pub const EVENT: &str = "kinds-changed";

/// Une modification à la fois : deux saisies rapprochées ne s'écrasent pas.
static WRITING: Mutex<()> = Mutex::new(());

/// Les types tels que la personne les a choisis.
pub fn load(state: &AppState) -> Kinds {
    state
        .store()
        .ok()
        .and_then(|store| store.setting(SETTING).ok().flatten())
        .map(|saved| read(&saved))
        .unwrap_or_default()
}

/// Relit les réglages enregistrés. Abîmés, ils laissent place aux types d'origine.
fn read(saved: &str) -> Kinds {
    serde_json::from_str::<Kinds>(saved)
        .map(|kinds| kinds.cleaned())
        .unwrap_or_default()
}

/// Renomme un type, change son nom court, son modèle ou sa couleur.
pub fn set(
    app: &AppHandle,
    kind: EntryKind,
    label: &str,
    short_label: &str,
    template: &str,
    color: Option<&str>,
) -> Result<Kinds, String> {
    update(app, |kinds| {
        kinds.set(kind, label, short_label, template);
        kinds.set_color(kind, color);
    })
}

/// Change l'ordre des types.
pub fn set_order(app: &AppHandle, order: &[EntryKind]) -> Result<Kinds, String> {
    update(app, |kinds| kinds.set_order(order))
}

/// Remet un type comme à l'origine.
pub fn reset(app: &AppHandle, kind: EntryKind) -> Result<Kinds, String> {
    update(app, |kinds| kinds.reset(kind))
}

fn update(app: &AppHandle, change: impl FnOnce(&mut Kinds)) -> Result<Kinds, String> {
    let _writing = WRITING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let state = app.state::<AppState>();
    let mut kinds = load(&state);
    change(&mut kinds);
    let saved = serde_json::to_string(&kinds).map_err(|err| err.to_string())?;
    state
        .store()?
        .set_setting(SETTING, &saved)
        .map_err(|err| err.to_string())?;
    let _ = app.emit(EVENT, &kinds);
    Ok(kinds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_changed_is_saved_and_read_back() {
        let mut kinds = Kinds::default();
        assert_eq!(serde_json::to_string(&kinds).unwrap(), "{}");

        kinds.set(EntryKind::Note, "Recette", "", "## Ingrédients\n");
        let saved = serde_json::to_string(&kinds).unwrap();
        assert_eq!(
            saved,
            r###"{"note":{"label":"Recette","template":"## Ingrédients\n"}}"###
        );
        assert_eq!(read(&saved), kinds);

        kinds.reset(EntryKind::Note);
        kinds.set_color(EntryKind::Snippet, Some("#1d4ed8"));
        let saved = serde_json::to_string(&kinds).unwrap();
        assert_eq!(saved, r##"{"snippet":{"color":"#1d4ed8"}}"##);
        assert_eq!(read(&saved), kinds);

        kinds.reset(EntryKind::Snippet);
        kinds.set_order(&[EntryKind::Snippet, EntryKind::Fix, EntryKind::Note]);
        let saved = serde_json::to_string(&kinds).unwrap();
        assert_eq!(saved, r#"{"order":["snippet","fix","note"]}"#);
        assert_eq!(read(&saved), kinds);
    }

    #[test]
    fn a_damaged_setting_gives_back_the_original_kinds() {
        assert_eq!(read("pas du json"), Kinds::default());
        assert_eq!(read(r#"{"fix":{"label":42}}"#), Kinds::default());
        // Un type inconnu (version future) est ignoré, les autres sont gardés.
        let kinds = read(r#"{"fix":{"label":"Panne"},"recette":{"label":"x"}}"#);
        assert_eq!(kinds.label(EntryKind::Fix), "Panne");
    }
}
