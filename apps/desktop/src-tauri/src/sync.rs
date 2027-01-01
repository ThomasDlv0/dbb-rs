//! Synchronisation avec le serveur DBB.
//!
//! Une fois l'ordinateur connecté à un compte (Réglages → Synchro), chaque modification
//! part au serveur dans les secondes qui suivent, et les fiches modifiées sur les autres
//! ordinateurs arrivent ici : au démarrage, à l'ouverture de la barre de recherche et
//! toutes les cinq minutes. Sans connexion, DBB marche comme avant, hors ligne.
//!
//! Les étoiles des favoris s'échangent à part des fiches.
//!
//! Les sources des fiches suivent : d'abord leur nom, puis les fichiers (30 Mo au plus) que
//! le serveur ou cet ordinateur n'a pas encore.
//!
//! Le jeton de connexion est rangé dans le trousseau du système, jamais dans la base.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use dbb_store::Store;
use dbb_types::{
    cut, t, tf, ApiError, FavoritesRequest, FavoritesResponse, LoginRequest, LoginResponse,
    ServerInfo, SourcesRequest, SourcesResponse, SyncRequest, SyncResponse, SyncStatus,
    SOURCE_SYNC_MAX_BYTES, SYNC_API_VERSION, SYNC_BATCH,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::sources::{self, SourceFiles, SOURCES_EVENT};
use crate::state::AppState;
use crate::{secrets, server_messages, tray};

/// Réglages de la synchronisation (dans la base locale).
const SERVER_SETTING: &str = "sync_server";
const USERNAME_SETTING: &str = "sync_username";
/// Compte avec lequel cette base a été synchronisée : en changer renvoie tout.
const ACCOUNT_SETTING: &str = "sync_account";
const CURSOR_SETTING: &str = "sync_cursor";
/// Les sources et les favoris ont leur propre avancée : un DBB mis à jour les reçoit tous,
/// même s'il a déjà reçu les fiches.
const SOURCES_CURSOR_SETTING: &str = "sync_sources_cursor";
const FAVORITES_CURSOR_SETTING: &str = "sync_favorites_cursor";
const LAST_SYNC_SETTING: &str = "sync_last";
/// Synchronisation régulière, en plus de celles déclenchées par les modifications.
const INTERVAL: Duration = Duration::from_secs(5 * 60);
/// À l'ouverture de la barre de recherche, on récupère les nouveautés si la dernière
/// synchronisation date de plus d'une minute.
const STALE_AFTER_MS: i64 = 60_000;
/// Envois de suite, au plus, quand des fiches changent pendant l'échange.
const EXCHANGE_ROUNDS: usize = 3;
/// Un fichier de 30 Mo peut prendre plusieurs minutes sur une connexion lente.
const FILE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// Événements envoyés à l'interface.
pub const STATUS_EVENT: &str = "sync-status";
pub const ENTRIES_EVENT: &str = "entries-changed";

pub struct SyncState {
    wake: Mutex<Sender<()>>,
    status: Mutex<RunStatus>,
}

/// Ce qui n'est pas lu dans les réglages : l'échange en cours et la dernière erreur.
#[derive(Clone, Default)]
struct RunStatus {
    syncing: bool,
    error: Option<String>,
    sources_unsupported: bool,
    favorites_unsupported: bool,
}

impl SyncState {
    fn status(&self) -> MutexGuard<'_, RunStatus> {
        self.status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Lance la synchronisation en arrière-plan.
pub fn start(app: &AppHandle) {
    let (sender, receiver) = mpsc::channel();
    app.manage(SyncState {
        wake: Mutex::new(sender),
        status: Mutex::new(RunStatus::default()),
    });
    let app = app.clone();
    std::thread::spawn(move || run_loop(&app, &receiver));
}

fn run_loop(app: &AppHandle, wake: &Receiver<()>) {
    sources::clean(app);
    // Première synchronisation peu après le démarrage.
    let mut timeout = Duration::from_secs(3);
    loop {
        match wake.recv_timeout(timeout) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Plusieurs demandes rapprochées (plusieurs enregistrements) : un seul échange.
        std::thread::sleep(Duration::from_millis(500));
        while wake.try_recv().is_ok() {}
        timeout = INTERVAL;
        notice_outside_changes(app);
        empty_old_trash(app);
        if is_connected(app) {
            run_once(app);
        }
    }
}

/// Efface pour de bon les fiches supprimées depuis plus d'un mois, avec leurs fichiers.
fn empty_old_trash(app: &AppHandle) {
    let erased = match app.state::<AppState>().store() {
        Ok(store) => store.erase_old_trash().unwrap_or(0),
        Err(_) => 0,
    };
    if erased > 0 {
        let _ = app.emit(ENTRIES_EVENT, ());
        sources::clean(app);
    }
}

/// Demande une synchronisation dès que possible.
pub fn request(app: &AppHandle) {
    if let Some(state) = app.try_state::<SyncState>() {
        if let Ok(sender) = state.wake.lock() {
            let _ = sender.send(());
        }
    }
}

/// Une IA branchée sur DBB a peut-être écrit une fiche : elle le fait dans la base, sans passer par
/// l'app. Les fenêtres, le menu et le serveur l'apprennent ici.
pub fn notice_outside_changes(app: &AppHandle) {
    // Base occupée : on n'attend pas, la question sera reposée bientôt.
    let changed = match app.state::<AppState>().store_lock().try_lock() {
        Ok(store) => store.changed_outside(),
        Err(_) => false,
    };
    if changed {
        let _ = app.emit(ENTRIES_EVENT, ());
        tray::refresh(app);
        request(app);
    }
}

/// À l'ouverture de la barre de recherche : récupère les nouveautés si besoin.
pub fn request_if_stale(app: &AppHandle) {
    let last = setting(app, LAST_SYNC_SETTING)
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    if is_connected(app) && now_ms() - last > STALE_AFTER_MS {
        request(app);
    }
}

/// L'état de la synchronisation, pour les Réglages.
pub fn status(app: &AppHandle) -> SyncStatus {
    let run = app
        .try_state::<SyncState>()
        .map(|state| state.status().clone())
        .unwrap_or_default();
    let pending = app
        .state::<AppState>()
        .store()
        .ok()
        .and_then(|store| store.pending_count().ok())
        .unwrap_or(0);
    SyncStatus {
        server: setting(app, SERVER_SETTING),
        username: setting(app, USERNAME_SETTING),
        syncing: run.syncing,
        last_sync: setting(app, LAST_SYNC_SETTING).and_then(|value| value.parse().ok()),
        pending,
        error: run.error,
        sources_unsupported: run.sources_unsupported,
        favorites_unsupported: run.favorites_unsupported,
    }
}

fn is_connected(app: &AppHandle) -> bool {
    setting(app, USERNAME_SETTING).is_some() && setting(app, SERVER_SETTING).is_some()
}

fn notify(app: &AppHandle) {
    let _ = app.emit(STATUS_EVENT, status(app));
}

fn set_run_status(app: &AppHandle, syncing: bool, error: Option<String>) {
    if let Some(state) = app.try_state::<SyncState>() {
        let mut status = state.status();
        status.syncing = syncing;
        status.error = error;
    }
    notify(app);
}

fn run_once(app: &AppHandle) {
    set_run_status(app, true, None);
    let result = tauri::async_runtime::block_on(exchange(app));
    match result {
        Ok(outcome) => {
            set_setting(app, LAST_SYNC_SETTING, &now_ms().to_string());
            if outcome.entries_changed {
                let _ = app.emit(ENTRIES_EVENT, ());
                tray::refresh(app);
            }
            if outcome.sources_changed {
                let _ = app.emit(SOURCES_EVENT, ());
                sources::clean(app);
            }
            if let Some(state) = app.try_state::<SyncState>() {
                let mut status = state.status();
                status.sources_unsupported = outcome.sources_unsupported;
                status.favorites_unsupported = outcome.favorites_unsupported;
            }
            set_run_status(app, false, outcome.problem);
        }
        Err(SyncError::Disconnected(message)) => {
            // Jeton refusé (mot de passe changé, ordinateur déconnecté depuis le
            // serveur) : on oublie la connexion, les Réglages proposent de se reconnecter.
            forget_token();
            set_setting(app, USERNAME_SETTING, "");
            set_run_status(app, false, Some(message));
        }
        Err(SyncError::Failed(message)) => {
            #[cfg(debug_assertions)]
            eprintln!("[dbb] synchronisation impossible : {message}");
            set_run_status(app, false, Some(message));
        }
    }
}

/// Ce qu'un échange a changé sur cet ordinateur.
#[derive(Debug, Default, PartialEq, Eq)]
struct Outcome {
    /// Des fiches, ou leurs étoiles.
    entries_changed: bool,
    sources_changed: bool,
    /// Le serveur est trop ancien pour les sources, pour les favoris.
    sources_unsupported: bool,
    favorites_unsupported: bool,
    /// Un fichier ou une fiche n'est pas passé ; tout le reste est synchronisé.
    problem: Option<String>,
}

async fn exchange(app: &AppHandle) -> Result<Outcome, SyncError> {
    let server = setting(app, SERVER_SETTING).ok_or_else(not_connected)?;
    let token = token().ok_or_else(not_connected)?;
    let client = client()?;
    let state = app.state::<AppState>();
    let entries_changed = exchange_with(state.store_lock(), &client, &server, &token).await?;
    // Avant les sources, dont les fichiers peuvent prendre plusieurs minutes.
    let favorites = exchange_favorites(state.store_lock(), &client, &server, &token).await?;
    let mut outcome = exchange_sources(
        state.store_lock(),
        &SourceFiles::of(app),
        &client,
        &server,
        &token,
    )
    .await?;
    outcome.entries_changed = entries_changed || favorites == Some(true);
    outcome.favorites_unsupported = favorites.is_none();
    if outcome.problem.is_none() {
        outcome.problem = stuck(&*lock(state.store_lock())?)?;
    }
    Ok(outcome)
}

/// Ce qu'on dit d'une fiche que le serveur refuserait : son titre, pour la retrouver, et pourquoi.
fn stuck(store: &Store) -> Result<Option<String>, SyncError> {
    const SHOWN: usize = 60;
    let Some((entry, problem)) = store.stuck_entry()? else {
        return Ok(None);
    };
    let mut title = cut(&entry.title, SHOWN).to_string();
    if title.len() < entry.title.len() {
        title.push('…');
    }
    Ok(Some(tf!(
        "« {title} » reste sur cet ordinateur. {problem}",
        "“{title}” stays on this computer. {problem}",
        title,
        problem
    )))
}

/// Échange les étoiles des favoris. Renvoie vrai si certaines ont changé ici, ou `None` si le
/// serveur est trop ancien : elles attendent alors sur cet ordinateur.
async fn exchange_favorites(
    store: &Mutex<Store>,
    client: &reqwest::Client,
    server: &str,
    token: &str,
) -> Result<Option<bool>, SyncError> {
    let mut since = cursor(store, FAVORITES_CURSOR_SETTING)?;
    let mut changed = false;
    loop {
        let changes = lock(store)?.pending_favorites(SYNC_BATCH)?;
        let sent = changes.len();
        let request = FavoritesRequest { since, changes };
        let Some(response) =
            post_if_known::<_, FavoritesResponse>(client, server, "favorites", token, &request)
                .await?
        else {
            return Ok(None);
        };
        {
            let store = lock(store)?;
            store.mark_favorites_sent(&request.changes)?;
            for favorite in &response.favorites {
                changed |= store.apply_remote_favorite(favorite)?;
            }
            since = response.cursor;
            store.set_setting(FAVORITES_CURSOR_SETTING, &since.to_string())?;
        }
        if !response.has_more && sent < SYNC_BATCH {
            return Ok(Some(changed));
        }
    }
}

/// Échange les sources, puis leurs fichiers : envoie ceux que le serveur attend, et reçoit
/// ceux qui manquent ici. Un fichier refusé n'empêche pas les autres de passer.
async fn exchange_sources(
    store: &Mutex<Store>,
    files: &SourceFiles,
    client: &reqwest::Client,
    server: &str,
    token: &str,
) -> Result<Outcome, SyncError> {
    let mut outcome = Outcome::default();
    // Un document modifié ici avec son app part avec le reste.
    let live = lock(store)?.live_sources()?;
    outcome.sources_changed =
        sources::notice_edits(store, files, &live).map_err(SyncError::Failed)?;

    let mut since = cursor(store, SOURCES_CURSOR_SETTING)?;
    let missing = loop {
        let changes = lock(store)?.pending_sources(SYNC_BATCH)?;
        let sent = changes.len();
        let request = SourcesRequest { since, changes };
        let Some(response) =
            post_if_known::<_, SourcesResponse>(client, server, "sources", token, &request).await?
        else {
            outcome.sources_unsupported = true;
            return Ok(outcome);
        };
        {
            let store = lock(store)?;
            store.mark_sources_sent(&request.changes)?;
            for source in &response.sources {
                outcome.sources_changed |= store.apply_remote_source(source)?;
            }
            since = response.cursor;
            store.set_setting(SOURCES_CURSOR_SETTING, &since.to_string())?;
        }
        if !response.has_more && sent < SYNC_BATCH {
            break response.missing;
        }
    };

    let live = lock(store)?.live_sources()?;
    let small = |size: u64| size <= SOURCE_SYNC_MAX_BYTES;
    for hash in &missing {
        let here = live.iter().find(|local| {
            local.is_current() && local.source.hash == *hash && small(local.source.size)
        });
        let Some(Ok(bytes)) = here.map(|local| std::fs::read(files.path(&local.source))) else {
            // Un autre ordinateur l'enverra.
            continue;
        };
        let response = client
            .put(format!("{server}/api/v1/files/{hash}"))
            .bearer_auth(token)
            .timeout(FILE_TIMEOUT)
            .body(bytes)
            .send()
            .await
            .map_err(network_error)?;
        if let Err(err) = check(response).await {
            outcome.keep(err)?;
        }
    }
    for local in &live {
        let source = &local.source;
        if local.is_current() && files.path(source).is_file() || !small(source.size) {
            continue;
        }
        let response = client
            .get(format!("{server}/api/v1/files/{}", source.hash))
            .bearer_auth(token)
            .timeout(FILE_TIMEOUT)
            .send()
            .await
            .map_err(network_error)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            // L'ordinateur qui l'a ajouté ne l'a pas encore envoyé.
            continue;
        }
        let bytes = match check(response).await {
            Ok(response) => response.bytes().await.map_err(network_error)?,
            Err(err) => {
                outcome.keep(err)?;
                continue;
            }
        };
        if sources::content_hash(&bytes) != source.hash {
            outcome.problem = Some(tf!(
                "« {name} » est arrivé abîmé : il sera redemandé au prochain échange.",
                "“{name}” arrived damaged: it will be requested again at the next sync.",
                name = source.name
            ));
            continue;
        }
        let written = files
            .write(&source.id, &source.name, &bytes)
            .map_err(|err| {
                SyncError::Failed(tf!(
                    "Impossible de ranger un fichier : {err}",
                    "Couldn't store a file: {err}",
                    err
                ))
            })?;
        sources::mark_downloaded(&files.path(source));
        lock(store)?.set_source_file(&source.id, &written)?;
        outcome.sources_changed = true;
    }
    Ok(outcome)
}

impl Outcome {
    /// Retient un fichier refusé. Un ordinateur déconnecté arrête tout.
    fn keep(&mut self, err: SyncError) -> Result<(), SyncError> {
        match err {
            SyncError::Failed(message) => {
                self.problem = Some(message);
                Ok(())
            }
            disconnected => Err(disconnected),
        }
    }
}

/// Envoie les modifications locales et récupère celles du serveur, par lots. Renvoie
/// vrai si des fiches ont changé ici. La base n'est verrouillée qu'entre deux échanges
/// réseau, jamais pendant.
///
/// S'il y a quelque chose à envoyer, on reçoit d'abord : le serveur ne garde que la dernière
/// version d'une fiche, et c'est ici que deux modifications peuvent être réunies.
async fn exchange_with(
    store: &Mutex<Store>,
    client: &reqwest::Client,
    server: &str,
    token: &str,
) -> Result<bool, SyncError> {
    let mut since = cursor(store, CURSOR_SETTING)?;
    let mut changed = false;
    let mut waiting = lock(store)?.pending_count()?;
    let mut receiving = waiting > 0;
    let mut rounds = 0;
    loop {
        let changes = if receiving {
            Vec::new()
        } else {
            lock(store)?.pending_changes(SYNC_BATCH)?
        };
        let request = SyncRequest { since, changes };
        let response: SyncResponse =
            post(client, server, "/api/v1/sync", Some(token), &request).await?;
        let (pending, done) = {
            let store = lock(store)?;
            // Avant de tenir les nôtres pour reçues : si un autre ordinateur est passé entre les
            // deux échanges, sa version et la nôtre sont encore là toutes les deux.
            for entry in &response.entries {
                changed |= store.apply_remote(entry)?;
            }
            store.mark_sent(&request.changes)?;
            since = response.cursor;
            store.set_setting(CURSOR_SETTING, &since.to_string())?;
            // Une fiche que le serveur refuserait attend encore, mais il n'y a rien à envoyer.
            let done = store.pending_changes(1)?.is_empty();
            (store.pending_count()?, done)
        };
        if response.has_more {
            continue;
        }
        if receiving {
            receiving = false;
            continue;
        }
        // Le lot suivant, ou une fiche réunie ou modifiée pendant l'échange, part tout de suite. Pas
        // indéfiniment, si leur nombre ne baisse pas : ce qui resterait attendra le prochain.
        if pending >= waiting {
            rounds += 1;
        }
        waiting = pending;
        if done || rounds == EXCHANGE_ROUNDS {
            return Ok(changed);
        }
    }
}

fn lock(store: &Mutex<Store>) -> Result<MutexGuard<'_, Store>, SyncError> {
    store.lock().map_err(|_| {
        SyncError::Failed(
            t!(
                "La base locale est bloquée : relance DBB.",
                "The local database is locked: restart DBB."
            )
            .into(),
        )
    })
}

