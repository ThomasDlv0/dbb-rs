//! Dans quelle langue on parle à l'IA.
//!
//! Les consignes lui demandent de répondre dans la langue de la personne, et de laisser une fiche
//! dans la sienne. Un petit modèle, sur l'ordinateur, suit plutôt la langue des consignes ou celle
//! de la fiche. Quand elles ne sont pas toutes les mêmes, un rappel suit donc le message, écrit
//! dans la langue de la demande. Le reste du temps, rien ne s'ajoute.

use dbb_types::{lang, t, with_lang, EntryInput, Lang};

/// Les mots courants d'une langue, et ses lettres à elle. Un mot qui existe aussi en anglais
/// (« die », « per », « no »…) n'y est pas : les messages d'erreur qu'on colle en sont pleins.
#[rustfmt::skip]
fn signs(lang: Lang) -> (&'static [&'static str], &'static str) {
    match lang {
        Lang::Fr => (&[
            "ajoute", "avec", "ce", "cette", "comment", "dans", "de", "des", "du", "est", "et",
            "explique", "fais", "je", "la", "le", "les", "ma", "mes", "mon", "ne", "pas", "pour",
            "pourquoi", "que", "qui", "quoi", "sur", "tu", "un", "une",
        ], "éèêàâçùûîôœ"),
        Lang::En => (&[
            "add", "and", "are", "explain", "for", "how", "in", "is", "it", "make", "me", "my",
            "not", "of", "please", "that", "the", "this", "to", "what", "why", "with", "write",
            "you",
        ], ""),
        Lang::De => (&[
            "aber", "auf", "aus", "bei", "bitte", "das", "dem", "den", "der", "dir", "du", "ein",
            "eine", "einen", "einer", "erstelle", "ich", "im", "ist", "kann", "mach", "mache",
            "mein", "meine", "mir", "mit", "nicht", "notiz", "schreib", "schreibe", "sie", "und",
            "von", "warum", "wie", "wird", "zu", "zum", "zur",
        ], "äöüß"),
        Lang::Es => (&[
            "agrega", "con", "crea", "cuando", "de", "del", "el", "en", "es", "escribe", "esta",
            "este", "explica", "haz", "la", "las", "los", "mi", "nota", "para", "por", "porque",
            "que", "se", "sin", "un", "una", "y",
        ], "áéíóúñü"),
        Lang::It => (&[
            "aggiungi", "che", "con", "crea", "da", "degli", "dei", "del", "della", "di", "fammi",
            "gli", "il", "la", "le", "mi", "nel", "non", "nota", "perché", "questa", "questo",
            "scrivi", "sono", "spiega", "su", "un", "una",
        ], "àèéìòù"),
        Lang::Nl => (&[
            "aan", "bij", "dat", "de", "deze", "dit", "een", "en", "het", "hoe", "ik", "je", "kan",
            "maak", "met", "mij", "mijn", "naar", "niet", "notitie", "om", "ook", "schrijf", "te",
            "uit", "van", "voeg", "voor", "waarom", "wat", "wordt", "zijn",
        ], "ëï"),
        Lang::Pl => (&[
            "aby", "co", "czy", "dlaczego", "dla", "dodaj", "jak", "jest", "mi", "moja", "na",
            "napisz", "nie", "notatka", "od", "opisz", "po", "przez", "tym", "za", "ze",
        ], "ąćęłńóśźż"),
        Lang::Pt => (&[
            "adicione", "com", "como", "crie", "da", "das", "de", "dos", "ela", "ele", "em",
            "escreva", "esta", "este", "explique", "isso", "meu", "minha", "na", "nota", "para",
            "pela", "pelo", "por", "que", "se", "sem", "seu", "sua", "um", "uma",
        ], "áâãàçéêíóôõú"),
        Lang::Ru => (&[
            "в", "для", "добавь", "и", "из", "к", "как", "когда", "мне", "мой", "на", "напиши",
            "не", "о", "объясни", "от", "по", "почему", "при", "с", "сделай", "что", "чтобы",
            "это", "я",
        ], "ыэъё"),
        Lang::Uk => (&[
            "в", "для", "до", "додай", "з", "за", "зроби", "й", "коли", "мені", "на", "напиши",
            "не", "по", "поясни", "при", "та", "у", "це", "чому", "що", "щоб", "як", "я",
        ], "іїєґ"),
    }
}

/// Combien de mots d'un texte montrent qu'il est dans cette langue.
fn count(text: &str, lang: Lang) -> usize {
    let (words, letters) = signs(lang);
    let cyrillic = matches!(lang, Lang::Ru | Lang::Uk);
    text.split(|letter: char| !letter.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let word = word.to_lowercase();
            let own =
                word.contains(|letter| letters.contains(letter)) || words.contains(&word.as_str());
            // L'alphabet en dit déjà long, même sans mot courant.
            let alphabet = cyrillic && word.contains(|letter| ('а'..='я').contains(&letter));
            usize::from(own) + usize::from(alphabet)
        })
        .sum()
}

