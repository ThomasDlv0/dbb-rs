//! Les sources d'une fiche : des fichiers joints (PDF, images, documents…), rangés à côté de
//! la base dans `sources/<identifiant>/<nom du fichier>`.
//!
//! Chaque fichier garde son nom : c'est lui qu'on voit en l'ouvrant ou dans le Finder. S'il est
//! modifié avec une autre app, DBB le remarque et synchronise la nouvelle version.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

use dbb_store::{LocalFile, LocalSource, Store};
use dbb_types::{
    extension, launches_code, readable_size, t, tf, Source, SourceKind, SourceText, SyncSource,
    SOURCE_MAX_BYTES,
};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::office;
use crate::state::AppState;

/// Événement envoyé aux fenêtres quand les sources d'une fiche ont changé.
pub const SOURCES_EVENT: &str = "sources-changed";
const MAX_TEXT_CHARS: usize = 300_000;
/// Un dossier plus récent que ça peut appartenir à une source en cours d'ajout.
const CLEAN_AFTER: Duration = Duration::from_secs(10 * 60);

/// Le dossier des sources.
#[derive(Debug, Clone)]
pub struct SourceFiles {
    dir: PathBuf,
}

impl SourceFiles {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("sources"),
        }
    }

    pub fn of(app: &AppHandle) -> Self {
        Self::new(&app.state::<AppState>().data_dir)
    }

    /// Où se trouve (ou se trouvera) le fichier d'une source. Son identifiant a été vérifié à
    /// l'enregistrement : lettres, chiffres et tirets.
    pub fn path(&self, source: &SyncSource) -> PathBuf {
        self.dir.join(&source.id).join(safe_name(&source.name))
    }

    /// Écrit le fichier d'un coup : jamais à moitié, même si DBB s'arrête pendant.
    pub fn write(&self, id: &str, name: &str, bytes: &[u8]) -> io::Result<LocalFile> {
        let dir = self.dir.join(id);
        std::fs::create_dir_all(&dir)?;
        let temporary = dir.join(".en-cours");
        let path = dir.join(safe_name(name));
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(&temporary, &path)?;
        Ok(LocalFile {
            hash: content_hash(bytes),
            mtime: modified_at(&path)?,
        })
    }

    pub fn remove(&self, id: &str) {
        let _ = std::fs::remove_dir_all(self.dir.join(id));
    }

    /// Efface les fichiers des sources qui ne sont pas à garder.
    pub fn clean(&self, kept: &HashSet<&str>) {
        let Ok(directories) = std::fs::read_dir(&self.dir) else {
            return;
        };
        for directory in directories.flatten() {
            let old_enough = directory
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|at| at.elapsed().ok())
                .is_some_and(|age| age > CLEAN_AFTER);
            let name = directory.file_name();
            if old_enough && !kept.contains(name.to_string_lossy().as_ref()) {
                let _ = std::fs::remove_dir_all(directory.path());
            }
        }
    }

    /// Le fichier est-il sur cet ordinateur, dans sa dernière version ?
    pub fn is_here(&self, local: &LocalSource) -> bool {
        local.is_current() && self.path(&local.source).is_file()
    }

    fn view(&self, local: &LocalSource) -> Source {
        Source {
            id: local.source.id.clone(),
            name: safe_name(&local.source.name),
            size: local.source.size,
            here: self.is_here(local),
        }
    }
}

/// Empreinte SHA-256 d'un contenu, en hexadécimal.
pub fn content_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn modified_at(path: &Path) -> io::Result<i64> {
    let modified = std::fs::metadata(path)?.modified()?;
    Ok(modified
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0))
}