/// La dernière révision reçue du serveur, pour les fiches, les sources ou les favoris.
fn cursor(store: &Mutex<Store>, setting: &str) -> Result<i64, SyncError> {
    Ok(lock(store)?
        .setting(setting)?
        .and_then(|value| value.parse().ok())
        .unwrap_or(0))
}

/// Connecte cet ordinateur à un compte du serveur.
pub async fn login(
    app: &AppHandle,
    server: &str,
    username: &str,
    password: &str,
) -> Result<SyncStatus, String> {
    let server = normalize_server(server)?;
    if username.trim().is_empty() || password.is_empty() {
        return Err(t!(
            "Indique ton identifiant et ton mot de passe.",
            "Enter your username and password."
        )
        .into());
    }
    let client = client().map_err(String::from)?;
    let info: ServerInfo = get(&client, &server, "/api/v1/info").await.map_err(|_| {
        tf!(
            "Pas de serveur DBB à l'adresse {server}.",
            "No DBB server at {server}.",
            server
        )
    })?;
    if info.name != "dbb" {
        return Err(tf!(
            "Pas de serveur DBB à l'adresse {server}.",
            "No DBB server at {server}.",
            server
        ));
    }
    if info.api != SYNC_API_VERSION {
        return Err(tf!(
            "Le serveur (version {version}) n'est pas compatible avec cette version de DBB : mets à jour DBB ou le serveur.",
            "The server (version {version}) isn't compatible with this version of DBB: update DBB or the server.",
            version = info.version
        ));
    }
    let credentials = LoginRequest {
        username: username.trim().to_string(),
        password: password.to_string(),
        device: device_name(),
    };
    let response: LoginResponse = post(&client, &server, "/api/v1/login", None, &credentials)
        .await
        .map_err(String::from)?;

    secrets::set(secrets::SYNC_TOKEN, &response.token)?;
    // Autre compte ou autre serveur que la dernière fois : toutes les fiches de cet
    // ordinateur partent sur ce compte, et on reçoit tout le sien.
    let account = format!("{server}|{}", response.username);
    if setting(app, ACCOUNT_SETTING).as_deref() != Some(account.as_str()) {
        let state = app.state::<AppState>();
        let store = state.store()?;
        store.mark_all_pending().map_err(|err| err.to_string())?;
        for cursor in [
            CURSOR_SETTING,
            SOURCES_CURSOR_SETTING,
            FAVORITES_CURSOR_SETTING,
        ] {
            store
                .set_setting(cursor, "0")
                .map_err(|err| err.to_string())?;
        }
        store
            .set_setting(ACCOUNT_SETTING, &account)
            .map_err(|err| err.to_string())?;
    }
    set_setting(app, SERVER_SETTING, &server);
    set_setting(app, USERNAME_SETTING, &response.username);
    set_run_status(app, false, None);
    request(app);
    Ok(status(app))
}

