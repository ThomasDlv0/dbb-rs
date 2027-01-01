//! Les brouillons : le texte en cours d'écriture, gardé de côté au cas où DBB s'arrêterait d'un coup
//! (coupure de courant, ordinateur éteint, plantage).
//!
//! Rien ne se voit : la page envoie son texte ici pendant qu'on écrit, et il est oublié dès qu'on
//! l'enregistre ou qu'on l'abandonne. S'il en reste un au démarrage, sa fenêtre revient telle qu'on
//! l'avait laissée.
//!
//! Un fichier par fenêtre, à côté de la base plutôt que dedans : il est écrit jusque sur le disque,
//! ce que la base ne fait pas à chaque modification.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use dbb_types::Draft;
use tauri::{AppHandle, Manager};

use crate::state::AppState;
use crate::{unsaved, windows};

const FOLDER: &str = "brouillons";
/// Bien plus que de fiches qu'on écrit en même temps.
const MOST_REOPENED: usize = 10;

/// Un seul changement à la fois dans le dossier : un texte enregistré ne laisse pas derrière lui un
/// brouillon écrit au même moment.
#[derive(Default)]
pub struct Drafts(Mutex<()>);

fn lock(app: &AppHandle) -> MutexGuard<'_, ()> {
    app.state::<Drafts>()
        .inner()
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn folder(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().data_dir.join(FOLDER)
}

/// Garde le texte de cette fenêtre, sauf s'il vient d'être enregistré.
pub fn keep(app: &AppHandle, label: &str, draft: &Draft) -> io::Result<()> {
    let _lock = lock(app);
    if unsaved::is_unsaved(app, label) {
        write(&folder(app), label, draft)
    } else {
        Ok(())
    }
}

/// Le texte de cette fenêtre est enregistré, ou abandonné.
pub fn forget(app: &AppHandle, label: &str) {
    let _lock = lock(app);
    let _ = fs::remove_file(file(&folder(app), label));
    // En dernier : DBB n'attendait peut-être que ça pour quitter.
    unsaved::set(app, label, false);
}

/// Le brouillon de cette fenêtre, s'il en reste un.
pub fn read(app: &AppHandle, label: &str) -> Option<Draft> {
    read_from(&file(&folder(app), label))
}

/// Rouvre les fenêtres dont le texte n'avait pas été enregistré. Cachées, elles attendent le
/// raccourci, comme celles qu'il cache. Renvoie leur nombre.
pub fn reopen(app: &AppHandle, visible: bool) -> usize {
    let mut reopened = 0;
    for (label, draft) in all(&folder(app)).into_iter().take(MOST_REOPENED) {
        match windows::reopen_editor(app, &label, draft.entry.id, visible) {
            Ok(()) => reopened += 1,
            Err(err) => eprintln!("DBB : brouillon pas rouvert : {err}"),
        }
    }
    reopened
}

fn file(folder: &Path, label: &str) -> PathBuf {
    folder.join(format!("{label}.json"))
}

/// Écrit d'un coup, et jusque sur le disque : une coupure de courant laisse ce brouillon ou celui
/// d'avant, jamais une moitié.
fn write(folder: &Path, label: &str, draft: &Draft) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let path = file(folder, label);
    let unfinished = path.with_extension("en-cours");
    let mut target = File::create(&unfinished)?;
    target.write_all(&serde_json::to_vec(draft)?)?;
    target.sync_all()?;
    fs::rename(&unfinished, &path)?;
    // Le nouveau nom aussi doit être sur le disque. Windows ne l'ouvre pas comme un fichier.
    #[cfg(unix)]
    File::open(folder)?.sync_all()?;
    Ok(())
}

fn read_from(path: &Path) -> Option<Draft> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Tous les brouillons, avec la fenêtre de chacun.
fn all(folder: &Path) -> Vec<(String, Draft)> {
    let Ok(files) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut drafts: Vec<(String, Draft)> = files
        .flatten()
        .map(|file| file.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .filter_map(|path| {
            let label = path.file_stem()?.to_str()?.to_string();
            Some((label, read_from(&path)?))
        })
        .filter(|(label, _)| windows::is_editor_label(label))
        .collect();
    drafts.sort_by(|a, b| a.0.cmp(&b.0));
    drafts
}

#[cfg(test)]
mod tests {
    use dbb_types::EntryInput;

    use super::*;

    fn draft(title: &str) -> Draft {
        Draft {
            entry: EntryInput {
                title: title.into(),
                body: "texte\nen cours".into(),
                ..EntryInput::default()
            },
            base: None,
        }
    }

    #[test]
    fn a_draft_is_found_back_until_it_is_forgotten() {
        let folder = std::env::temp_dir().join(format!("dbb-brouillons-{}", dbb_store::new_id()));
        assert!(all(&folder).is_empty());
        write(&folder, "editor-new-12", &draft("Première")).unwrap();
        write(&folder, "editor-abc", &draft("Deuxième")).unwrap();
        // Le dernier texte remplace le précédent.
        write(&folder, "editor-new-12", &draft("Première, corrigée")).unwrap();
        let found = all(&folder);
        let titles: Vec<&str> = found
            .iter()
            .map(|(_, draft)| draft.entry.title.as_str())
            .collect();
        assert_eq!(titles, ["Deuxième", "Première, corrigée"]);
        assert_eq!(found[1].0, "editor-new-12");
        assert_eq!(
            read_from(&file(&folder, "editor-abc")),
            Some(draft("Deuxième"))
        );

        // Ni un fichier abîmé ou inachevé, ni celui d'une autre fenêtre, ne gênent les autres.
        fs::write(file(&folder, "editor-abime"), "{").unwrap();
        fs::write(folder.join("editor-x.en-cours"), "{}").unwrap();
        fs::write(
            file(&folder, "settings"),
            serde_json::to_vec(&draft("Non")).unwrap(),
        )
        .unwrap();
        assert_eq!(all(&folder).len(), 2);
        fs::remove_dir_all(&folder).unwrap();
    }
}
