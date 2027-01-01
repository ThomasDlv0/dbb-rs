//! L'extrait affiché sous chaque fiche dans la barre de recherche.
//!
//! Une fiche s'écrit en Markdown, son extrait se lit comme du texte : sans mise en forme, et sans
//! les titres de section, qui reviennent dans toutes les fiches du même type. Le code reste tel
//! qu'il a été tapé.

use std::borrow::Cow;
use std::ops::Range;

use crate::letters::{folded, plain};
use crate::{HIGHLIGHT_END, HIGHLIGHT_START};

/// Longueur maximale d'un extrait, en caractères.
const MAX_CHARS: usize = 160;

/// Le début d'un extrait que l'on voit à coup sûr, en octets : la barre de recherche en montre
/// deux lignes d'une quarantaine de caractères.
const VISIBLE: usize = 60;

/// Entre deux lignes de la fiche.
const SEPARATOR: &str = " · ";

/// Rend lisible le contenu Markdown d'une fiche, sur une seule ligne.
///
/// Les passages trouvés en cherchant `query` sont entourés dans `text` de [`HIGHLIGHT_START`] et
/// [`HIGHLIGHT_END`]. L'extrait est pris là où ils sont et les garde marqués ; sans eux, c'est le
/// début de la fiche.
pub fn excerpt(text: &str, query: &str) -> String {
    let (body, found) = split_marks(text);
    let reader = Reader::read(&body, &found);
    reader.cut(reader.start(query))
}

/// Les mots marqués dans une longue fiche, au plus : les premiers suffisent à choisir l'extrait.
const MOST_MARKS: usize = 200;

/// Marque dans `text` les mots qui commencent par l'un de `words`, comme [`excerpt`] les attend.
///
/// SQLite sait le faire (`highlight`), mais recopie tout le texte à chaque mot trouvé : sur une fiche
/// d'un million de lettres, la recherche prend une seconde par touche. Ceci la lit une seule fois.
pub fn mark_words(text: &str, words: &[&str]) -> String {
    let words: Vec<Vec<char>> = words
        .iter()
        .map(|word| folded(word).collect())
        .filter(|word: &Vec<char>| !word.is_empty())
        .collect();
    let is_found = |word: &str| {
        words.iter().any(|start| {
            let mut letters = folded(word);
            start.iter().all(|letter| letters.next() == Some(*letter))
        })
    };
    let mut marked = String::with_capacity(text.len() + 2 * MOST_MARKS);
    let (mut done, mut marks) = (0, 0);
    for word in text.split(|letter: char| !letter.is_alphanumeric()) {
        if marks == MOST_MARKS {
            break;
        }
        if word.is_empty() || !is_found(word) {
            continue;
        }
        let start = word.as_ptr() as usize - text.as_ptr() as usize;
        marked.push_str(&text[done..start]);
        marked.push(HIGHLIGHT_START);
        marked.push_str(word);
        marked.push(HIGHLIGHT_END);
        done = start + word.len();
        marks += 1;
    }
    marked.push_str(&text[done..]);
    marked
}

/// Sépare le contenu d'une fiche et la place des passages qui y sont marqués.
fn split_marks(text: &str) -> (Cow<'_, str>, Vec<Range<usize>>) {
    let mut found = Vec::new();
    if !text.contains(HIGHLIGHT_START) {
        return (Cow::Borrowed(text), found);
    }
    let mut body = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(HIGHLIGHT_START) {
        let (passage, after) = after.split_once(HIGHLIGHT_END).unwrap_or((after, ""));
        body.push_str(before);
        found.push(body.len()..body.len() + passage.len());
        body.push_str(passage);
        rest = after;
    }
    body.push_str(rest);
    (Cow::Owned(body), found)
}

/// Le texte lisible d'une fiche.
struct Reader<'a> {
    body: &'a str,
    /// Les passages trouvés dans `body`, dans l'ordre.
    found: &'a [Range<usize>],
    text: String,
    /// Le début de chaque ligne de la fiche dans `text`.
    lines: Vec<usize>,
    /// Les passages trouvés dans `text`, dans l'ordre.
    passages: Vec<Range<usize>>,
}

