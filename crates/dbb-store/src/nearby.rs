//! Les fiches proches de ce qu'on cherche, quand presque aucune ne le contient exactement.
//!
//! Tout se passe dans la base de cet ordinateur : ni IA, ni réseau. On est plus souple que la
//! recherche exacte de trois façons :
//! - les mots qui ne disent rien (« comment », « le ») sont laissés de côté, et il suffit que la
//!   moitié des autres soit trouvée ;
//! - un mot compte aussi au milieu d'un autre (`sql` dans `postgresql`), sans sa terminaison
//!   (`réparer` et `réparation`), collé à son voisin ou séparé en deux (`wifi` et `wi-fi`) ;
//! - et avec une faute de frappe (`ngnix`, `kubctl`), devinée parmi les mots de tes fiches.

use std::collections::HashMap;

use dbb_types::{without_special_letters, SearchHit};
use rusqlite::{params, Connection, ToSql};

use crate::search::{hit_from_row, words_of, Scope, EMPTY_WORDS, FOUND_TEXT};
use crate::Result;

/// Au-delà, les mots d'un long texte collé n'aident plus à départager les fiches.
const MOST_WORDS: usize = 24;
/// Mots de la base retenus pour un mot tapé, par genre de ressemblance.
const MOST_MATCHES: usize = 24;
/// Un mot plus court au milieu d'un autre est un hasard.
const SHORTEST_INSIDE: usize = 3;
/// Un mot plus court n'a pas de terminaison à laisser de côté.
const SHORTEST_STEM: usize = 6;
/// Un mot plus long est un identifiant ou un texte collé : on n'y cherche pas de faute de frappe.
const LONGEST_TYPO: usize = 30;

/// Ce que vaut un mot trouvé autrement que tel qu'il est tapé.
const STEM: f64 = 0.8;
const GLUED: f64 = 0.8;
const INSIDE: f64 = 0.6;
const ONE_TYPO: f64 = 0.6;
const TWO_TYPOS: f64 = 0.4;

/// Prépare de quoi lire les mots de l'index, et couper ce qui est tapé comme lui. Ces tables
/// n'existent que le temps de la connexion.
pub(crate) fn prepare(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA temp_store = MEMORY;
         CREATE VIRTUAL TABLE temp.known_words USING fts5vocab('main', 'entries_fts', 'row');
         CREATE VIRTUAL TABLE temp.typed USING fts5(
             word, tokenize = 'unicode61 remove_diacritics 2'
         );
         CREATE VIRTUAL TABLE temp.typed_words USING fts5vocab('temp', 'typed', 'instance');",
    )
}

/// Un mot tapé.
struct Word {
    /// Tel que l'index l'écrit : en minuscules, sans accents.
    text: String,
    /// Précédé d'un `#` : il ne se cherche que dans les tags.
    in_tags: bool,
}

/// Un mot de la base.
struct Known {
    text: String,
    /// Sans les lettres qu'on tape souvent autrement (`ł`, `ё`…).
    plain: String,
    /// Les lettres qu'il a (voir [`letter_set`]).
    letters: u64,
}

/// Les lettres d'un mot, sans leur nombre ni leur ordre : de quoi écarter d'un coup d'œil presque
/// tous les mots trop différents.
fn letter_set(word: &str) -> u64 {
    word.chars()
        .fold(0, |set, letter| set | 1 << (letter as u32 % 64))
}