/// Déconnecte cet ordinateur. Ses fiches restent ici.
pub async fn logout(app: &AppHandle) -> SyncStatus {
    if let (Some(server), Some(token), Ok(client)) =
        (setting(app, SERVER_SETTING), token(), client())
    {
        // Le serveur oublie ce jeton ; sans réseau, il expirera de lui-même côté app.
        let _ = client
            .post(format!("{server}/api/v1/logout"))
            .bearer_auth(&token)
            .timeout(Duration::from_secs(5))
            .send()
            .await;
    }
    forget_token();
    set_setting(app, USERNAME_SETTING, "");
    set_run_status(app, false, None);
    status(app)
}

// ---------------------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------------------

enum SyncError {
    /// Le serveur ne reconnaît plus cet ordinateur.
    Disconnected(String),
    Failed(String),
}

impl From<SyncError> for String {
    fn from(err: SyncError) -> Self {
        match err {
            SyncError::Disconnected(message) | SyncError::Failed(message) => message,
        }
    }
}

impl From<dbb_store::Error> for SyncError {
    fn from(err: dbb_store::Error) -> Self {
        SyncError::Failed(err.to_string())
    }
}

fn not_connected() -> SyncError {
    SyncError::Disconnected(
        t!(
            "Cet ordinateur n'est pas connecté au serveur.",
            "This computer isn't signed in to the server."
        )
        .into(),
    )
}

