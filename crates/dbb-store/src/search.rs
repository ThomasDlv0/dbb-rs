//! Recherche dans les fiches.

use dbb_types::{Entry, EntryKind, SearchHit, HIGHLIGHT_END, HIGHLIGHT_START};
use rusqlite::{params, Connection, Row};

use crate::{entry_from_row, split_tags, Result};

/// Les fiches où chercher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    All,
    Favorites,
}

/// Longueur maximale d'un extrait affiché sous un résultat.
const EXCERPT_CHARS: usize = 160;
/// Sans texte tapé, combien de fiches consultées passent devant les autres : assez pour s'y
/// retrouver, sans repousser trop loin celles qu'on vient d'écrire.
const CONSULTED_FIRST: usize = 20;
/// Au-delà, les mots d'une demande n'aident plus à trouver une fiche proche.
const SIMILAR_WORDS: usize = 40;
/// Mots d'une demande qui ne disent rien de son sujet, en français puis en anglais : quelle
/// que soit la langue de l'app, on écrit ses fiches dans l'une ou l'autre. `make`, `which` ou
/// `where` n'y sont pas : ce sont aussi des commandes.
#[rustfmt::skip]
const EMPTY_WORDS: &[&str] = &[
    "a", "à", "ai", "aimerais", "as", "au", "aux", "avec", "c", "ce", "ces", "cette", "comment",
    "commande", "cree", "crée", "creer", "créer", "d", "dans", "de", "des", "du", "ecris", "écris",
    "en", "est", "et", "faire", "fais", "fait", "faut", "fiche", "il", "j", "je", "l", "la", "le",
    "les", "m", "ma", "me", "mes", "moi", "mon", "n", "ne", "note", "on", "ou", "où", "par", "pas",
    "pour", "qu", "quand", "que", "qui", "quoi", "s", "sa", "se", "ses", "son", "sur", "t", "ta",
    "te", "tes", "ton", "tu", "un", "une", "veux", "voici", "voir", "voudrais", "y",
    //
    "about", "an", "and", "are", "at", "be", "by", "can", "command", "create", "do", "does", "for",
    "from", "give", "have", "how", "i", "in", "is", "it", "its", "like", "my", "need", "of", "or",
    "please", "that", "the", "this", "to", "want", "was", "we", "what", "when", "why", "with",
    "would", "write", "you", "your",
];

/// Transforme la saisie de l'utilisateur en requête FTS5 sûre.
///
/// - chaque mot est cherché comme un début de mot : `cert` trouve `certificat` ;
/// - tous les mots doivent être présents ;
/// - un mot qui commence par `#` ne cherche que dans les tags ;
/// - guillemets et opérateurs FTS5 (`AND`, `*`, `-`…) tapés par l'utilisateur sont
///   traités comme du texte, jamais comme de la syntaxe.
pub fn build_fts_query(input: &str) -> String {
    let mut terms = Vec::new();
    for word in input.split_whitespace() {
        let (tags_only, word) = match word.strip_prefix('#') {
            Some(tag) => (true, tag),
            None => (false, word),
        };
        if !word.chars().any(char::is_alphanumeric) {
            continue;
        }
        let phrase = format!("\"{}\"*", word.replace('"', "\"\""));
        terms.push(if tags_only {
            format!("tags : {phrase}")
        } else {
            phrase
        });
    }
    terms.join(" ")
}

