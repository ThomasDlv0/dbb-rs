//! Les lettres que la recherche confond.
//!
//! SQLite ignore les accents : « probleme » trouve « problème ». Mais il prend les lettres
//! ci-dessous pour d'autres, alors qu'on les tape souvent autrement : « wylaczyc » pour
//! « wyłączyć », « еще » pour « ещё », « strasse » pour « Straße », « coeur » pour « cœur ».

/// Une lettre, en minuscule, et comment on l'écrit sans elle.
const LETTERS: [(char, &str); 6] = [
    ('ł', "l"),
    ('ё', "е"),
    ('ґ', "г"),
    ('ß', "ss"),
    ('œ', "oe"),
    ('æ', "ae"),
];

/// Le nombre d'écritures essayées pour un mot : assez pour qu'un mot où l'une de ces lettres a six
/// places possibles en ait deux.
const MOST_SPELLINGS: usize = 24;

/// Un texte en minuscules, sans ces lettres.
pub(crate) fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for letter in text.to_lowercase().chars() {
        match LETTERS.iter().find(|(special, _)| *special == letter) {
            Some((_, usual)) => plain.push_str(usual),
            None => plain.push(letter),
        }
    }
    plain
}

/// Les écritures d'un mot tapé, à chercher toutes : `usluga` donne `usluga`, `usługa`, et
/// `usługa` donne les deux aussi. Un mot sans aucune de ces lettres est rendu tel quel.
pub fn spellings(word: &str) -> Vec<String> {
    let plain = plain(word);
    // Les endroits où l'une de ces lettres peut se trouver : la place, l'écriture sans elle, elle.
    let mut places: Vec<(usize, &str, char)> = LETTERS
        .iter()
        .flat_map(|(letter, usual)| {
            plain
                .match_indices(usual)
                .map(|(at, usual)| (at, usual, *letter))
        })
        .collect();
    if places.is_empty() {
        return vec![word.to_string()];
    }
    places.sort_unstable_by_key(|(at, ..)| *at);

    let mut spellings = vec![word.to_lowercase()];
    // D'abord sans aucune de ces lettres, puis avec une seule, puis deux…
    let mut choices: Vec<Vec<usize>> = vec![Vec::new()];
    let mut next = 0;
    while next < choices.len() && spellings.len() < MOST_SPELLINGS {
        let chosen = choices[next].clone();
        next += 1;
        let mut spelling = String::with_capacity(plain.len());
        let mut done = 0;
        for (at, usual, letter) in chosen.iter().map(|index| places[*index]) {
            spelling.push_str(&plain[done..at]);
            spelling.push(letter);
            done = at + usual.len();
        }
        spelling.push_str(&plain[done..]);
        if !spellings.contains(&spelling) {
            spellings.push(spelling);
        }
        let after = chosen.last().map_or(0, |last| last + 1);
        choices.extend((after..places.len()).map(|index| {
            let mut longer = chosen.clone();
            longer.push(index);
            longer
        }));
    }
    spellings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_searched_with_and_without_its_letters() {
        for (word, expected) in [
            ("docker", vec!["docker"]),
            ("NOT", vec!["NOT"]),
            ("usluga", vec!["usluga", "usługa"]),
            ("Usługa", vec!["usługa", "usluga"]),
            ("еще", vec!["еще", "ёще", "ещё", "ёщё"]),
            ("ещё", vec!["ещё", "еще", "ёще", "ёщё"]),
            ("strasse", vec!["strasse", "straße"]),
            ("STRAẞE", vec!["straße", "strasse"]),
            ("coeur", vec!["coeur", "cœur"]),
            ("ганок", vec!["ганок", "ґанок"]),
        ] {
            assert_eq!(spellings(word), expected, "{word}");
        }
    }

    #[test]
    fn a_long_word_keeps_its_likely_spellings() {
        // Six « е » : toutes les écritures à un ou deux « ё », les seules qui existent vraiment.
        let found = spellings("переопределение");
        assert_eq!(found.len(), MOST_SPELLINGS);
        for spelling in ["пёреопределение", "переопределёние", "переопрёделениё"]
        {
            assert!(found.contains(&spelling.to_string()), "{spelling}");
        }
        assert_eq!(spellings(&"l".repeat(500)).len(), MOST_SPELLINGS);
        assert_eq!(spellings(""), [""]);
    }

    #[test]
    fn plain_letters_compare_words() {
        assert_eq!(plain("Wyłączyć"), "wylączyć");
        assert_eq!(plain("Größe, Œuvre, ЕЩЁ"), "grösse, oeuvre, еще");
    }
}
