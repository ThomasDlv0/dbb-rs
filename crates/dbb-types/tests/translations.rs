//! Chaque texte de DBB existe dans chaque langue.
//!
//! Le français et l'anglais sont écrits côte à côte dans le code (`t!`, `tf!`, `Text::new`). On relit
//! donc le code, et on compare ses textes anglais aux fichiers des autres langues.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use dbb_types::Lang;

/// Les fichiers dont les textes sont montrés à quelqu'un.
fn sources() -> Vec<PathBuf> {
    fn add(folder: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add(&path, files);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for folder in [
        "crates/dbb-types/src",
        "crates/dbb-store/src",
        "crates/dbb-mcp/src",
        "apps/desktop/src",
        "apps/desktop/src-tauri/src",
    ] {
        add(&root.join(folder), &mut files);
    }
    // Les langues elles-mêmes, dont les exemples ne sont montrés à personne.
    files.retain(|file| {
        !file.ends_with("lang.rs") && file.parent().unwrap().file_name().unwrap() != "lang"
    });
    files
}

/// Le texte Rust au début de `code`, qui commence par un guillemet, et ce qui le suit.
fn literal(code: &str) -> Option<(String, &str)> {
    let mut text = String::new();
    let mut letters = code.strip_prefix('"')?.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        match letter {
            '"' => return Some((text, &code[at + 2..])),
            '\\' => match letters.next()?.1 {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                // Un texte continue à la ligne, sans l'espace qui la commence.
                '\n' => while letters.next_if(|(_, next)| next.is_whitespace()).is_some() {},
                other => text.push(other),
            },
            _ => text.push(letter),
        }
    }
    None
}

/// Les textes anglais du code, sans ceux des tests ni du mode démo.
fn english_texts() -> BTreeSet<String> {
    let mut texts = BTreeSet::new();
    for file in sources() {
        let code = fs::read_to_string(&file).unwrap();
        let end = ["#[cfg(test)]\nmod tests", "\nmod demo {"]
            .iter()
            .filter_map(|start| code.find(start))
            .min()
            .unwrap_or(code.len());
        let code = &code[..end];
        for call in ["t!(", "tf!(", "Text::new("] {
            for (at, _) in code.match_indices(call) {
                // `format!(` et `prompt!(` finissent aussi par `t!(`.
                let inside_a_name = code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
                if inside_a_name {
                    continue;
                }
                let first = code[at + call.len()..].trim_start();
                let Some((_, rest)) = literal(first) else {
                    continue;
                };
                let second = rest.trim_start().strip_prefix(',').map(str::trim_start);
                if let Some((english, _)) = second.and_then(literal) {
                    texts.insert(english);
                }
            }
        }
    }
    texts
}

/// Les langues qui ont leur propre fichier.
fn languages() -> impl Iterator<Item = Lang> {
    let own_file = |lang: &Lang| !matches!(lang, Lang::Fr | Lang::En);
    Lang::ALL.into_iter().filter(own_file)
}

/// Les morceaux entre accolades : `{count}`, `{count|Notiz|Notizen}`.
fn values(text: &str) -> Vec<Vec<&str>> {
    text.split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(value, _)| value.split('|').collect())
        .collect()
}

#[test]
fn every_text_exists_in_every_language() {
    let english = english_texts();
    assert!(
        english.len() > 400,
        "le code n'a pas été relu : {}",
        english.len()
    );
    let mut problems = Vec::new();
    for lang in languages() {
        let mut seen = HashMap::new();
        for (text, translation) in lang.texts() {
            if seen.insert(*text, *translation).is_some() {
                problems.push(format!("{lang:?}, en double : {text}"));
            }
            if !english.contains(*text) {
                problems.push(format!("{lang:?}, plus dans le code : {text}"));
            }
        }
        for text in &english {
            if !seen.contains_key(text.as_str()) {
                problems.push(format!("{lang:?}, à traduire : {text}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_translation_keeps_the_values_and_the_shape_of_its_text() {
    let mut problems = Vec::new();
    for lang in languages() {
        let forms = if matches!(lang, Lang::Pl | Lang::Ru | Lang::Uk) {
            3
        } else {
            2
        };
        for (text, translation) in lang.texts() {
            // Le « s » du pluriel anglais ne sert qu'à l'anglais et au français.
            let names = |text| -> BTreeSet<&str> {
                let names = values(text).into_iter().map(|value| value[0]);
                names.filter(|name| *name != "plural").collect()
            };
            let wrong_forms = values(translation)
                .iter()
                .any(|value| value.len() != 1 && value.len() != forms + 1);
            let lines = |text: &str| text.matches('\n').count();
            let sections = |text: &str| text.matches("## ").count();
            let ends = |text: &str| (text.starts_with(' '), text.ends_with(' '));
            let lost_space =
                (ends(text).0 && !ends(translation).0) || ends(text).1 != ends(translation).1;
            if names(text) != names(translation)
                || wrong_forms
                || lines(text) != lines(translation)
                || sections(text) != sections(translation)
                || lost_space
                || translation.trim().is_empty()
            {
                problems.push(format!("{lang:?} : {text:?} → {translation:?}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
