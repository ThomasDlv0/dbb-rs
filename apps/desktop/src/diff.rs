//! Comparaison ligne à ligne, pour surligner ce que l'IA a écrit.

/// Au-delà, la comparaison serait trop coûteuse : tout est alors considéré comme modifié.
const MAX_LINES: usize = 3_000;

/// Pour chaque ligne de `after`, vrai si elle n'existait pas dans `before` (ajoutée ou
/// modifiée). Les lignes vides ne sont jamais marquées, pour un surlignage plus lisible.
///
/// Méthode : plus longue sous-suite commune des lignes ; les lignes qui n'en font pas
/// partie sont les nouveautés.
pub fn changed_lines(before: &str, after: &str) -> Vec<bool> {
    let old: Vec<&str> = before.split('\n').collect();
    let new: Vec<&str> = after.split('\n').collect();
    if old.len() > MAX_LINES || new.len() > MAX_LINES {
        return new.iter().map(|line| !line.trim().is_empty()).collect();
    }

    // lengths[i][j] : longueur de la plus longue sous-suite commune de old[i..] et new[j..].
    let width = new.len() + 1;
    let mut lengths = vec![0u16; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            lengths[i * width + j] = if old[i].trim_end() == new[j].trim_end() {
                lengths[(i + 1) * width + j + 1] + 1
            } else {
                lengths[(i + 1) * width + j].max(lengths[i * width + j + 1])
            };
        }
    }

    let mut changed = vec![true; new.len()];
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i].trim_end() == new[j].trim_end() {
            changed[j] = false;
            i += 1;
            j += 1;
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    for (flag, line) in changed.iter_mut().zip(&new) {
        if line.trim().is_empty() {
            *flag = false;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_text_has_no_marks() {
        let text = "## Problème\n\nLe port est pris.\n";
        assert!(changed_lines(text, text).iter().all(|changed| !changed));
    }

    #[test]
    fn added_and_modified_lines_are_marked() {
        let before = "## Problème\n\nLe port est pris.\n\n## Solution\n";
        let after = "## Problème\n\nLe port 80 est pris par Apache.\n\n## Cause\n\nApache tourne.\n\n## Solution\n";
        let marks = changed_lines(before, after);
        let marked: Vec<&str> = after
            .split('\n')
            .zip(&marks)
            .filter(|(_, changed)| **changed)
            .map(|(line, _)| line)
            .collect();
        assert_eq!(
            marked,
            vec![
                "Le port 80 est pris par Apache.",
                "## Cause",
                "Apache tourne."
            ]
        );
    }

    #[test]
    fn everything_is_new_when_starting_from_scratch() {
        let marks = changed_lines("", "## Résumé\n\nTexte\n");
        assert_eq!(marks, vec![true, false, true, false]);
    }
}