/// Les fiches les plus proches de `query`, la meilleure d'abord, sans celles de `found`.
pub(crate) fn search(
    conn: &Connection,
    query: &str,
    limit: usize,
    scope: Scope,
    found: &[SearchHit],
) -> Result<Vec<SearchHit>> {
    let words = typed_words(conn, query)?;
    if words.is_empty() || limit == 0 {
        return Ok(Vec::new());
    }
    let known = known_words(conn)?;
    let matches: Vec<Vec<(f64, String)>> = words
        .iter()
        .enumerate()
        .map(|(index, word)| matches_of(word, words.get(index + 1), &known))
        .collect();
    // Un mot absent de toutes les fiches ne peut en départager aucune.
    let useful = matches.iter().filter(|found| !found.is_empty()).count();

    // Par fiche : combien de mots tapés elle a, et ce qu'ils valent en tout.
    let mut scores: HashMap<i64, (usize, f64)> = HashMap::new();
    for groups in &matches {
        let mut best: HashMap<i64, f64> = HashMap::new();
        for (worth, terms) in groups {
            for (entry, rank) in ranks(conn, terms, scope)? {
                let value = worth * rank;
                let best = best.entry(entry).or_insert(value);
                *best = best.max(value);
            }
        }
        for (entry, value) in best {
            let score = scores.entry(entry).or_default();
            score.0 += 1;
            score.1 += value;
        }
    }
    let mut ranked: Vec<(i64, usize, f64)> = scores
        .into_iter()
        .filter(|(_, (count, _))| count * 2 >= useful)
        .map(|(entry, (count, value))| (entry, count, value))
        .collect();
    ranked.sort_by(|a, b| {
        let by_value = || b.2.total_cmp(&a.2).then(b.0.cmp(&a.0));
        b.1.cmp(&a.1).then_with(by_value)
    });
    ranked.truncate(limit + found.len());

    let all_terms: Vec<&str> = matches
        .iter()
        .flatten()
        .map(|(_, terms)| terms.as_str())
        .collect();
    // Les mots entre guillemets, sauf ceux qui ne se cherchent que dans les tags.
    let in_text = all_terms
        .iter()
        .filter(|terms| !terms.starts_with("tags : "));
    let words: Vec<&str> = in_text
        .flat_map(|terms| terms.split('"').skip(1).step_by(2))
        .flat_map(words_of)
        .collect();
    let mut hits = Vec::new();
    for (entry, ..) in ranked {
        let hit = read_hit(conn, entry, &all_terms.join(" OR "), &words)?;
        if found.iter().all(|exact| exact.id != hit.id) {
            hits.push(hit);
        }
    }
    hits.truncate(limit);
    Ok(hits)
}

/// Les mots utiles de ce qui est tapé, tels que l'index les écrit.
fn typed_words(conn: &Connection, query: &str) -> Result<Vec<Word>> {
    let mut words = Vec::new();
    for part in query.split_whitespace() {
        let in_tags = part.starts_with('#');
        for word in part.split(|c: char| !c.is_alphanumeric()) {
            if !word.is_empty() && !EMPTY_WORDS.contains(&word.to_lowercase().as_str()) {
                words.push((word, in_tags));
            }
        }
    }
    words.truncate(MOST_WORDS);
    conn.execute("DELETE FROM temp.typed", [])?;
    for (index, (word, _)) in words.iter().enumerate() {
        conn.prepare_cached("INSERT INTO temp.typed (rowid, word) VALUES (?1, ?2)")?
            .execute(params![index as i64, word])?;
    }
    let mut stmt =
        conn.prepare_cached("SELECT doc, term FROM temp.typed_words ORDER BY doc, offset")?;
    let written = stmt
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
    Ok(written
        .into_iter()
        .filter_map(|(index, text)| {
            let (_, in_tags) = words.get(index as usize)?;
            Some(Word {
                text,
                in_tags: *in_tags,
            })
        })
        .collect())
}

/// Tous les mots des fiches.
fn known_words(conn: &Connection) -> Result<Vec<Known>> {
    let mut stmt = conn.prepare_cached("SELECT term FROM temp.known_words")?;
    let words = stmt.query_map([], |row| {
        let text: String = row.get(0)?;
        let plain = if text.is_ascii() {
            text.clone()
        } else {
            without_special_letters(&text)
        };
        let letters = letter_set(&plain);
        Ok(Known {
            text,
            plain,
            letters,
        })
    })?;
    Ok(words.collect::<rusqlite::Result<_>>()?)
}

