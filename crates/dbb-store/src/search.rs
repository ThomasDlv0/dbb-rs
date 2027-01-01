//! Recherche dans les fiches.

use dbb_types::{excerpt, mark_words, spellings, Entry, EntryKind, SearchHit, HIGHLIGHT_START};
use rusqlite::{params, Connection, Row};

use crate::{entry_from_row, nearby, split_tags, Result};

/// Les fiches où chercher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    All,
    Favorites,
}

impl Scope {
    /// Ce qu'une requête sur `entries AS e` doit ajouter pour s'y tenir.
    pub(crate) fn condition(self) -> &'static str {
        match self {
            Scope::All => "",
            Scope::Favorites => "AND e.id IN (SELECT entry_id FROM favorites WHERE favorite = 1)",
        }
    }
}

/// Le texte d'une fiche trouvée, avec les mots cherchés marqués. Pas dans une longue fiche : SQLite y
/// mettrait une seconde, et [`hit_from_row`] s'en charge.
pub(crate) const FOUND_TEXT: &str = "CASE WHEN length(entries_fts.body) > 50000
          THEN entries_fts.body
          ELSE highlight(entries_fts, 1, char(2), char(3)) END";
/// Aucune longue fiche ne tient en moins d'octets.
const LONG: usize = 50_000;

/// Avec moins de résultats exacts, on propose aussi les fiches proches.
const ENOUGH: usize = 3;
/// Fiches proches proposées, au plus.
const MOST_CLOSE: usize = 10;

/// Sans texte tapé, combien de fiches consultées passent devant les autres : assez pour s'y
/// retrouver, sans repousser trop loin celles qu'on vient d'écrire.
const CONSULTED_FIRST: usize = 20;
/// Au-delà, les mots d'une demande n'aident plus à trouver une fiche proche.
const SIMILAR_WORDS: usize = 40;
/// Mots d'une demande qui ne disent rien de son sujet, dans toutes les langues de l'app : on
/// n'écrit pas toujours dans celle des menus. `make`, `which` ou `where` n'y sont pas, ni `su`,
/// `man`, `del`, `net` ou `lo` : ce sont aussi des commandes ou des noms d'informatique.
#[rustfmt::skip]
pub(crate) const EMPTY_WORDS: &[&str] = &[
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
    // Allemand
    "als", "am", "auf", "aus", "befehl", "bei", "bitte", "das", "dem", "den", "der", "die", "ein",
    "eine", "einem", "einen", "einer", "erkläre", "erstelle", "es", "für", "ich", "im", "ist",
    "kann", "mach", "mache", "mein", "meine", "mich", "mir", "mit", "nach", "nicht", "notiz",
    "oder", "schreib", "schreibe", "sich", "sie", "um", "und", "vom", "von", "was", "wenn", "wie",
    "will", "wird", "zu", "zum", "zur", "über",
    // Espagnol
    "al", "comando", "como", "con", "crea", "crear", "cuando", "cómo", "el", "escribe", "esta",
    "este", "esto", "explica", "hacer", "hay", "haz", "las", "los", "mi", "mis", "nota", "o",
    "para", "pero", "por", "porque", "quiero", "qué", "sin", "sus", "una", "yo",
    // Italien
    "alla", "che", "come", "cosa", "creare", "da", "dal", "dalla", "dei", "della", "delle", "di",
    "e", "fammi", "fare", "gli", "ho", "mia", "mio", "nel", "nella", "non", "per", "perché",
    "più", "questa", "questo", "scrivi", "sono", "spiega", "uno", "vorrei",
    // Néerlandais
    "aan", "bij", "commando", "dat", "deze", "dit", "een", "er", "het", "hoe", "ik", "kan", "leg",
    "maak", "maken", "met", "mij", "mijn", "naar", "niet", "notitie", "om", "ook", "over",
    "schrijf", "uit", "van", "voor", "waarom", "wat", "wil", "ze", "zijn",
    // Polonais
    "aby", "albo", "ale", "chcę", "co", "czy", "dla", "dlaczego", "gdy", "jak", "jest", "lub",
    "mnie", "moja", "mój", "na", "napisz", "nie", "notatka", "notatki", "notatkę", "od", "po",
    "polecenie", "przez", "się", "stwórz", "utwórz", "w", "z", "za", "zrób", "że",
    // Portugais
    "ao", "com", "crie", "criar", "ela", "ele", "em", "escreva", "eu", "explique", "fazer", "faça",
    "isso", "mais", "meu", "minha", "não", "os", "pela", "pelo", "quando", "quero", "sem", "seu",
    "sua", "uma", "você",
    // Russe
    "без", "бы", "в", "во", "для", "до", "если", "заметка", "заметки", "заметку", "и", "из", "или",
    "к", "как", "когда", "команда", "команду", "команды", "мне", "мой", "моя", "на", "напиши",
    "не", "о", "об", "объясни", "от", "по", "под", "почему", "при", "про", "с", "сделай", "со",
    "создай", "так", "то", "у", "хочу", "что", "чтобы", "это", "этот", "я",
    // Ukrainien
    "або", "але", "від", "з", "за", "зроби", "зі", "й", "команди", "коли", "мені", "мій",
    "нотатка", "нотатки", "нотатку", "поясни", "створи", "та", "це", "цей", "чому", "що", "щоб",
    "як", "якщо", "і", "із",
];

