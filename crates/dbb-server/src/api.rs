//! L'API HTTP du serveur, appelée par l'app de bureau.
//!
//! - `GET  /api/v1/info`   : vérifie qu'on parle à un serveur DBB.
//! - `POST /api/v1/login`  : connecte un ordinateur à un compte et lui donne un jeton.
//! - `POST /api/v1/logout` : déconnecte l'ordinateur (le jeton ne marche plus).
//! - `POST /api/v1/sync`   : échange les fiches modifiées.
//! - `POST /api/v1/favorites`: échange les étoiles des favoris.
//! - `POST /api/v1/sources`: échange les sources modifiées (nom, taille, empreinte).
//! - `PUT  /api/v1/files/{empreinte}` : reçoit le fichier d'une source.
//! - `GET  /api/v1/files/{empreinte}` : le renvoie à un autre ordinateur du compte.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use dbb_types::{
    is_content_hash, is_id, readable_size, ApiError, FavoritesRequest, FavoritesResponse,
    LoginRequest, LoginResponse, ServerInfo, SourcesRequest, SourcesResponse, SyncEntry,
    SyncFavorite, SyncRequest, SyncResponse, BODY_MAX_CHARS, SOURCE_SYNC_MAX_BYTES,
    SYNC_API_VERSION, SYNC_BATCH, TAGS_MAX, TAG_MAX_CHARS, TITLE_MAX_CHARS,
};
use sqlx::PgPool;

use crate::auth::{self, RateLimiter};
use crate::db::{self, Device};
use crate::files::{content_hash, FileStore};

/// Au-delà de 10 mots de passe faux en 15 minutes, une adresse ou un compte attend.
const MAX_LOGIN_FAILURES: u32 = 10;
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Taille maximale d'une requête (200 fiches).
const MAX_BODY_BYTES: usize = 32 * 1024 * 1024;
/// Place par défaut pour les fichiers d'un compte : 5 Go.
pub const DEFAULT_QUOTA_BYTES: u64 = 5 * 1024 * 1024 * 1024;

#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
    limiter: Arc<RateLimiter>,
    files: FileStore,
    quota: u64,
}

impl AppState {
    pub fn new(pool: PgPool, files: FileStore) -> Self {
        Self {
            pool,
            limiter: Arc::new(RateLimiter::new(MAX_LOGIN_FAILURES, LOGIN_WINDOW)),
            files,
            quota: DEFAULT_QUOTA_BYTES,
        }
    }

    /// Change la place accordée aux fichiers de chaque compte.
    pub fn with_quota(mut self, bytes: u64) -> Self {
        self.quota = bytes;
        self
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/info", get(info))
        .route("/api/v1/login", post(login))
        .route("/api/v1/logout", post(logout))
        .route("/api/v1/sync", post(sync))
        .route("/api/v1/favorites", post(sync_favorites))
        .route("/api/v1/sources", post(sync_sources))
        .route("/api/v1/files/{hash}", get(download_file).put(upload_file))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
}

// ---------------------------------------------------------------------------------------
// Erreurs
// ---------------------------------------------------------------------------------------

/// Une erreur renvoyée à l'app, avec un message en français.
#[derive(Debug)]
pub enum Failure {
    Unauthorized,
    WrongCredentials,
    TooManyAttempts,
    BadRequest(String),
    NotFound(&'static str),
    /// Plus de place pour les fichiers de ce compte.
    Full(String),
    Internal,
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Failure::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "Cet ordinateur n'est plus connecté : reconnecte-toi dans les Réglages.".into(),
            ),
            Failure::WrongCredentials => (
                StatusCode::UNAUTHORIZED,
                "Identifiant ou mot de passe incorrect.".into(),
            ),
            Failure::TooManyAttempts => (
                StatusCode::TOO_MANY_REQUESTS,
                "Trop d'essais ratés : réessaie dans un quart d'heure.".into(),
            ),
            Failure::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            Failure::NotFound(message) => (StatusCode::NOT_FOUND, message.into()),
            Failure::Full(message) => (StatusCode::INSUFFICIENT_STORAGE, message),
            Failure::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Erreur du serveur : réessaie dans un moment.".into(),
            ),
        };
        (status, Json(ApiError { error: message })).into_response()
    }
}