/// Les mots de la base qui ressemblent à un mot tapé, par genre de ressemblance : ce qu'elle vaut,
/// et de quoi les chercher. `next` est le mot tapé juste après.
fn matches_of(word: &Word, next: Option<&Word>, known: &[Known]) -> Vec<(f64, String)> {
    let typed = without_special_letters(&word.text);
    let letters: Vec<char> = typed.chars().collect();
    let has_digits = letters.iter().any(char::is_ascii_digit);
    let stem: String = letters[..letters.len().saturating_sub(2)].iter().collect();
    let glued = next.map(|next| typed.clone() + &without_special_letters(&next.text));

    let mut same = Vec::new();
    let mut groups = [
        (GLUED, Vec::new()),
        (STEM, Vec::new()),
        (INSIDE, Vec::new()),
    ];
    for known in known {
        let text = known.text.as_str();
        if known.plain.starts_with(&typed) {
            same.push(text);
        } else if glued
            .as_ref()
            .is_some_and(|glued| known.plain.starts_with(glued))
        {
            groups[0].1.push(text);
        } else if letters.len() >= SHORTEST_STEM && !has_digits && known.plain.starts_with(&stem) {
            groups[1].1.push(text);
        } else if letters.len() >= SHORTEST_INSIDE && known.plain.contains(&typed) {
            groups[2].1.push(text);
        }
    }

    let mut matches = Vec::new();
    let column = if word.in_tags { "tags : " } else { "" };
    let mut add = |worth: f64, terms: Vec<String>| {
        if !terms.is_empty() {
            matches.push((worth, format!("{column}({})", terms.join(" OR "))));
        }
    };
    let quoted = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
    if same.is_empty() {
        // Aucune fiche n'a ce mot tel quel : il a peut-être une faute, ou il en vaut deux.
        let mut typos = [Vec::new(), Vec::new()];
        let typed_letters = letter_set(&typed);
        // Un mot avec un chiffre est un port ou un code d'erreur : 502 n'est pas 503.
        for known in known.iter().filter(|_| !has_digits) {
            let missing = (typed_letters & !known.letters).count_ones() as usize;
            if missing > typos.len() {
                continue;
            }
            if let Some(count @ 1..) = typos_between(&letters, &known.plain) {
                typos[count - 1].push(quoted(&known.text));
            }
        }
        let [mut one, mut two] = typos;
        // Deux fautes ne servent que si une seule ne mène nulle part.
        if !one.is_empty() {
            two.clear();
        }
        one.truncate(MOST_MATCHES);
        two.truncate(MOST_MATCHES);
        add(ONE_TYPO, one);
        add(TWO_TYPOS, two);
        add(GLUED, in_two_words(&typed, known));
    } else {
        add(1.0, vec![format!("{}*", quoted(&word.text))]);
    }
    for (worth, mut terms) in groups {
        // Les plus courts ressemblent le plus à ce qui est tapé.
        terms.sort_by_key(|term| term.len());
        terms.truncate(MOST_MATCHES);
        add(worth, terms.into_iter().map(quoted).collect());
    }
    matches
}

/// `wifi` pour `wi-fi` : deux mots de la base, l'un derrière l'autre.
fn in_two_words(typed: &str, known: &[Known]) -> Vec<String> {
    let is_known = |part: &str| known.iter().any(|known| known.plain == part);
    typed
        .char_indices()
        .skip(1)
        .map(|(cut, _)| typed.split_at(cut))
        .filter(|(start, end)| is_known(start) && is_known(end))
        .map(|(start, end)| format!("\"{start} {end}\""))
        .collect()
}

/// Le nombre de fautes entre un mot tapé et un mot de la base, ou son début : une lettre en trop,
/// oubliée ou changée, ou deux lettres inversées. `None` si c'est trop pour un mot de cette
/// longueur.
fn typos_between(typed: &[char], known: &str) -> Option<usize> {
    let most = match typed.len() {
        0..=2 => return None,
        3..=7 => 1,
        8..=LONGEST_TYPO => 2,
        _ => return None,
    };
    // Au-delà, le début du mot est trop long pour se comparer.
    let mut start = ['\0'; LONGEST_TYPO + 2];
    let mut length = 0;
    for (place, letter) in start[..typed.len() + most].iter_mut().zip(known.chars()) {
        *place = letter;
        length += 1;
    }
    let known = &start[..length];
    if length + most < typed.len() {
        return None;
    }
    // Un mot court n'a presque rien d'autre que ses premières lettres.
    if typed.len() <= 5 {
        let swapped = length > 1 && typed[0] == known[1] && typed[1] == known[0];
        if typed[0] != known[0] && !swapped {
            return None;
        }
    }
    // Trois lettres : seulement dans le désordre (`dsn` pour `dns`).
    if let [a, b, c] = *typed {
        let swapped = known.starts_with(&[b, a, c]) || known.starts_with(&[a, c, b]);
        return swapped.then_some(1);
    }

    // Distance d'édition : `row[j]`, entre les lettres déjà lues et les `j` premières de `known`.
    type Row = [usize; LONGEST_TYPO + 3];
    let mut before: Row = [0; LONGEST_TYPO + 3];
    let mut row: Row = std::array::from_fn(|j| j);
    for (i, letter) in typed.iter().enumerate() {
        let mut next: Row = [0; LONGEST_TYPO + 3];
        next[0] = i + 1;
        let mut least = next[0];
        for (j, other) in known.iter().enumerate() {
            let change = row[j] + usize::from(letter != other);
            let mut best = change.min(row[j + 1] + 1).min(next[j] + 1);
            if i > 0 && j > 0 && *letter == known[j - 1] && typed[i - 1] == *other {
                best = best.min(before[j - 1] + 1);
            }
            next[j + 1] = best;
            least = least.min(best);
        }
        if least > most {
            return None;
        }
        (before, row) = (row, next);
    }
    row[..=length]
        .iter()
        .copied()
        .min()
        .filter(|count| *count <= most)
}