/// La langue d'un texte, si ses mots la montrent. L'anglais ne l'emporte que seul : on colle
/// souvent une erreur en anglais, avec ou sans un mot de demande. Un seul mot suffit pour la
/// langue de l'app.
fn language_of(text: &str) -> Option<Lang> {
    let app = lang();
    let (words, found) = Lang::ALL
        .into_iter()
        .filter(|lang| *lang != Lang::En)
        .map(|lang| (count(text, lang), lang))
        .max_by_key(|(words, lang)| (*words, *lang == app))?;
    if words >= 2 || words == 1 && found == app {
        return Some(found);
    }
    (count(text, Lang::En) >= 2).then_some(Lang::En)
}

/// Une demande en anglais, et pas seulement une erreur : une ligne commence par un verbe de demande
/// ou un mot de question.
fn asks_in_english(message: &str) -> bool {
    #[rustfmt::skip]
    const FIRST_WORDS: &[&str] = &[
        "add", "create", "explain", "give", "how", "make", "please", "shorten", "summarize",
        "translate", "turn", "what", "why", "write",
    ];
    message.lines().any(|line| {
        let first = line.split(|letter: char| !letter.is_alphabetic()).next();
        first.is_some_and(|first| FIRST_WORDS.contains(&first.to_lowercase().as_str()))
    })
}

/// Le rappel à mettre après le message, s'il en faut un. `current` : la fiche à compléter, si
/// elle a déjà du contenu.
pub(super) fn reminder(message: &str, current: Option<&EntryInput>) -> Option<&'static str> {
    let app = lang();
    // Les consignes ne sont écrites que dans ces deux langues.
    let instructed = matches!(app, Lang::Fr | Lang::En);
    let found = language_of(message);
    let only_pasted = found.is_none_or(|found| found == Lang::En && !asks_in_english(message));
    if !instructed && only_pasted {
        return Some(pasted_reminder(current.is_some()));
    }
    let spoken = found.unwrap_or(app);
    let written =
        current.and_then(|entry| language_of(&format!("{}\n{}", entry.title, entry.body)));
    if instructed && spoken == app && written.is_none_or(|written| written == spoken) {
        return None;
    }
    // Une erreur collée seule ressemble à une demande en anglais : c'est à l'IA d'en juger.
    Some(with_lang(spoken, || {
        match current {
        None => t!(
            "Si ce message est une demande écrite en français, et pas seulement une erreur, une sortie de terminal ou du code : écris \"reply\" en français, et une nouvelle fiche entièrement en français, titres des sections compris.",
            "If this message is a request written in English, and not just an error message, terminal output or code: write \"reply\" in English, and a new note entirely in English, section titles included."
        ),
        Some(_) => t!(
            "Si ce message est une demande écrite en français, et pas seulement une erreur, une sortie de terminal ou du code, écris \"reply\" en français. Sauf s'il demande une traduction, la fiche garde la langue où elle est écrite.",
            "If this message is a request written in English, and not just an error message, terminal output or code, write \"reply\" in English. Unless it asks for a translation, the note keeps the language it is already in."
        ),
    }
    }))
}

