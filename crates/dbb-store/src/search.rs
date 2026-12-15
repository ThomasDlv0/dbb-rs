//! Recherche dans les fiches.

use dbb_types::{EntryKind, SearchHit};
use rusqlite::{params, Connection, Row};

use crate::{split_tags, Result};

/// Longueur maximale d'un extrait affiché sous un résultat.
const EXCERPT_CHARS: usize = 160;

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

/// Cherche les fiches correspondant à `query`. Sans mot utile, renvoie les plus récentes.
pub(crate) fn search(conn: &Connection, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
    let fts_query = build_fts_query(query);
    if fts_query.is_empty() {
        return recent(conn, limit);
    }
    // Classement : un mot trouvé dans le titre compte 8 fois plus que dans le contenu,
    // dans les tags 4 fois plus.
    let mut stmt = conn.prepare_cached(
        "SELECT e.id, e.kind, e.title, e.tags, e.updated_at,
                snippet(entries_fts, 1, char(2), char(3), '…', 14)
         FROM entries_fts
         JOIN entries AS e ON e.pk = entries_fts.rowid
         WHERE entries_fts MATCH ?1 AND e.deleted_at IS NULL
         ORDER BY bm25(entries_fts, 8.0, 1.0, 4.0), e.updated_at DESC
         LIMIT ?2",
    )?;
    let hits = stmt
        .query_map(params![fts_query, limit as i64], |row| {
            hit_from_row(row, clean_snippet)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(hits)
}

fn recent(conn: &Connection, limit: usize) -> Result<Vec<SearchHit>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, kind, title, tags, updated_at, substr(body, 1, 600)
         FROM entries
         WHERE deleted_at IS NULL
         ORDER BY updated_at DESC
         LIMIT ?1",
    )?;
    let hits = stmt
        .query_map(params![limit as i64], |row| hit_from_row(row, excerpt))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(hits)
}

fn hit_from_row(row: &Row<'_>, make_snippet: fn(&str) -> String) -> rusqlite::Result<SearchHit> {
    let kind: String = row.get(1)?;
    let tags: String = row.get(3)?;
    let text: String = row.get(5)?;
    Ok(SearchHit {
        id: row.get(0)?,
        kind: EntryKind::parse(&kind).unwrap_or_default(),
        title: row.get(2)?,
        tags: split_tags(&tags),
        snippet: make_snippet(&text),
        updated_at: row.get(4)?,
    })
}

/// Retire les marques de mise en forme Markdown (`**gras**`, `` `code` ``…) d'un extrait.
fn strip_inline_marks(text: &str) -> String {
    text.replace("```", " ")
        .replace("**", "")
        .replace("__", "")
        .replace('`', "")
}

/// Met l'extrait renvoyé par FTS5 sur une ligne, sans mise en forme Markdown.
fn clean_snippet(snippet: &str) -> String {
    strip_inline_marks(snippet)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Début lisible d'un contenu Markdown : une ligne, sans titres ni mise en forme.
fn excerpt(body: &str) -> String {
    let text = body
        .lines()
        .map(|line| {
            line.trim()
                .trim_start_matches('#')
                .trim_start_matches(['-', '*', '>'])
                .trim()
        })
        .filter(|line| !line.is_empty() && !line.starts_with("```"))
        .map(strip_inline_marks)
        .collect::<Vec<_>>()
        .join(" · ");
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
        // Le nom du langage d'un bloc de code reste : c'est un mot comme un autre.
        assert_eq!(
            clean_snippet("voir `docker ps`\n```bash"),
            "voir docker ps bash"
        );
    }
}