/// Les fiches qui ont l'un de ces mots, et ce qu'il y pèse : plus s'il est rare, et dans le titre.
fn ranks(conn: &Connection, terms: &str, scope: Scope) -> Result<Vec<(i64, f64)>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT e.pk, -bm25(entries_fts, 8.0, 1.0, 4.0)
         FROM entries_fts
         JOIN entries AS e ON e.pk = entries_fts.rowid
         WHERE entries_fts MATCH ?1 AND e.deleted_at IS NULL {}",
        scope.condition()
    ))?;
    let ranks = stmt.query_map([terms], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(ranks.collect::<rusqlite::Result<_>>()?)
}

/// Une fiche, avec son extrait là où ces mots sont.
fn read_hit(conn: &Connection, entry: i64, terms: &str, words: &[&str]) -> Result<SearchHit> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT e.id, e.kind, e.title, e.tags, e.updated_at,
                {FOUND_TEXT},
                EXISTS (SELECT 1 FROM favorites WHERE entry_id = e.id AND favorite = 1)
         FROM entries_fts
         JOIN entries AS e ON e.pk = entries_fts.rowid
         WHERE entries_fts MATCH ?1 AND entries_fts.rowid = ?2"
    ))?;
    let hit = stmt.query_row([&terms as &dyn ToSql, &entry], |row| {
        let hit = hit_from_row(row, "", words)?;
        Ok(SearchHit { close: true, ..hit })
    })?;
    Ok(hit)
}

#[cfg(test)]
mod tests {
    use dbb_types::{EntryInput, EntryKind, HIGHLIGHT_START};

    use super::*;
    use crate::Store;

    fn store() -> Store {
        let store = Store::open_in_memory().unwrap();
        for (title, body, tags) in [
            (
                "Nginx ne démarre pas : port 80 déjà utilisé",
                "`bind() to 0.0.0.0:80 failed`\n\n```bash\nsudo systemctl restart nginx\n```",
                "nginx linux",
            ),
            (
                "Voir les pods d'un cluster",
                "```bash\nkubectl get pods -A\n```",
                "kubernetes",
            ),
            (
                "Vider le cache DNS",
                "```\nipconfig /flushdns\n```",
                "réseau windows",
            ),
            (
                "Sauvegarder une base PostgreSQL",
                "```bash\npg_dump -Fc mabase > mabase.dump\n```",
                "postgres",
            ),
            (
                "Réparation des fichiers système",
                "```\nsfc /scannow\n```",
                "windows",
            ),
            (
                "Mot de passe du wi-fi",
                "```\nnetsh wlan show profile\n```",
                "réseau",
            ),
            (
                "Ouvrir PowerShell en administrateur",
                "Win + X, puis A",
                "windows",
            ),
            (
                "Renouveler un certificat Let's Encrypt",
                "```bash\nsudo certbot renew\n```",
                "https",
            ),
            (
                "Erreur 502 derrière un proxy",
                "Le service est arrêté.",
                "nginx",
            ),
            ("Wyłączyć usługę", "```\nsc stop spooler\n```", "windows"),
        ] {
            let input = EntryInput {
                id: None,
                kind: EntryKind::Snippet,
                title: title.into(),
                body: body.into(),
                tags: tags.split(' ').map(str::to_string).collect(),
            };
            store.save(input).unwrap();
        }
        store
    }

    /// Le premier résultat d'une recherche, et s'il est seulement proche.
    fn first(store: &Store, query: &str) -> Option<(String, bool)> {
        let hits = store.search(query, 10).unwrap();
        hits.into_iter().next().map(|hit| (hit.title, hit.close))
    }

