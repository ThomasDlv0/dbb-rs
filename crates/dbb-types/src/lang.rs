//! La langue de DBB : français ou anglais.
//!
//! Chaque texte est écrit dans les deux langues au même endroit, avec [`t!`](crate::t) ou
//! [`tf!`](crate::tf) : on ne peut pas en ajouter un sans sa traduction. La langue se choisit
//! une fois par programme avec [`set_lang`] ; sans ce choix, c'est le français. Le serveur ne la
//! change jamais.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// Une langue de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    Fr,
    En,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::Fr, Lang::En];

    /// Code de la langue, dans les réglages, l'adresse des fenêtres et la page (`lang`).
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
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
}

/// Un texte fixé à l'avance dans les deux langues, pour les tableaux `const`.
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
        crate::t!(self.fr, self.en)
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
        if CURRENT.load(Ordering::Relaxed) == Lang::En as u8 {
            Lang::En
        } else {
            Lang::Fr
        }
    })
}

/// Change la langue du programme.
pub fn set_lang(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Fait un travail dans une langue, sans changer celle du programme : les tests, qui tournent
/// en même temps, vérifient ainsi les deux.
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
    ($fr:expr, $en:expr $(,)?) => {
        match $crate::lang() {
            $crate::Lang::Fr => $fr,
            $crate::Lang::En => $en,
        }
    };
}

/// Comme `format!`, avec une phrase par langue : `tf!("{count} fiches", "{count} notes")`. Les
/// deux phrases doivent utiliser les mêmes valeurs : sinon, le programme ne se compile pas.
#[macro_export]
macro_rules! tf {
    ($fr:literal, $en:literal $(, $($value:tt)*)?) => {
        match $crate::lang() {
            $crate::Lang::Fr => ::std::format!($fr $(, $($value)*)?),
            $crate::Lang::En => ::std::format!($en $(, $($value)*)?),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_saved_and_read_back() {
        for lang in Lang::ALL {
            assert_eq!(Lang::parse(lang.as_str()), Some(lang));
        }
        assert_eq!(Lang::parse("de"), None);
    }

    #[test]
    fn the_system_languages_choose_the_one_dbb_speaks() {
        for (locales, expected) in [
            (vec!["fr-FR", "en-US"], Lang::Fr),
            (vec!["fr_CA.UTF-8"], Lang::Fr),
            (vec!["FR"], Lang::Fr),
            (vec!["en-GB", "fr-FR"], Lang::En),
            // DBB ne parle pas allemand : la langue suivante de la personne.
            (vec!["de-DE", "fr-FR", "en-US"], Lang::Fr),
            // Aucune des deux : l'anglais.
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
                tf!("{count} fiches", "{count} notes"),
                tf!("« {} »", "“{}”", "nginx"),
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
