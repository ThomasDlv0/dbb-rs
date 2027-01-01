//! L'export : toutes les fiches en fichiers Markdown, dans une archive ZIP.
//!
//! Chaque fiche devient un fichier que n'importe quel éditeur ouvre, avec son type, ses tags et ses
//! dates en tête, comme les lisent Obsidian et les sites écrits en Markdown. Ses sources sont à côté,
//! dans le dossier `sources`, et la fiche y renvoie. `import` sait relire l'archive.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Seek, Write};
use std::path::{Path, PathBuf};

use dbb_store::LocalSource;
use dbb_types::{calendar, iso_date, t, tf, Entry, Kinds, SourceKind};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::kinds;
use crate::sources::{safe_name, SourceFiles};
use crate::state::AppState;

/// Le dossier qui contient tout, dans l'archive.
const FOLDER: &str = "DBB";
/// Ce qui précède les liens vers les sources, à la fin d'une fiche. Invisible une fois le Markdown mis
/// en page, il dit à l'import que la suite n'est pas du texte de la fiche.
pub const SOURCES_MARK: &str = "<!-- dbb:sources -->";

/// Une fiche à exporter.
struct Exported {
    entry: Entry,
    favorite: bool,
    /// Ses sources, et où est leur fichier. `None` : pas sur cet ordinateur.
    sources: Vec<(String, Option<PathBuf>)>,
}

/// Écrit toutes les fiches dans l'archive `path`. Renvoie leur nombre.
pub fn run(state: &AppState, path: &Path) -> Result<usize, String> {
    let files = SourceFiles::new(&state.data_dir);
    let kinds = kinds::load(state);
    let entries = {
        let store = state.store()?;
        let mut entries = Vec::new();
        for (entry, favorite) in store.all_entries().map_err(|err| err.to_string())? {
            let sources = store.sources(&entry.id).map_err(|err| err.to_string())?;
            let locate = |local: LocalSource| {
                let file = files.is_here(&local).then(|| files.path(&local.source));
                (safe_name(&local.source.name), file)
            };
            entries.push(Exported {
                sources: sources.into_iter().map(locate).collect(),
                entry,
                favorite,
            });
        }
        entries
    };
    write_to(path, &entries, &kinds).map_err(|err| {
        tf!(
            "Impossible d'écrire l'export : {err}",
            "Couldn't write the export: {err}",
            err
        )
    })?;
    Ok(entries.len())
}

/// L'archive prend sa place une fois finie : jamais à moitié écrite.
fn write_to(path: &Path, entries: &[Exported], kinds: &Kinds) -> io::Result<()> {
    let mut unfinished = path.as_os_str().to_owned();
    unfinished.push(".en-cours");
    let unfinished = PathBuf::from(unfinished);
    let written = File::create(&unfinished)
        .and_then(|file| write(io::BufWriter::new(file), entries, kinds))
        .and_then(|()| std::fs::rename(&unfinished, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&unfinished);
    }
    written
}

fn write(archive: impl Write + Seek, entries: &[Exported], kinds: &Kinds) -> io::Result<()> {
    let mut archive = ZipWriter::new(archive);
    let options = SimpleFileOptions::default();
    let mut names = Names::default();
    for exported in entries {
        let entry = &exported.entry;
        let date = zip_date(entry.updated_at);
        let name = names.pick(&file_name(&entry.title), ".md");
        let folder = name.trim_end_matches(".md");

        let mut links = Vec::new();
        let mut source_names = Names::default();
        for (name, file) in &exported.sources {
            let (stem, extension) = match name.rsplit_once('.') {
                Some((stem, extension)) => (stem, format!(".{extension}")),
                None => (name.as_str(), String::new()),
            };
            let Some(mut file) = file.as_ref().and_then(|file| File::open(file).ok()) else {
                links.push(tf!(
                    "- {source} (pas sur cet ordinateur)",
                    "- {source} (not on this computer)",
                    source = name
                ));
                continue;
            };
            // Deux sources du même nom ont chacune leur fichier, et gardent leur nom dans le lien.
            let source = source_names.pick(stem, &extension);
            links.push(format!("- [{name}](<sources/{folder}/{source}>)"));
            // Un PDF ou une image sont déjà compressés.
            let compression = match SourceKind::of(&source) {
                SourceKind::Text => CompressionMethod::Deflated,
                _ => CompressionMethod::Stored,
            };
            let options = options.compression_method(compression);
            archive.start_file(
                format!("{FOLDER}/sources/{folder}/{source}"),
                options.last_modified_time(date),
            )?;
            io::copy(&mut file, &mut archive)?;
        }

        let options = options.compression_method(CompressionMethod::Deflated);
        archive.start_file(format!("{FOLDER}/{name}"), options.last_modified_time(date))?;
        archive.write_all(markdown(exported, kinds, &links).as_bytes())?;
    }
    archive.finish()?.flush()
}

/// Une fiche en Markdown, avec ce qu'on sait d'elle en tête.
fn markdown(exported: &Exported, kinds: &Kinds, links: &[String]) -> String {
    let entry = &exported.entry;
    let tags: Vec<String> = entry.tags.iter().map(|tag| yaml(tag)).collect();
    // `type` est le nom que la personne a donné au type ; `kind`, celui que DBB reconnaît partout.
    let mut text = format!(
        "---\nid: {}\ntitle: {}\ntype: {}\nkind: {}\ntags: [{}]\nfavorite: {}\ncreated: {}\nupdated: {}\n---\n\n{}\n",
        entry.id,
        yaml(&entry.title),
        yaml(kinds.label(entry.kind)),
        entry.kind.as_str(),
        tags.join(", "),
        exported.favorite,
        iso_date(entry.created_at),
        iso_date(entry.updated_at),
        entry.body.trim_end(),
    );
    if !links.is_empty() {
        let title = t!("Sources", "Sources");
        text.push_str(&format!(
            "\n{SOURCES_MARK}\n## {title}\n\n{}\n",
            links.join("\n")
        ));
    }
    text
}