impl<'a> Reader<'a> {
    fn read(body: &'a str, found: &'a [Range<usize>]) -> Self {
        let mut reader = Reader {
            body,
            found,
            text: String::new(),
            lines: Vec::new(),
            passages: Vec::new(),
        };
        // Dans un bloc de code : les ``` qui l'ont ouvert.
        let mut code = None;
        for line in body.lines() {
            let mut text = line.trim();
            if let Some(fence) = code {
                if closes_code(text, fence) {
                    code = None;
                } else if !text.is_empty() {
                    reader.start_line();
                    reader.push(text);
                }
                continue;
            }
            while let Some(rest) = strip_mark(text) {
                text = rest.trim_start();
            }
            code = opens_code(text);
            if code.is_some() {
                continue;
            }
            // Décalé de quatre espaces, `# …` est le commentaire d'une commande.
            let is_indented = line.starts_with("    ") || line.starts_with('\t');
            if let Some(title) = title(text).filter(|_| !is_indented) {
                if !reader.is_found(title) {
                    continue;
                }
                text = title;
            }
            // Rien à lire dans un trait de séparation ou un élément de liste vide.
            if !text.contains(char::is_alphanumeric) {
                continue;
            }
            if text.starts_with('|') && text.ends_with('|') {
                // Une ligne de tableau. Dans une cellule, « | » s'écrit `\|`.
                for cell in text.split(" | ") {
                    reader.add_text(cell.trim_matches([' ', '|']));
                }
            } else {
                reader.add_text(text);
            }
        }
        reader
    }

    fn start_line(&mut self) {
        if !self.text.is_empty() {
            self.text.push_str(SEPARATOR);
        }
        self.lines.push(self.text.len());
    }

    /// Ajoute une ligne de texte, sans sa mise en forme.
    fn add_text(&mut self, line: &'a str) {
        let mut parts = plain_parts(line);
        parts.retain(|part| !part.is_empty());
        if parts.is_empty() {
            return;
        }
        self.start_line();
        for part in parts {
            self.push(part);
        }
    }

    /// Ajoute un morceau de `body` tel quel, avec les passages trouvés qu'il contient.
    fn push(&mut self, part: &'a str) {
        let at = self.text.len();
        self.text.push_str(part);
        let place = self.place(part);
        for passage in self.found_in(&place) {
            let start = at + passage.start.max(place.start) - place.start;
            let end = at + passage.end.min(place.end) - place.start;
            match self.passages.last_mut() {
                // Un passage dont une marque a été retirée reste d'un seul tenant.
                Some(last) if last.end == start => last.end = end,
                _ => self.passages.push(start..end),
            }
        }
    }

    /// La place dans `body` d'un de ses morceaux.
    fn place(&self, part: &str) -> Range<usize> {
        let start = part.as_ptr() as usize - self.body.as_ptr() as usize;
        start..start + part.len()
    }