    #[test]
    fn what_people_really_type_finds_the_entry() {
        let store = store();
        for (typed, expected) in [
            // Des fautes de frappe.
            ("ngnix", "Nginx ne démarre pas : port 80 déjà utilisé"),
            ("ngix", "Nginx ne démarre pas : port 80 déjà utilisé"),
            ("kubctl", "Voir les pods d'un cluster"),
            ("kubernets", "Voir les pods d'un cluster"),
            ("postgrse", "Sauvegarder une base PostgreSQL"),
            ("certifcat", "Renouveler un certificat Let's Encrypt"),
            ("certiffikat", "Renouveler un certificat Let's Encrypt"),
            ("dsn", "Vider le cache DNS"),
            ("vidre le cahce", "Vider le cache DNS"),
            ("rennouveler", "Renouveler un certificat Let's Encrypt"),
            // Une question, comme on la poserait.
            ("comment vider le dns", "Vider le cache DNS"),
            (
                "comment réparer mon système ?",
                "Réparation des fichiers système",
            ),
            (
                "sauvegarde base données postgres",
                "Sauvegarder une base PostgreSQL",
            ),
            (
                "nginx refuse de démarrer",
                "Nginx ne démarre pas : port 80 déjà utilisé",
            ),
            // Un morceau de mot, un mot collé ou coupé.
            ("sql", "Sauvegarder une base PostgreSQL"),
            ("wifi", "Mot de passe du wi-fi"),
            ("power shell", "Ouvrir PowerShell en administrateur"),
            ("lets encrypt", "Renouveler un certificat Let's Encrypt"),
            // Dans les tags, et avec les lettres d'une autre langue.
            ("#kubernets", "Voir les pods d'un cluster"),
            ("wylaczyc uslge", "Wyłączyć usługę"),
        ] {
            assert_eq!(
                first(&store, typed),
                Some((expected.into(), true)),
                "« {typed} »"
            );
        }
    }

    #[test]
    fn exact_results_stay_first() {
        let store = store();
        assert_eq!(
            first(&store, "nginx"),
            Some(("Nginx ne démarre pas : port 80 déjà utilisé".into(), false))
        );
        // « dns » est dans une seule fiche, et au milieu d'un mot de la même : une seule fois.
        let found = store.search("dns", 10).unwrap();
        assert_eq!(
            found.iter().filter(|hit| hit.title.contains("DNS")).count(),
            1
        );
        // Assez de résultats exacts : rien d'autre ne s'y ajoute.
        let exact = store.search("#windows", 10).unwrap();
        assert_eq!(exact.len(), 4);
        assert!(exact.iter().all(|hit| !hit.close));
    }

    #[test]
    fn unrelated_searches_still_find_nothing() {
        let store = store();
        for typed in [
            "recette de crêpes",
            "xyz",
            "503",
            "8080",
            "comment faire",
            "zz",
            "#nginx2",
        ] {
            assert_eq!(first(&store, typed), None, "« {typed} »");
        }
    }

    #[test]
    fn close_results_follow_the_favorites_and_the_trash() {
        let store = store();
        assert!(store.search_favorites("ngnix", 10).unwrap().is_empty());
        let nginx = store.search("ngnix", 10).unwrap().remove(0);
        store.set_favorite(&nginx.id, true).unwrap();
        let starred = store.search_favorites("ngnix", 10).unwrap();
        assert!(starred.len() == 1 && starred[0].favorite && starred[0].close);
        // L'extrait montre le mot trouvé, même s'il est écrit autrement.
        assert!(starred[0]
            .snippet
            .contains(&format!("{HIGHLIGHT_START}nginx")));
        store.delete(&nginx.id).unwrap();
        assert!(store
            .search("ngnix", 10)
            .unwrap()
            .iter()
            .all(|hit| hit.id != nginx.id));
    }

    #[test]
    fn typos_are_counted() {
        let count =
            |typed: &str, known: &str| typos_between(&typed.chars().collect::<Vec<_>>(), known);
        // Inversées, oubliée, en trop, changée.
        for typed in ["ngnix", "ngix", "nginxx", "nginy"] {
            assert_eq!(count(typed, "nginx"), Some(1), "{typed}");
        }
        // Le début d'un mot plus long.
        assert_eq!(count("postgrse", "postgresql"), Some(1));
        assert_eq!(count("dokcre", "docker"), None);
        assert_eq!(count("kuberntse", "kubernetes"), Some(2));
        // Trop courts pour se tromper : « ssh » n'est pas « ssl », « port » n'est pas « sort ».
        assert_eq!(count("ssh", "ssl"), None);
        assert_eq!(count("dsn", "dns"), Some(1));
        assert_eq!(count("port", "sort"), None);
        assert_eq!(count("op", "po"), None);
        assert_eq!(count("dns", ""), None);
        assert_eq!(count("nginx", "é"), None);
    }

    #[test]
    fn anything_can_be_typed() {
        let store = store();
        for typed in [
            "\"",
            "'",
            "* OR",
            "AND",
            "NEAR(",
            "#",
            "##",
            "a\"b c",
            "ngnix\" OR \"1",
            "-",
            "({[",
            "\u{0}",
            "é",
            "ł",
            "🙂 ngnix 🙂",
            "e\u{301}",
            "日本語 ngnix",
            &"mot ".repeat(400),
            &"x".repeat(5_000),
        ] {
            store.search(typed, 10).unwrap();
            store.search_favorites(typed, 10).unwrap();
        }
    }
}
