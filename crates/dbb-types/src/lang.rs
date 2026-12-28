//! La langue de DBB.
//!
//! Chaque texte est écrit en français et en anglais au même endroit, avec [`t!`](crate::t) ou
//! [`tf!`](crate::tf). Les autres langues ont chacune leur fichier (`lang/de.rs`…), où l'on
//! cherche le texte anglais : s'il y manque, c'est l'anglais qui s'affiche, et le test
//! `tests/translations.rs` le signale. La langue se choisit une fois par programme avec
//! [`set_lang`] ; sans ce choix, c'est le français. Le serveur ne la change jamais.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

mod de;
mod es;
mod it;
mod nl;
mod pl;
mod pt;
mod ru;
mod uk;

/// Une langue de l'interface. Le portugais est celui du Brésil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    Fr,
    En,
    De,
    Es,
    It,
    Nl,
    Pl,
    Pt,
    Ru,
    Uk,
}

/// Les textes d'une langue : l'anglais, puis sa traduction.
type Texts = &'static [(&'static str, &'static str)];

impl Lang {
    /// Toutes les langues, dans l'ordre alphabétique de leur nom.
    pub const ALL: [Lang; 10] = [
        Lang::De,
        Lang::En,
        Lang::Es,
        Lang::Fr,
        Lang::It,
        Lang::Nl,
        Lang::Pl,
        Lang::Pt,
        Lang::Ru,
        Lang::Uk,
    ];

    /// Code de la langue, dans les réglages, l'adresse des fenêtres et la page (`lang`).
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
            Lang::De => "de",
            Lang::Es => "es",
            Lang::It => "it",
            Lang::Nl => "nl",
            Lang::Pl => "pl",
            Lang::Pt => "pt",
            Lang::Ru => "ru",
            Lang::Uk => "uk",
        }
    }

    /// Inverse de [`Lang::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lang| lang.as_str() == value)
    }

    /// Le nom de la langue, écrit dans cette langue.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Fr => "Français",
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::It => "Italiano",
            Lang::Nl => "Nederlands",
            Lang::Pl => "Polski",
            Lang::Pt => "Português",
            Lang::Ru => "Русский",
            Lang::Uk => "Українська",
        }
    }

    /// Le nom de la langue en anglais, pour les consignes données à l'IA.
    pub fn english_name(self) -> &'static str {
        match self {
            Lang::Fr => "French",
            Lang::En => "English",
            Lang::De => "German",
            Lang::Es => "Spanish",
            Lang::It => "Italian",
            Lang::Nl => "Dutch",
            Lang::Pl => "Polish",
            Lang::Pt => "Brazilian Portuguese",
            Lang::Ru => "Russian",
            Lang::Uk => "Ukrainian",
        }
    }

    /// Comment écrire une date dans cette langue, quand le système de la personne en parle une
    /// autre.
    pub fn locale(self) -> &'static str {
        match self {
            Lang::Fr => "fr-FR",
            // Le jour avant le mois, comme partout sauf aux États-Unis.
            Lang::En => "en-GB",
            Lang::De => "de-DE",
            Lang::Es => "es-ES",
            Lang::It => "it-IT",
            Lang::Nl => "nl-NL",
            Lang::Pl => "pl-PL",
            Lang::Pt => "pt-BR",
            Lang::Ru => "ru-RU",
            Lang::Uk => "uk-UA",
        }
    }

    /// La langue de DBB pour une personne, d'après celles de son système, par ordre de
    /// préférence (`fr-FR`, `en_US.UTF-8`…) : la première que DBB parle, sinon l'anglais.
    pub fn preferred<I, S>(locales: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        locales
            .into_iter()
            .find_map(|locale| {
                let code = locale.as_ref().split(['-', '_', '.', '@']).next()?;
                Self::parse(&code.to_ascii_lowercase())
            })
            .unwrap_or(Lang::En)
    }

    /// Les textes traduits, rangés comme dans leur fichier. Le français et l'anglais sont dans le
    /// code.
    pub fn texts(self) -> Texts {
        match self {
            Lang::Fr | Lang::En => &[],
            Lang::De => de::TEXTS,
            Lang::Es => es::TEXTS,
            Lang::It => it::TEXTS,
            Lang::Nl => nl::TEXTS,
            Lang::Pl => pl::TEXTS,
            Lang::Pt => pt::TEXTS,
            Lang::Ru => ru::TEXTS,
            Lang::Uk => uk::TEXTS,
        }
    }

    /// Laquelle des formes d'un mot va avec ce nombre : `note`, `notes` ; ou en russe `заметка`,
    /// `заметки`, `заметок`.
    fn plural(self, number: u64) -> usize {
        let (units, tens) = (number % 10, number % 100);
        let few = (2..=4).contains(&units) && !(12..=14).contains(&tens);
        match self {
            Lang::Fr => usize::from(number > 1),
            Lang::Pl if number == 1 => 0,
            Lang::Ru | Lang::Uk if units == 1 && tens != 11 => 0,
            Lang::Pl | Lang::Ru | Lang::Uk => 2 - usize::from(few),
            _ => usize::from(number != 1),
        }
    }
}

