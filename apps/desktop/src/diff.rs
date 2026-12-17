//! Comparaison ligne à ligne, pour surligner ce que l'IA a écrit.

/// Au-delà, la comparaison serait trop coûteuse : tout est alors considéré comme modifié.
const MAX_LINES: usize = 3_000;

/// Pour chaque ligne de `after`, vrai si elle n'existait pas dans `before` (ajoutée ou
/// modifiée). Les lignes vides ne sont jamais marquées, pour un surlignage plus lisible.
///
/// Méthode : plus longue sous-suite commune des lignes ; les lignes qui n'en font pas
/// partie sont les nouveautés.
pub fn changed_lines(before: &str, after: &str) -> Vec<bool> {
    let lines: Vec<&str> = after.split('\n').collect();
    // Les lignes se comparent sans leurs espaces de fin : rognées une fois pour toutes.
    let old: Vec<&str> = before.split('\n').map(str::trim_end).collect();
    let new: Vec<&str> = lines.iter().map(|line| line.trim_end()).collect();
    if old.len() > MAX_LINES || new.len() > MAX_LINES {
        return lines.iter().map(|line| !line.trim().is_empty()).collect();
    }

    // Le début commun aux deux textes est inchangé : le parcours ci-dessous l'associerait de
    // toute façon ligne à ligne. Seule la suite est comparée, pour le même résultat.
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let (old_rest, new_rest) = (&old[start..], &new[start..]);

    // lengths[i][j] : longueur de la plus longue sous-suite commune de old_rest[i..] et
    // new_rest[j..].
    let width = new_rest.len() + 1;
    let mut lengths = vec![0u16; (old_rest.len() + 1) * width];
    for i in (0..old_rest.len()).rev() {
        for j in (0..new_rest.len()).rev() {
            lengths[i * width + j] = if old_rest[i] == new_rest[j] {
                lengths[(i + 1) * width + j + 1] + 1
            } else {
                lengths[(i + 1) * width + j].max(lengths[i * width + j + 1])
            };
        }
    }

    let mut changed = vec![true; new.len()];
    changed[..start].fill(false);
    let (mut i, mut j) = (0, 0);
    while i < old_rest.len() && j < new_rest.len() {
        if old_rest[i] == new_rest[j] {
            changed[start + j] = false;
            i += 1;
            j += 1;
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    for (flag, line) in changed.iter_mut().zip(&lines) {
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

    /// La version d'avant, qui rognait chaque ligne à chaque comparaison et comparait aussi
    /// le début commun : le surlignage doit rester exactement le même.
    fn reference(before: &str, after: &str) -> Vec<bool> {
        let old: Vec<&str> = before.split('\n').collect();
        let new: Vec<&str> = after.split('\n').collect();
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

    /// Tirage pseudo-aléatoire reproductible.
    struct Lcg(u64);

    impl Lcg {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % n
        }
    }

    #[test]
    fn same_marks_as_before_the_speedup() {
        // Peu de lignes différentes : beaucoup de répétitions, donc de cas ambigus.
        let pool = [
            "## Problème",
            "",
            "texte",
            "texte  ",
            "```",
            "autre",
            "- point",
        ];
        let mut rng = Lcg(7);
        for _ in 0..2_000 {
            let count = 1 + rng.below(30);
            let before: Vec<&str> = (0..count).map(|_| pool[rng.below(pool.len())]).collect();
            let mut after = before.clone();
            for _ in 0..1 + rng.below(4) {
                let at = rng.below(after.len() + 1);
                match rng.below(3) {
                    0 if at < after.len() => after[at] = pool[rng.below(pool.len())],
                    1 => after.insert(at, pool[rng.below(pool.len())]),
                    _ if at < after.len() && after.len() > 1 => {
                        after.remove(at);
                    }
                    _ => {}
                }
            }
            let (before, after) = (before.join("\n"), after.join("\n"));
            assert_eq!(
                changed_lines(&before, &after),
                reference(&before, &after),
                "{before:?} → {after:?}"
            );
        }
    }
}
