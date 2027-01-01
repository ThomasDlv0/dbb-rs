//! La touche Tab dans le texte d'une fiche : elle décale, au lieu d'emmener le curseur ailleurs.
//!
//! Sur une ligne qui n'est pas décalée, Maj+Tab passe au champ d'avant : au clavier seul, on n'est
//! jamais coincé dans le texte.

use wasm_bindgen::JsCast;

/// Quatre espaces : ce qu'il faut pour une sous-liste en Markdown, et l'usage en Python.
const STEP: &str = "    ";

/// Ce qu'il faut remplacer dans le texte, et ce qui est sélectionné ensuite. En unités UTF-16, comme
/// les compte un champ de texte.
#[derive(Debug, PartialEq, Eq)]
struct Change {
    from: usize,
    to: usize,
    text: String,
    selection: (usize, usize),
}

/// Décale le texte sélectionné, ou le ramène si `back`. `None` s'il n'y a rien à ramener.
fn change(text: &str, (start, end): (usize, usize), back: bool) -> Option<Change> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (start, end) = (start.min(units.len()), end.min(units.len()));
    let newline = u16::from(b'\n');
    let line_start = |at: usize| {
        let before = units[..at].iter().rposition(|unit| *unit == newline);
        before.map_or(0, |place| place + 1)
    };
    let from = line_start(start);
    // Une sélection qui s'arrête au début d'une ligne ne prend pas cette ligne.
    let last = if end > start && units[end - 1] == newline {
        end - 1
    } else {
        end
    };
    let to = units[last..].iter().position(|unit| *unit == newline);
    let to = to.map_or(units.len(), |length| last + length);
    let lines = String::from_utf16_lossy(&units[from..to]);

    if !back && !lines.contains('\n') && !is_item(&lines) {
        let at = start + STEP.len();
        return Some(Change {
            from: start,
            to: end,
            text: STEP.into(),
            selection: (at, at),
        });
    }
    let mut moved = Vec::new();
    // De combien bougent la première ligne, et toutes ensemble.
    let (mut first, mut all) = (None, 0);
    for line in lines.split('\n') {
        let removed = if back { leading(line) } else { 0 };
        let added = if back || (line.is_empty() && lines.contains('\n')) {
            ""
        } else {
            STEP
        };
        let by = added.len() as isize - removed as isize;
        first.get_or_insert(by);
        all += by;
        moved.push(format!("{added}{}", &line[removed..]));
    }
    if back && all == 0 {
        return None;
    }
    let follow = |at: usize, by: isize| (at as isize + by).max(from as isize) as usize;
    let selection = (follow(start, first.unwrap_or(0)), follow(end, all));
    Some(Change {
        from,
        to,
        text: moved.join("\n"),
        selection: (selection.0, selection.1.max(selection.0)),
    })
}

/// Un élément de liste : Tab décale toute la ligne, où que soit le curseur.
fn is_item(line: &str) -> bool {
    let (mark, _) = line.trim_start().split_once(' ').unwrap_or_default();
    let number = mark.strip_suffix(['.', ')']).unwrap_or_default();
    matches!(mark, "-" | "*" | "+")
        || (!number.is_empty() && number.bytes().all(|letter| letter.is_ascii_digit()))
}

/// Le décalage à retirer d'une ligne : une tabulation, ou quatre espaces au plus.
fn leading(line: &str) -> usize {
    if line.starts_with('\t') {
        return 1;
    }
    let spaces = line.len() - line.trim_start_matches(' ').len();
    spaces.min(STEP.len())
}

/// Applique Tab ou Maj+Tab au champ. Faux s'il n'y avait rien à faire : la touche passe alors au champ
/// voisin.
pub fn on_tab(area: &web_sys::HtmlTextAreaElement, back: bool) -> bool {
    let at = |place: Result<Option<u32>, _>| place.ok().flatten().unwrap_or(0) as usize;
    let selection = (at(area.selection_start()), at(area.selection_end()));
    let Some(change) = change(&area.value(), selection, back) else {
        return false;
    };
    let _ = area.set_selection_range(change.from as u32, change.to as u32);
    // Comme une frappe : ⌘Z l'annule, et le champ prévient qu'il a changé.
    let typed = crate::util::document()
        .dyn_into::<web_sys::HtmlDocument>()
        .ok()
        .and_then(|document| {
            let command = if change.text.is_empty() {
                "delete"
            } else {
                "insertText"
            };
            document
                .exec_command_with_show_ui_and_value(command, false, &change.text)
                .ok()
        });
    if typed != Some(true) {
        return false;
    }
    let (from, to) = change.selection;
    let _ = area.set_selection_range(from as u32, to as u32);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le texte après la touche, avec la sélection entre crochets.
    fn after(text: &str, back: bool) -> Option<String> {
        let start = text.find('[').unwrap();
        let end = text.find(']').unwrap() - 1;
        let plain = text.replace(['[', ']'], "");
        let place = |at: usize| plain[..at].encode_utf16().count();
        let change = change(&plain, (place(start), place(end)), back)?;
        let mut units: Vec<u16> = plain.encode_utf16().collect();
        units.splice(change.from..change.to, change.text.encode_utf16());
        let (from, to) = change.selection;
        units.insert(to, u16::from(b']'));
        units.insert(from, u16::from(b'['));
        Some(String::from_utf16(&units).unwrap())
    }

    #[test]
    fn tab_moves_the_text_and_keeps_the_selection() {
        for (before, expected) in [
            // Dans une ligne : quatre espaces au curseur.
            ("été[]fin", "été    []fin"),
            ("a\n[]", "a\n    []"),
            ("un [mot] là", "un     [] là"),
            // Un élément de liste se décale en entier.
            ("- a\n- b[]", "- a\n    - b[]"),
            ("1. 👩‍👩‍👧 a[]", "    1. 👩‍👩‍👧 a[]"),
            // Plusieurs lignes aussi, sans la dernière si rien n'y est pris, ni les vides.
            ("[a\nb\n]c", "    [a\n    b\n]c"),
            ("x[a\n\nb]", "    x[a\n\n    b]"),
        ] {
            assert_eq!(
                after(before, false).as_deref(),
                Some(expected),
                "{before:?}"
            );
        }
    }

    #[test]
    fn shift_tab_brings_it_back() {
        for (before, expected) in [
            ("    a[]", Some("a[]")),
            ("  a[]", Some("a[]")),
            ("\ta[]", Some("a[]")),
            ("      a[]", Some("  a[]")),
            ("    - a\n  [ - b]", Some("    - a\n[- b]")),
            ("    [a\n    b\nc]", Some("[a\nb\nc]")),
            // Rien à ramener : Maj+Tab passe au champ d'avant.
            ("a[]", None),
            ("[]", None),
        ] {
            assert_eq!(after(before, true).as_deref(), expected, "{before:?}");
        }
    }

    #[test]
    fn a_change_is_undone_by_the_other_key() {
        for text in ["[a\nb]", "- é[]", "[fn main() {\n    x\n}]"] {
            let there = after(text, false).unwrap();
            assert_eq!(after(&there, true).as_deref(), Some(text));
        }
    }
}