/// Un texte anglais dans cette langue. S'il n'est pas traduit, il reste en anglais.
pub fn translated(lang: Lang, english: &'static str) -> &'static str {
    static INDEXES: [OnceLock<HashMap<&str, &str>>; Lang::ALL.len()] =
        [const { OnceLock::new() }; Lang::ALL.len()];
    if lang == Lang::En {
        return english;
    }
    INDEXES[lang as usize]
        .get_or_init(|| lang.texts().iter().copied().collect())
        .get(english)
        .copied()
        .unwrap_or(english)
}

/// Une phrase traduite, avec ses valeurs. Dans une traduction, `{count}` est remplacé par la valeur
/// de ce nom, et `{count|Notiz|Notizen}` par la forme qui va avec ce nombre.
pub fn filled(lang: Lang, english: &'static str, values: &[(&str, &dyn Display)]) -> String {
    fill(lang, translated(lang, english), values)
}

fn fill(lang: Lang, sentence: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut text = String::new();
    let mut rest = sentence;
    while let Some(at) = rest.find(['{', '}']) {
        text.push_str(&rest[..at]);
        let (brace, after) = rest[at..].split_at(1);
        // Une accolade doublée est une vraie accolade, comme dans `format!`.
        if let Some(after) = after.strip_prefix(brace) {
            text.push_str(brace);
            rest = after;
            continue;
        }
        let Some((inside, after)) = after.split_once('}') else {
            break;
        };
        rest = after;
        let mut forms = inside.split('|');
        let name = forms.next().unwrap_or_default();
        let value = values
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value.to_string())
            .unwrap_or_default();
        let forms: Vec<&str> = forms.collect();
        match forms.last() {
            None => text.push_str(&value),
            Some(last) => text.push_str(
                value
                    .parse()
                    .ok()
                    .and_then(|number| forms.get(lang.plural(number)))
                    .unwrap_or(last),
            ),
        }
    }
    text.push_str(rest);
    text
}

/// Un texte fixé à l'avance en français et en anglais, pour les tableaux `const`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text {
    fr: &'static str,
    en: &'static str,
}

impl Text {
    pub const fn new(fr: &'static str, en: &'static str) -> Self {
        Self { fr, en }
    }

    /// Le texte dans la langue du programme.
    pub fn get(self) -> &'static str {
        match lang() {
            Lang::Fr => self.fr,
            other => translated(other, self.en),
        }
    }

    /// Le texte français, quelle que soit la langue du programme.
    pub const fn french(self) -> &'static str {
        self.fr
    }

    /// Le texte anglais, quelle que soit la langue du programme.
    pub const fn english(self) -> &'static str {
        self.en
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::Fr as u8);

