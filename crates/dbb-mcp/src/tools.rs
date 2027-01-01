//! Ce que l'IA peut faire : chercher, lire, créer et modifier une fiche. Pas en supprimer.
//!
//! Les descriptions sont en anglais, que toutes les IA comprennent. Seuls les noms montrés à la
//! personne quand l'app lui demande son accord sont dans sa langue.

use dbb_store::Store;
use dbb_types::{
    iso_date, lang, normalize_tags, readable_size, t, tf, Entry, EntryInput, EntryKind, Kinds,
    SavedEntry, SearchHit, HIGHLIGHT_END, HIGHLIGHT_START, TRASH_DAYS,
};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::Connector;

const SEARCH: &str = "search_notes";
const READ: &str = "read_note";
const CREATE: &str = "create_note";
const EDIT: &str = "edit_note";

const FOUND_BY_DEFAULT: usize = 10;
const MOST_FOUND: usize = 50;
/// Ce que le serveur DBB accepte. Une fiche plus longue resterait sur cet ordinateur.
const MAX_TITLE_CHARS: usize = 500;
const MAX_BODY_CHARS: usize = 1_000_000;

const WRITING_RULES: &str = "\
Write in the language the user speaks to you in. Give a short, precise title, with the words they \
would type to find the note again. The body is Markdown, with commands in fenced code blocks: put the \
main command first, because DBB copies the first code block when the user presses Enter. \
Copy commands, paths and error messages exactly. \
Never write a password, key or token: put a placeholder instead.";

/// Les outils et ce qu'ils font, pour les présenter à la personne.
pub fn summary() -> [(&'static str, &'static str); 4] {
    [
        (SEARCH, t!("Chercher dans tes fiches", "Search your notes")),
        (READ, t!("Lire une fiche", "Read a note")),
        (CREATE, t!("Créer une fiche", "Create a note")),
        (EDIT, t!("Modifier une fiche", "Edit a note")),
    ]
}

/// Les outils tels que l'app les reçoit, toujours dans le même ordre.
pub fn list(kinds: &Kinds) -> Vec<Value> {
    let kind = json!({
        "type": "string",
        "enum": EntryKind::ALL.map(EntryKind::as_str),
        "description": "The kind of note."
    });
    let tags = json!({
        "type": "array",
        "items": {"type": "string"},
        "description": "2 to 5 lowercase words without “#”, such as docker or network."
    });
    let id = json!({"type": "string", "description": "The note's id, as search_notes gives it."});
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        let title = summary()
            .into_iter()
            .find(|(tool, _)| *tool == name)
            .map_or(name, |(_, title)| title);
        json!({
            "name": name,
            "title": title,
            "description": description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            },
            "annotations": {
                "title": title,
                "readOnlyHint": name == SEARCH || name == READ,
                "destructiveHint": name == EDIT,
                "idempotentHint": name == SEARCH || name == READ,
                "openWorldHint": false,
            },
        })
    };
    vec![
        tool(
            SEARCH,
            "Search the user's personal notes in DBB: fixes for problems, commands, course notes. \
             Give one to four words, as in a search engine; typos are fine, and #word looks in the tags. \
             Without a query, returns the notes used last. Returns an excerpt of each note: call \
             read_note for the full text.",
            json!({
                "query": {"type": "string", "description": "The words to look for."},
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": MOST_FOUND,
                    "description": format!("How many notes at most ({FOUND_BY_DEFAULT} by default).")
                },
            }),
            &[],
        ),
        tool(
            READ,
            "Read the full text of a note, in Markdown, with the version that edit_note asks for.",
            json!({"id": id}),
            &["id"],
        ),
        tool(
            CREATE,
            &format!(
                "Add a note to DBB. Only when the user asks for it, and after a search to check that \
                 there isn't already one to complete instead. {WRITING_RULES}\n\n{}",
                kinds_guide(kinds)
            ),
            json!({
                "title": {"type": "string"},
                "type": kind,
                "body": {"type": "string", "description": "The text of the note, in Markdown."},
                "tags": tags,
            }),
            &["title", "type", "body"],
        ),
        tool(
            EDIT,
            &format!(
                "Change a note. Only when the user asks for it. Read the note first, and keep \
                 everything they didn't ask you to change. To change the text, use old_text and \
                 new_text for one passage, append to add to the end, or body to rewrite it all. \
                 {WRITING_RULES}"
            ),
            json!({
                "id": id,
                "version": {"type": "string", "description": "The version read_note gave you."},
                "title": {"type": "string"},
                "type": kind,
                "tags": tags,
                "old_text": {
                    "type": "string",
                    "description": "A passage of the note, copied exactly, that appears only once."
                },
                "new_text": {"type": "string", "description": "What replaces old_text."},
                "append": {"type": "string", "description": "Markdown to add at the end."},
                "body": {"type": "string", "description": "The whole new text, in Markdown."},
            }),
            &["id", "version"],
        ),
    ]
}

