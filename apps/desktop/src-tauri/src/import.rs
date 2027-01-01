//! L'import : relire une archive écrite par l'export (voir `export`), sur cet ordinateur ou un autre.
//!
//! N'importe quelle archive de fichiers Markdown convient : sans en-tête de DBB, chaque fichier
//! devient une fiche, avec son nom pour titre.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use dbb_store::Imported;
use dbb_types::{
    is_id, parse_date, t, tf, Entry, EntryKind, ImportReport, Kinds, SOURCE_MAX_BYTES,
};
use zip::result::ZipError;
use zip::{DateTime, ZipArchive};

use crate::export::SOURCES_MARK;
use crate::kinds;
use crate::sources::{self, content_hash};
use crate::state::AppState;

/// Bien plus que la plus longue des fiches.
const MAX_NOTE_BYTES: u64 = 16 * 1024 * 1024;

/// Une fiche lue dans l'archive.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Note {
    entry: Entry,
    favorite: bool,
    /// Ses fichiers joints : leur nom, et leur chemin dans l'archive.
    files: Vec<(String, String)>,
}

/// Remet les fiches de l'archive `path`.
pub fn run(state: &AppState, path: &Path) -> Result<ImportReport, String> {
    let no_note = || {
        t!(
            "Il n'y a aucune fiche dans ce fichier.",
            "There are no notes in this file."
        )
        .to_string()
    };
    let file = File::open(path).map_err(|err| unreadable(&err))?;
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|err| match err {
        ZipError::Io(err) => unreadable(&err),
        _ => no_note(),
    })?;
    let (notes, mut report) = read_notes(&mut archive, &kinds::load(state));
    if notes.is_empty() && report.unreadable == 0 {
        return Err(no_note());
    }
    for note in notes {
        // La base n'est prise que le temps d'une fiche : on peut continuer à chercher.
        let imported = state
            .store()?
            .import(&note.entry, note.favorite)
            .map_err(|err| err.to_string())?;
        let mut completed = false;
        if imported != Imported::Newer {
            for (name, path) in &note.files {
                let Some(bytes) = read(&mut archive, path, SOURCE_MAX_BYTES) else {
                    continue;
                };
                completed |= sources::import(state, &note.entry.id, name, &bytes)?;
            }
        }
        if completed || imported == Imported::Done {
            report.imported += 1;
        } else {
            report.kept += 1;
        }
    }
    Ok(report)
}

fn unreadable(err: &std::io::Error) -> String {
    tf!(
        "Impossible de lire ce fichier : {err}",
        "Couldn't read this file: {err}",
        err
    )
}

/// Un fichier de l'archive, sauf s'il est absent, abîmé ou plus gros que `max`.
fn read(archive: &mut ZipArchive<impl Read + Seek>, name: &str, max: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = archive.by_name(name).ok()?;
    // La taille annoncée peut être fausse : c'est ce qu'on lit qui compte.
    file.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}

/// Toutes les fiches de l'archive, dans son ordre.
fn read_notes(
    archive: &mut ZipArchive<impl Read + Seek>,
    kinds: &Kinds,
) -> (Vec<Note>, ImportReport) {
    let names: Vec<String> = archive
        .file_names()
        .filter_map(|name| Some(name.ok()?.into_owned()))
        .collect();
    let (mut notes, mut report) = (Vec::new(), ImportReport::default());
    for name in names.into_iter().filter(|name| is_note(name)) {
        let written_at = archive
            .by_name(&name)
            .ok()
            .and_then(|file| file.last_modified())
            .filter(|date| *date != DateTime::default())
            .and_then(|date| {
                parse_date(&format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                    date.year(),
                    date.month(),
                    date.day(),
                    date.hour(),
                    date.minute(),
                    date.second()
                ))
            });
        let text =
            read(archive, &name, MAX_NOTE_BYTES).and_then(|text| String::from_utf8(text).ok());
        match text {
            Some(text) => notes.push((read_note(&name, &text, written_at, kinds), name)),
            None => report.unreadable += 1,
        }
    }
    // Un fichier Markdown joint à une fiche n'est pas une fiche.
    let attached: HashSet<String> = notes
        .iter()
        .flat_map(|(note, _)| note.files.iter().map(|(_, path)| path.clone()))
        .collect();
    notes.retain(|(_, name)| !attached.contains(name));
    (notes.into_iter().map(|(note, _)| note).collect(), report)
}

