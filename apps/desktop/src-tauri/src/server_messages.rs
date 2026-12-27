//! Les messages du serveur, dans la langue de l'app.
//!
//! Le serveur les écrit en français : il ne sait pas quelle langue parle chaque ordinateur, et
//! il peut être plus ancien que l'app. Ils sont donc traduits ici. Un message inconnu, celui d'un
//! serveur plus récent, est montré tel quel.

use dbb_types::{lang, Lang};

/// Chaque message, avec `{}` là où le serveur écrit un nombre, une taille ou un titre.
const MESSAGES: &[(&str, &str)] = &[
    (
        "Cet ordinateur n'est plus connecté : reconnecte-toi dans les Réglages.",
        "This computer is no longer signed in: sign in again in Settings.",
    ),
    (
        "Identifiant ou mot de passe incorrect.",
        "Wrong username or password.",
    ),
    (
        "Trop d'essais ratés : réessaie dans un quart d'heure.",
        "Too many failed attempts: try again in 15 minutes.",
    ),
    (
        "Erreur du serveur : réessaie dans un moment.",
        "Server error: try again in a moment.",
    ),
    (
        "Trop de fiches d'un coup : {} au plus.",
        "Too many notes at once: {} at most.",
    ),
    (
        "Trop de favoris d'un coup : {} au plus.",
        "Too many favorites at once: {} at most.",
    ),
    (
        "Trop de sources d'un coup : {} au plus.",
        "Too many sources at once: {} at most.",
    ),
    ("Favori invalide.", "Invalid favorite."),
    (
        "Empreinte de fichier invalide.",
        "Invalid file fingerprint.",
    ),
    (
        "Fichier trop gros : {} au plus.",
        "File too big: {} at most.",
    ),
    (
        "Aucune source n'attend ce fichier.",
        "No source is waiting for this file.",
    ),
    (
        "Plus de place pour tes sources sur le serveur ({} au plus).",
        "No room left for your sources on the server ({} at most).",
    ),
    (
        "Fichier abîmé pendant l'envoi : il repartira au prochain échange.",
        "File damaged on the way: it will be sent again at the next sync.",
    ),
    (
        "Ce fichier n'est pas encore sur le serveur.",
        "This file isn't on the server yet.",
    ),
    (
        "Fiche invalide : identifiant inattendu.",
        "Invalid note: unexpected identifier.",
    ),
    (
        "Fiche « {} » : titre trop long.",
        "Note “{}”: the title is too long.",
    ),
    (
        "Fiche « {} » : contenu trop long ({} caractères au plus).",
        "Note “{}”: the content is too long ({} characters at most).",
    ),
    ("Fiche « {} » : trop de tags.", "Note “{}”: too many tags."),
    ("Fiche « {} » : date invalide.", "Note “{}”: invalid date."),
    (
        "Source invalide : identifiant inattendu.",
        "Invalid source: unexpected identifier.",
    ),
    (
        "Source invalide : empreinte inattendue.",
        "Invalid source: unexpected fingerprint.",
    ),
    (
        "Source invalide : nom de fichier inattendu.",
        "Invalid source: unexpected file name.",
    ),
    (
        "Source invalide : taille ou date inattendue.",
        "Invalid source: unexpected size or date.",
    ),
];

/// Un message du serveur, dans la langue de l'app.
pub fn translated(message: String) -> String {
    match lang() {
        Lang::Fr => message,
        Lang::En => MESSAGES
            .iter()
            .find_map(|(french, english)| rewrite(&message, french, english))
            .unwrap_or(message),
    }
}

/// Réécrit un message en anglais s'il suit ce modèle français.
fn rewrite(message: &str, french: &str, english: &str) -> Option<String> {
    let mut parts = french.split("{}");
    let mut rest = message.strip_prefix(parts.next()?)?;
    let mut values = Vec::new();
    for part in parts {
        let (value, after) = rest.split_once(part)?;
        values.push(size_in_english(value));
        rest = after;
    }
    if !rest.is_empty() {
        return None;
    }
    let mut values = values.into_iter();
    let mut written = String::new();
    for (index, part) in english.split("{}").enumerate() {
        if index > 0 {
            written.push_str(&values.next()?);
        }
        written.push_str(part);
    }
    Some(written)
}

/// « 30,0 Mo » devient « 30.0 MB ». Le reste ne change pas.
fn size_in_english(value: &str) -> String {
    let Some((number, unit)) = value.split_once(' ') else {
        return value.to_string();
    };
    let is_number = number.chars().all(|c| c.is_ascii_digit() || c == ',');
    match unit {
        "Ko" if is_number => format!("{} KB", number.replace(',', ".")),
        "Mo" if is_number => format!("{} MB", number.replace(',', ".")),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use dbb_types::with_lang;

    use super::*;

    fn english(message: &str) -> String {
        with_lang(Lang::En, || translated(message.to_string()))
    }

    #[test]
    fn messages_are_translated_with_their_values() {
        assert_eq!(
            english("Plus de place pour tes sources sur le serveur (2048,0 Mo au plus)."),
            "No room left for your sources on the server (2048.0 MB at most)."
        );
        assert_eq!(
            english("Fiche « Nginx : port 80 » : contenu trop long (200000 caractères au plus)."),
            "Note “Nginx : port 80”: the content is too long (200000 characters at most)."
        );
        // Inconnu : tel quel, plutôt que rien.
        assert_eq!(english("Le café est prêt."), "Le café est prêt.");
        let french = "Identifiant ou mot de passe incorrect.";
        assert_eq!(translated(french.into()), french);
    }

    /// Un message ajouté au serveur doit l'être ici : on relit son code.
    #[test]
    fn every_message_of_the_server_has_its_translation() {
        let api = include_str!("../../../../crates/dbb-server/src/api.rs").lines();
        // Une source refusée l'est par une règle partagée avec l'app.
        let shared = include_str!("../../../../crates/dbb-types/src/lib.rs").lines();
        let texts = api
            .chain(shared.filter(|line| line.contains("\"Source invalide")))
            .filter_map(|line| line.split('"').nth(1))
            .filter(|text| text.ends_with('.') && text.contains(' '));
        let mut checked = 0;
        for text in texts {
            // `{}` et `{SYNC_BATCH}` deviennent une valeur.
            let parts = text.split(['{', '}']).enumerate();
            let message: String = parts
                .map(|(index, part)| if index % 2 == 0 { part } else { "5" })
                .collect();
            assert_ne!(english(&message), message, "pas traduit : {message}");
            checked += 1;
        }
        assert_eq!(checked, MESSAGES.len());
    }
}