fn client() -> Result<reqwest::Client, SyncError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("DBB/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|err| SyncError::Failed(err.to_string()))
}

async fn get<R: DeserializeOwned>(
    client: &reqwest::Client,
    server: &str,
    path: &str,
) -> Result<R, SyncError> {
    let response = client
        .get(format!("{server}{path}"))
        .send()
        .await
        .map_err(network_error)?;
    read(response).await
}

async fn post<B: Serialize, R: DeserializeOwned>(
    client: &reqwest::Client,
    server: &str,
    path: &str,
    token: Option<&str>,
    body: &B,
) -> Result<R, SyncError> {
    let mut request = client.post(format!("{server}{path}")).json(body);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.map_err(network_error)?;
    read(response).await
}

/// Comme [`post`], mais `None` si le serveur, trop ancien, ne connaît pas cet échange.
async fn post_if_known<B: Serialize, R: DeserializeOwned>(
    client: &reqwest::Client,
    server: &str,
    name: &str,
    token: &str,
    body: &B,
) -> Result<Option<R>, SyncError> {
    let response = client
        .post(format!("{server}/api/v1/{name}"))
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .map_err(network_error)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    read(response).await.map(Some)
}

async fn read<R: DeserializeOwned>(response: reqwest::Response) -> Result<R, SyncError> {
    let text = check(response).await?.text().await.map_err(network_error)?;
    serde_json::from_str(&text).map_err(|_| {
        SyncError::Failed(
            t!(
                "Réponse inattendue du serveur.",
                "Unexpected response from the server."
            )
            .into(),
        )
    })
}

/// La réponse si le serveur a accepté, sinon son message d'erreur.
async fn check(response: reqwest::Response) -> Result<reqwest::Response, SyncError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let text = response.text().await.map_err(network_error)?;
    let message = serde_json::from_str::<ApiError>(&text)
        .map(|error| error.error)
        .unwrap_or_else(|_| {
            tf!(
                "Erreur du serveur (code {code}).",
                "Server error (code {code}).",
                code = status.as_u16()
            )
        });
    let disconnected =
        status == reqwest::StatusCode::UNAUTHORIZED && message.contains("reconnecte-toi");
    let message = server_messages::translated(message);
    if disconnected {
        Err(SyncError::Disconnected(message))
    } else {
        Err(SyncError::Failed(message))
    }
}

