//! Synchronisation avec le serveur DBB.
//!
//! Une fois l'ordinateur connecté à un compte (Réglages → Fiches), chaque modification
//! part au serveur dans les secondes qui suivent, et les fiches modifiées sur les autres
//! ordinateurs arrivent ici : au démarrage, à l'ouverture de la barre de recherche et
//! toutes les cinq minutes. Sans connexion, DBB marche comme avant, hors ligne.
//!
//! Le jeton de connexion est rangé dans le trousseau du système, jamais dans la base.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use dbb_store::Store;
use dbb_types::{
    ApiError, LoginRequest, LoginResponse, ServerInfo, SyncRequest, SyncResponse, SyncStatus,
    SYNC_API_VERSION, SYNC_BATCH,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;
use crate::tray;

/// Le jeton est rangé dans le trousseau sous l'identifiant de l'app : une copie de test
/// (autre identifiant) ne touche jamais au jeton de la vraie.
const KEYRING_ACCOUNT: &str = "sync-token";
/// Réglages de la synchronisation (dans la base locale).
const SERVER_SETTING: &str = "sync_server";
const USERNAME_SETTING: &str = "sync_username";
/// Compte avec lequel cette base a été synchronisée : en changer renvoie tout.
const ACCOUNT_SETTING: &str = "sync_account";
const CURSOR_SETTING: &str = "sync_cursor";
const LAST_SYNC_SETTING: &str = "sync_last";
/// Synchronisation régulière, en plus de celles déclenchées par les modifications.
const INTERVAL: Duration = Duration::from_secs(5 * 60);
/// À l'ouverture de la barre de recherche, on récupère les nouveautés si la dernière
/// synchronisation date de plus d'une minute.
const STALE_AFTER_MS: i64 = 60_000;
/// Événements envoyés à l'interface.
pub const STATUS_EVENT: &str = "sync-status";
pub const ENTRIES_EVENT: &str = "entries-changed";

pub struct SyncState {
    wake: Mutex<Sender<()>>,
    status: Mutex<RunStatus>,
}

/// Ce qui n'est pas lu dans les réglages : l'échange en cours et la dernière erreur.
#[derive(Default)]
struct RunStatus {
    syncing: bool,
    error: Option<String>,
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
        if is_connected(app) {
            run_once(app);
        }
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
    let (syncing, error) = app
        .try_state::<SyncState>()
        .map(|state| {
            let status = state.status();
            (status.syncing, status.error.clone())
        })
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
        syncing,
        last_sync: setting(app, LAST_SYNC_SETTING).and_then(|value| value.parse().ok()),
        pending,
        error,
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
        Ok(changed) => {
            set_setting(app, LAST_SYNC_SETTING, &now_ms().to_string());
            if changed {
                let _ = app.emit(ENTRIES_EVENT, ());
                tray::refresh(app);
            }
            set_run_status(app, false, None);
        }
        Err(SyncError::Disconnected(message)) => {
            // Jeton refusé (mot de passe changé, ordinateur déconnecté depuis le
            // serveur) : on oublie la connexion, les Réglages proposent de se reconnecter.
            forget_token(app);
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

async fn exchange(app: &AppHandle) -> Result<bool, SyncError> {
    let server = setting(app, SERVER_SETTING).ok_or_else(not_connected)?;
    let token = token(app).ok_or_else(not_connected)?;
    let client = client()?;
    exchange_with(
        app.state::<AppState>().store_lock(),
        &client,
        &server,
        &token,
    )
    .await
}

/// Envoie les modifications locales et récupère celles du serveur, par lots. Renvoie
/// vrai si des fiches ont changé ici. La base n'est verrouillée qu'entre deux échanges
/// réseau, jamais pendant.
async fn exchange_with(
    store: &Mutex<Store>,
    client: &reqwest::Client,
    server: &str,
    token: &str,
) -> Result<bool, SyncError> {
    let mut since = lock(store)?
        .setting(CURSOR_SETTING)?
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    let mut changed = false;
    loop {
        let changes = lock(store)?.pending_changes(SYNC_BATCH)?;
        let sent = changes.len();
        let request = SyncRequest { since, changes };
        let response: SyncResponse =
            post(client, server, "/api/v1/sync", Some(token), &request).await?;
        {
            let store = lock(store)?;
            store.mark_sent(&request.changes)?;
            for entry in &response.entries {
                changed |= store.apply_remote(entry)?;
            }
            since = response.cursor;
            store.set_setting(CURSOR_SETTING, &since.to_string())?;
        }
        if !response.has_more && sent < SYNC_BATCH {
            return Ok(changed);
        }
    }
}

fn lock(store: &Mutex<Store>) -> Result<MutexGuard<'_, Store>, SyncError> {
    store
        .lock()
        .map_err(|_| SyncError::Failed("La base locale est bloquée : relance DBB.".into()))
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
        return Err("Indique ton identifiant et ton mot de passe.".into());
    }
    let client = client().map_err(String::from)?;
    let info: ServerInfo = get(&client, &server, "/api/v1/info")
        .await
        .map_err(|_| format!("Pas de serveur DBB à l'adresse {server}."))?;
    if info.name != "dbb" {
        return Err(format!("Pas de serveur DBB à l'adresse {server}."));
    }
    if info.api != SYNC_API_VERSION {
        return Err(format!(
            "Le serveur (version {}) n'est pas compatible avec cette version de DBB : mets à jour DBB ou le serveur.",
            info.version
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

    keyring_entry(app)?
        .set_password(&response.token)
        .map_err(|err| format!("Trousseau du système inaccessible : {err}"))?;
    // Autre compte ou autre serveur que la dernière fois : toutes les fiches de cet
    // ordinateur partent sur ce compte, et on reçoit tout le sien.
    let account = format!("{server}|{}", response.username);
    if setting(app, ACCOUNT_SETTING).as_deref() != Some(account.as_str()) {
        let state = app.state::<AppState>();
        let store = state.store()?;
        store.mark_all_pending().map_err(|err| err.to_string())?;
        store
            .set_setting(CURSOR_SETTING, "0")
            .map_err(|err| err.to_string())?;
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
        (setting(app, SERVER_SETTING), token(app), client())
    {
        // Le serveur oublie ce jeton ; sans réseau, il expirera de lui-même côté app.
        let _ = client
            .post(format!("{server}/api/v1/logout"))
            .bearer_auth(&token)
            .timeout(Duration::from_secs(5))
            .send()
            .await;
    }
    forget_token(app);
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
    SyncError::Disconnected("Cet ordinateur n'est pas connecté au serveur.".into())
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

async fn read<R: DeserializeOwned>(response: reqwest::Response) -> Result<R, SyncError> {
    let status = response.status();
    let text = response.text().await.map_err(network_error)?;
    if status.is_success() {
        return serde_json::from_str(&text)
            .map_err(|_| SyncError::Failed("Réponse inattendue du serveur.".into()));
    }
    let message = serde_json::from_str::<ApiError>(&text)
        .map(|error| error.error)
        .unwrap_or_else(|_| format!("Erreur du serveur (code {}).", status.as_u16()));
    if status == reqwest::StatusCode::UNAUTHORIZED && message.contains("reconnecte-toi") {
        Err(SyncError::Disconnected(message))
    } else {
        Err(SyncError::Failed(message))
    }
}

fn network_error(err: reqwest::Error) -> SyncError {
    SyncError::Failed(if err.is_timeout() {
        "Le serveur met trop de temps à répondre.".into()
    } else {
        "Serveur injoignable : vérifie ta connexion internet.".into()
    })
}

/// `dbb.exemple.fr` devient `https://dbb.exemple.fr`. Le HTTPS est obligatoire, sauf pour
/// un serveur sur cet ordinateur (développement).
fn normalize_server(input: &str) -> Result<String, String> {
    let input = input.trim().trim_end_matches('/');
    if input.is_empty() {
        return Err("Indique l'adresse du serveur.".into());
    }
    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let url = reqwest::Url::parse(&with_scheme)
        .map_err(|_| "Adresse du serveur invalide.".to_string())?;
    let host = url.host_str().unwrap_or_default();
    let local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        _ => return Err("L'adresse du serveur doit commencer par https://.".into()),
    }
    if url.query().is_some() || url.fragment().is_some() || !url.username().is_empty() {
        return Err("Adresse du serveur invalide.".into());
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
        "Ordinateur".into()
    } else {
        name
    }
}

// ---------------------------------------------------------------------------------------
// Trousseau et réglages
// ---------------------------------------------------------------------------------------

fn keyring_entry(app: &AppHandle) -> Result<keyring::Entry, String> {
    keyring::Entry::new(&app.config().identifier, KEYRING_ACCOUNT)
        .map_err(|err| format!("Trousseau du système inaccessible : {err}"))
}

fn token(app: &AppHandle) -> Option<String> {
    keyring_entry(app).ok()?.get_password().ok()
}

fn forget_token(app: &AppHandle) {
    if let Ok(entry) = keyring_entry(app) {
        let _ = entry.delete_credential();
    }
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
        let name = format!("dbb_e2e_{:016x}", rand_suffix());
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
        let app = dbb_server::api::router(dbb_server::api::AppState::new(pool));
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

    fn rand_suffix() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64
    }

    /// Un ordinateur : sa base locale et son jeton.
    struct Computer {
        store: Mutex<Store>,
        token: String,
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
            Self {
                store: Mutex::new(Store::open_in_memory().unwrap()),
                token: response.token,
            }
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

        // Modifiée des deux côtés : la dernière modification gagne partout.
        mac.save(Some(&nginx), "Version du Mac");
        std::thread::sleep(Duration::from_millis(5));
        pc.save(Some(&nginx), "Version du PC, plus récente");
        mac.sync(&server).await;
        pc.sync(&server).await;
        mac.sync(&server).await;
        assert_eq!(mac.titles(), vec!["Version du PC, plus récente"]);
        assert_eq!(pc.titles(), vec!["Version du PC, plus récente"]);

        // Un troisième ordinateur reçoit tout l'état actuel, sans les fiches supprimées.
        let tower = Computer::connect(&server, "Tour").await;
        assert!(tower.sync(&server).await);
        assert_eq!(tower.titles(), vec!["Version du PC, plus récente"]);
    }
}
