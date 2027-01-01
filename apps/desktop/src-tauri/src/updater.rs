//! Mises à jour automatiques, publiées sur les releases GitHub du projet.
//!
//! DBB vérifie peu après le démarrage puis toutes les six heures s'il existe une version
//! plus récente. Si oui, une pastille orange apparaît sur son icône dans la barre des
//! menus, avec une entrée pour l'installer ; les Réglages montrent aussi l'état. Chaque
//! paquet est signé : l'app refuse une mise à jour dont la signature ne correspond pas à
//! la clé publique inscrite dans `tauri.conf.json`.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dbb_types::{t, tf, Leaving, UpdateStatus};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::tray::{self, UpdateBadge};
use crate::{unsaved, voice};

/// Première vérification peu après le démarrage, pour ne pas le ralentir.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
/// Une vérification réussie vaut pour six heures.
const CHECK_INTERVAL_MS: i64 = 6 * 60 * 60 * 1000;
/// La boucle se réveille toutes les dix minutes et regarde l'heure réelle : un ordinateur
/// en veille ne fait pas avancer les minuteries. Après un échec (pas de réseau), la
/// vérification est donc retentée dix minutes plus tard.
const TICK: Duration = Duration::from_secs(10 * 60);

/// L'état des mises à jour, partagé par la boucle de vérification, le menu et les Réglages.
#[derive(Default)]
pub struct Updates(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    status: UpdateStatus,
    /// La mise à jour trouvée, prête à être téléchargée.
    pending: Option<Update>,
}

impl Updates {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Lance les vérifications automatiques.
pub fn start(app: &AppHandle) {
    app.manage(Updates::default());
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK_DELAY);
        loop {
            if check_due(&app) {
                tauri::async_runtime::block_on(check(&app));
            }
            std::thread::sleep(TICK);
        }
    });
}

fn check_due(app: &AppHandle) -> bool {
    let updates = app.state::<Updates>();
    let inner = updates.lock();
    !inner.status.installing
        && inner
            .status
            .checked_at
            .is_none_or(|at| now_ms() - at >= CHECK_INTERVAL_MS)
}

/// L'état actuel, pour les Réglages.
pub fn status(app: &AppHandle) -> UpdateStatus {
    let mut status = app.state::<Updates>().lock().status.clone();
    status.current = app.package_info().version.to_string();
    status
}

/// Cherche une version plus récente et met à jour l'icône du menu.
pub async fn check(app: &AppHandle) -> UpdateStatus {
    {
        let updates = app.state::<Updates>();
        let mut inner = updates.lock();
        if inner.status.checking || inner.status.installing {
            drop(inner);
            return status(app);
        }
        inner.status.checking = true;
    }

    let result = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(err) => Err(err),
    };

    let available = {
        let updates = app.state::<Updates>();
        let mut inner = updates.lock();
        inner.status.checking = false;
        match result {
            Ok(update) => {
                inner.status.available = update.as_ref().map(|update| update.version.clone());
                inner.status.notes = update.as_ref().and_then(|update| update.body.clone());
                inner.status.error = None;
                inner.status.checked_at = Some(now_ms());
                inner.pending = update;
            }
            Err(err) => {
                eprintln!("DBB : vérification des mises à jour impossible : {err}");
                inner.status.error = Some(
                    t!(
                        "Impossible de vérifier les mises à jour : pas de connexion, ou GitHub ne \
                     répond pas. Nouvel essai dans quelques minutes.",
                        "Couldn't check for updates: no connection, or GitHub isn't \
                     responding. Trying again in a few minutes."
                    )
                    .to_string(),
                );
            }
        }
        inner.status.available.clone()
    };

    tray::show_update(app, UpdateBadge::from(available));
    status(app)
}

/// Ce que l'icône du menu doit montrer en ce moment.
pub fn badge(app: &AppHandle) -> UpdateBadge {
    let status = status(app);
    if status.installing {
        UpdateBadge::Installing(None)
    } else {
        UpdateBadge::from(status.available)
    }
}

/// Cherche de nouveau si la dernière vérification a échoué.
pub fn retry(app: &AppHandle) {
    if status(app).error.is_some() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { check(&app).await });
    }
}

/// Télécharge et installe la mise à jour trouvée, puis relance DBB. Ne revient qu'en cas
/// d'erreur, ou si une fiche pas encore enregistrée a fait préférer attendre.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let update = {
        let updates = app.state::<Updates>();
        let mut inner = updates.lock();
        if inner.status.installing {
            return Err(t!(
                "La mise à jour est déjà en cours d'installation.",
                "The update is already being installed."
            )
            .to_string());
        }
        let Some(update) = inner.pending.take() else {
            return Err(t!("Aucune mise à jour à installer.", "No update to install.").to_string());
        };
        inner.status.installing = true;
        inner.status.error = None;
        update
    };
    tray::show_update(app, UpdateBadge::Installing(None));

    let mut downloaded = 0u64;
    let mut shown = 0u64;
    let result = update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                if let Some(total) = total.filter(|total| *total > 0) {
                    // Le menu affiche l'avancement par paliers de 5 %.
                    let percent = (downloaded * 100 / total).min(100);
                    if percent >= shown + 5 {
                        shown = percent;
                        tray::show_update(app, UpdateBadge::Installing(Some(percent as u8)));
                    }
                }
            },
            || {},
        )
        .await;

    let problem = match result {
        // L'installer relance DBB, et on a pu écrire pendant le téléchargement.
        Ok(_) if !unsaved::settled(app, Leaving::Update).await => None,
        Ok(package) => {
            // Sous Windows, le fichier d'un programme en marche ne se remplace pas.
            voice::shut_down(app);
            match update.install(package) {
                // Sous Windows, l'installeur ferme DBB lui-même avant d'arriver ici.
                Ok(()) => app.restart(),
                Err(err) => Some(err),
            }
        }
        Err(err) => Some(err),
    };
    let message = problem.map(|err| {
        tf!(
            "L'installation de la mise à jour a échoué : {err}",
            "The update couldn't be installed: {err}",
            err
        )
    });
    unsaved::stay(app);
    let version = update.version.clone();
    {
        let updates = app.state::<Updates>();
        let mut inner = updates.lock();
        inner.status.installing = false;
        inner.status.error = message.clone();
        inner.pending = Some(update);
    }
    tray::show_update(app, UpdateBadge::Available(version));
    match message {
        Some(message) => {
            eprintln!("DBB : {message}");
            Err(message)
        }
        None => Err(t!(
            "Mise à jour en attente : une fiche n'est pas enregistrée.",
            "Update on hold: a note isn't saved."
        )
        .to_string()),
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}