thread_local! {
    /// Langue imposée par [`with_lang`] dans ce fil.
    static FORCED: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// La langue du programme.
pub fn lang() -> Lang {
    FORCED.get().unwrap_or_else(|| {
        let current = CURRENT.load(Ordering::Relaxed);
        Lang::ALL
            .into_iter()
            .find(|lang| *lang as u8 == current)
            .unwrap_or_default()
    })
}

/// Change la langue du programme.
pub fn set_lang(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Fait un travail dans une langue, sans changer celle du programme : les tests, qui tournent
/// en même temps, les vérifient ainsi toutes.
pub fn with_lang<T>(lang: Lang, work: impl FnOnce() -> T) -> T {
    /// Rend sa langue au fil, même si le travail s'arrête sur une erreur.
    struct Restore(Option<Lang>);
    impl Drop for Restore {
        fn drop(&mut self) {
            FORCED.set(self.0);
        }
    }
    let _restore = Restore(FORCED.replace(Some(lang)));
    work()
}

/// Un texte dans la langue du programme : `t!("Fermer", "Close")`.
#[macro_export]
macro_rules! t {
    ($fr:literal, $en:literal $(,)?) => {
        match $crate::lang() {
            $crate::Lang::Fr => $fr,
            other => $crate::translated(other, $en),
        }
    };
}

/// Comme `format!`, avec une phrase par langue. Chaque valeur a un nom, car l'ordre des mots
/// change d'une langue à l'autre : `tf!("{count} fiches", "{count} notes", count)`, ou
/// `tf!("« {name} »", "“{name}”", name = file.name())`. Le français et l'anglais doivent utiliser
/// toutes les valeurs : sinon, le programme ne se compile pas.
#[macro_export]
macro_rules! tf {
    (@value $name:ident) => { $name };
    (@value $name:ident $value:expr) => { $value };
    ($fr:literal, $en:literal $(, $name:ident $(= $value:expr)?)+ $(,)?) => {{
        $(let $name = &$crate::tf!(@value $name $($value)?);)+
        match $crate::lang() {
            $crate::Lang::Fr => ::std::format!($fr, $($name = $name),+),
            $crate::Lang::En => ::std::format!($en, $($name = $name),+),
            other => $crate::filled(
                other,
                $en,
                &[$((::std::stringify!($name), $name as &dyn ::std::fmt::Display)),+],
            ),
        }
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_saved_and_read_back() {
        for lang in Lang::ALL {
            assert_eq!(Lang::parse(lang.as_str()), Some(lang));
        }
        assert_eq!(Lang::parse("ja"), None);
    }

    #[test]
    fn the_system_languages_choose_the_one_dbb_speaks() {
        for (locales, expected) in [
            (vec!["fr-FR", "en-US"], Lang::Fr),
            (vec!["fr_CA.UTF-8"], Lang::Fr),
            (vec!["FR"], Lang::Fr),
            (vec!["en-GB", "fr-FR"], Lang::En),
            (vec!["de-AT", "en-US"], Lang::De),
            (vec!["es-419"], Lang::Es),
            // Au Brésil et au Portugal.
            (vec!["pt-BR"], Lang::Pt),
            (vec!["pt_PT.UTF-8"], Lang::Pt),
            (vec!["uk-UA", "ru-RU"], Lang::Uk),
            // DBB ne parle pas japonais : la langue suivante de la personne.
            (vec!["ja-JP", "it-IT", "en-US"], Lang::It),
            // Aucune des siennes : l'anglais.
            (vec!["ja-JP"], Lang::En),
            (vec!["C"], Lang::En),
            (vec!["frr-DE"], Lang::En),
            (vec![], Lang::En),
        ] {
            assert_eq!(Lang::preferred(&locales), expected, "{locales:?}");
        }
    }

    #[test]
    fn texts_follow_the_language() {
        let count = 3;
        let texts = || {
            (
                t!("Fermer", "Close"),
                tf!("{count} fiches", "{count} notes", count),
                tf!("« {name} »", "“{name}”", name = "nginx"),
                Text::new("équilibré", "balanced").get(),
            )
        };
        // Sans choix, le français : celui des messages du serveur.
        assert_eq!(texts().0, "Fermer");
        let english = with_lang(Lang::En, texts);
        assert_eq!(
            english,
            ("Close", "3 notes".into(), "“nginx”".into(), "balanced")
        );
        assert_eq!(
            texts(),
            ("Fermer", "3 fiches".into(), "« nginx »".into(), "équilibré")
        );
    }

    #[test]
    fn a_text_without_a_translation_stays_in_english() {
        for lang in Lang::ALL {
            let text = with_lang(lang, || t!("jamais écrit", "never written"));
            let expected = if lang == Lang::Fr {
                "jamais écrit"
            } else {
                "never written"
            };
            assert_eq!(text, expected, "{lang:?}");
        }
        let sentence = with_lang(Lang::Pl, || {
            tf!("{a} jamais {b}", "{a} never {b}", a = 1, b = "x")
        });
        assert_eq!(sentence, "1 never x");
    }

    #[test]
    fn a_translation_puts_the_values_where_its_language_wants_them() {
        let values: &[(&str, &dyn Display)] = &[("name", &"a{b}.txt"), ("limit", &"5 MB")];
        for (sentence, expected) in [
            ("{limit} für „{name}“", "5 MB für „a{b}.txt“"),
            ("{name}{name}", "a{b}.txta{b}.txt"),
            ("rien", "rien"),
            ("{{{limit}}}", "{5 MB}"),
            ("", ""),
        ] {
            assert_eq!(fill(Lang::De, sentence, values), expected, "{sentence}");
        }
    }

    #[test]
    fn words_agree_with_their_number() {
        let notes = |lang, forms: &str, numbers: &[u64]| -> Vec<String> {
            let form = |number: &u64| fill(lang, forms, &[("count", number)]);
            numbers.iter().map(form).collect()
        };
        assert_eq!(
            notes(Lang::De, "{count} {count|Notiz|Notizen}", &[0, 1, 2, 21]),
            ["0 Notizen", "1 Notiz", "2 Notizen", "21 Notizen"]
        );
        let russian = "{count|заметка|заметки|заметок}";
        for (numbers, expected) in [
            ([1, 21, 101], "заметка"),
            ([2, 24, 103], "заметки"),
            ([0, 5, 20], "заметок"),
            ([11, 12, 114], "заметок"),
        ] {
            assert_eq!(notes(Lang::Ru, russian, &numbers), [expected; 3]);
            assert_eq!(notes(Lang::Uk, russian, &numbers), [expected; 3]);
        }
        let polish = "{count|notatka|notatki|notatek}";
        for (numbers, expected) in [
            ([1, 1, 1], "notatka"),
            ([2, 24, 103], "notatki"),
            ([0, 5, 21], "notatek"),
            ([11, 12, 114], "notatek"),
        ] {
            assert_eq!(notes(Lang::Pl, polish, &numbers), [expected; 3]);
        }
        // Ce qui n'est pas un nombre entier prend la dernière forme.
        let sizes = fill(Lang::Pl, "{size|a|b|c}", &[("size", &"0,5")]);
        assert_eq!(sizes, "c");
    }

    #[test]
    fn a_forced_language_ends_with_its_work() {
        with_lang(Lang::En, || {
            with_lang(Lang::Fr, || assert_eq!(lang(), Lang::Fr));
            assert_eq!(lang(), Lang::En);
        });
        let failed = std::panic::catch_unwind(|| with_lang(Lang::En, || panic!("raté")));
        assert!(failed.is_err());
        assert_eq!(lang(), Lang::Fr);
    }
}
