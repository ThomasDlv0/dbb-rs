//! Dans quelle langue on parle à l'IA.
//!
//! Les consignes lui demandent de répondre dans la langue de la personne, et de laisser une fiche
//! dans la sienne. Un petit modèle, sur l'ordinateur, suit plutôt la langue des consignes ou celle
//! de la fiche. Quand elles ne sont pas toutes les mêmes, un rappel suit donc le message, écrit
//! dans la langue de la demande. Le reste du temps, rien ne s'ajoute.

use dbb_types::{lang, EntryInput, Lang};

/// Mots courants en français. On n'en trouve guère dans une commande ou un message d'erreur.
#[rustfmt::skip]
const FRENCH: &[&str] = &[
    "ajoute", "avec", "ce", "cette", "comment", "dans", "de", "des", "du", "est", "et", "explique",
    "fais", "je", "la", "le", "les", "ma", "mes", "mon", "ne", "pas", "pour", "pourquoi", "que",
    "qui", "quoi", "sur", "tu", "un", "une",
];
/// Mots courants en anglais. Les messages d'erreur en sont pleins : ils ne prouvent rien seuls.
#[rustfmt::skip]
const ENGLISH: &[&str] = &[
    "add", "and", "are", "explain", "for", "how", "in", "is", "it", "make", "me", "my", "not", "of",
    "please", "that", "the", "this", "to", "what", "why", "with", "write", "you",
];

/// Combien de mots français, puis anglais, dans un texte.
fn count(text: &str) -> (usize, usize) {
    let (mut french, mut english) = (0, 0);
    for word in text.split(|letter: char| !letter.is_alphabetic()) {
        let word = word.to_lowercase();
        let accents = ['é', 'è', 'ê', 'à', 'â', 'ç', 'ù', 'û', 'î', 'ô', 'œ'];
        french += usize::from(word.contains(accents) || FRENCH.contains(&word.as_str()));
        english += usize::from(ENGLISH.contains(&word.as_str()));
    }
    (french, english)
}

/// Le rappel à mettre après le message, s'il en faut un. `current` : la fiche à compléter, si
/// elle a déjà du contenu.
pub(super) fn reminder(message: &str, current: Option<&EntryInput>) -> Option<&'static str> {
    // Un seul mot français suffit dans une app en français : on colle souvent une erreur en
    // anglais, avec ou sans un mot de demande.
    let (french, english) = count(message);
    let spoken = match lang() {
        Lang::Fr if french == 0 && english >= 2 => Lang::En,
        Lang::En if french >= 2 => Lang::Fr,
        app => app,
    };
    let written = current.and_then(|entry| {
        let (french, english) = count(&format!("{}\n{}", entry.title, entry.body));
        match (french, english) {
            (2.., _) => Some(Lang::Fr),
            (0, 2..) => Some(Lang::En),
            _ => None,
        }
    });
    if spoken == lang() && written.is_none_or(|written| written == spoken) {
        return None;
    }
    // Une erreur collée seule ressemble à une demande en anglais : c'est à l'IA d'en juger.
    Some(match (spoken, current) {
        (Lang::Fr, None) => {
            r#"Si ce message est une demande écrite en français, et pas seulement une erreur, une sortie de terminal ou du code : écris "reply" en français, et une nouvelle fiche entièrement en français, titres des sections compris."#
        }
        (Lang::Fr, Some(_)) => {
            r#"Si ce message est une demande écrite en français, et pas seulement une erreur, une sortie de terminal ou du code, écris "reply" en français. Sauf s'il demande une traduction, la fiche garde la langue où elle est écrite."#
        }
        (Lang::En, None) => {
            r#"If this message is a request written in English, and not just an error message, terminal output or code: write "reply" in English, and a new note entirely in English, section titles included."#
        }
        (Lang::En, Some(_)) => {
            r#"If this message is a request written in English, and not just an error message, terminal output or code, write "reply" in English. Unless it asks for a translation, the note keeps the language it is already in."#
        }
    })
}

#[cfg(test)]
mod tests {
    use dbb_types::with_lang;

    use super::*;

    const ERROR: &str = "permission denied while trying to connect to the Docker daemon socket at \
                         unix:///var/run/docker.sock: the user is not in the docker group";

    fn entry(title: &str, body: &str) -> EntryInput {
        EntryInput {
            title: title.into(),
            body: body.into(),
            ..EntryInput::default()
        }
    }

    /// La langue du rappel, dans une app en français puis en anglais.
    fn reminders(message: &str, current: Option<&EntryInput>) -> [Option<Lang>; 2] {
        Lang::ALL.map(|app| {
            let reminder = with_lang(app, || reminder(message, current))?;
            Some(if reminder.starts_with("Si ce message") {
                Lang::Fr
            } else {
                Lang::En
            })
        })
    }

    #[test]
    fn nothing_is_added_when_everything_is_in_the_language_of_the_app() {
        let french = entry("Port 80 déjà pris", "## Problème\n\nnginx ne démarre pas.");
        let english = entry("Port 80 in use", "## Problem\n\nThe port is taken.");
        let app = |app, message, current| with_lang(app, || reminder(message, current));
        assert_eq!(app(Lang::Fr, "ajoute la cause", Some(&french)), None);
        assert_eq!(
            app(Lang::Fr, "Fais-moi une fiche pour vider le cache DNS", None),
            None
        );
        assert_eq!(app(Lang::En, "add the cause", Some(&english)), None);
        assert_eq!(app(Lang::En, ERROR, None), None);
        // Une commande seule n'est dans aucune langue.
        assert_eq!(reminders("docker ps -a", None), [None, None]);
    }

    #[test]
    fn a_request_in_the_other_language_is_noticed() {
        let write = "Write me a note about flushing the DNS cache on Windows";
        assert_eq!(reminders(write, None), [Some(Lang::En), None]);
        let ecris = "Fais-moi une fiche pour vider le cache DNS sous Windows";
        assert_eq!(reminders(ecris, None), [None, Some(Lang::Fr)]);
    }

    /// Le cas le plus courant en français : une erreur en anglais, collée avec un mot.
    #[test]
    fn an_english_error_pasted_with_a_french_word_stays_in_french() {
        let french = entry(
            "Docker refuse la connexion",
            "La commande docker ps échoue.",
        );
        let pasted = format!("ajoute : {ERROR}");
        assert_eq!(reminders(&pasted, Some(&french))[0], None);
        assert_eq!(
            reminders(&format!("comment corriger ça ?\n{ERROR}"), None)[0],
            None
        );
    }

    #[test]
    fn a_note_in_another_language_is_not_translated() {
        let french = entry("Port 80 déjà pris", "## Problème\n\nnginx ne démarre pas.");
        let english = entry("Port 80 in use", "## Problem\n\nThe port is taken.");
        let kept =
            |app, message, current| with_lang(app, || reminder(message, Some(current))).unwrap();
        assert!(kept(Lang::En, "add the cause", &french).ends_with("language it is already in."));
        assert!(kept(Lang::Fr, "ajoute la cause", &english).ends_with("où elle est écrite."));
    }
}
