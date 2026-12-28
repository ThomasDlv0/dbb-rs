//! Les messages du serveur, dans la langue de l'app.
//!
//! Le serveur les écrit en français : il ne sait pas quelle langue parle chaque ordinateur, et
//! il peut être plus ancien que l'app. Ils sont donc traduits ici. Un message inconnu, celui d'un
//! serveur plus récent, est montré tel quel.

use std::fmt::Display;

use dbb_types::{decimal, filled, lang, tf, Lang, Text};

/// Chaque message, avec un nom là où le serveur écrit un nombre, une taille ou un titre.
const MESSAGES: &[Text] = &[
    Text::new(
        "Cet ordinateur n'est plus connecté : reconnecte-toi dans les Réglages.",
        "This computer is no longer signed in: sign in again in Settings.",
    ),
    Text::new(
        "Identifiant ou mot de passe incorrect.",
        "Wrong username or password.",
    ),
    Text::new(
        "Trop d'essais ratés : réessaie dans un quart d'heure.",
        "Too many failed attempts: try again in 15 minutes.",
    ),
    Text::new(
        "Erreur du serveur : réessaie dans un moment.",
        "Server error: try again in a moment.",
    ),
    Text::new(
        "Trop de fiches d'un coup : {count} au plus.",
        "Too many notes at once: {count} at most.",
    ),
    Text::new(
        "Trop de favoris d'un coup : {count} au plus.",
        "Too many favorites at once: {count} at most.",
    ),
    Text::new(
        "Trop de sources d'un coup : {count} au plus.",
        "Too many sources at once: {count} at most.",
    ),
    Text::new("Favori invalide.", "Invalid favorite."),
    Text::new(
        "Empreinte de fichier invalide.",
        "Invalid file fingerprint.",
    ),
    Text::new(
        "Fichier trop gros : {limit} au plus.",
        "File too big: {limit} at most.",
    ),
    Text::new(
        "Aucune source n'attend ce fichier.",
        "No source is waiting for this file.",
    ),
    Text::new(
        "Plus de place pour tes sources sur le serveur ({limit} au plus).",
        "No room left for your sources on the server ({limit} at most).",
    ),
    Text::new(
        "Fichier abîmé pendant l'envoi : il repartira au prochain échange.",
        "File damaged on the way: it will be sent again at the next sync.",
    ),
    Text::new(
        "Ce fichier n'est pas encore sur le serveur.",
        "This file isn't on the server yet.",
    ),
    Text::new(
        "Fiche invalide : identifiant inattendu.",
        "Invalid note: unexpected identifier.",
    ),
    Text::new(
        "Fiche « {title} » : titre trop long.",
        "Note “{title}”: the title is too long.",
    ),
    Text::new(
        "Fiche « {title} » : contenu trop long ({count} caractères au plus).",
        "Note “{title}”: the content is too long ({count} characters at most).",
    ),
    Text::new(
        "Fiche « {title} » : trop de tags.",
        "Note “{title}”: too many tags.",
    ),
    Text::new(
        "Fiche « {title} » : date invalide.",
        "Note “{title}”: invalid date.",
    ),
    Text::new(
        "Source invalide : identifiant inattendu.",
        "Invalid source: unexpected identifier.",
    ),
    Text::new(
        "Source invalide : empreinte inattendue.",
        "Invalid source: unexpected fingerprint.",
    ),
    Text::new(
        "Source invalide : nom de fichier inattendu.",
        "Invalid source: unexpected file name.",
    ),
    Text::new(
        "Source invalide : taille ou date inattendue.",
        "Invalid source: unexpected size or date.",
    ),
];

/// Un message du serveur, dans la langue de l'app.
pub fn translated(message: String) -> String {
    if lang() == Lang::Fr {
        return message;
    }
    MESSAGES
        .iter()
        .find_map(|text| rewrite(&message, *text))
        .unwrap_or(message)
}

/// Réécrit un message dans la langue de l'app s'il suit ce modèle.
fn rewrite(message: &str, text: Text) -> Option<String> {
    // Un morceau sur deux est le nom d'une valeur.
    let mut parts = text.french().split(['{', '}']);
    let mut rest = message.strip_prefix(parts.next()?)?;
    let mut values = Vec::new();
    while let (Some(name), Some(part)) = (parts.next(), parts.next()) {
        let (value, after) = rest.split_once(part)?;
        values.push((name, translated_size(value)));
        rest = after;
    }
    if !rest.is_empty() {
        return None;
    }
    let values: Vec<(&str, &dyn Display)> = values
        .iter()
        .map(|(name, value)| (*name, value as &dyn Display))
        .collect();
    Some(filled(lang(), text.english(), &values))
}

/// « 30,0 Mo » devient « 30.0 MB » en anglais. Ce qui n'est pas une taille ne change pas.
fn translated_size(value: &str) -> String {
    let Some((number, unit)) = value.split_once(' ') else {
        return value.to_string();
    };
    if !number.chars().all(|c| c.is_ascii_digit() || c == ',') {
        return value.to_string();
    }
    let number = decimal(number.replace(',', "."));
    match unit {
        "Ko" => tf!("{kilobytes} Ko", "{kilobytes} KB", kilobytes = number),
        "Mo" => tf!("{megabytes} Mo", "{megabytes} MB", megabytes = number),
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