/// Un fichier Markdown, sauf ceux que macOS et les éditeurs ajoutent pour eux-mêmes.
fn is_note(name: &str) -> bool {
    let hidden = |part: &str| part.starts_with('.') || part == "__MACOSX";
    name.to_lowercase().ends_with(".md") && !name.split('/').any(hidden)
}

fn read_note(name: &str, text: &str, written_at: Option<i64>, kinds: &Kinds) -> Note {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (head, body) = split_head(&text);
    let (body, files) = split_sources(body);
    let first = |key: &str| head.get(key)?.first().map(String::as_str);

    let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
    let title = first("title")
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or(&file[..file.len() - ".md".len()])
        .to_string();
    let body = body.trim_end().to_string();
    let kind = first("kind").and_then(EntryKind::parse).or_else(|| {
        let label = first("type")?.to_lowercase();
        let named = |kind: &EntryKind| kinds.label(*kind).to_lowercase() == label;
        EntryKind::ALL.into_iter().find(named)
    });
    let now = now_ms();
    let date = |key: &str| first(key).and_then(parse_date);
    let updated_at = date("updated").or(written_at).unwrap_or(now).clamp(0, now);
    let created_at = date("created").unwrap_or(updated_at).clamp(0, now);
    Note {
        entry: Entry {
            id: first("id")
                .filter(|id| is_id(id))
                .map_or_else(|| made_up_id(&title, &body), str::to_string),
            kind: kind.unwrap_or(EntryKind::Note),
            title,
            body,
            tags: head.get("tags").cloned().unwrap_or_default(),
            created_at,
            updated_at: updated_at.max(created_at),
        },
        favorite: first("favorite") == Some("true"),
        files: files
            .into_iter()
            .map(|(name, path)| match folder {
                "" => (name, path),
                folder => (name, format!("{folder}/{path}")),
            })
            .collect(),
    }
}

/// L'identifiant d'une fiche qui n'en a pas, tiré de son contenu : relue une deuxième fois, elle est
/// reconnue.
fn made_up_id(title: &str, body: &str) -> String {
    let hash = content_hash(format!("{title}\n{body}").as_bytes());
    format!("import-{}", &hash[..32])
}

/// L'en-tête d'un fichier, entre deux lignes `---`, et le texte qui suit. Chaque champ a une ou
/// plusieurs valeurs.
fn split_head(text: &str) -> (HashMap<String, Vec<String>>, &str) {
    let mut fields: HashMap<String, Vec<String>> = HashMap::new();
    let Some(rest) = text.strip_prefix("---\n") else {
        return (fields, text);
    };
    let (head, body) = match rest.split_once("\n---\n") {
        Some(parts) => parts,
        None => match rest.strip_suffix("\n---") {
            Some(head) => (head, ""),
            None => return (fields, text),
        },
    };
    let mut last = String::new();
    for line in head.lines() {
        // Une liste peut s'écrire à raison d'une valeur par ligne.
        if let Some(item) = line.trim_start().strip_prefix("- ") {
            fields.entry(last.clone()).or_default().push(unquoted(item));
        } else if let Some((key, value)) = line.split_once(':') {
            last = key.trim().to_lowercase();
            fields.insert(last.clone(), values(value.trim()));
        }
    }
    // L'export laisse une ligne vide après l'en-tête.
    (fields, body.strip_prefix('\n').unwrap_or(body))
}

/// Les valeurs d'un champ : aucune, une seule, ou une liste `[a, "b"]`.
fn values(text: &str) -> Vec<String> {
    let Some(list) = text
        .strip_prefix('[')
        .and_then(|list| list.strip_suffix(']'))
    else {
        return match text {
            "" => Vec::new(),
            text => vec![unquoted(text)],
        };
    };
    let (mut items, mut item, mut quoted, mut escaped) = (Vec::new(), String::new(), false, false);
    for letter in list.chars() {
        if letter == ',' && !quoted {
            items.push(std::mem::take(&mut item));
            continue;
        }
        if letter == '"' && !escaped {
            quoted = !quoted;
        }
        escaped = letter == '\\' && !escaped;
        item.push(letter);
    }
    items.push(item);
    let items = items.iter().map(|item| unquoted(item));
    items.filter(|item| !item.is_empty()).collect()
}