/// Un texte entre guillemets, tel que YAML le relit sans rien y voir de spécial.
fn yaml(text: &str) -> String {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", text.replace(['\n', '\r', '\t'], " "))
}

/// Un nom de fichier tiré d'un titre : « Erreur 502 : nginx » devient « Erreur 502 - nginx ».
fn file_name(title: &str) -> String {
    let readable = title
        .replace(" : ", " - ")
        .replace(": ", " - ")
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
    let name = safe_name(&format!("{readable}.md"));
    name.trim_end_matches(".md").trim().to_string()
}

/// Les noms déjà pris dans un dossier. Windows et macOS ne distinguent pas les majuscules.
#[derive(Default)]
struct Names(HashSet<String>);

impl Names {
    fn pick(&mut self, stem: &str, extension: &str) -> String {
        let mut name = format!("{stem}{extension}");
        let mut number = 2;
        while !self.0.insert(name.to_lowercase()) {
            name = format!("{stem} ({number}){extension}");
            number += 1;
        }
        name
    }
}

fn zip_date(ms: i64) -> DateTime {
    let (year, month, day, hour, minute, second) = calendar(ms);
    u16::try_from(year)
        .ok()
        .and_then(|year| DateTime::from_date_and_time(year, month, day, hour, minute, second).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use dbb_types::EntryKind;
    use zip::ZipArchive;

    use super::*;

    fn exported(title: &str, body: &str) -> Exported {
        Exported {
            entry: Entry {
                id: "a".into(),
                kind: EntryKind::Snippet,
                title: title.into(),
                body: body.into(),
                tags: vec!["nginx".into(), "c#".into()],
                created_at: 0,
                updated_at: 1_798_796_096_000,
            },
            favorite: true,
            sources: Vec::new(),
        }
    }

    /// Chaque fichier de l'archive, et son contenu.
    fn unpack(entries: &[Exported]) -> Vec<(String, String)> {
        let folder = std::env::temp_dir().join(format!("dbb-export-{}", dbb_store::new_id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("DBB.zip");
        write_to(&path, entries, &Kinds::default()).unwrap();
        // Rien d'autre que l'archive ne reste derrière.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        let mut archive = ZipArchive::new(File::open(&path).unwrap()).unwrap();
        let files = (0..archive.len())
            .map(|index| {
                let mut file = archive.by_index(index).unwrap();
                let mut text = String::new();
                file.read_to_string(&mut text).unwrap();
                (file.name().unwrap().into_owned(), text)
            })
            .collect();
        std::fs::remove_dir_all(&folder).unwrap();
        files
    }

    #[test]
    fn an_entry_becomes_a_readable_file() {
        let files = unpack(&[exported(
            "Erreur \"502\" : nginx",
            "## Solution\n\n`ls`\n\n",
        )]);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "DBB/Erreur -502- - nginx.md");
        assert_eq!(
            files[0].1,
            "---\nid: a\ntitle: \"Erreur \\\"502\\\" : nginx\"\ntype: \"Commande\"\nkind: snippet\n\
             tags: [\"nginx\", \"c#\"]\nfavorite: true\ncreated: 1970-01-01T00:00:00Z\n\
             updated: 2027-01-01T09:34:56Z\n---\n\n## Solution\n\n`ls`\n"
        );
    }

    #[test]
    fn names_never_collide_nor_leave_the_folder() {
        let entries = [
            exported("Nginx", "1"),
            exported("nginx", "2"),
            exported("../../etc/passwd", "3"),
            exported("CON", "4"),
            exported("???", "5"),
        ];
        let names: Vec<String> = unpack(&entries).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names[..2], ["DBB/Nginx.md", "DBB/nginx (2).md"]);
        for name in &names {
            let parts: Vec<&str> = name.split('/').collect();
            assert!(parts.len() == 2 && parts[1] != "..", "{name}");
        }
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), entries.len());
    }

    #[test]
    fn sources_are_beside_their_entry() {
        let folder = std::env::temp_dir().join(format!("dbb-sources-{}", dbb_store::new_id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("notes.txt");
        std::fs::write(&file, "contenu").unwrap();
        let mut entry = exported("Cours : réseau", "texte");
        entry.sources = vec![
            ("notes.txt".into(), Some(file.clone())),
            ("notes.txt".into(), Some(file)),
            ("video.mov".into(), None),
        ];
        let files = unpack(&[entry]);
        std::fs::remove_dir_all(&folder).unwrap();
        let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "DBB/sources/Cours - réseau/notes.txt",
                "DBB/sources/Cours - réseau/notes (2).txt",
                "DBB/Cours - réseau.md",
            ]
        );
        assert_eq!(files[0].1, "contenu");
        assert!(files[2].1.ends_with(
            "\n\ntexte\n\n<!-- dbb:sources -->\n## Sources\n\n\
             - [notes.txt](<sources/Cours - réseau/notes.txt>)\n\
             - [notes.txt](<sources/Cours - réseau/notes (2).txt>)\n\
             - video.mov (pas sur cet ordinateur)\n"
        ));
    }

    #[test]
    fn a_date_that_zip_cannot_hold_is_left_out() {
        assert_eq!(zip_date(-1_000), DateTime::default());
    }
}