fn network_error(err: reqwest::Error) -> SyncError {
    SyncError::Failed(if err.is_timeout() {
        t!(
            "Le serveur met trop de temps à répondre.",
            "The server is taking too long to respond."
        )
        .into()
    } else {
        t!(
            "Serveur injoignable : vérifie ta connexion internet.",
            "Server unreachable: check your internet connection."
        )
        .into()
    })
}

/// `dbb.exemple.fr` devient `https://dbb.exemple.fr`. Le HTTPS est obligatoire, sauf pour
/// un serveur sur cet ordinateur (développement).
fn normalize_server(input: &str) -> Result<String, String> {
    let input = input.trim().trim_end_matches('/');
    if input.is_empty() {
        return Err(t!("Indique l'adresse du serveur.", "Enter the server address.").into());
    }
    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let url = reqwest::Url::parse(&with_scheme)
        .map_err(|_| t!("Adresse du serveur invalide.", "Invalid server address.").to_string())?;
    let host = url.host_str().unwrap_or_default();
    let local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        _ => {
            return Err(t!(
                "L'adresse du serveur doit commencer par https://.",
                "The server address must start with https://."
            )
            .into())
        }
    }
    if url.query().is_some() || url.fragment().is_some() || !url.username().is_empty() {
        return Err(t!("Adresse du serveur invalide.", "Invalid server address.").into());
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// Nom de l'ordinateur, affiché côté serveur pour reconnaître ses connexions.
fn device_name() -> String {
    let name = gethostname::gethostname()
        .to_string_lossy()
        .trim()
        .to_string();
    let name = name.strip_suffix(".local").unwrap_or(&name).to_string();
    if name.is_empty() {
        t!("Ordinateur", "Computer").into()
    } else {
        name
    }
}

// ---------------------------------------------------------------------------------------
// Trousseau et réglages
// ---------------------------------------------------------------------------------------

/// Le jeton de connexion au serveur, rangé avec les autres secrets de DBB.
fn token() -> Option<String> {
    secrets::get(secrets::SYNC_TOKEN).ok().flatten()
}

fn forget_token() {
    let _ = secrets::remove(secrets::SYNC_TOKEN);
}

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    app.state::<AppState>()
        .store()
        .ok()?
        .setting(key)
        .ok()
        .flatten()
        .filter(|value| !value.is_empty())
}