/// Une valeur sans les guillemets que YAML demande parfois.
fn unquoted(text: &str) -> String {
    let text = text.trim();
    let between = |quote: char| text.strip_prefix(quote)?.strip_suffix(quote);
    if let Some(text) = between('\'') {
        return text.replace("''", "'");
    }
    let Some(quoted) = between('"') else {
        return text.to_string();
    };
    let mut plain = String::new();
    let mut letters = quoted.chars();
    while let Some(letter) = letters.next() {
        plain.extend(if letter == '\\' {
            letters.next()
        } else {
            Some(letter)
        });
    }
    plain
}

/// Le texte d'une fiche, et les fichiers auxquels l'export l'a fait renvoyer.
fn split_sources(body: &str) -> (&str, Vec<(String, String)>) {
    let Some((text, links)) = body.rsplit_once(SOURCES_MARK) else {
        return (body, Vec::new());
    };
    let file = |line: &str| {
        let (name, path) = line.strip_prefix("- [")?.split_once("](<")?;
        Some((name.to_string(), path.strip_suffix(">)")?.to_string()))
    };
    (text, links.lines().filter_map(file).collect())
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::PathBuf;

    use dbb_store::Store;
    use dbb_types::{with_lang, EntryInput, Lang};
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    use super::*;
    use crate::export;
    use crate::sources::SourceFiles;

    /// Une fiche, son étoile, et ses fichiers joints : leur nom et leur contenu.
    type Full = (Entry, bool, Vec<(String, Option<Vec<u8>>)>);

    /// Un ordinateur, avec ses données dans un dossier à lui.
    struct Computer {
        folder: PathBuf,
        state: AppState,
    }

    impl Computer {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(format!("dbb-import-{}", dbb_store::new_id()));
            std::fs::create_dir_all(&folder).unwrap();
            let store = Store::open(folder.join("dbb.sqlite3")).unwrap();
            let state = AppState::new(store, folder.clone());
            Self { folder, state }
        }

        fn save(&self, kind: EntryKind, title: &str, body: &str, tags: &[&str]) -> Entry {
            let input = EntryInput {
                kind,
                title: title.into(),
                body: body.into(),
                tags: tags.iter().map(|tag| tag.to_string()).collect(),
                ..EntryInput::default()
            };
            self.state.store().unwrap().save(input).unwrap()
        }

        fn attach(&self, entry: &Entry, name: &str, bytes: &[u8]) {
            assert!(sources::import(&self.state, &entry.id, name, bytes).unwrap());
        }

        fn export(&self) -> PathBuf {
            let path = self.folder.join("export.zip");
            export::run(&self.state, &path).unwrap();
            path
        }

        fn import(&self, path: &Path) -> (usize, usize, usize) {
            let report = run(&self.state, path).unwrap();
            (report.imported, report.kept, report.unreadable)
        }

        fn all(&self) -> Vec<Full> {
            let files = SourceFiles::new(&self.folder);
            let store = self.state.store().unwrap();
            let entries = store.all_entries().unwrap().into_iter();
            entries
                .map(|(entry, favorite)| {
                    let sources = store.sources(&entry.id).unwrap().into_iter();
                    let sources = sources.map(|local| {
                        let bytes = std::fs::read(files.path(&local.source)).ok();
                        (local.source.name, bytes)
                    });
                    (entry, favorite, sources.collect())
                })
                .collect()
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    /// Une archive faite par une autre app.
    fn archive(folder: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        let path = folder.join("autre.zip");
        let mut archive = ZipWriter::new(File::create(&path).unwrap());
        for (name, bytes) in files {
            archive
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            archive.write_all(bytes).unwrap();
        }
        archive.finish().unwrap();
        path
    }

    /// De quoi piéger la relecture : ce qui ressemble à l'en-tête, aux liens ou à du YAML.
    fn filled() -> Computer {
        let computer = Computer::new();
        let nginx = computer.save(
            EntryKind::Fix,
            "Erreur \"502\" : nginx \\ proxy #1, [suite]",
            "## Problème\n\n---\ntitle: pas un en-tête\n---\n\n## Sources\n\n- [lien](<sources/x>)\n",
            &["nginx", "c#", "réseau"],
        );
        computer.attach(&nginx, "journal.txt", b"premier");
        computer.attach(&nginx, "journal.txt", b"second");
        computer.attach(
            &nginx,
            "fiche.md",
            b"---\ntitle: jointe\n---\n\nPas une fiche",
        );
        let store = computer.state.store().unwrap();
        store.set_favorite(&nginx.id, true).unwrap();
        drop(store);
        computer.save(
            EntryKind::Snippet,
            "Vider le cache DNS",
            "```\nipconfig /flushdns\n```\n\n\n",
            &[],
        );
        computer.save(EntryKind::Note, "---", "\n\nCommence plus bas", &["a"]);
        computer
    }

    /// Ce que l'export garde d'une fiche : ses dates à la seconde, sans les lignes vides de la fin.
    fn rounded(mut all: Vec<Full>) -> String {
        for (entry, _, _) in &mut all {
            entry.created_at -= entry.created_at % 1_000;
            entry.updated_at -= entry.updated_at % 1_000;
            entry.body = entry.body.trim_end().to_string();
        }
        format!("{all:#?}")
    }

    #[test]
    fn an_export_brings_everything_to_another_computer() {
        let (mine, other) = (filled(), Computer::new());
        let export = mine.export();
        assert_eq!(other.import(&export), (3, 0, 0));
        assert_eq!(rounded(other.all()), rounded(mine.all()));
        assert_eq!(other.all()[0].2.len(), 3);

        // Une deuxième fois, là-bas ou ici : tout y est déjà.
        assert_eq!(other.import(&export), (0, 3, 0));
        assert_eq!(mine.import(&export), (0, 3, 0));
        assert_eq!(rounded(other.all()), rounded(mine.all()));
    }

    #[test]
    fn what_was_deleted_comes_back_with_its_files() {
        let computer = filled();
        let export = computer.export();
        let before = computer.all();
        let id = before[0].0.id.clone();
        computer.state.store().unwrap().delete(&id).unwrap();
        assert_eq!(computer.import(&export), (1, 2, 0));
        assert_eq!(computer.all()[0].2, before[0].2);

        // Effacée pour de bon, et ses fichiers avec elle.
        {
            let store = computer.state.store().unwrap();
            store.delete(&id).unwrap();
            store.empty_trash().unwrap();
        }
        std::fs::remove_dir_all(computer.folder.join("sources")).unwrap();
        assert_eq!(computer.import(&export), (1, 2, 0));
        let mut files = computer.all()[0].2.clone();
        files.sort();
        let mut expected = before[0].2.clone();
        expected.sort();
        assert_eq!(files, expected);
    }

    #[test]
    fn types_survive_their_names_and_the_language() {
        let (mine, other) = (Computer::new(), Computer::new());
        let note = mine.save(EntryKind::Note, "Crêpes", "Farine", &[]);
        mine.attach(&note, "photo.txt", b"miam");
        let mut kinds = Kinds::default();
        kinds.set(EntryKind::Note, "Recette", "", "");
        let saved = serde_json::to_string(&kinds).unwrap();
        mine.state
            .store()
            .unwrap()
            .set_setting("kinds", &saved)
            .unwrap();
        let export = with_lang(Lang::De, || mine.export());
        assert_eq!(other.import(&export), (1, 0, 0));
        let (entry, _, files) = other.all().remove(0);
        assert_eq!(
            (entry.kind, entry.body.as_str()),
            (EntryKind::Note, "Farine")
        );
        assert_eq!(files.len(), 1);
    }

    #[test]
    fn markdown_from_another_app_becomes_notes() {
        let computer = Computer::new();
        let path = archive(
            &computer.folder,
            &[
                ("Coffre/Docker/Lister les conteneurs.md", b"docker ps -a\r\n"),
                (
                    "Coffre/recette.MD",
                    "\u{feff}---\ntitle: 'L''omelette'\ntags:\n  - cuisine\n  - \"Vite fait\"\ntype: Commande\ncreated: 2026-02-03\n---\nDeux oeufs".as_bytes(),
                ),
                ("Coffre/.obsidian/plugins.md", b"non"),
                ("__MACOSX/Coffre/._recette.md", b"non"),
                ("Coffre/image.png", b"non"),
                ("Coffre/vide.md", b""),
            ],
        );
        assert_eq!(computer.import(&path), (3, 0, 0));
        let found = |title: &str| {
            let all = computer.all().into_iter();
            all.map(|(entry, _, _)| entry)
                .find(|entry| entry.title == title)
                .unwrap_or_else(|| panic!("{title} manque"))
        };
        let docker = found("Lister les conteneurs");
        assert_eq!(
            (docker.kind, docker.body.as_str()),
            (EntryKind::Note, "docker ps -a")
        );
        let omelette = found("L'omelette");
        assert_eq!(omelette.kind, EntryKind::Snippet);
        assert_eq!(omelette.tags, ["cuisine", "vite-fait"]);
        assert_eq!(Some(omelette.created_at), parse_date("2026-02-03"));
        assert_eq!(found("vide").body, "");
        // Relue, puis relue après une modification : jamais de doublon.
        assert_eq!(computer.import(&path), (0, 3, 0));
        let input = EntryInput {
            id: Some(docker.id),
            title: "Renommée".into(),
            ..EntryInput::default()
        };
        computer.state.store().unwrap().save(input).unwrap();
        assert_eq!(computer.import(&path), (0, 3, 0));
        assert_eq!(computer.all().len(), 3);
    }

    #[test]
    fn a_file_that_is_not_an_export_says_so() {
        let computer = Computer::new();
        let refused = |path: &Path| run(&computer.state, path).unwrap_err();
        let none = "Il n'y a aucune fiche dans ce fichier.";
        let text = computer.folder.join("texte.zip");
        std::fs::write(&text, "pas une archive").unwrap();
        assert_eq!(refused(&text), none);
        assert_eq!(
            refused(&archive(&computer.folder, &[("photo.png", b"x")])),
            none
        );
        assert!(refused(&computer.folder.join("absent.zip")).starts_with("Impossible de lire"));

        // Une fiche abîmée n'empêche pas de lire les autres.
        let long = vec![b'a'; MAX_NOTE_BYTES as usize + 1];
        let path = archive(
            &computer.folder,
            &[
                ("a.md", b"\xff\xfe\x00"),
                ("b.md", &long),
                ("c.md", b"bonne"),
            ],
        );
        assert_eq!(computer.import(&path), (1, 0, 2));
    }

    #[test]
    fn nothing_leaves_the_data_folder() {
        let computer = Computer::new();
        let note = format!(
            "---\nid: ../../etc\ntitle: Piège\n---\n\nx\n\n{SOURCES_MARK}\n## Sources\n\n\
             - [../../evasion.txt](<../../../evasion.txt>)\n- [b](<sources/absent.txt>)\n"
        );
        let path = archive(
            &computer.folder,
            &[
                ("DBB/Piège.md", note.as_bytes()),
                ("DBB/../../../evasion.txt", b"bonjour"),
            ],
        );
        assert_eq!(computer.import(&path), (1, 0, 0));
        let (entry, _, files) = computer.all().remove(0);
        // Un identifiant qui n'en est pas un est remplacé.
        assert!(entry.id.starts_with("import-"));
        assert_eq!(files.len(), 1);
        assert!(!files[0].0.contains('/'), "{}", files[0].0);
        assert_eq!(files[0].1.as_deref(), Some(&b"bonjour"[..]));
        let stored = computer.folder.join("sources");
        let inside = std::fs::read_dir(stored).unwrap().count();
        assert_eq!(inside, 1);
    }

    #[test]
    fn heads_are_read_as_yaml_writes_them() {
        let head = "---\ntitle: \"a \\\"b\\\" \\\\ : c\"\ntags: [\"x, y\", z , 'w']\nvide:\nliste:\n- un\n  - deux\n---\n\n\ntexte";
        let (fields, body) = split_head(head);
        assert_eq!(fields["title"], ["a \"b\" \\ : c"]);
        assert_eq!(fields["tags"], ["x, y", "z", "w"]);
        assert!(fields["vide"].is_empty());
        assert_eq!(fields["liste"], ["un", "deux"]);
        assert_eq!(body, "\ntexte");
        // Pas d'en-tête, ou jamais refermé : tout est du texte.
        for text in ["texte", "---\ntitle: a\n\ntexte", "", "---", "---\n"] {
            let (fields, body) = split_head(text);
            assert!(fields.is_empty() && body == text, "{text:?}");
        }
        assert_eq!(split_head("---\na: 1\n---").0["a"], ["1"]);
        assert_eq!(unquoted("\""), "\"");
        assert_eq!(values("[]"), Vec::<String>::new());
    }
}