    fn found_in(&self, place: &Range<usize>) -> &'a [Range<usize>] {
        let first = self.found.partition_point(|found| found.end <= place.start);
        let last = self.found.partition_point(|found| found.start < place.end);
        self.found.get(first..last).unwrap_or_default()
    }

    fn is_found(&self, part: &str) -> bool {
        !self.found_in(&self.place(part)).is_empty()
    }

    /// Où commence l'extrait : le plus tôt possible, tant que les passages à montrer restent
    /// visibles. Au début d'une ligne de la fiche si l'un d'eux convient, sinon d'un mot.
    fn start(&self, query: &str) -> usize {
        let Some(shown) = self.best_passages(query) else {
            return 0;
        };
        let earliest = shown.end.saturating_sub(VISIBLE);
        let is_close = |at: &usize| (earliest..=shown.start).contains(at);
        // Ni une accolade seule sur sa ligne, ni un « : » entre deux espaces.
        let is_readable = |at: &usize, end: &str| {
            let part = self.text[*at..].split(end).next();
            part.is_some_and(|part| part.contains(char::is_alphanumeric))
        };
        let mut lines = self.lines.iter().copied().filter(is_close);
        let words = self.text[..shown.start].rmatch_indices(' ');
        let words = words.map(|(at, _)| at + 1).take_while(is_close);
        lines
            .find(|at| is_readable(at, SEPARATOR))
            .or_else(|| words.filter(|at| is_readable(at, " ")).last())
            .unwrap_or(shown.start)
    }

    /// Le premier groupe de passages assez proches pour être vus ensemble, parmi ceux qui
    /// réunissent le plus de mots cherchés.
    fn best_passages(&self, query: &str) -> Option<Range<usize>> {
        let words: Vec<String> = query
            .split_whitespace()
            // `#docker` ne cherche que dans les tags.
            .filter(|word| !word.starts_with('#'))
            .filter_map(|word| {
                word.split(|c: char| !c.is_alphanumeric())
                    .find(|word| !word.is_empty())
            })
            .map(plain)
            .collect();
        let passages: Vec<String> = self
            .passages
            .iter()
            .map(|passage| plain(&self.text[passage.clone()]))
            .collect();
        let mut best = None;
        let mut most = 0;
        for (index, first) in self.passages.iter().enumerate() {
            let mut seen = vec![false; words.len()];
            let mut end = first.end;
            for (passage, letters) in self.passages.iter().zip(&passages).skip(index) {
                if passage.end > first.start + VISIBLE {
                    break;
                }
                for (word, seen) in words.iter().zip(&mut seen) {
                    if !*seen && starts_with(letters, word) {
                        *seen = true;
                        end = passage.end;
                    }
                }
            }
            let count = seen.iter().filter(|seen| **seen).count();
            if best.is_none() || count > most {
                best = Some(first.start..end);
                most = count;
            }
            if most == words.len() {
                break;
            }
        }
        best
    }

    /// L'extrait qui commence à `start`, avec des « … » là où il est coupé.
    fn cut(&self, start: usize) -> String {
        let end = self.text[start..]
            .char_indices()
            .nth(MAX_CHARS)
            .map_or(self.text.len(), |(length, _)| start + length);
        let mut excerpt = String::from(if start > 0 { "…" } else { "" });
        let mut at = start;
        for passage in &self.passages {
            let (from, to) = (passage.start.max(start), passage.end.min(end));
            if from < to {
                excerpt.push_str(&self.text[at..from]);
                excerpt.push(HIGHLIGHT_START);
                excerpt.push_str(&self.text[from..to]);
                excerpt.push(HIGHLIGHT_END);
                at = to;
            }
        }
        excerpt.push_str(&self.text[at..end]);
        if end < self.text.len() {
            excerpt.push('…');
        }
        excerpt
    }
}

/// Dit si un passage trouvé commence par `word`, tous deux passés par [`plain`]. FTS5 a déjà
/// vérifié les lettres sans tenir compte des accents : une lettre accentuée va donc avec n'importe
/// quelle autre.
fn starts_with(passage: &str, word: &str) -> bool {
    let mut letters = passage.chars();
    word.chars().all(|expected| {
        letters
            .next()
            .is_some_and(|letter| !letter.is_ascii() || !expected.is_ascii() || letter == expected)
    })
}

/// Retire la marque d'une citation, d'un élément de liste ou d'une case à cocher. L'espace après
/// la marque compte : `-v` est l'option d'une commande.
fn strip_mark(line: &str) -> Option<&str> {
    let marks = [">", "[ ] ", "[x] ", "[X] "];
    if let Some(text) = marks.iter().find_map(|mark| line.strip_prefix(mark)) {
        return Some(text);
    }
    let (mark, text) = line.split_once(char::is_whitespace)?;
    let is_mark = match mark {
        "-" | "+" => true,
        // `* * * * *` : l'horaire d'une ligne de crontab.
        "*" => !text.trim_start().starts_with("* "),
        _ => mark.strip_suffix(['.', ')']).is_some_and(|number| {
            !number.is_empty() && number.len() < 10 && number.bytes().all(|c| c.is_ascii_digit())
        }),
    };
    is_mark.then_some(text)
}