impl From<sqlx::Error> for Failure {
    fn from(err: sqlx::Error) -> Self {
        tracing::error!("base de données : {err}");
        Failure::Internal
    }
}

// ---------------------------------------------------------------------------------------
// Authentification
// ---------------------------------------------------------------------------------------

/// L'ordinateur qui appelle, reconnu grâce au jeton de l'en-tête `Authorization`.
impl FromRequestParts<AppState> for Device {
    type Rejection = Failure;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .ok_or(Failure::Unauthorized)?;
        db::find_device(&state.pool, &auth::token_hash(token))
            .await?
            .ok_or(Failure::Unauthorized)
    }
}

// ---------------------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------------------

async fn info() -> Json<ServerInfo> {
    Json(ServerInfo {
        name: "dbb".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        api: SYNC_API_VERSION,
    })
}

async fn login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(request): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, Failure> {
    // Derrière nginx, l'adresse du client est dans `X-Real-IP`.
    let ip = headers
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| peer.ip().to_string());
    let ip_key = format!("ip:{ip}");
    let username = auth::normalize_username(&request.username).unwrap_or_default();
    let user_key = format!("user:{username}");
    if state.limiter.is_blocked(&ip_key) || state.limiter.is_blocked(&user_key) {
        return Err(Failure::TooManyAttempts);
    }

    let user = if username.is_empty() {
        None
    } else {
        db::find_user(&state.pool, &username).await?
    };
    let (user_id, hash) = match user {
        Some((id, hash)) => (Some(id), Some(hash)),
        None => (None, None),
    };
    let password = request.password;
    let valid =
        tokio::task::spawn_blocking(move || auth::verify_password(&password, hash.as_deref()))
            .await
            .map_err(|_| Failure::Internal)?;
    let Some(user_id) = user_id.filter(|_| valid) else {
        state.limiter.record_failure(&ip_key);
        state.limiter.record_failure(&user_key);
        tracing::info!("connexion refusée pour « {username} » depuis {ip}");
        return Err(Failure::WrongCredentials);
    };
    state.limiter.reset(&user_key);

    let device: String = request.device.trim().chars().take(100).collect();
    let device = if device.is_empty() {
        "Ordinateur".to_string()
    } else {
        device
    };
    let token = auth::new_token();
    db::add_device(&state.pool, user_id, &auth::token_hash(&token), &device).await?;
    tracing::info!("« {username} » connecté depuis « {device} » ({ip})");
    Ok(Json(LoginResponse { token, username }))
}

