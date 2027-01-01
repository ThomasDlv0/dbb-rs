//! Une fiche modifiée à deux endroits à la fois, réunie en une seule.
//!
//! Elle existe alors en trois versions : celle d'avant, que les deux connaissaient, la nôtre, et
//! celle de l'autre ordinateur. Ligne par ligne, ce qu'un seul des deux a changé est gardé. Une même
//! ligne changée des deux côtés garde ses deux versions, l'une après l'autre : rien de ce qui a été
//! écrit ne disparaît sans qu'on le voie.

use std::ops::Range;

use crate::EntryInput;

/// Au-delà, comparer les lignes deux à deux serait trop coûteux.
const MAX_LINES: usize = 3_000;

/// Les lignes que deux textes ont en commun, dans l'ordre : leur place dans l'un et dans l'autre
/// (plus longue sous-suite commune). `None` s'ils sont trop longs pour être comparés.
pub fn common_lines(old: &[&str], new: &[&str]) -> Option<Vec<(usize, usize)>> {
    if old.len() > MAX_LINES || new.len() > MAX_LINES {
        return None;
    }
    // Le début commun aux deux textes : le parcours ci-dessous l'associerait de toute façon ligne à
    // ligne. Seule la suite est comparée, pour le même résultat.
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let mut common: Vec<(usize, usize)> = (0..start).map(|line| (line, line)).collect();
    let (old, new) = (&old[start..], &new[start..]);

    // lengths[i][j] : longueur de la plus longue sous-suite commune de old[i..] et new[j..].
    let width = new.len() + 1;
    let mut lengths = vec![0u16; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            lengths[i * width + j] = if old[i] == new[j] {
                lengths[(i + 1) * width + j + 1] + 1
            } else {
                lengths[(i + 1) * width + j].max(lengths[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            common.push((start + i, start + j));
            i += 1;
            j += 1;
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    Some(common)
}

/// Deux versions d'un texte, réunies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub text: String,
    /// Les deux ont changé une même ligne : ses deux versions se suivent dans le texte.
    pub overlap: bool,
    /// Où est passée chaque ligne de notre version.
    places: Vec<usize>,
}

impl Merged {
    /// Où retrouver, dans le texte réuni, un endroit de notre version. Les deux se comptent comme
    /// le curseur d'un champ de texte, en unités UTF-16.
    pub fn follow(&self, ours: &str, at: usize) -> usize {
        let length = |text: &str| text.encode_utf16().count();
        let mut before = 0;
        for (line, text) in ours.split('\n').enumerate() {
            let end = before + length(text);
            if at <= end {
                let place = self.places.get(line).copied().unwrap_or_default();
                let mut lines = self.text.split('\n');
                let start: usize = lines
                    .by_ref()
                    .take(place)
                    .map(|line| length(line) + 1)
                    .sum();
                return start + (at - before).min(lines.next().map_or(0, length));
            }
            before = end + 1;
        }
        length(&self.text)
    }
}

/// Ce qu'une version a fait de chaque ligne du texte d'avant.
struct Edits<'a> {
    lines: Vec<&'a str>,
    /// Les lignes ajoutées avant chaque ligne d'avant, et à la fin.
    added: Vec<Range<usize>>,
    /// La place de chaque ligne gardée, ou les lignes qui la remplacent (aucune si elle est
    /// supprimée).
    fate: Vec<Fate>,
}

#[derive(Clone, PartialEq)]
enum Fate {
    Kept(usize),
    Replaced(Range<usize>),
}

impl<'a> Edits<'a> {
    fn read(base: &[&str], text: &'a str) -> Option<Self> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut common = common_lines(base, &lines)?;
        common.push((base.len(), lines.len()));
        let mut added = Vec::with_capacity(base.len() + 1);
        let mut fate = Vec::with_capacity(base.len());
        let (mut old, mut new) = (0, 0);
        for (next_old, next_new) in common {
            // Entre deux lignes communes : celles d'avant qui ont changé, et celles qui ont pris
            // leur place. Elles vont par paires, et la dernière prend tout ce qui reste.
            while old < next_old {
                let last = old + 1 == next_old;
                let end = if last {
                    next_new
                } else {
                    (new + 1).min(next_new)
                };
                added.push(new..new);
                fate.push(Fate::Replaced(new..end));
                old += 1;
                new = end;
            }
            added.push(new..next_new);
            if next_old < base.len() {
                fate.push(Fate::Kept(next_new));
            }
            (old, new) = (next_old + 1, next_new + 1);
        }
        Some(Self { lines, added, fate })
    }

    fn text(&self, lines: &Range<usize>) -> &[&'a str] {
        &self.lines[lines.clone()]
    }
}

/// Réunit deux versions d'un texte, écrites à partir de `base`. Là où les deux ont ajouté quelque
/// chose, la nôtre passe d'abord.
pub fn merge(base: &str, ours: &str, theirs: &str) -> Merged {
    let base: Vec<&str> = base.split('\n').collect();
    let (Some(us), Some(them)) = (Edits::read(&base, ours), Edits::read(&base, theirs)) else {
        // Trop long pour être comparé : les deux textes, l'un après l'autre.
        return Merged {
            text: format!("{ours}\n\n{theirs}"),
            overlap: true,
            places: (0..ours.split('\n').count()).collect(),
        };
    };

    let mut text: Vec<&str> = Vec::new();
    let mut places = vec![0; us.lines.len()];
    let mut overlap = false;
    for line in 0..=base.len() {
        let (ours, theirs) = (&us.added[line], &them.added[line]);
        keep(&us, ours, &mut text, &mut places);
        if us.text(ours) != them.text(theirs) {
            text.extend(them.text(theirs));
        }
        let Some((ours, theirs)) = us.fate.get(line).zip(them.fate.get(line)) else {
            continue;
        };
        match (ours, theirs) {
            (Fate::Kept(place), Fate::Kept(_)) => {
                places[*place] = text.len();
                text.push(us.lines[*place]);
            }
            (Fate::Replaced(ours), Fate::Kept(_)) => keep(&us, ours, &mut text, &mut places),
            (Fate::Kept(place), Fate::Replaced(theirs)) => {
                places[*place] = text.len();
                text.extend(them.text(theirs));
            }
            (Fate::Replaced(ours), Fate::Replaced(theirs)) => {
                keep(&us, ours, &mut text, &mut places);
                if us.text(ours) != them.text(theirs) {
                    overlap = true;
                    text.extend(them.text(theirs));
                }
            }
        }
    }
    Merged {
        text: text.join("\n"),
        overlap,
        places,
    }
}

/// Ajoute des lignes de notre version au texte réuni, et retient où elles sont.
fn keep<'a>(ours: &Edits<'a>, lines: &Range<usize>, text: &mut Vec<&'a str>, places: &mut [usize]) {
    for line in lines.clone() {
        places[line] = text.len();
        text.push(ours.lines[line]);
    }
}

/// Réunit deux versions d'une fiche, champ par champ. `ours_last` : la nôtre est la plus récente.
/// Elle donne alors le titre et le type, si les deux versions les ont changés : une fiche n'en a
/// qu'un.
///
/// Renvoie aussi comment son contenu a été réuni.
pub fn merge_entries(
    base: &EntryInput,
    ours: &EntryInput,
    theirs: &EntryInput,
    ours_last: bool,
) -> (EntryInput, Merged) {
    let body = merge(&base.body, &ours.body, &theirs.body);
    let take_ours =
        |changed_here: bool, changed_there: bool| changed_here && (ours_last || !changed_there);
    let title = if take_ours(ours.title != base.title, theirs.title != base.title) {
        &ours.title
    } else {
        &theirs.title
    };
    let kind = if take_ours(ours.kind != base.kind, theirs.kind != base.kind) {
        ours.kind
    } else {
        theirs.kind
    };
    // Un tag retiré d'un côté l'est, un tag ajouté de l'autre aussi.
    let removed = |tag: &String| base.tags.contains(tag) && !theirs.tags.contains(tag);
    let mut tags: Vec<String> = ours
        .tags
        .iter()
        .filter(|tag| !removed(tag))
        .cloned()
        .collect();
    for tag in &theirs.tags {
        if !base.tags.contains(tag) && !tags.contains(tag) {
            tags.push(tag.clone());
        }
    }
    let merged = EntryInput {
        id: ours.id.clone(),
        kind,
        title: title.clone(),
        body: body.text.clone(),
        tags,
    };
    (merged, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EntryKind;

    /// Le texte réuni, et si les deux versions se sont marché dessus.
    fn merged(base: &str, ours: &str, theirs: &str) -> (String, bool) {
        let merged = merge(base, ours, theirs);
        (merged.text, merged.overlap)
    }

    #[test]
    fn what_only_one_side_changed_is_kept() {
        let base = "## Problème\n\nPort pris.\n\n## Solution\n\nRedémarrer.";
        let ours = "## Problème\n\nPort 80 pris.\n\n## Solution\n\nRedémarrer.";
        let theirs = "## Problème\n\nPort pris.\n\n## Solution\n\nRedémarrer.\n\nPuis vérifier.";
        let both = "## Problème\n\nPort 80 pris.\n\n## Solution\n\nRedémarrer.\n\nPuis vérifier.";
        assert_eq!(merged(base, ours, theirs), (both.into(), false));
        assert_eq!(merged(base, theirs, ours), (both.into(), false));
        // Un seul a changé quelque chose, ou les deux la même chose.
        assert_eq!(merged(base, base, theirs), (theirs.into(), false));
        assert_eq!(merged(base, ours, base), (ours.into(), false));
        assert_eq!(merged(base, ours, ours), (ours.into(), false));
        assert_eq!(merged(base, base, base), (base.into(), false));
    }

    #[test]
    fn two_additions_at_the_same_place_are_both_kept() {
        assert_eq!(
            merged("Départ", "Départ\n\nSur le Mac", "Départ\n\nSur le PC"),
            ("Départ\n\nSur le Mac\n\nSur le PC".into(), false)
        );
        // Avec un saut de ligne à la fin, comme dans les modèles.
        assert_eq!(
            merged("a\n", "a\nb\n", "a\nc\n"),
            ("a\nb\nc\n".into(), false)
        );
        assert_eq!(
            merged("", "à nous", "à eux"),
            ("à nous\nà eux".into(), true)
        );
        // Dans un même bloc de code.
        assert_eq!(
            merged("```\nls\n```", "```\nls\npwd\n```", "```\nls\ncd\n```"),
            ("```\nls\npwd\ncd\n```".into(), false)
        );
    }

    #[test]
    fn neighbouring_lines_can_change_on_each_side() {
        assert_eq!(merged("a\nb", "A\nb", "a\nB"), ("A\nB".into(), false));
        assert_eq!(merged("a\nb\nc", "A\nc", "a\nb\nC"), ("A\nC".into(), false));
        // Une ligne ajoutée juste avant une ligne que l'autre a changée : l'ordre reste le bon.
        assert_eq!(merged("a\nb", "a\nB", "a\nx\nb"), ("a\nx\nB".into(), false));
        assert_eq!(merged("a\nb", "a\nx\nb", "a\nB"), ("a\nx\nB".into(), false));
        // Une ligne coupée en deux d'un côté.
        assert_eq!(
            merged("a\nb\nc", "a\nb1\nb2\nc", "a\nb\nC"),
            ("a\nb1\nb2\nC".into(), false)
        );
    }

    #[test]
    fn the_same_line_changed_twice_keeps_both_versions() {
        assert_eq!(
            merged("port 80\nfin", "port 8080\nfin", "port 443\nfin"),
            ("port 8080\nport 443\nfin".into(), true)
        );
        // Supprimée d'un côté, modifiée de l'autre : la modification reste.
        assert_eq!(
            merged("a\nb\nc", "a\nc", "a\nB\nc"),
            ("a\nB\nc".into(), true)
        );
        assert_eq!(merged("a\nb\nc", "a\nc", "a\nc"), ("a\nc".into(), false));
    }

    #[test]
    fn a_huge_text_is_kept_twice_instead_of_compared() {
        let long = "x\n".repeat(MAX_LINES + 1);
        let merged = merge("", &long, "court");
        assert!(merged.overlap);
        assert!(merged.text.starts_with(&long) && merged.text.ends_with("court"));
    }

    #[test]
    fn the_cursor_stays_in_its_line() {
        let base = "un\ndeux\ntrois";
        let ours = "un\ndeux ici\ntrois";
        let theirs = "zéro\nun\ndeux\ntrois\nquatre";
        let merged = merge(base, ours, theirs);
        assert_eq!(merged.text, "zéro\nun\ndeux ici\ntrois\nquatre");
        let follow = |found: &str| {
            let at = ours.find(found).unwrap();
            let at = merged.follow(ours, ours[..at].encode_utf16().count());
            String::from_utf16(&merged.text.encode_utf16().skip(at).collect::<Vec<_>>()).unwrap()
        };
        assert!(follow("un").starts_with("un\n"));
        assert!(follow("ici").starts_with("ici\n"));
        assert!(follow("trois").starts_with("trois\n"));
        // À la fin du texte, et au-delà.
        let end = ours.encode_utf16().count();
        assert_eq!(
            merged.follow(ours, end),
            "zéro\nun\ndeux ici\ntrois".chars().count()
        );
        assert_eq!(merged.follow(ours, end + 9), merged.text.chars().count());
        // Un émoji compte pour deux.
        let merged = merge("a", "🙂 a", "0\na");
        assert_eq!(merged.text, "0\n🙂 a");
        assert_eq!(merged.follow("🙂 a", 3), 5);
        // Sa ligne a disparu : il reste à cet endroit.
        let merged = merge("a\nb\nc", "a\nb\nc", "a\nc");
        assert_eq!(merged.follow("a\nb\nc", 3), 3);
    }

    /// Rien de ce qu'un côté a écrit ne disparaît, quels que soient les textes.
    #[test]
    fn nothing_written_is_ever_lost() {
        let mut seed = 11u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        // Des lignes qui se répètent, pour des comparaisons ambiguës.
        let pool = ["", "## Titre", "```", "texte", "- point"];
        for round in 0..3_000 {
            let base: Vec<String> = (0..below(12)).map(|_| pool[below(5)].to_string()).collect();
            let mut edit = |name: &str| {
                let mut lines = base.clone();
                for step in 0..below(4) {
                    let at = below(lines.len() + 1);
                    let new = format!("{name} {round}.{step}");
                    match below(3) {
                        0 if at < lines.len() => lines[at] = new,
                        1 if at < lines.len() => {
                            lines.remove(at);
                        }
                        _ => lines.insert(at, new),
                    }
                }
                lines.join("\n")
            };
            let (ours, theirs) = (edit("nous"), edit("eux"));
            let base = base.join("\n");
            let merged = merge(&base, &ours, &theirs);
            for line in ours.lines().chain(theirs.lines()) {
                let written = line.starts_with("nous") || line.starts_with("eux");
                let count = merged.text.lines().filter(|kept| *kept == line).count();
                assert!(
                    !written || count == 1,
                    "« {line} » {count} fois\n{base:?}\n{ours:?}\n{theirs:?}\n→ {merged:?}"
                );
            }
            // Dans un sens ou dans l'autre, les mêmes lignes.
            let mut lines: Vec<&str> = merged.text.split('\n').collect();
            let other = merge(&base, &theirs, &ours);
            let mut reversed: Vec<&str> = other.text.split('\n').collect();
            lines.sort_unstable();
            reversed.sort_unstable();
            assert_eq!(lines, reversed, "{base:?}\n{ours:?}\n{theirs:?}");
            assert_eq!(merged.overlap, other.overlap);
        }
    }

    #[test]
    fn a_whole_entry_is_merged_field_by_field() {
        let entry = |kind, title: &str, tags: &[&str], body: &str| EntryInput {
            id: Some("a".into()),
            kind,
            title: title.into(),
            body: body.into(),
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
        };
        let base = entry(EntryKind::Note, "Nginx", &["web", "linux"], "un");
        let ours = entry(EntryKind::Fix, "Nginx", &["web", "nginx"], "un\ndeux");
        let theirs = entry(
            EntryKind::Note,
            "Nginx en panne",
            &["web", "linux", "port"],
            "un",
        );
        for ours_last in [true, false] {
            let (merged, body) = merge_entries(&base, &ours, &theirs, ours_last);
            let expected = entry(
                EntryKind::Fix,
                "Nginx en panne",
                &["web", "nginx", "port"],
                "un\ndeux",
            );
            assert_eq!(merged, expected);
            assert!(!body.overlap);
        }
        // Renommée des deux côtés : le dernier titre.
        let renamed = entry(EntryKind::Note, "Nginx ne démarre pas", &[], "un");
        let title = |ours_last| merge_entries(&base, &renamed, &theirs, ours_last).0.title;
        assert_eq!(title(true), "Nginx ne démarre pas");
        assert_eq!(title(false), "Nginx en panne");
    }
}
