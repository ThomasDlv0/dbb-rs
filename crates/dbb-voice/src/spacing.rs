//! Les espaces d'une langue, que le modèle ne met pas.

/// En français, une espace insécable précède « ? », « ! », « : » et « ; ». Le modèle les colle au
/// mot, comme en anglais.
pub fn spaced(text: &str, language: &str) -> String {
    if language != "fr" {
        return text.to_string();
    }
    let mut spaced = String::with_capacity(text.len() + 8);
    let mut before = None;
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        // « 10:30 » et « page?id=3 » restent entiers, et « ?! » ne se sépare pas.
        let ends = letters
            .peek()
            .is_none_or(|next| !next.is_alphanumeric() && *next != '/');
        let follows =
            before.is_some_and(|before: char| before.is_alphanumeric() || "»)%\"".contains(before));
        if "?!:;".contains(letter) && ends && follows {
            spaced.push('\u{a0}');
        }
        spaced.push(letter);
        before = Some(letter);
    }
    spaced
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_gets_its_spaces() {
        let french = |text| spaced(text, "fr").replace('\u{a0}', "_");
        assert_eq!(
            french("Ça marche? Oui! Voici: a; b"),
            "Ça marche_? Oui_! Voici_: a_; b"
        );
        assert_eq!(french("Vraiment?! À 100%?"), "Vraiment_?! À 100%_?");
        assert_eq!(french("Déjà ? Fait."), "Déjà ? Fait.");
        for whole in [
            "À 10:30, sur http://localhost:8080/page?id=3",
            "Un mot (?)",
            "",
        ] {
            assert_eq!(french(whole), whole);
        }
    }

    /// Le texte en direct s'allonge : ce qui est déjà écrit ne doit plus bouger.
    #[test]
    fn a_growing_text_keeps_its_beginning() {
        let whole = "Ça marche? Relance le serveur: il est tombé!";
        let last = spaced(whole, "fr");
        for (at, _) in whole.char_indices() {
            let so_far = spaced(&whole[..at], "fr");
            assert!(last.starts_with(&so_far), "{so_far}");
        }
    }

    #[test]
    fn other_languages_stay_as_they_are() {
        assert_eq!(spaced("Does it work? Yes!", "en"), "Does it work? Yes!");
    }
}