async fn logout(State(state): State<AppState>, device: Device) -> Result<StatusCode, Failure> {
    db::remove_device(&state.pool, device).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn sync(
    State(state): State<AppState>,
    device: Device,
    Json(request): Json<SyncRequest>,
) -> Result<Json<SyncResponse>, Failure> {
    if request.changes.len() > SYNC_BATCH {
        return Err(Failure::BadRequest(format!(
            "Trop de fiches d'un coup : {SYNC_BATCH} au plus."
        )));
    }
    if let Some(problem) = request.changes.iter().find_map(invalid_entry) {
        return Err(Failure::BadRequest(problem));
    }
    let response = db::sync(&state.pool, device.user_id, &request).await?;
    Ok(Json(response))
}

async fn sync_favorites(
    State(state): State<AppState>,
    device: Device,
    Json(request): Json<FavoritesRequest>,
) -> Result<Json<FavoritesResponse>, Failure> {
    if request.changes.len() > SYNC_BATCH {
        return Err(Failure::BadRequest(format!(
            "Trop de favoris d'un coup : {SYNC_BATCH} au plus."
        )));
    }
    if !request.changes.iter().all(SyncFavorite::is_valid) {
        return Err(Failure::BadRequest("Favori invalide.".into()));
    }
    let response = db::sync_favorites(&state.pool, device.user_id, &request).await?;
    Ok(Json(response))
}

async fn sync_sources(
    State(state): State<AppState>,
    device: Device,
    Json(request): Json<SourcesRequest>,
) -> Result<Json<SourcesResponse>, Failure> {
    if request.changes.len() > SYNC_BATCH {
        return Err(Failure::BadRequest(format!(
            "Trop de sources d'un coup : {SYNC_BATCH} au plus."
        )));
    }
    if let Some(problem) = request.changes.iter().find_map(|source| source.problem()) {
        return Err(Failure::BadRequest(problem.into()));
    }
    let (response, useless) = db::sync_sources(&state.pool, device.user_id, &request).await?;
    state.files.remove(device.user_id, &useless).await;
    Ok(Json(response))
}

/// Reçoit le fichier d'une source. Le serveur ne garde que ce qu'une source du compte
/// attend, et vérifie que le contenu est bien celui annoncé.
async fn upload_file(
    State(state): State<AppState>,
    device: Device,
    Path(hash): Path<String>,
    body: Bytes,
) -> Result<StatusCode, Failure> {
    let user = device.user_id;
    if !is_content_hash(&hash) {
        return Err(Failure::BadRequest("Empreinte de fichier invalide.".into()));
    }
    let size = body.len() as u64;
    if size > SOURCE_SYNC_MAX_BYTES {
        return Err(Failure::BadRequest(format!(
            "Fichier trop gros : {} au plus.",
            readable_size(SOURCE_SYNC_MAX_BYTES)
        )));
    }
    if db::has_file(&state.pool, user, &hash).await? {
        return Ok(StatusCode::NO_CONTENT);
    }
    if !db::wants_file(&state.pool, user, &hash).await? {
        return Err(Failure::NotFound("Aucune source n'attend ce fichier."));
    }
    if db::file_bytes(&state.pool, user).await? + size > state.quota {
        return Err(Failure::Full(format!(
            "Plus de place pour tes sources sur le serveur ({} au plus).",
            readable_size(state.quota)
        )));
    }
    let content = body.clone();
    let actual = tokio::task::spawn_blocking(move || content_hash(&content))
        .await
        .map_err(|_| Failure::Internal)?;
    if actual != hash {
        return Err(Failure::BadRequest(
            "Fichier abîmé pendant l'envoi : il repartira au prochain échange.".into(),
        ));
    }
    state.files.write(user, &hash, &body).await.map_err(disk)?;
    db::record_file(&state.pool, user, &hash, size).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Renvoie le fichier d'une source à un ordinateur du même compte.
async fn download_file(
    State(state): State<AppState>,
    device: Device,
    Path(hash): Path<String>,
) -> Result<Response, Failure> {
    const ABSENT: Failure = Failure::NotFound("Ce fichier n'est pas encore sur le serveur.");
    if !is_content_hash(&hash) || !db::has_file(&state.pool, device.user_id, &hash).await? {
        return Err(ABSENT);
    }
    match state.files.read(device.user_id, &hash).await {
        Ok(bytes) => Ok((
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (header::CONTENT_DISPOSITION, "attachment"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CACHE_CONTROL, "private, no-store"),
            ],
            bytes,
        )
            .into_response()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            db::forget_file(&state.pool, device.user_id, &hash).await?;
            Err(ABSENT)
        }
        Err(err) => Err(disk(err)),
    }
}

fn disk(err: std::io::Error) -> Failure {
    tracing::error!("fichiers : {err}");
    Failure::Internal
}

/// Une fiche envoyée doit être raisonnable. L'app garde les autres chez elle (voir
/// `dbb_types::entry_problem`) : en refuser une, c'est refuser tout l'envoi.
fn invalid_entry(entry: &SyncEntry) -> Option<String> {
    if !is_id(&entry.id) {
        return Some("Fiche invalide : identifiant inattendu.".into());
    }
    if entry.title.chars().count() > TITLE_MAX_CHARS {
        return Some(format!("Fiche « {} » : titre trop long.", entry.id));
    }
    if entry.body.chars().count() > BODY_MAX_CHARS {
        return Some(format!(
            "Fiche « {} » : contenu trop long ({BODY_MAX_CHARS} caractères au plus).",
            entry.title
        ));
    }
    let too_long = |tag: &String| tag.chars().count() > TAG_MAX_CHARS;
    if entry.tags.len() > TAGS_MAX || entry.tags.iter().any(too_long) {
        return Some(format!("Fiche « {} » : trop de tags.", entry.title));
    }
    if entry.created_at < 0 || entry.updated_at < 0 {
        return Some(format!("Fiche « {} » : date invalide.", entry.title));
    }
    None
}