/// Cherche les fiches correspondant à `query`. Sans mot utile, renvoie les dernières consultées
/// puis les dernières modifiées, ou les favoris en commençant par le dernier ajouté.
pub(crate) fn search(
    conn: &Connection,
    query: &str,
    limit: usize,
    scope: Scope,
) -> Result<Vec<SearchHit>> {
    let fts_query = build_fts_query(query);
    if fts_query.is_empty() {
        return match scope {
            Scope::All => recent(conn, limit),
            Scope::Favorites => favorites(conn, limit),
        };
    }
    let only = match scope {
        Scope::All => "",
        Scope::Favorites => "AND e.id IN (SELECT entry_id FROM favorites WHERE favorite = 1)",
    };
    // Classement : un mot trouvé dans le titre compte 8 fois plus que dans le contenu,
    // dans les tags 4 fois plus ; à égalité, la fiche modifiée le plus récemment d'abord.
    // L'extrait n'est calculé qu'ensuite, pour les fiches gardées : le calculer pour toutes
    // les fiches trouvées prenait l'essentiel du temps. Le « + » devant `rowid` évite de
    // relancer la recherche plein texte pour chacune d'elles. Le contenu de la fiche, que FTS5
    // vient de lire pour en tirer l'extrait, sert à rendre celui-ci lisible.
    let mut stmt = conn.prepare_cached(&format!(
        "WITH top AS MATERIALIZED (
             SELECT e.pk AS pk, e.id AS id, e.kind AS kind, e.title AS title, e.tags AS tags,
                    e.updated_at AS updated_at, bm25(entries_fts, 8.0, 1.0, 4.0) AS score
             FROM entries_fts
             JOIN entries AS e ON e.pk = entries_fts.rowid
             WHERE entries_fts MATCH ?1 AND e.deleted_at IS NULL {only}
             ORDER BY score, e.updated_at DESC
             LIMIT ?2
         )
         SELECT top.id, top.kind, top.title, top.tags, top.updated_at,
                snippet(entries_fts, 1, char(2), char(3), '…', 14),
                EXISTS (SELECT 1 FROM favorites WHERE entry_id = top.id AND favorite = 1),
                entries_fts.body
         FROM entries_fts
         JOIN top ON top.pk = +entries_fts.rowid
         WHERE entries_fts MATCH ?1
         ORDER BY top.score, top.updated_at DESC"
    ))?;
    let hits = stmt
        .query_map(params![fts_query, limit as i64], |row| {
            let snippet = clean_snippet(row.get_ref(5)?.as_str()?, row.get_ref(7)?.as_str()?);
            hit_from_row(row, snippet)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(hits)
}

/// Transforme un texte libre en requête FTS5 où chaque mot compte, sans être obligatoire. Les
/// mots longs sont cherchés sans leur fin : « réparer » trouve « réparation ».
fn build_similar_query(text: &str) -> String {
    let mut terms: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        if word.is_empty() || EMPTY_WORDS.contains(&word.as_str()) {
            continue;
        }
        let length = word.chars().count();
        let term = match length {
            // « R » de « Win + R », « 80 » : tels quels.
            1..=2 => format!("\"{word}\""),
            3..=5 => format!("\"{word}\"*"),
            _ => {
                let start: String = word.chars().take(length - 2).collect();
                format!("\"{start}\"*")
            }
        };
        if !terms.contains(&term) {
            terms.push(term);
        }
        if terms.len() == SIMILAR_WORDS {
            break;
        }
    }
    terms.join(" OR ")
}