/// Le texte d'un titre : `## Cause`. `#!/bin/sh` et `#docker` n'en sont pas.
fn title(line: &str) -> Option<&str> {
    let text = line.trim_start_matches('#');
    let level = line.len() - text.len();
    let is_title = (1..=6).contains(&level) && text.starts_with(char::is_whitespace);
    is_title.then(|| text.trim_start())
}

/// Les ``` ou ~~~ qui ouvrent un bloc de code. Une commande écrite entre ``` sur une seule ligne
/// n'en ouvre pas.
fn opens_code(line: &str) -> Option<&str> {
    ['`', '~'].into_iter().find_map(|mark| {
        let language = line.trim_start_matches(mark);
        let fence = &line[..line.len() - language.len()];
        (fence.len() >= 3 && !language.contains('`')).then_some(fence)
    })
}

fn closes_code(line: &str, fence: &str) -> bool {
    // Un bloc de code dans une citation se ferme par `> ```.
    line.trim_start_matches(['>', ' '])
        .strip_prefix(fence)
        .is_some_and(|rest| rest.chars().all(|c| fence.starts_with(c)))
}

/// Ce qui reste d'une ligne de texte sans ses marques de mise en forme : `**gras**`, `*italique*`,
/// `~~barré~~`, `` `code` ``, `[lien](adresse)`.
fn plain_parts(line: &str) -> Vec<&str> {
    let mut marks: Vec<Range<usize>> = Vec::new();
    let mut brackets: Vec<Range<usize>> = Vec::new();
    // Les marques d'emphase qui attendent d'être fermées.
    let mut open: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    while let Some(next) = line[at..]
        .bytes()
        .position(|c| matches!(c, b'\\' | b'`' | b'*' | b'_' | b'~' | b'[' | b']'))
    {
        at += next;
        let mark = &line[at..=at];
        let after = line[at..].trim_start_matches(mark);
        let end = line.len() - after.len();
        match mark {
            "\\" => {
                let is_escape = line[at + 1..].starts_with(|c: char| c.is_ascii_punctuation());
                if is_escape {
                    marks.push(at..at + 1);
                }
                at += 1 + usize::from(is_escape);
            }
            "`" => {
                let ticks = at..end;
                at = end;
                if let Some(length) = after.find(&line[ticks.clone()]) {
                    at = end + length + ticks.len();
                    marks.push(end + length..at);
                    marks.push(ticks);
                }
            }
            "[" => {
                let is_image = line[..at].ends_with('!');
                brackets.push(at - usize::from(is_image)..at + 1);
                at += 1;
            }
            "]" => {
                let address = address_length(&line[at + 1..]);
                let link = at..at + 1 + address.unwrap_or_default();
                at = link.end;
                if let (Some(bracket), Some(_)) = (brackets.pop(), address) {
                    marks.extend([bracket, link]);
                }
            }
            _ => {
                let (opens, closes) = emphasis(&line[..at], &line[at..end], after);
                // `***gras** et italique*` : une marque peut en fermer plusieurs, et n'être
                // fermée qu'en partie. Au milieu d'un mot, où elle pourrait aussi en ouvrir une,
                // elle ne ferme que sa pareille : `*.log et dé**mar**rer`.
                while closes && at < end {
                    let Some(last) = open.iter().rposition(|open| {
                        line[open.start..].starts_with(mark) && (!opens || open.len() == end - at)
                    }) else {
                        break;
                    };
                    let opening = open.drain(last..).next().unwrap_or_default();
                    let length = opening.len().min(end - at);
                    marks.push(opening.end - length..opening.end);
                    marks.push(at..at + length);
                    at += length;
                    if length < opening.len() {
                        open.push(opening.start..opening.end - length);
                    }
                }
                if opens && at < end {
                    open.push(at..end);
                }
                at = end;
            }
        }
    }
    marks.sort_unstable_by_key(|mark| mark.start);
    let mut parts = Vec::with_capacity(marks.len() + 1);
    let mut from = 0;
    for mark in marks {
        parts.push(&line[from..mark.start]);
        from = mark.end;
    }
    parts.push(&line[from..]);
    parts
}