/// Les types de fiche, avec les noms et les modèles que la personne leur a donnés.
fn kinds_guide(kinds: &Kinds) -> String {
    let mut guide = format!(
        "The types, and the outline of each (written in {}; use the language of the note):",
        lang().english_name()
    );
    for kind in kinds.ordered() {
        let outline = kinds.template(kind).trim_end();
        guide.push_str(&format!(
            "\n\n<type name=\"{}\" label=\"{}\">\n{outline}\n</type>",
            kind.as_str(),
            kinds.label(kind)
        ));
    }
    guide
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    #[serde(default)]
    query: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    title: String,
    #[serde(rename = "type")]
    kind: EntryKind,
    body: String,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    id: String,
    version: Version,
    title: Option<String>,
    #[serde(rename = "type")]
    kind: Option<EntryKind>,
    tags: Option<Vec<String>>,
    old_text: Option<String>,
    new_text: Option<String>,
    append: Option<String>,
    body: Option<String>,
}

/// Demandée en texte ; certaines IA la rendent en nombre.
#[derive(Deserialize)]
#[serde(untagged)]
enum Version {
    Text(String),
    Number(i64),
}

impl Connector<'_> {
    /// Ce que répond un outil, ou pourquoi il refuse. `None` : il n'existe pas.
    pub(crate) fn use_tool(
        &mut self,
        name: &str,
        arguments: Value,
    ) -> Option<Result<String, String>> {
        Some(match name {
            SEARCH => read_arguments(arguments).and_then(|search| self.search(&search)),
            READ => read_arguments(arguments).and_then(|read: Read| self.read(&read.id)),
            CREATE => read_arguments(arguments).and_then(|create| self.create(create)),
            EDIT => read_arguments(arguments).and_then(|edit| self.edit(edit)),
            _ => return None,
        })
    }

    fn search(&self, search: &Search) -> Result<String, String> {
        let limit = search
            .limit
            .unwrap_or(FOUND_BY_DEFAULT)
            .clamp(1, MOST_FOUND);
        let hits = self
            .store
            .search(&search.query, limit)
            .map_err(|err| err.to_string())?;
        let total = self.store.count().map_err(|err| err.to_string())?;
        if hits.is_empty() {
            return Ok(format!(
                "No note found, among {total}. Other or fewer words may help; if not, the user \
                 probably hasn't written it down."
            ));
        }
        let mut text = format!("{} of {total} notes:", hits.len());
        for hit in &hits {
            text.push_str(&self.found(hit));
        }
        Ok(text)
    }

    fn found(&self, hit: &SearchHit) -> String {
        let mut about = self.about(hit.kind, &hit.tags);
        about.push_str(&format!(" | updated: {}", day(hit.updated_at)));
        if hit.favorite {
            about.push_str(" | favorite");
        }
        if hit.close {
            about.push_str(" | close match: doesn't have all the words");
        }
        let excerpt = hit.snippet.replace([HIGHLIGHT_START, HIGHLIGHT_END], "");
        format!(
            "\n\n{}\nid: {}\n{about}\nexcerpt: {excerpt}",
            hit.title, hit.id
        )
    }

    fn about(&self, kind: EntryKind, tags: &[String]) -> String {
        let mut about = format!("type: {} ({})", kind.as_str(), self.kinds.label(kind));
        if !tags.is_empty() {
            about.push_str(&format!(" | tags: {}", tags.join(", ")));
        }
        about
    }

    fn read(&self, id: &str) -> Result<String, String> {
        let entry = find(self.store, id)?;
        let files: Vec<String> = self
            .store
            .sources(&entry.id)
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(|local| {
                let size = readable_size(local.source.size);
                format!("{} ({size})", local.source.name)
            })
            .collect();
        let mut text = format!(
            "title: {}\nid: {}\nversion: {}\n{} | created: {} | updated: {}\n",
            entry.title,
            entry.id,
            entry.updated_at,
            self.about(entry.kind, &entry.tags),
            day(entry.created_at),
            day(entry.updated_at),
        );
        if !files.is_empty() {
            text.push_str(&format!(
                "attached files, which only the user can open in DBB: {}\n",
                files.join(", ")
            ));
        }
        Ok(format!("{text}\n{}", entry.body))
    }

    fn create(&mut self, create: Create) -> Result<String, String> {
        let input = EntryInput {
            id: None,
            kind: create.kind,
            title: one_line(&create.title),
            body: lines(&create.body),
            tags: create.tags,
        };
        check_size(&input)?;
        let entry = self.store.save(input).map_err(|err| err.to_string())?;
        self.written.insert(entry.id.clone(), entry.updated_at);
        Ok(format!(
            "Created in DBB: {}\nid: {}\nversion: {}",
            entry.title, entry.id, entry.updated_at
        ))
    }

    fn edit(&mut self, edit: Edit) -> Result<String, String> {
        let current = find(self.store, &edit.id)?;
        let version = match &edit.version {
            Version::Text(text) => text.trim().parse().unwrap_or_default(),
            Version::Number(number) => *number,
        };
        if version != current.updated_at {
            return Err(stale(&current));
        }
        let before = EntryInput {
            id: Some(current.id.clone()),
            kind: current.kind,
            title: current.title.clone(),
            body: current.body.clone(),
            tags: current.tags.clone(),
        };
        let input = EntryInput {
            id: before.id.clone(),
            kind: edit.kind.unwrap_or(current.kind),
            title: edit
                .title
                .as_deref()
                .map_or_else(|| current.title.clone(), one_line),
            body: new_body(&current.body, &edit)?,
            tags: edit
                .tags
                .as_deref()
                .map_or_else(|| current.tags.clone(), normalize_tags),
        };
        if input == before {
            return Err("This changes nothing in the note.".into());
        }
        check_size(&input)?;
        // La dernière version que la personne a écrite, ou relue, reste dans la corbeille.
        let kept_as = (self.written.get(&current.id) != Some(&version)).then(|| {
            tf!(
                "{title} (version d'avant)",
                "{title} (previous version)",
                title = current.title
            )
        });
        let saved = self
            .store
            .save_over(input, Some(version), kept_as.as_deref())
            .map_err(|err| err.to_string())?;
        let entry = match saved {
            SavedEntry::Saved(entry) => entry,
            SavedEntry::Changed(entry) => return Err(stale(&entry)),
        };
        self.written.insert(entry.id.clone(), entry.updated_at);
        let mut text = format!(
            "Saved in DBB: {}\nid: {}\nversion: {}",
            entry.title, entry.id, entry.updated_at
        );
        if kept_as.is_some() {
            text.push_str(&format!(
                "\nThe previous version stays in DBB's trash for {TRASH_DAYS} days."
            ));
        }
        Ok(text)
    }
}