/// Transforme la saisie de l'utilisateur en requête FTS5 sûre.
///
/// - chaque mot est cherché comme un début de mot : `cert` trouve `certificat` ;
/// - et sous toutes ses écritures : `usluga` trouve `usługa` ;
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
        let phrase = any_spelling(word, "*");
        terms.push(if tags_only {
            format!("tags : {phrase}")
        } else {
            phrase
        });
    }
    terms.join(" AND ")
}

/// Un mot sous l'une de ses écritures. `end` : `*` pour chercher un début de mot, sinon rien.
fn any_spelling(word: &str, end: &str) -> String {
    let phrases: Vec<String> = spellings(word)
        .iter()
        .map(|word| format!("\"{}\"{end}", word.replace('"', "\"\"")))
        .collect();
    match phrases.as_slice() {
        [phrase] => phrase.clone(),
        phrases => format!("({})", phrases.join(" OR ")),
    }
}

/// Cherche les fiches correspondant à `query`, puis, s'il y en a peu, celles qui s'en approchent.
/// Sans mot utile, renvoie les dernières consultées puis les dernières modifiées, ou les favoris en
/// commençant par le dernier ajouté.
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
    let only = scope.condition();
    // Classement : un mot trouvé dans le titre compte 8 fois plus que dans le contenu,
    // dans les tags 4 fois plus ; à égalité, la fiche modifiée le plus récemment d'abord.
    // L'extrait n'est calculé qu'ensuite, pour les fiches gardées : le calculer pour toutes
    // les fiches trouvées prenait l'essentiel du temps. Le « + » devant `rowid` évite de
    // relancer la recherche plein texte pour chacune d'elles.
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
                {FOUND_TEXT},
                EXISTS (SELECT 1 FROM favorites WHERE entry_id = top.id AND favorite = 1)
         FROM entries_fts
         JOIN top ON top.pk = +entries_fts.rowid
         WHERE entries_fts MATCH ?1
         ORDER BY top.score, top.updated_at DESC"
    ))?;
    // Un mot précédé d'un `#` ne se cherche que dans les tags.
    let in_text = query
        .split_whitespace()
        .filter(|word| !word.starts_with('#'));
    let words: Vec<&str> = in_text.flat_map(words_of).collect();
    let mut hits = stmt
        .query_map(params![fts_query, limit as i64], |row| {
            hit_from_row(row, query, &words)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if hits.len() < ENOUGH {
        let room = (limit - hits.len()).min(MOST_CLOSE);
        hits.extend(nearby::search(conn, query, room, scope, &hits)?);
    }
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
            1..=2 => any_spelling(&word, ""),
            3..=5 => any_spelling(&word, "*"),
            _ => {
                let start: String = word.chars().take(length - 2).collect();
                any_spelling(&start, "*")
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
        .query_map(params![limit as i64], |row| hit_from_row(row, "", &[]))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(hits)
}

/// Les mots d'un texte, comme SQLite les découpe.
pub(crate) fn words_of(text: &str) -> impl Iterator<Item = &str> {
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    words.filter(|word| !word.is_empty())
}

/// `query` est la recherche qui a trouvé la fiche, dont les passages trouvés sont marqués ; `words`,
/// les mots à marquer soi-même dans une longue fiche.
pub(crate) fn hit_from_row(
    row: &Row<'_>,
    query: &str,
    words: &[&str],
) -> rusqlite::Result<SearchHit> {
    let kind: String = row.get(1)?;
    let tags: String = row.get(3)?;
    let text = row.get_ref(5)?.as_str()?;
    let snippet = if text.len() > LONG && !text.contains(HIGHLIGHT_START) {
        excerpt(&mark_words(text, words), query)
    } else {
        excerpt(text, query)
    };
    Ok(SearchHit {
        id: row.get(0)?,
        kind: EntryKind::parse(&kind).unwrap_or_default(),
        title: row.get(2)?,
        tags: split_tags(&tags),
        snippet,
        updated_at: row.get(4)?,
        favorite: row.get(6)?,
        close: false,
    })
}

#[cfg(test)]
mod tests {
    use dbb_types::{HIGHLIGHT_END, HIGHLIGHT_START};

    use super::*;

    #[test]
    fn query_uses_prefixes_and_tags() {
        assert_eq!(build_fts_query("nginx  502"), r#""nginx"* AND "502"*"#);
        assert_eq!(
            build_fts_query("#docker port"),
            r#"tags : "docker"* AND "port"*"#
        );
        assert_eq!(
            build_fts_query("#usluga port"),
            r#"tags : ("usluga"* OR "usługa"*) AND "port"*"#
        );
    }

    /// Ce qu'on tape d'habitude, avec ou sans les lettres de sa langue, trouve la fiche. Le mot
    /// surligné reste celui de la fiche.
    #[test]
    fn every_language_is_found_as_people_type_it() {
        let store = crate::Store::open_in_memory().unwrap();
        for (text, typed) in [
            ("Vider le cache du cœur", &["coeur", "cœur", "CŒUR"][..]),
            (
                "Dienst schließen",
                &["schliessen", "schließen", "SCHLIESSEN"],
            ),
            ("Größe der Straße", &["grosse", "größe", "strasse"]),
            (
                "Configuración de la conexión",
                &["configuracion", "conexión"],
            ),
            ("Perché è già attivo", &["perche", "gia"]),
            ("Één geïnstalleerd pakket", &["een", "geinstalleerd"]),
            (
                "Wyłączyć usługę",
                &["wylacz", "wyłączyć", "WYLACZYC", "usluge"],
            ),
            ("Załadował półkę", &["zaladowal", "polke"]),
            ("Não há conexão", &["nao", "conexao"]),
            (
                "Ещё одна учётная запись",
                &["еще", "ещё", "учетная", "УЧЁТНАЯ"],
            ),
            ("Все настройки приема", &["приёма", "приема"]),
            (
                "Увімкнути комп’ютер на ґанку",
                &["комп'ютер", "ганку", "ґанку"],
            ),
        ] {
            let saved = store
                .save(dbb_types::EntryInput {
                    title: "Essai".into(),
                    body: format!("Avant. {text}, après."),
                    ..Default::default()
                })
                .unwrap();
            for word in typed {
                let hits = search(&store.conn, word, 50, Scope::All).unwrap();
                let hit = hits.iter().find(|hit| hit.id == saved.id);
                let snippet = &hit
                    .unwrap_or_else(|| panic!("« {word} » ne trouve rien"))
                    .snippet;
                let (_, rest) = snippet.split_once(HIGHLIGHT_START).unwrap();
                let (found, _) = rest.split_once(HIGHLIGHT_END).unwrap();
                assert!(text.contains(found), "« {word} » : {snippet:?}");
            }
            store.delete(&saved.id).unwrap();
        }
    }

    /// Le texte d'une longue fiche n'est pas marqué par SQLite : l'extrait doit être le même.
    #[test]
    fn a_long_entry_is_shown_where_its_words_are() {
        let store = crate::Store::open_in_memory().unwrap();
        let filling = "Une ligne de journal sans rien d'utile.\n".repeat(2_000);
        store
            .save(dbb_types::EntryInput {
                title: "Journal".into(),
                body: format!("{filling}Le Café déborde sur le réseau.\n{filling}"),
                tags: vec!["cafe".into()],
                ..Default::default()
            })
            .unwrap();
        let snippet = |query: &str| {
            let hits = search(&store.conn, query, 50, Scope::All).unwrap();
            let snippet = hits[0].snippet.clone();
            (
                snippet.replace([HIGHLIGHT_START, HIGHLIGHT_END], "|"),
                hits[0].close,
            )
        };
        let (found, close) = snippet("café réseau");
        assert!(
            found.starts_with("…Le |Café| déborde sur le |réseau|."),
            "{found}"
        );
        assert!(!close);
        // Avec une faute de frappe.
        let (found, close) = snippet("réesau");
        assert!(found.contains("déborde sur le |réseau|."), "{found}");
        assert!(close);
        // Un tag ne se cherche pas dans le texte : on en voit le début.
        assert!(snippet("#cafe").0.starts_with("Une ligne de journal"));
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
        // Les petits mots des autres langues ne comptent pas non plus.
        for (request, subject) in [
            (
                "Erstelle eine Notiz, um den DNS-Cache zu leeren",
                r#""dns"* OR "cache"* OR ("leer"* OR "łeer"*)"#,
            ),
            (
                "Crea una nota para reiniciar nginx",
                r#""reinici"* OR "nginx"*"#,
            ),
            (
                "Fammi una nota per riavviare nginx",
                r#""riavvia"* OR "nginx"*"#,
            ),
            ("Maak een notitie voor mijn router", r#""rout"*"#),
            ("Utwórz notatkę o porcie 80", r#""porc"* OR "80""#),
            (
                "Crie uma nota para reiniciar o nginx",
                r#""reinici"* OR "nginx"*"#,
            ),
            ("Напиши заметку про nginx", r#""nginx"*"#),
            ("Створи нотатку про nginx", r#""nginx"*"#),
        ] {
            assert_eq!(build_similar_query(request), subject, "{request}");
        }
        // Syntaxe FTS5 et répétitions : sans effet.
        assert_eq!(build_similar_query("\"* NEAR( near"), r#""near"*"#);
        let long = (0..500).map(|n| format!("mot{n} ")).collect::<String>();
        assert_eq!(
            build_similar_query(&long).matches(" OR ").count(),
            SIMILAR_WORDS - 1
        );
    }

    /// Chaque mot d'une fiche est cherché à son tour. L'extrait est toujours un morceau du texte
    /// de la fiche, où ce mot se voit et où lui seul est surligné. Un titre n'y est que s'il le
    /// contient.
    #[test]
    fn every_word_is_shown_in_a_piece_of_the_text() {
        let body = "## Problème\n\nLe port **80** est déjà pris au démarrage.\n\n\
                    ## Solution\n\nVoir ce qui l'occupe, puis l'arrêter :\n\n\
                    ```bash\nsudo lsof -i :80\nsudo systemctl disable --now apache2\n```\n\n\
                    - `ss -ltnp` montre aussi les ports ouverts\n\
                    - sous Windows, la commande change :\n\n\
                    ```powershell\nGet-NetTCPConnection -LocalPort 80\n```\n\n\
                    ## Cause\n\nApache tournait encore.\n";
        let titles = ["Problème", "Solution", "Cause"];
        let lines = [
            "Problème",
            "Le port 80 est déjà pris au démarrage.",
            "Solution",
            "Voir ce qui l'occupe, puis l'arrêter :",
            "sudo lsof -i :80",
            "sudo systemctl disable --now apache2",
            "ss -ltnp montre aussi les ports ouverts",
            "sous Windows, la commande change :",
            "Get-NetTCPConnection -LocalPort 80",
            "Cause",
            "Apache tournait encore.",
        ];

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
            let text: Vec<&str> = lines
                .into_iter()
                .filter(|line| !titles.contains(line) || line.starts_with(word))
                .collect();
            let plain = snippet.replace([HIGHLIGHT_START, HIGHLIGHT_END], "");
            assert!(
                text.join(" · ").contains(plain.trim_matches('…')),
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
            // Un langage n'est pas dans l'extrait, même quand c'est lui qui a été trouvé.
            let language = ["bash", "powershell"].contains(&word.as_str());
            assert_eq!(found.is_empty(), language, "« {word} » : {snippet:?}");
            // La barre de recherche ne montre que deux lignes d'une quarantaine de caractères.
            let seen: String = snippet.chars().take(65).collect();
            assert!(
                language || seen.contains(HIGHLIGHT_END),
                "« {word} » : {snippet:?}"
            );
        }
    }

    /// La recherche en deux temps donne exactement les résultats de la requête directe, qui
    /// calculait l'extrait de toutes les fiches trouvées : même ordre (ex aequo compris),
    /// mêmes extraits, fiches supprimées écartées.
    #[test]
    fn two_step_search_matches_the_direct_query() {
        const DIRECT: &str = "SELECT e.id, highlight(entries_fts, 1, char(2), char(3))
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
                    Ok((row.get(0)?, excerpt(&row.get::<_, String>(1)?, query)))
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