/// Le rappel d'un message où rien n'est dans la langue de l'app : souvent une erreur collée seule,
/// en anglais comme les consignes. Sans lui, l'IA répondrait en anglais.
fn pasted_reminder(has_note: bool) -> &'static str {
    if has_note {
        t!(
            "Si ce message est seulement une erreur, une sortie de terminal ou du code, sans demande, écris \"reply\" en français. Si c'est une demande dans une autre langue, réponds dans cette langue. La fiche garde la langue où elle est écrite.",
            "If this message is only an error message, terminal output or code, without a request, write \"reply\" in English. If it is a request in another language, reply in that language. The note keeps the language it is already in."
        )
    } else {
        t!(
            "Si ce message est seulement une erreur, une sortie de terminal ou du code, sans demande : écris \"reply\" en français, et une nouvelle fiche entièrement en français, titres des sections compris. Si c'est une demande dans une autre langue, utilise cette langue.",
            "If this message is only an error message, terminal output or code, without a request: write \"reply\" in English, and a new note entirely in English, section titles included. If it is a request in another language, use that language."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ERROR: &str = "permission denied while trying to connect to the Docker daemon socket at \
                         unix:///var/run/docker.sock: the user is not in the docker group";
    /// La même demande dans chaque langue.
    const REQUESTS: [(Lang, &str); 10] = [
        (
            Lang::Fr,
            "Fais-moi une fiche pour vider le cache DNS sous Windows",
        ),
        (
            Lang::En,
            "Write me a note about flushing the DNS cache on Windows",
        ),
        (
            Lang::De,
            "Schreib mir eine Notiz, wie man den DNS-Cache unter Windows leert",
        ),
        (
            Lang::Es,
            "Hazme una nota para vaciar la caché DNS en Windows",
        ),
        (
            Lang::It,
            "Scrivi una nota su come svuotare la cache DNS di Windows",
        ),
        (
            Lang::Nl,
            "Maak een notitie over het legen van de DNS-cache in Windows",
        ),
        (
            Lang::Pl,
            "Napisz mi notatkę o czyszczeniu pamięci podręcznej DNS w Windows",
        ),
        (Lang::Pt, "Crie uma nota para limpar o cache DNS no Windows"),
        (
            Lang::Ru,
            "Напиши мне заметку о том, как очистить кэш DNS в Windows",
        ),
        (
            Lang::Uk,
            "Напиши мені нотатку про те, як очистити кеш DNS у Windows",
        ),
    ];

    fn entry(title: &str, body: &str) -> EntryInput {
        EntryInput {
            title: title.into(),
            body: body.into(),
            ..EntryInput::default()
        }
    }

    fn in_app(app: Lang, message: &str, current: Option<&EntryInput>) -> Option<&'static str> {
        with_lang(app, || reminder(message, current))
    }

    /// La langue du rappel, dans une app en français puis en anglais.
    fn reminders(message: &str, current: Option<&EntryInput>) -> [Option<Lang>; 2] {
        [Lang::Fr, Lang::En].map(|app| {
            let reminder = in_app(app, message, current)?;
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
        assert_eq!(in_app(Lang::Fr, "ajoute la cause", Some(&french)), None);
        assert_eq!(
            in_app(Lang::Fr, "Fais-moi une fiche pour vider le cache DNS", None),
            None
        );
        assert_eq!(in_app(Lang::En, "add the cause", Some(&english)), None);
        assert_eq!(in_app(Lang::En, ERROR, None), None);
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

    #[test]
    fn a_request_is_recognized_in_every_language() {
        for app in Lang::ALL {
            for (expected, request) in REQUESTS {
                let found = with_lang(app, || language_of(request));
                assert_eq!(found, Some(expected), "app {app:?} : {request}");
            }
        }
    }

    /// Hors du français et de l'anglais, les consignes ne sont pas dans la langue de la personne.
    #[test]
    fn the_other_languages_always_get_their_reminder() {
        for (app, request) in REQUESTS {
            let reminder = in_app(app, request, None);
            if matches!(app, Lang::Fr | Lang::En) {
                assert_eq!(reminder, None);
                // Une demande en anglais, dans une app en russe : tout sera en anglais.
                let elsewhere = in_app(Lang::Ru, request, None).unwrap();
                let named = if app == Lang::En {
                    "in English"
                } else {
                    "en français"
                };
                assert!(elsewhere.contains(named), "{elsewhere}");
                continue;
            }
            // Une erreur collée seule : une fiche dans la langue de l'app.
            for pasted in [ERROR, "docker ps -a"] {
                let expected = with_lang(app, || pasted_reminder(false));
                assert_eq!(in_app(app, pasted, None), Some(expected), "{app:?}");
                assert_ne!(reminder, Some(expected), "{app:?}");
            }
            let mut seen: Vec<_> = Lang::ALL
                .into_iter()
                .filter(|other| *other != app)
                .filter_map(|other| in_app(other, request, None))
                .collect();
            seen.dedup();
            assert_eq!(seen, [reminder.unwrap()], "{app:?}");
        }
    }

    /// Le cas le plus courant hors de l'anglais : une erreur en anglais, collée avec un mot.
    #[test]
    fn an_english_error_pasted_with_a_word_stays_in_the_language_of_the_app() {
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
        for (app, word) in [
            (Lang::De, "füge hinzu"),
            (Lang::Es, "añade esto"),
            (Lang::It, "aggiungi"),
            (Lang::Nl, "voeg toe"),
            (Lang::Pl, "dodaj"),
            (Lang::Pt, "adicione"),
            (Lang::Ru, "добавь"),
            (Lang::Uk, "додай"),
        ] {
            let found = with_lang(app, || language_of(&format!("{word}: {ERROR}")));
            assert_eq!(found, Some(app));
        }
    }

    #[test]
    fn a_note_in_another_language_is_not_translated() {
        let french = entry("Port 80 déjà pris", "## Problème\n\nnginx ne démarre pas.");
        let english = entry("Port 80 in use", "## Problem\n\nThe port is taken.");
        let kept = |app, message, current| in_app(app, message, Some(current)).unwrap();
        assert!(kept(Lang::En, "add the cause", &french).ends_with("language it is already in."));
        assert!(kept(Lang::Fr, "ajoute la cause", &english).ends_with("où elle est écrite."));
    }
}