/// Un nom de fichier valable partout. Il a pu arriver d'un autre ordinateur : ni chemin, ni
/// caractère invisible ou qui inverse le sens de lecture (un programme pourrait se faire passer
/// pour un PDF), ni nom réservé par Windows.
pub fn safe_name(name: &str) -> String {
    const MAX_BYTES: usize = 180;
    let cleaned: String = name
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}' => '_',
            letter if letter.is_control() => '_',
            letter => letter,
        })
        .collect();
    let cleaned = cleaned
        .trim()
        .trim_start_matches('.')
        .trim_end_matches(['.', ' ']);
    let (stem, suffix) = match cleaned.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && extension.len() <= 16 => {
            (stem, format!(".{extension}"))
        }
        _ => (cleaned, String::new()),
    };
    let mut stem = stem.to_string();
    while stem.len() + suffix.len() > MAX_BYTES {
        stem.pop();
    }
    let reserved = {
        let upper = stem.to_uppercase();
        matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (upper.len() == 4
                && (upper.starts_with("COM") || upper.starts_with("LPT"))
                && upper.ends_with(|last: char| last.is_ascii_digit()))
    };
    if stem.is_empty() {
        stem = "source".into();
    } else if reserved {
        stem.insert(0, '_');
    }
    stem + &suffix
}

/// Joint un fichier à une fiche.
pub fn add(app: &AppHandle, entry_id: &str, name: &str, bytes: &[u8]) -> Result<Source, String> {
    let local = attach(&app.state::<AppState>(), entry_id, name, bytes)?;
    Ok(SourceFiles::of(app).view(&local))
}

fn attach(
    state: &AppState,
    entry_id: &str,
    name: &str,
    bytes: &[u8],
) -> Result<LocalSource, String> {
    let name = safe_name(name);
    if bytes.is_empty() {
        return Err(tf!("« {name} » est vide.", "“{name}” is empty.", name));
    }
    if bytes.len() as u64 > SOURCE_MAX_BYTES {
        return Err(tf!(
            "« {name} » est trop gros : {limit} au plus par fichier.",
            "“{name}” is too big: {limit} at most per file.",
            name,
            limit = readable_size(SOURCE_MAX_BYTES)
        ));
    }
    let files = SourceFiles::new(&state.data_dir);
    let id = dbb_store::new_id();
    let file = files.write(&id, &name, bytes).map_err(|err| {
        tf!(
            "Impossible de ranger « {name} » : {err}",
            "Couldn't store “{name}”: {err}",
            name,
            err
        )
    })?;
    let added = state.store().and_then(|store| {
        let source = store
            .add_source(&id, entry_id, &name, bytes.len() as u64, &file.hash)
            .and_then(|source| store.set_source_file(&id, &file).map(|()| source))
            .map_err(|err| err.to_string())?;
        Ok(LocalSource {
            source,
            file: Some(file),
        })
    });
    if added.is_err() {
        files.remove(&id);
    }
    added
}

/// Joint un fichier relu dans un export, sauf si la fiche l'a déjà. Renvoie vrai s'il manquait.
pub fn import(state: &AppState, entry_id: &str, name: &str, bytes: &[u8]) -> Result<bool, String> {
    let files = SourceFiles::new(&state.data_dir);
    let hash = content_hash(bytes);
    let sources = {
        let store = state.store()?;
        store.sources(entry_id).map_err(|err| err.to_string())?
    };
    let source = match sources.into_iter().find(|local| local.source.hash == hash) {
        Some(local) if files.is_here(&local) => return Ok(false),
        // Connue, mais son fichier était resté sur un autre ordinateur, ou a été effacé.
        Some(LocalSource { source, .. }) => {
            let written = files.write(&source.id, &source.name, bytes);
            let written = written.map_err(|err| err.to_string())?;
            state
                .store()?
                .set_source_file(&source.id, &written)
                .map_err(|err| err.to_string())?;
            source
        }
        None => attach(state, entry_id, name, bytes)?.source,
    };
    // L'archive vient peut-être de quelqu'un d'autre.
    mark_downloaded(&files.path(&source));
    Ok(true)
}

/// Les sources d'une fiche.
pub fn list(app: &AppHandle, entry_id: &str) -> Result<Vec<Source>, String> {
    let files = SourceFiles::of(app);
    let state = app.state::<AppState>();
    let read = || {
        let sources = state.store()?.sources(entry_id);
        sources.map_err(|err| err.to_string())
    };
    let mut sources = read()?;
    if notice_edits(state.store_lock(), &files, &sources)? {
        sources = read()?;
    }
    Ok(sources.iter().map(|local| files.view(local)).collect())
}

pub fn remove(app: &AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    state
        .store()?
        .remove_source(id)
        .map_err(|err| err.to_string())?;
    SourceFiles::of(app).remove(id);
    Ok(())
}