pub(crate) fn similar(conn: &Connection, text: &str, limit: usize) -> Result<Vec<Entry>> {
    let query = build_similar_query(text);
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare_cached(
        "SELECT e.id, e.kind, e.title, e.body, e.tags, e.created_at, e.updated_at
         FROM entries_fts
         JOIN entries AS e ON e.pk = entries_fts.rowid
         WHERE entries_fts MATCH ?1 AND e.deleted_at IS NULL
         ORDER BY bm25(entries_fts, 8.0, 1.0, 4.0), e.updated_at DESC
         LIMIT ?2",
    )?;
    let entries = stmt
        .query_map(params![query, limit as i64], entry_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(entries)
}

/// Les dernières fiches consultées, puis les autres en commençant par la dernière modifiée.
fn recent(conn: &Connection, limit: usize) -> Result<Vec<SearchHit>> {
    let mut hits = list(
        conn,
        "SELECT e.id, e.kind, e.title, e.tags, e.updated_at, substr(e.body, 1, 600),
                EXISTS (SELECT 1 FROM favorites WHERE entry_id = e.id AND favorite = 1)
         FROM consulted AS c
         JOIN entries AS e ON e.id = c.entry_id
         WHERE e.deleted_at IS NULL
         ORDER BY c.consulted_at DESC
         LIMIT ?1",
        limit.min(CONSULTED_FIRST),
    )?;
    let mut others = list(
        conn,
        "SELECT id, kind, title, tags, updated_at, substr(body, 1, 600),
                EXISTS (SELECT 1 FROM favorites WHERE entry_id = entries.id AND favorite = 1)
         FROM entries
         WHERE deleted_at IS NULL
         ORDER BY updated_at DESC
         LIMIT ?1",
        limit,
    )?;
    others.retain(|other| hits.iter().all(|hit| hit.id != other.id));
    hits.append(&mut others);
    hits.truncate(limit);
    Ok(hits)
}

fn favorites(conn: &Connection, limit: usize) -> Result<Vec<SearchHit>> {
    list(
        conn,
        "SELECT e.id, e.kind, e.title, e.tags, e.updated_at, substr(e.body, 1, 600), 1
         FROM favorites AS f
         JOIN entries AS e ON e.id = f.entry_id
         WHERE f.favorite = 1 AND e.deleted_at IS NULL
         ORDER BY f.updated_at DESC, e.pk DESC
         LIMIT ?1",
        limit,
    )
}

fn list(conn: &Connection, sql: &str, limit: usize) -> Result<Vec<SearchHit>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let hits = stmt
        .query_map(params![limit as i64], |row| {
            hit_from_row(row, excerpt(row.get_ref(5)?.as_str()?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(hits)
}

fn hit_from_row(row: &Row<'_>, snippet: String) -> rusqlite::Result<SearchHit> {
    let kind: String = row.get(1)?;
    let tags: String = row.get(3)?;
    Ok(SearchHit {
        id: row.get(0)?,
        kind: EntryKind::parse(&kind).unwrap_or_default(),
        title: row.get(2)?,
        tags: split_tags(&tags),
        snippet,
        updated_at: row.get(4)?,
        favorite: row.get(6)?,
    })
}

/// Retire les marques de mise en forme Markdown (`**gras**`, `` `code` ``…) d'un extrait.
fn strip_inline_marks(text: &str) -> String {
    // Le plus souvent, il n'y en a pas : une copie au lieu de quatre.
    if !text.contains(['`', '*', '_']) {
        return text.to_string();
    }
    text.replace("```", " ")
        .replace("**", "")
        .replace("__", "")
        .replace('`', "")
}

/// Retire ce qui fait d'une ligne un titre, un élément de liste ou une citation. L'espace après
/// la marque compte : `-v` est l'option d'une commande, `#!/bin/sh` le début d'un script.
fn strip_line_marks(line: &str) -> &str {
    let mut line = line.trim();
    while let Some((mark, text)) = line.split_once(char::is_whitespace) {
        let is_mark = match mark {
            "-" | ">" => true,
            // `* * * * *` : l'horaire d'une ligne de crontab.
            "*" => text.split_whitespace().next() != Some("*"),
            _ => mark.chars().all(|c| c == '#'),
        };
        if !is_mark {
            break;
        }
        line = text.trim_start();
    }
    line
}

/// Le début ou la fin d'un bloc de code, avec son langage. Une commande écrite entre ``` sur une
/// seule ligne n'en est pas.
fn is_fence(line: &str) -> bool {
    strip_line_marks(line)
        .strip_prefix("```")
        .is_some_and(|language| !language.trim_start_matches('`').contains('`'))
}

/// Le texte d'une ligne, sans mise en forme Markdown. Vide pour un trait de séparation, un titre
/// ou un élément de liste sans texte.
fn line_text(line: &str) -> String {
    let text = strip_line_marks(line);
    if text.chars().all(|c| "#-*_> ".contains(c)) {
        return String::new();
    }
    strip_inline_marks(text).trim().to_string()
}

/// Met un morceau de fiche sur une ligne, sans mise en forme Markdown. `whole` contient les mêmes
/// lignes entières : dans un extrait coupé juste après les ``` d'un bloc de code, rien d'autre ne
/// dit que le premier mot est un langage.
fn one_line(part: &str, whole: &str) -> String {
    let mut text = String::new();
    let mut open = false;
    for (line, whole_line) in part.lines().zip(whole.lines()) {
        // Un passage trouvé peut s'étendre sur plusieurs lignes : chacune reçoit ses deux marques,
        // pour qu'une ligne retirée n'en emporte pas une. La dernière marque d'une ligne dit si
        // un passage y reste ouvert.
        let was_open = open;
        let (start, end) = (line.rfind(HIGHLIGHT_START), line.rfind(HIGHLIGHT_END));
        if start != end {
            open = start > end;
        }
        let line = line_text(line);
        if line.is_empty() || is_fence(whole_line) {
            continue;
        }
        if !text.is_empty() {
            text.push_str(" · ");
        }
        if was_open {
            text.push(HIGHLIGHT_START);
        }
        text.push_str(&line);
        if open {
            text.push(HIGHLIGHT_END);
        }
    }
    text
}

/// Rend lisible l'extrait de `body` choisi par FTS5 : il se lit comme [`excerpt`], avec les
/// passages trouvés et les « … » des endroits où il est coupé.
fn clean_snippet(snippet: &str, body: &str) -> String {
    let (start, part) = match snippet.strip_prefix('…') {
        Some(part) => ("…", part),
        None => ("", snippet),
    };
    let (part, end) = match part.strip_suffix('…') {
        Some(part) => (part, "…"),
        None => (part, ""),
    };
    let plain = part.replace([HIGHLIGHT_START, HIGHLIGHT_END], "");
    let whole = match body.find(&plain) {
        Some(at) => &body[body[..at].rfind('\n').map_or(0, |newline| newline + 1)..],
        None => &plain,
    };
    format!("{start}{}{end}", one_line(part, whole))
}

/// Début lisible d'un contenu Markdown : une ligne, sans titres ni mise en forme.
fn excerpt(body: &str) -> String {
    let text = one_line(body, body);
    let mut excerpt: String = text.chars().take(EXCERPT_CHARS).collect();
    if text.chars().count() > EXCERPT_CHARS {
        excerpt.push('…');
    }
    excerpt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_uses_prefixes_and_tags() {
        assert_eq!(build_fts_query("nginx  502"), r#""nginx"* "502"*"#);
        assert_eq!(
            build_fts_query("#docker port"),
            r#"tags : "docker"* "port"*"#
        );
    }

    #[test]
    fn query_neutralizes_syntax() {
        assert_eq!(build_fts_query(r#"a"b"#), r#""a""b"*"#);
        assert_eq!(build_fts_query("- * ( # \""), "");
        assert_eq!(build_fts_query("NOT"), r#""NOT"*"#);
    }

    #[test]
    fn a_free_text_keeps_the_words_of_its_subject() {
        assert_eq!(
            build_similar_query("Fais-moi une fiche pour réparer l'image avec Win + R, port 80"),
            r#""répar"* OR "image"* OR "win"* OR "r" OR "port"* OR "80""#
        );
        assert_eq!(build_similar_query("crée une note pour moi"), "");
        assert_eq!(
            build_similar_query("Write me a note about how to use make on port 80"),
            r#""use"* OR "make"* OR "port"* OR "80""#
        );
        assert_eq!(build_similar_query("I'd like to create a command"), "");
        // Syntaxe FTS5 et répétitions : sans effet.
        assert_eq!(build_similar_query("\"* NEAR( near"), r#""near"*"#);
        let long = (0..500).map(|n| format!("mot{n} ")).collect::<String>();
        assert_eq!(
            build_similar_query(&long).matches(" OR ").count(),
            SIMILAR_WORDS - 1
        );
    }

    #[test]
    fn excerpt_is_one_clean_line() {
        let body = "## Problème\n\nLe port 80 est pris.\n\n```bash\nsudo lsof -i :80\n```";
        assert_eq!(
            excerpt(body),
            "Problème · Le port 80 est pris. · sudo lsof -i :80"
        );
    }

    #[test]
    fn snippets_drop_markdown_marks() {
        assert_eq!(
            excerpt("Il y a **7 couches** et `ls`"),
            "Il y a 7 couches et ls"
        );
        let body = "## Voir\n\n- `docker ps`\n\n```bash\nls\n```\n---\n> fin";
        assert_eq!(clean_snippet(body, body), "Voir · docker ps · ls · fin");
        assert_eq!(excerpt(body), "Voir · docker ps · ls · fin");
    }

    /// Une option, un script ou une ligne de crontab commencent comme une liste ou un titre.
    #[test]
    fn commands_are_shown_as_they_are_typed() {
        let body = "```bash\n#!/bin/sh\ndocker run \\\n  -p 80:80 \\\n  --rm nginx\n```\n\n\
                    ```\n* * * * * /bin/sante\n```\n\n```shutdown /r```\n";
        let text = "#!/bin/sh · docker run \\ · -p 80:80 \\ · --rm nginx · \
                    * * * * * /bin/sante · shutdown /r";
        assert_eq!(excerpt(body), text);
        assert_eq!(clean_snippet(body, body), text);
    }

    /// Chaque mot d'une fiche est cherché à son tour : l'extrait est coupé partout, y compris
    /// entre les ``` et le langage d'un bloc de code. C'est toujours un morceau du texte que
    /// montre la liste sans recherche, où seul le mot cherché est surligné.
    #[test]
    fn every_snippet_is_a_piece_of_the_clean_text() {
        let body = "## Problème\n\nLe port **80** est déjà pris au démarrage.\n\n\
                    ## Solution\n\nVoir ce qui l'occupe, puis l'arrêter :\n\n\
                    ```bash\nsudo lsof -i :80\nsudo systemctl disable --now apache2\n```\n\n\
                    - `ss -ltnp` montre aussi les ports ouverts\n\
                    - sous Windows, la commande change :\n\n\
                    ```powershell\nGet-NetTCPConnection -LocalPort 80\n```\n\n\
                    ## Cause\n\nApache tournait encore.\n";
        let text = "Problème · Le port 80 est déjà pris au démarrage. · \
                    Solution · Voir ce qui l'occupe, puis l'arrêter : · \
                    sudo lsof -i :80 · sudo systemctl disable --now apache2 · \
                    ss -ltnp montre aussi les ports ouverts · \
                    sous Windows, la commande change : · \
                    Get-NetTCPConnection -LocalPort 80 · \
                    Cause · Apache tournait encore.";
        assert_eq!(one_line(body, body), text);

        let store = crate::Store::open_in_memory().unwrap();
        store
            .save(dbb_types::EntryInput {
                title: "Titre".into(),
                body: body.into(),
                ..Default::default()
            })
            .unwrap();
        for word in body.split(|c: char| !c.is_alphanumeric()) {
            if word.is_empty() {
                continue;
            }
            let snippet = search(&store.conn, word, 1, Scope::All).unwrap()[0]
                .snippet
                .clone();
            let plain = snippet.replace([HIGHLIGHT_START, HIGHLIGHT_END], "");
            assert!(
                text.contains(plain.trim_matches('…')),
                "« {word} » : {snippet:?}"
            );
            let found: Vec<&str> = snippet
                .split(HIGHLIGHT_START)
                .skip(1)
                .map(|passage| passage.split_once(HIGHLIGHT_END).unwrap().0)
                .collect();
            let word = word.to_lowercase();
            assert!(
                found
                    .iter()
                    .all(|found| found.to_lowercase().starts_with(&word)),
                "« {word} » : {snippet:?}"
            );
            // Un langage n'est plus dans l'extrait, même quand c'est lui qui a été trouvé.
            let language = ["bash", "powershell"].contains(&word.as_str());
            assert_eq!(found.is_empty(), language, "« {word} » : {snippet:?}");
        }
    }

    /// La recherche en deux temps donne exactement les résultats de la requête directe, qui
    /// calculait l'extrait de toutes les fiches trouvées : même ordre (ex aequo compris),
    /// mêmes extraits, fiches supprimées écartées.
    #[test]
    fn two_step_search_matches_the_direct_query() {
        const DIRECT: &str =
            "SELECT e.id, snippet(entries_fts, 1, char(2), char(3), '…', 14), e.body
             FROM entries_fts
             JOIN entries AS e ON e.pk = entries_fts.rowid
             WHERE entries_fts MATCH ?1 AND e.deleted_at IS NULL
             ORDER BY bm25(entries_fts, 8.0, 1.0, 4.0), e.updated_at DESC
             LIMIT ?2";
        let store = crate::Store::open_in_memory().unwrap();
        let words = [
            "docker", "nginx", "dns", "disque", "cache", "port", "réseau", "erreur",
        ];
        // 24 fiches différentes, chacune en 5 exemplaires modifiés à des moments différents :
        // des ex aequo à départager, de part et d'autre de la 50e place.
        for i in 0..120usize {
            let entry = store
                .save(dbb_types::EntryInput {
                    id: None,
                    kind: EntryKind::Fix,
                    title: format!("{} {}", words[i % 8], words[(i * 3 + 1) % 8]),
                    body: format!(
                        "## Problème\n\nIl y a de la {} et du {}.",
                        words[i * 5 % 8],
                        words[(i * 7 + 2) % 8]
                    ),
                    tags: vec![words[i % 3].to_string()],
                })
                .unwrap();
            store
                .conn
                .execute(
                    "UPDATE entries SET updated_at = ?2 WHERE id = ?1",
                    params![entry.id, i as i64],
                )
                .unwrap();
            if i % 17 == 0 {
                store.delete(&entry.id).unwrap();
            }
        }
        for query in ["d", "do", "dns", "erreur nginx", "#doc", "r", "probleme"] {
            let fts = build_fts_query(query);
            let expected: Vec<(String, String)> = store
                .conn
                .prepare(DIRECT)
                .unwrap()
                .query_map(params![fts, 50i64], |row| {
                    let (snippet, body): (String, String) = (row.get(1)?, row.get(2)?);
                    Ok((row.get(0)?, clean_snippet(&snippet, &body)))
                })
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            let found: Vec<(String, String)> = search(&store.conn, query, 50, Scope::All)
                .unwrap()
                .into_iter()
                .map(|hit| (hit.id, hit.snippet))
                .collect();
            assert!(!expected.is_empty(), "« {query} » ne trouve rien");
            assert_eq!(found, expected, "« {query} »");
        }
    }
}