fn set_setting(app: &AppHandle, key: &str, value: &str) {
    if let Ok(store) = app.state::<AppState>().store() {
        let _ = store.set_setting(key, value);
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_addresses_use_https() {
        assert_eq!(
            normalize_server(" dbb.exemple.fr/ ").unwrap(),
            "https://dbb.exemple.fr"
        );
        assert_eq!(
            normalize_server("https://dbb.exemple.fr").unwrap(),
            "https://dbb.exemple.fr"
        );
        assert_eq!(
            normalize_server("http://127.0.0.1:8080").unwrap(),
            "http://127.0.0.1:8080"
        );
        assert!(normalize_server("http://dbb.exemple.fr").is_err());
        assert!(normalize_server("").is_err());
        assert!(normalize_server("https://dbb.exemple.fr/?x=1").is_err());
        assert!(normalize_server("https://moi@dbb.exemple.fr").is_err());
    }

    #[test]
    fn the_device_has_a_name() {
        assert!(!device_name().is_empty());
        assert!(!device_name().ends_with(".local"));
    }

    /// Le serveur répond en français, quelle que soit la langue de l'app : elle doit reconnaître
    /// un ordinateur déconnecté, et l'annoncer dans la sienne.
    #[test]
    fn a_disconnected_computer_is_told_in_the_language_of_the_app() {
        async fn refuse() -> (axum::http::StatusCode, axum::Json<ApiError>) {
            let error = "Cet ordinateur n'est plus connecté : reconnecte-toi dans les Réglages.";
            let answer = ApiError {
                error: error.into(),
            };
            (axum::http::StatusCode::UNAUTHORIZED, axum::Json(answer))
        }
        let ask = || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let server = format!("http://{}", listener.local_addr().unwrap());
                let app = axum::Router::new().fallback(refuse);
                tokio::spawn(async move { axum::serve(listener, app).await });
                let client = client().ok().unwrap();
                match get::<ServerInfo>(&client, &server, "/api/v1/info").await {
                    Err(SyncError::Disconnected(message)) => message,
                    _ => panic!("l'app ne se sait pas déconnectée"),
                }
            })
        };
        assert!(ask().contains("reconnecte-toi"));
        assert_eq!(
            dbb_types::with_lang(dbb_types::Lang::En, ask),
            "This computer is no longer signed in: sign in again in Settings."
        );
    }

    // -----------------------------------------------------------------------------------
    // De bout en bout : deux ordinateurs et un vrai serveur DBB, sur une base PostgreSQL
    // jetable (`DBB_TEST_DATABASE_URL`). Sans cette variable, le test est ignoré.
    // -----------------------------------------------------------------------------------

    use dbb_types::{EntryInput, EntryKind};

    const PASSWORD: &str = "mot de passe de test";

    /// Lance un serveur DBB sur un port libre, avec une base neuve et un compte.
    async fn start_server() -> Option<String> {
        use sqlx::Executor;

        let url = std::env::var("DBB_TEST_DATABASE_URL")
            .ok()
            .filter(|url| !url.is_empty())?;
        let name = format!("dbb_e2e_{}", unique());
        let admin = sqlx::PgPool::connect(&url).await.unwrap();
        admin
            .execute(format!("CREATE DATABASE {name}").as_str())
            .await
            .unwrap();
        let mut database = reqwest::Url::parse(&url).unwrap();
        database.set_path(&name);
        let pool = dbb_server::db::connect(database.as_str()).await.unwrap();
        dbb_server::db::migrate(&pool).await.unwrap();
        dbb_server::db::create_user(&pool, "thomas", &dbb_server::auth::hash_password(PASSWORD))
            .await
            .unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let files = dbb_server::files::FileStore::new(std::env::temp_dir().join(&name));
        let app = dbb_server::api::router(dbb_server::api::AppState::new(pool, files));
        tokio::spawn(async move {
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
            )
            .await
            .unwrap();
        });
        Some(format!("http://{address}"))
    }

    /// Les tests tournent en même temps : l'heure ne suffit pas à distinguer leurs noms.
    fn unique() -> String {
        dbb_store::new_id().replace('-', "")
    }

    /// Un ordinateur : sa base locale et son jeton.
    struct Computer {
        store: Mutex<Store>,
        token: String,
        files: SourceFiles,
        folder: std::path::PathBuf,
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    impl Computer {
        async fn connect(server: &str, name: &str) -> Self {
            let client = client().ok().unwrap();
            let credentials = LoginRequest {
                username: "thomas".into(),
                password: PASSWORD.into(),
                device: name.into(),
            };
            let response: LoginResponse =
                post(&client, server, "/api/v1/login", None, &credentials)
                    .await
                    .ok()
                    .unwrap();
            let folder = std::env::temp_dir().join(format!("dbb-{name}-{}", unique()));
            Self {
                store: Mutex::new(Store::open_in_memory().unwrap()),
                token: response.token,
                files: SourceFiles::new(&folder),
                folder,
            }
        }

        async fn sync_sources(&self, server: &str) -> Outcome {
            let client = client().ok().unwrap();
            exchange_sources(&self.store, &self.files, &client, server, &self.token)
                .await
                .ok()
                .expect("échange des sources")
        }

        /// Joint un fichier, comme l'app quand on le glisse sur une fiche.
        fn attach(&self, entry_id: &str, name: &str, content: &[u8]) -> String {
            let id = dbb_store::new_id();
            let file = self.files.write(&id, name, content).unwrap();
            let store = self.store.lock().unwrap();
            store
                .add_source(&id, entry_id, name, content.len() as u64, &file.hash)
                .unwrap();
            store.set_source_file(&id, &file).unwrap();
            id
        }

        /// Nom et contenu de chaque fichier d'une fiche ; `None` s'il n'est pas ici.
        fn sources(&self, entry_id: &str) -> Vec<(String, Option<Vec<u8>>)> {
            let sources = self.store.lock().unwrap().sources(entry_id).unwrap();
            sources
                .into_iter()
                .map(|local| {
                    let content = local
                        .is_current()
                        .then(|| std::fs::read(self.files.path(&local.source)).ok())
                        .flatten();
                    (local.source.name, content)
                })
                .collect()
        }

        async fn sync_favorites(&self, server: &str) -> Option<bool> {
            exchange_favorites(&self.store, &client().ok().unwrap(), server, &self.token)
                .await
                .ok()
                .expect("échange des favoris")
        }

        fn star(&self, id: &str, favorite: bool) {
            let store = self.store.lock().unwrap();
            store.set_favorite(id, favorite).unwrap();
        }

        fn favorites(&self) -> Vec<String> {
            let found = self.store.lock().unwrap().search_favorites("", 100);
            found.unwrap().into_iter().map(|hit| hit.title).collect()
        }

        async fn sync(&self, server: &str) -> bool {
            exchange_with(&self.store, &client().ok().unwrap(), server, &self.token)
                .await
                .ok()
                .expect("échange avec le serveur")
        }

        fn save(&self, id: Option<&str>, title: &str) -> String {
            self.store
                .lock()
                .unwrap()
                .save(EntryInput {
                    id: id.map(str::to_string),
                    kind: EntryKind::Fix,
                    title: title.into(),
                    body: format!("## Problème\n\n{title}"),
                    tags: vec!["test".into()],
                })
                .unwrap()
                .id
        }

        fn body(&self, id: &str) -> Option<String> {
            let entry = self.store.lock().unwrap().get(id).unwrap();
            entry.map(|entry| entry.body)
        }

        /// Ajoute une ligne à la fin d'une fiche.
        fn append(&self, id: &str, line: &str) {
            let store = self.store.lock().unwrap();
            let entry = store.get(id).unwrap().unwrap();
            store
                .save(EntryInput {
                    id: Some(entry.id),
                    kind: entry.kind,
                    title: entry.title,
                    body: format!("{}\n{line}", entry.body),
                    tags: entry.tags,
                })
                .unwrap();
        }

        fn titles(&self) -> Vec<String> {
            let mut titles: Vec<String> = self
                .store
                .lock()
                .unwrap()
                .search("", 100)
                .unwrap()
                .into_iter()
                .map(|hit| hit.title)
                .collect();
            titles.sort();
            titles
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn two_computers_stay_in_sync_through_a_real_server() {
        let Some(server) = start_server().await else {
            eprintln!("DBB_TEST_DATABASE_URL absent : test ignoré");
            return;
        };
        let mac = Computer::connect(&server, "Mac").await;
        let pc = Computer::connect(&server, "PC").await;

        // Le Mac a deux fiches ; le PC les reçoit.
        let nginx = mac.save(None, "Nginx ne démarre pas");
        let docker = mac.save(None, "Lister les conteneurs");
        assert!(!mac.sync(&server).await);
        assert!(pc.sync(&server).await);
        assert_eq!(
            pc.titles(),
            vec!["Lister les conteneurs", "Nginx ne démarre pas"]
        );
        assert_eq!(mac.store.lock().unwrap().pending_count().unwrap(), 0);
        assert_eq!(pc.store.lock().unwrap().pending_count().unwrap(), 0);

        // Le PC modifie l'une et supprime l'autre ; le Mac suit.
        std::thread::sleep(Duration::from_millis(5));
        pc.save(Some(&nginx), "Nginx : port 80 déjà utilisé");
        pc.store.lock().unwrap().delete(&docker).unwrap();
        pc.sync(&server).await;
        assert!(mac.sync(&server).await);
        assert_eq!(mac.titles(), vec!["Nginx : port 80 déjà utilisé"]);

        // La même ligne modifiée des deux côtés : la dernière modification gagne partout, et
        // l'autre reste dans une fiche à part.
        mac.save(Some(&nginx), "Version du Mac");
        std::thread::sleep(Duration::from_millis(5));
        pc.save(Some(&nginx), "Version du PC, plus récente");
        mac.sync(&server).await;
        pc.sync(&server).await;
        mac.sync(&server).await;
        let both = vec![
            "Version du Mac (autre version)",
            "Version du PC, plus récente",
        ];
        assert_eq!(mac.titles(), both);
        assert_eq!(pc.titles(), both);

        // Un troisième ordinateur reçoit tout l'état actuel, sans les fiches supprimées.
        let tower = Computer::connect(&server, "Tour").await;
        assert!(tower.sync(&server).await);
        assert_eq!(tower.titles(), both);
    }

    /// Le défaut d'avant : enregistrer une fiche restée ouverte effaçait ce que l'autre ordinateur
    /// y avait ajouté entre-temps.
    #[tokio::test(flavor = "multi_thread")]
    async fn additions_from_two_computers_end_up_in_the_same_entry() {
        let Some(server) = start_server().await else {
            eprintln!("DBB_TEST_DATABASE_URL absent : test ignoré");
            return;
        };
        let mac = Computer::connect(&server, "Mac").await;
        let pc = Computer::connect(&server, "PC").await;
        let id = mac.save(None, "Nginx");
        mac.sync(&server).await;
        pc.sync(&server).await;

        // Aucun des deux ne sait que l'autre écrit, quel que soit celui qui se synchronise d'abord.
        pc.append(&id, "ajout du PC");
        std::thread::sleep(Duration::from_millis(5));
        mac.append(&id, "ajout du Mac");
        pc.sync(&server).await;
        assert!(mac.sync(&server).await);
        pc.sync(&server).await;
        let expected = "## Problème\n\nNginx\najout du Mac\najout du PC";
        for computer in [&mac, &pc] {
            assert_eq!(computer.body(&id).as_deref(), Some(expected));
            assert_eq!(computer.titles(), vec!["Nginx"]);
            assert_eq!(computer.store.lock().unwrap().pending_count().unwrap(), 0);
        }

        // Supprimée sur le PC, restaurée sur le Mac depuis sa corbeille.
        pc.store.lock().unwrap().delete(&id).unwrap();
        pc.sync(&server).await;
        mac.sync(&server).await;
        assert!(mac.titles().is_empty());
        mac.store.lock().unwrap().restore(&id).unwrap();
        mac.sync(&server).await;
        pc.sync(&server).await;
        assert_eq!(pc.body(&id).as_deref(), Some(expected));

        // La corbeille vidée sur un ordinateur l'est partout, serveur compris.
        mac.store.lock().unwrap().delete(&id).unwrap();
        mac.sync(&server).await;
        pc.sync(&server).await;
        assert_eq!(pc.store.lock().unwrap().trash().unwrap().len(), 1);
        mac.store.lock().unwrap().empty_trash().unwrap();
        mac.sync(&server).await;
        pc.sync(&server).await;
        assert!(pc.store.lock().unwrap().trash().unwrap().is_empty());
        let tower = Computer::connect(&server, "Tour").await;
        tower.sync(&server).await;
        assert!(tower.titles().is_empty());
    }

    /// Plus de fiches que n'en porte un échange, des deux côtés à la fois.
    #[tokio::test(flavor = "multi_thread")]
    async fn many_entries_cross_in_several_batches() {
        let Some(server) = start_server().await else {
            eprintln!("DBB_TEST_DATABASE_URL absent : test ignoré");
            return;
        };
        let mac = Computer::connect(&server, "Mac").await;
        let pc = Computer::connect(&server, "PC").await;
        let count = SYNC_BATCH * 2 + 30;
        for number in 0..count {
            mac.save(None, &format!("Mac {number}"));
            pc.save(None, &format!("PC {number}"));
        }
        mac.sync(&server).await;
        pc.sync(&server).await;
        mac.sync(&server).await;
        for computer in [&mac, &pc] {
            let store = computer.store.lock().unwrap();
            assert_eq!(store.count().unwrap() as usize, count * 2);
            assert_eq!(store.pending_count().unwrap(), 0);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_entry_the_server_refuses_does_not_stop_the_others() {
        let Some(server) = start_server().await else {
            eprintln!("DBB_TEST_DATABASE_URL absent : test ignoré");
            return;
        };
        let mac = Computer::connect(&server, "Mac").await;
        let pc = Computer::connect(&server, "PC").await;
        let long = "Erreur interminable ".repeat(40);
        // L'app ne l'enregistre plus. Un DBB plus ancien l'a fait.
        mac.store
            .lock()
            .unwrap()
            .apply_remote(&dbb_types::SyncEntry {
                id: "longue".into(),
                kind: EntryKind::Fix,
                title: long.trim().into(),
                body: "texte".into(),
                tags: Vec::new(),
                created_at: 1,
                updated_at: 1,
                deleted_at: None,
            })
            .unwrap();
        mac.store.lock().unwrap().mark_all_pending().unwrap();
        mac.save(None, "Bonne");
        mac.sync(&server).await;
        pc.sync(&server).await;
        assert_eq!(pc.titles(), ["Bonne"]);
        let said = stuck(&mac.store.lock().unwrap()).ok().flatten().unwrap();
        assert!(
            said.starts_with("« Erreur interminable") && said.contains("… »"),
            "{said}"
        );
        assert!(said.contains("500"), "{said}");

        // Supprimée, elle ne gêne plus personne.
        mac.store.lock().unwrap().delete("longue").unwrap();
        mac.sync(&server).await;
        assert_eq!(mac.store.lock().unwrap().pending_count().unwrap(), 0);
        assert!(stuck(&mac.store.lock().unwrap()).ok().flatten().is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn favorites_follow_from_one_computer_to_another() {
        let Some(server) = start_server().await else {
            eprintln!("DBB_TEST_DATABASE_URL absent : test ignoré");
            return;
        };
        let mac = Computer::connect(&server, "Mac").await;
        let pc = Computer::connect(&server, "PC").await;
        let regedit = mac.save(None, "regedit");
        let taskmgr = mac.save(None, "taskmgr");
        mac.star(&regedit, true);
        mac.sync(&server).await;
        // Ce qu'on vient d'envoyer ne change rien ici.
        assert_eq!(mac.sync_favorites(&server).await, Some(false));

        // Le PC reçoit l'étoile, même si elle arrive avant la fiche.
        assert_eq!(pc.sync_favorites(&server).await, Some(true));
        assert!(pc.favorites().is_empty());
        pc.sync(&server).await;
        assert_eq!(pc.favorites(), vec!["regedit"]);
        assert_eq!(pc.sync_favorites(&server).await, Some(false));

        // Le PC la retire et en met une autre : le Mac suit, sans que ses fiches bougent.
        std::thread::sleep(Duration::from_millis(5));
        pc.star(&regedit, false);
        pc.star(&taskmgr, true);
        pc.sync_favorites(&server).await;
        let before = mac.store.lock().unwrap().search("", 10).unwrap();
        assert_eq!(mac.sync_favorites(&server).await, Some(true));
        assert_eq!(mac.favorites(), vec!["taskmgr"]);
        let after = mac.store.lock().unwrap().search("", 10).unwrap();
        let dates = |hits: &[dbb_types::SearchHit]| {
            hits.iter()
                .map(|hit| (hit.title.clone(), hit.updated_at))
                .collect::<Vec<_>>()
        };
        assert_eq!(dates(&before), dates(&after));

        // Un ordinateur ajouté plus tard reçoit les favoris du moment.
        let tower = Computer::connect(&server, "Tour").await;
        tower.sync(&server).await;
        tower.sync_favorites(&server).await;
        assert_eq!(tower.favorites(), vec!["taskmgr"]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn favorites_wait_for_a_server_that_knows_them() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let old_server = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, axum::Router::new()).await });

        let store = Mutex::new(Store::open_in_memory().unwrap());
        let entry = store
            .lock()
            .unwrap()
            .save(EntryInput {
                title: "regedit".into(),
                ..EntryInput::default()
            })
            .unwrap();
        store.lock().unwrap().set_favorite(&entry.id, true).unwrap();
        let client = client().ok().unwrap();
        let outcome = exchange_favorites(&store, &client, &old_server, "jeton").await;
        assert_eq!(outcome.ok().expect("pas une erreur"), None);
        // L'étoile reste ici, et partira quand le serveur sera à jour.
        let store = store.lock().unwrap();
        assert_eq!(store.search_favorites("", 10).unwrap().len(), 1);
        assert_eq!(store.pending_favorites(10).unwrap().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sources_follow_their_entry_from_one_computer_to_another() {
        let Some(server) = start_server().await else {
            eprintln!("DBB_TEST_DATABASE_URL absent : test ignoré");
            return;
        };
        let mac = Computer::connect(&server, "Mac").await;
        let pc = Computer::connect(&server, "PC").await;
        let entry = mac.save(None, "Cours réseau");
        let pdf = mac.attach(&entry, "cours.pdf", b"%PDF version 1");
        let image = mac.attach(&entry, "sch\u{e9}ma.png", b"image");
        mac.sync(&server).await;
        assert_eq!(mac.sync_sources(&server).await, Outcome::default());

        // Le PC reçoit les fichiers, avec leur nom et leur contenu.
        pc.sync(&server).await;
        assert!(pc.sync_sources(&server).await.sources_changed);
        assert_eq!(
            pc.sources(&entry),
            vec![
                ("cours.pdf".to_string(), Some(b"%PDF version 1".to_vec())),
                ("sch\u{e9}ma.png".to_string(), Some(b"image".to_vec())),
            ]
        );
        // Rien de neuf : rien ne bouge.
        assert_eq!(pc.sync_sources(&server).await, Outcome::default());

        // Le PC ouvre le PDF, l'annote et l'enregistre : le Mac reçoit la nouvelle version.
        std::thread::sleep(Duration::from_millis(20));
        let on_pc = pc.store.lock().unwrap().source(&pdf).unwrap().unwrap();
        std::fs::write(
            pc.files.path(&on_pc.source),
            b"%PDF version 2, annot\xc3\xa9e",
        )
        .unwrap();
        assert!(pc.sync_sources(&server).await.sources_changed);
        assert!(mac.sync_sources(&server).await.sources_changed);
        assert_eq!(
            mac.sources(&entry)[0].1.as_deref(),
            Some("%PDF version 2, annotée".as_bytes())
        );

        // Un fichier effacé par erreur dans le Finder revient.
        let on_mac = mac.store.lock().unwrap().source(&image).unwrap().unwrap();
        std::fs::remove_file(mac.files.path(&on_mac.source)).unwrap();
        mac.sync_sources(&server).await;
        assert_eq!(mac.sources(&entry)[1].1.as_deref(), Some(&b"image"[..]));

        // Trop gros pour le serveur : le PC voit son nom, pas son contenu.
        let big = vec![7u8; SOURCE_SYNC_MAX_BYTES as usize + 1];
        mac.attach(&entry, "video.mov", &big);
        assert_eq!(mac.sync_sources(&server).await.problem, None);
        pc.sync_sources(&server).await;
        assert_eq!(pc.sources(&entry)[2], ("video.mov".to_string(), None));

        // Retirée d'un côté, elle l'est de l'autre ; la fiche supprimée emporte le reste.
        mac.store.lock().unwrap().remove_source(&image).unwrap();
        mac.sync_sources(&server).await;
        pc.sync_sources(&server).await;
        assert_eq!(pc.sources(&entry).len(), 2);
        pc.store.lock().unwrap().delete(&entry).unwrap();
        pc.sync(&server).await;
        pc.sync_sources(&server).await;
        mac.sync(&server).await;
        mac.sync_sources(&server).await;
        assert!(mac.store.lock().unwrap().live_sources().unwrap().is_empty());

        // Un ordinateur ajouté plus tard ne reçoit rien de ce qui a été supprimé.
        let tower = Computer::connect(&server, "Tour").await;
        tower.sync(&server).await;
        tower.sync_sources(&server).await;
        assert!(tower
            .store
            .lock()
            .unwrap()
            .live_sources()
            .unwrap()
            .is_empty());
    }
}