/// Une source dont le fichier est sur cet ordinateur.
fn local(app: &AppHandle, id: &str) -> Result<(SyncSource, PathBuf), String> {
    let files = SourceFiles::of(app);
    let local = app
        .state::<AppState>()
        .store()?
        .source(id)
        .map_err(|err| err.to_string())?
        .ok_or(t!(
            "Cette source n'existe plus.",
            "This source no longer exists."
        ))?;
    if !files.is_here(&local) {
        // Elle arrive peut-être : on redemande tout de suite.
        crate::sync::request(app);
        return Err(if local.source.size > dbb_types::SOURCE_SYNC_MAX_BYTES {
            t!(
                "Ce fichier est trop gros pour la synchronisation : il est resté sur l'ordinateur où il a été ajouté.",
                "This file is too big to sync: it stayed on the computer where it was added."
            ).into()
        } else {
            t!(
                "Ce fichier n'est pas encore arrivé sur cet ordinateur : réessaie dans un instant.",
                "This file hasn't reached this computer yet: try again in a moment."
            )
            .into()
        });
    }
    let path = files.path(&local.source);
    Ok((local.source, path))
}

/// Le contenu d'une source, pour montrer une image ou un PDF.
pub fn bytes(app: &AppHandle, id: &str) -> Result<Vec<u8>, String> {
    let (source, path) = local(app, id)?;
    std::fs::read(path).map_err(|err| {
        tf!(
            "Impossible de lire « {name} » : {err}",
            "Couldn't read “{name}”: {err}",
            name = source.name,
            err
        )
    })
}

/// Le texte d'une source, pour montrer un document ou un fichier texte.
pub fn text(app: &AppHandle, id: &str) -> Result<SourceText, String> {
    let (source, path) = local(app, id)?;
    let bytes = std::fs::read(path).map_err(|err| {
        tf!(
            "Impossible de lire « {name} » : {err}",
            "Couldn't read “{name}”: {err}",
            name = source.name,
            err
        )
    })?;
    let extension = extension(&source.name);
    match SourceKind::of(&source.name) {
        SourceKind::Document => Ok(SourceText {
            text: office::markdown(&extension, &bytes)?,
            markdown: true,
        }),
        SourceKind::Text => Ok(SourceText {
            text: decode(&bytes),
            markdown: matches!(extension.as_str(), "md" | "markdown"),
        }),
        _ => Err(t!(
            "Pas d'aperçu pour ce genre de fichier.",
            "No preview for this kind of file."
        )
        .into()),
    }
}

/// Texte en UTF-8, en UTF-16 (Bloc-notes de Windows) ou, à défaut, en Latin-1.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| read([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    };
    let text = match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.trim_start_matches('\u{feff}').to_string(),
            Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
        },
    };
    let text = text.replace("\r\n", "\n");
    match text.char_indices().nth(MAX_TEXT_CHARS) {
        Some((cut, _)) => tf!(
            "{text}\n\n[…] La suite est dans le fichier.",
            "{text}\n\n[…] The rest is in the file.",
            text = &text[..cut]
        ),
        None => text,
    }
}

/// Ouvre une source avec son app ; un programme est seulement montré dans son dossier.
pub fn open(app: &AppHandle, id: &str) -> Result<(), String> {
    let (source, path) = local(app, id)?;
    if launches_code(&source.name) {
        return reveal_path(app, &path);
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|_| {
            tf!(
                "Aucune app pour ouvrir « {name} » sur cet ordinateur.",
                "No app to open “{name}” on this computer.",
                name = source.name
            )
        })
}

/// Montre une source dans le Finder ou l'Explorateur.
pub fn reveal(app: &AppHandle, id: &str) -> Result<(), String> {
    let (_, path) = local(app, id)?;
    reveal_path(app, &path)
}

fn reveal_path(app: &AppHandle, path: &Path) -> Result<(), String> {
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|err| err.to_string())
}

/// Efface les fichiers des sources retirées et des fiches effacées. Ceux des fiches de la
/// corbeille restent : on peut encore les restaurer.
pub fn clean(app: &AppHandle) {
    let kept = match app.state::<AppState>().store() {
        Ok(store) => store.kept_sources(),
        Err(_) => return,
    };
    if let Ok(kept) = kept {
        let ids: HashSet<&str> = kept.iter().map(String::as_str).collect();
        SourceFiles::of(app).clean(&ids);
    }
}