fn read_arguments<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments).map_err(|err| format!("Wrong arguments: {err}"))
}

fn find(store: &Store, id: &str) -> Result<Entry, String> {
    store
        .get(id.trim())
        .map_err(|err| err.to_string())?
        .ok_or_else(|| "There is no note with this id. It may have been deleted.".into())
}

fn stale(current: &Entry) -> String {
    format!(
        "Nothing was saved: this is not the current version of the note, which is {}. \
         Read it again, then redo your change on that text.",
        current.updated_at
    )
}

/// Le texte une fois modifié, d'une seule façon à la fois.
fn new_body(body: &str, edit: &Edit) -> Result<String, String> {
    match (&edit.body, &edit.append, &edit.old_text, &edit.new_text) {
        (None, None, None, None) => Ok(body.to_string()),
        (Some(body), None, None, None) => Ok(lines(body)),
        (None, Some(end), None, None) => Ok(match body.trim_end() {
            "" => lines(end),
            start => format!("{start}\n\n{}", lines(end)),
        }),
        (None, None, Some(old), Some(new)) if !old.is_empty() => match body.matches(old.as_str()).count() {
            1 => Ok(body.replacen(old.as_str(), &lines(new), 1)),
            0 => Err("old_text isn't in the note. Copy the passage exactly as read_note gives it.".into()),
            count => Err(format!(
                "old_text is in the note {count} times. Copy a longer passage, which appears only once."
            )),
        },
        _ => Err("Change the text in one way only: old_text with new_text, or append, or body.".into()),
    }
}

fn check_size(input: &EntryInput) -> Result<(), String> {
    for (what, text, most) in [
        ("title", &input.title, MAX_TITLE_CHARS),
        ("body", &input.body, MAX_BODY_CHARS),
    ] {
        if text.chars().count() > most {
            return Err(format!(
                "The {what} is too long: {most} characters at most."
            ));
        }
    }
    Ok(())
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Les fins de ligne de DBB.
fn lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn day(ms: i64) -> String {
    iso_date(ms).chars().take(10).collect()
}