/// Dit si une marque d'emphase peut en ouvrir une, et si elle peut en fermer une : collée au début
/// ou à la fin d'un mot. `2 * 3`, `snake_case` et `HEAD~1` n'en ont pas.
fn emphasis(before: &str, mark: &str, after: &str) -> (bool, bool) {
    if mark.starts_with('~') && mark.len() != 2 {
        return (false, false);
    }
    let before = before.chars().next_back().unwrap_or(' ');
    let after = after.chars().next().unwrap_or(' ');
    let (word_before, word_after) = (before.is_alphanumeric(), after.is_alphanumeric());
    let opens = !after.is_whitespace() && (word_after || !word_before);
    let closes = !before.is_whitespace() && (word_before || !word_after);
    if mark.starts_with('_') {
        (opens && !word_before, closes && !word_after)
    } else {
        (opens, closes)
    }
}

/// La longueur de l'adresse d'un lien, entre parenthèses au début de `text`.
fn address_length(text: &str) -> Option<usize> {
    // Au-delà, ce n'est pas une adresse : inutile de lire jusqu'au bout une ligne interminable.
    const MAX_CHARS: usize = 2_000;
    let mut depth = 0;
    for (at, c) in text.char_indices().take(MAX_CHARS) {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth <= 0 {
            return (at > 0).then_some(at + 1);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le texte lisible d'une fiche, sans limite de longueur.
    fn read(body: &str) -> String {
        Reader::read(body, &[]).text
    }

    /// L'extrait d'une fiche quand on cherche `query`. FTS5 marque chaque mot qui commence par un
    /// mot cherché ; les passages trouvés sont écrits ici entre crochets.
    fn found(body: &str, query: &str) -> String {
        let starts_with_query = |word: &str| {
            let word = word.to_lowercase();
            query
                .split_whitespace()
                .any(|start| word.starts_with(start))
        };
        let marked: String = body
            .split_inclusive(|c: char| !c.is_alphanumeric())
            .map(|part| {
                let word = part.trim_end_matches(|c: char| !c.is_alphanumeric());
                let rest = &part[word.len()..];
                if starts_with_query(word) {
                    format!("{HIGHLIGHT_START}{word}{HIGHLIGHT_END}{rest}")
                } else {
                    part.to_string()
                }
            })
            .collect();
        excerpt(&marked, query)
            .replace(HIGHLIGHT_START, "[")
            .replace(HIGHLIGHT_END, "]")
    }

    #[test]
    fn section_titles_are_left_out() {
        let body = "## Problème\n\nLe port 80 est pris.\n\n## Solution\n\n```bash\n\
                    # Qui l'occupe ?\nsudo lsof -i :80\n```\n\n#urgent #nginx\n";
        assert_eq!(
            excerpt(body, ""),
            "Le port 80 est pris. · # Qui l'occupe ? · sudo lsof -i :80 · #urgent #nginx"
        );
        // Sauf celui où se trouve un mot cherché.
        assert_eq!(
            found(body, "solution"),
            "Le port 80 est pris. · [Solution] · # Qui l'occupe ? · sudo lsof -i :80 · \
             #urgent #nginx"
        );
        assert_eq!(excerpt("## Problème\n\n\n## Cause\n", ""), "");
    }

    #[test]
    fn code_stays_as_it_was_typed() {
        for code in [
            "#!/bin/sh",
            "# Un commentaire",
            "docker run -p 80:80 \\",
            "-p 80:80 \\",
            "- name: nginx",
            "* * * * * /bin/sante",
            "print(2 ** 8, __name__, `a`, [b](c))",
            "ls *.log *.txt | grep _a_",
            "| tee sortie.txt",
            "}",
        ] {
            for block in [
                format!("```\n{code}\n```"),
                format!("```bash\n  {code}\n```\n## Titre"),
                format!("- ```bash\n  {code}\n  ```\n## Titre"),
                format!("~~~\n{code}\n~~~\n## Titre"),
                format!("````md\n{code}\n````\n## Titre"),
            ] {
                assert_eq!(read(&block), code, "{block:?}");
            }
        }
        // Une commande écrite entre ``` sur une seule ligne, et un bloc jamais fermé.
        assert_eq!(read("```shutdown /r```\n## Titre"), "shutdown /r");
        assert_eq!(read("```bash\nls\n# fin"), "ls · # fin");
        assert_eq!(
            read("Avant :\n\n    # Un commentaire\n    ls"),
            "Avant : · # Un commentaire · ls"
        );
    }

    #[test]
    fn marks_at_the_start_of_a_line_are_removed() {
        for (line, text) in [
            ("- Couche 3", "Couche 3"),
            ("  * Couche 3", "Couche 3"),
            ("+ Couche 3", "Couche 3"),
            ("1. Installer", "Installer"),
            ("12) Installer", "Installer"),
            ("- [ ] À faire", "À faire"),
            ("- [x] Fait", "Fait"),
            ("> Citation", "Citation"),
            (">> - Citation", "Citation"),
            ("| Port | Service |", "Port · Service"),
            (r"| `ps \| grep ssh` | | **22** |", r"ps \| grep ssh · 22"),
            // Rien à lire.
            ("---", ""),
            ("* * *", ""),
            ("=====", ""),
            ("-", ""),
            ("##", ""),
            ("|---|:-:|", ""),
            ("![](https://exemple.fr/image.png)", ""),
            // Ces lignes n'ont pas de marque.
            ("-v affiche la version", "-v affiche la version"),
            ("80:80 est pris", "80:80 est pris"),
            ("3.5 Go libres", "3.5 Go libres"),
            ("* * * * * /bin/sante", "* * * * * /bin/sante"),
            ("a | b", "a | b"),
        ] {
            assert_eq!(read(line), text, "{line:?}");
        }
    }

    #[test]
    fn marks_inside_a_line_are_removed() {
        for (line, text) in [
            ("Il y a **7 couches** et `ls`", "Il y a 7 couches et ls"),
            (
                "*italique*, _italique_ et ~~barré~~",
                "italique, italique et barré",
            ),
            ("***gras** et italique*", "gras et italique"),
            ("**gras *et italique***", "gras et italique"),
            ("__gras__ (*italique*)", "gras (italique)"),
            ("**`ls`** et ``a ` b``", "ls et a ` b"),
            ("`**kwargs` et `[a](b)`", "**kwargs et [a](b)"),
            (
                "[Wikipédia](https://fr.wikipedia.org/wiki/OSI_(réseau)).",
                "Wikipédia.",
            ),
            ("[**a** `b`](c \"titre\") ![image](d)", "a b image"),
            ("[![badge](a)](b)", "badge"),
            (
                r"\*pas gras\* et C:\Users\_moi",
                "*pas gras* et C:\\Users_moi",
            ),
            // Ces lignes n'ont pas de marque.
            ("2 * 3 * 4 et 2 ** 8", "2 * 3 * 4 et 2 ** 8"),
            ("snake_case et _prive", "snake_case et _prive"),
            ("rm *.log *.txt", "rm *.log *.txt"),
            ("*.log et dé**mar**rer", "*.log et démarrer"),
            (
                "cp ~/a ~/b, HEAD~1 et HEAD~2",
                "cp ~/a ~/b, HEAD~1 et HEAD~2",
            ),
            ("[INFO] tab[0] (a) ](", "[INFO] tab[0] (a) ]("),
            ("un ` seul et **ouvert", "un ` seul et **ouvert"),
        ] {
            assert_eq!(read(line), text, "{line:?}");
        }
    }

    #[test]
    fn passages_stay_marked() {
        for (body, query, text) in [
            (
                "**Le certificat** : `ssl_certificate`",
                "cert",
                "Le [certificat] : ssl_[certificate]",
            ),
            (
                "[La doc](https://nginx.org) de nginx",
                "nginx",
                "La doc de [nginx]",
            ),
            ("```nginx\nlisten 80;\n```", "nginx", "listen 80;"),
            ("1. Installer", "1", "Installer"),
        ] {
            assert_eq!(found(body, query), text, "{body:?}");
        }
        // Des passages de plusieurs mots : autour d'une marque, puis d'une ligne à l'autre.
        for (marked, text) in [
            ("**[docker** ps] -a", "[docker ps] -a"),
            ("## [Fin\n\n```bash\nsudo] ls\n```", "[Fin] · [sudo] ls"),
        ] {
            let (start, end) = (HIGHLIGHT_START, HIGHLIGHT_END);
            let marked = marked
                .replace("[", &start.to_string())
                .replace("]", &end.to_string());
            let text = text
                .replace("[", &start.to_string())
                .replace("]", &end.to_string());
            assert_eq!(excerpt(&marked, "docker/ps fin/bash"), text);
        }
    }

    #[test]
    fn found_words_are_shown_first() {
        let body = "Le certificat se renouvelle tout seul, la nuit, grâce à une tâche planifiée.\n\
                    Pour le faire à la main :\n\n```bash\nsudo certbot renew\n```\n\n\
                    Ensuite, relancer nginx, puis vérifier la date du certificat dans le \
                    navigateur : elle doit être à trois mois, sinon c'est que nginx sert encore \
                    l'ancien certificat, gardé en mémoire depuis son démarrage.";
        for (query, text) in [
            // Visible dès le début de la fiche.
            (
                "renouvelle",
                "Le certificat se [renouvelle] tout seul, la nuit, grâce à une tâche planifiée. · \
                 Pour le faire à la main : · sudo certbot renew · Ensuite, relancer nginx, puis \
                 vé…",
            ),
            // Au début d'une ligne, avec celles d'avant si elles sont courtes.
            (
                "sudo",
                "…Pour le faire à la main : · [sudo] certbot renew · Ensuite, relancer nginx, \
                 puis vérifier la date du certificat dans le navigateur : elle doit être à trois \
                 mois, …",
            ),
            // Au milieu d'une longue ligne.
            (
                "ancien",
                "…à trois mois, sinon c'est que nginx sert encore l'[ancien] certificat, gardé en mémoire \
                 depuis son démarrage.",
            ),
            // Là où les deux mots se suivent, et non au premier trouvé.
            (
                "nginx sert",
                "…elle doit être à trois mois, sinon c'est que [nginx] [sert] encore l'ancien \
                 certificat, gardé en mémoire depuis son démarrage.",
            ),
            (
                "absent",
                "Le certificat se renouvelle tout seul, la nuit, grâce à une tâche planifiée. · \
                 Pour le faire à la main : · sudo certbot renew · Ensuite, relancer nginx, puis \
                 vé…",
            ),
        ] {
            assert_eq!(found(body, query), text, "« {query} »");
        }
    }

    /// N'importe quel texte donne un extrait bien formé.
    #[test]
    fn odd_texts_never_break_an_excerpt() {
        const PASSAGE: &str = "\u{2}mot** [`é\n> mot\u{3}";
        const PARTS: [&str; 26] = [
            "*",
            "**",
            "_",
            "__",
            "~~",
            "`",
            "```",
            "[",
            "](",
            "]",
            ")",
            "!",
            "\\",
            "#",
            "- ",
            "> ",
            "|",
            "1. ",
            " ",
            "\n",
            "\n\n",
            "é",
            "mot",
            "🔑",
            PASSAGE,
            "\u{2}é\u{3}",
        ];
        // Tirage pseudo-aléatoire reproductible.
        let mut seed = 42u64;
        let mut below = |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % n
        };
        for _ in 0..20_000 {
            let text: String = (0..below(40)).map(|_| PARTS[below(26)]).collect();
            let excerpt = excerpt(&text, "mot é");
            let mut open = false;
            for c in excerpt.chars() {
                if [HIGHLIGHT_START, HIGHLIGHT_END].contains(&c) {
                    assert_eq!(open, c == HIGHLIGHT_END, "{text:?} : {excerpt:?}");
                    open = !open;
                }
            }
            assert!(!open, "{text:?} : {excerpt:?}");
        }
    }

    /// Les fiches du mode démo, et celle de la démo du README.
    #[test]
    fn sample_notes_read_as_text() {
        let nginx = "## Problème\n\n`bind() to 0.0.0.0:80 failed (98: Address already in use)`\n\n\
                     ## Cause\n\nApache tournait encore sur le serveur.\n\n## Solution\n\n\
                     ```bash\nsudo lsof -i :80\nsudo systemctl disable --now apache2\n\
                     sudo systemctl restart nginx\n```\n";
        let docker = "```bash\ndocker ps -a --format 'table {{.Names}}\\t{{.Status}}'\n```\n\n\
                      ## À quoi ça sert\n\nVoir tous les conteneurs, même arrêtés, avec leur état.";
        let osi = "## Résumé\n\nLe modèle OSI découpe une communication réseau en \
                   **7 couches**.\n\n## Points clés\n\n- Couche 3, réseau : IP\n\
                   - Couche 4, transport : TCP et UDP\n- Couche 7, application : HTTP, DNS\n\n\
                   Plus d'infos sur \
                   [Wikipédia](https://fr.wikipedia.org/wiki/Mod%C3%A8le_OSI).";
        let certbot = "```bash\nsudo certbot renew\n```\n\n## À quoi ça sert\n\nRenouvelle les \
                       certificats qui expirent dans moins de 30 jours. Certbot recharge nginx \
                       tout seul s'il l'a configuré.\n\n## À savoir\n\n\
                       - `sudo certbot renew --dry-run` teste sans rien changer.\n";
        for (body, text) in [
            (
                nginx,
                "bind() to 0.0.0.0:80 failed (98: Address already in use) · Apache tournait \
                 encore sur le serveur. · sudo lsof -i :80 · sudo systemctl disable --now apache2 \
                 · sudo systemctl restart nginx",
            ),
            (
                docker,
                "docker ps -a --format 'table {{.Names}}\\t{{.Status}}' · Voir tous les \
                 conteneurs, même arrêtés, avec leur état.",
            ),
            (
                osi,
                "Le modèle OSI découpe une communication réseau en 7 couches. · Couche 3, réseau \
                 : IP · Couche 4, transport : TCP et UDP · Couche 7, application : HTTP, DNS · \
                 Plus d'infos sur Wikipédia.",
            ),
            (
                certbot,
                "sudo certbot renew · Renouvelle les certificats qui expirent dans moins de 30 \
                 jours. Certbot recharge nginx tout seul s'il l'a configuré. · sudo certbot renew \
                 --dry-run teste sans rien changer.",
            ),
        ] {
            assert_eq!(read(body), text);
        }
        let https =
            "```nginx\nserver {\n    listen 80;\n    return 301 https://$host$uri;\n}\n```\n\n\
                     ## À quoi ça sert\n\nEnvoie toutes les visites en HTTPS. Le certificat se \
                     déclare avec `ssl_certificate`.";
        assert_eq!(
            found(https, "cert"),
            "…Envoie toutes les visites en HTTPS. Le [certificat] se déclare avec \
             ssl_[certificate]."
        );
        assert_eq!(
            found(certbot, "cert"),
            "sudo [certbot] renew · Renouvelle les [certificats] qui expirent dans moins de 30 \
             jours. [Certbot] recharge nginx tout seul s'il l'a configuré. · sudo [certbot] renew \
             -…"
        );
    }

    #[test]
    fn words_are_marked_as_sqlite_does() {
        let marked = |text: &str, words: &[&str]| {
            mark_words(text, words)
                .replace(HIGHLIGHT_START, "[")
                .replace(HIGHLIGHT_END, "]")
        };
        assert_eq!(
            marked("Le réseau, RÉSEAUX.", &["resea"]),
            "Le [réseau], [RÉSEAUX]."
        );
        assert_eq!(
            marked("Straße cœur ещё Все", &["strasse", "coe", "ЕЩЕ"]),
            "[Straße] [cœur] [ещё] Все"
        );
        assert_eq!(marked("wi-fi nginx", &["fi", "gin"]), "wi-[fi] nginx");
        assert_eq!(marked("rien", &["", "x"]), "rien");
        // Les premiers suffisent, et rien n'est perdu.
        let long = "mot ".repeat(1_000);
        let many = mark_words(&long, &["mo"]);
        assert_eq!(many.matches(HIGHLIGHT_START).count(), MOST_MARKS);
        assert_eq!(many.replace([HIGHLIGHT_START, HIGHLIGHT_END], ""), long);
    }
}