/// Relit les fichiers modifiés ici avec une autre app (un Word enregistré, une image
/// retouchée) : leur nouvelle version devient celle de la source. Renvoie vrai si une source a
/// changé.
pub fn notice_edits(
    store: &Mutex<Store>,
    files: &SourceFiles,
    sources: &[LocalSource],
) -> Result<bool, String> {
    let mut changed = false;
    for local in sources {
        let Some(known) = &local.file else { continue };
        let path = files.path(&local.source);
        let Ok(mtime) = modified_at(&path) else {
            continue;
        };
        if mtime == known.mtime {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if bytes.is_empty() || bytes.len() as u64 > SOURCE_MAX_BYTES {
            continue;
        }
        let file = LocalFile {
            hash: content_hash(&bytes),
            mtime,
        };
        let store = store.lock().map_err(|_| {
            t!(
                "La base locale est bloquée : relance DBB.",
                "The local database is locked: restart DBB."
            )
            .to_string()
        })?;
        let saved = if file.hash == known.hash {
            store.set_source_file(&local.source.id, &file)
        } else {
            changed = true;
            store.source_edited(&local.source.id, bytes.len() as u64, &file)
        };
        saved.map_err(|err| err.to_string())?;
    }
    Ok(changed)
}

/// Un fichier arrivé d'un autre ordinateur ou d'un export garde la marque « téléchargé d'Internet » :
/// macOS et Windows le contrôlent avant qu'il puisse lancer quoi que ce soit.
pub fn mark_downloaded(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        let _ = std::process::Command::new("/usr/bin/xattr")
            .args(["-w", "com.apple.quarantine"])
            .arg(format!("0081;{now:08x};DBB;"))
            .arg(path)
            .status();
    }
    #[cfg(target_os = "windows")]
    {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_safe_on_every_system() {
        for (name, safe) in [
            ("cours réseau.pdf", "cours réseau.pdf"),
            ("../../.ssh/authorized_keys", "_.._.ssh_authorized_keys"),
            ("C:\\Windows\\x.dll", "C__Windows_x.dll"),
            ("facture\u{202e}fdp.exe", "facture_fdp.exe"),
            ("a\nb.txt", "a_b.txt"),
            (".pdf", "pdf"),
            ("  ", "source"),
            ("nul.txt", "_nul.txt"),
            ("COM1", "_COM1"),
            ("fin. ", "fin"),
        ] {
            assert_eq!(safe_name(name), safe, "{name:?}");
        }
        let long = safe_name(&format!("{}.docx", "é".repeat(300)));
        assert!(long.len() <= 180 && long.ends_with(".docx"));
        // Un nom sûr le reste.
        assert_eq!(safe_name(&long), long);
    }

    #[test]
    fn text_files_are_read_whatever_their_encoding() {
        assert_eq!(decode("\u{feff}été\r\nfin".as_bytes()), "été\nfin");
        assert_eq!(decode(&[0xff, 0xfe, 0xe9, 0, b't', 0]), "ét");
        assert_eq!(decode(&[0xe9, b't', 0xe9]), "été");
        assert!(decode("x".repeat(MAX_TEXT_CHARS + 1).as_bytes()).ends_with("dans le fichier."));
    }

    #[test]
    fn a_file_is_written_found_and_erased() {
        let root = std::env::temp_dir().join(format!("dbb-sources-{}", std::process::id()));
        let files = SourceFiles::new(&root);
        let file = files.write("abc", "cours.pdf", b"contenu").unwrap();
        assert_eq!(file.hash, content_hash(b"contenu"));
        let source = SyncSource {
            id: "abc".into(),
            entry_id: "fiche".into(),
            name: "cours.pdf".into(),
            size: 7,
            hash: file.hash.clone(),
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
        };
        mark_downloaded(&files.path(&source));
        assert_eq!(std::fs::read(files.path(&source)).unwrap(), b"contenu");
        // Trop récent pour être nettoyé : il est peut-être en cours d'ajout.
        files.clean(&HashSet::new());
        assert!(files.path(&source).is_file());
        files.remove("abc");
        assert!(!files.path(&source).exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
