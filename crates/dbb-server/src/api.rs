//! L'API HTTP du serveur, appelée par l'app de bureau.
//!
//! - `GET  /api/v1/info`   : vérifie qu'on parle à un serveur DBB.
//! - `POST /api/v1/login`  : connecte un ordinateur à un compte et lui donne un jeton.
//! - `POST /api/v1/logout` : déconnecte l'ordinateur (le jeton ne marche plus).
//! - `POST /api/v1/sync`   : échange les fiches modifiées.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use dbb_types::{
    ApiError, LoginRequest, LoginResponse, ServerInfo, SyncEntry, SyncRequest, SyncResponse,
    SYNC_API_VERSION, SYNC_BATCH,
};
use sqlx::PgPool;

use crate::auth::{self, RateLimiter};
use crate::db::{self, Device};

/// Au-delà de 10 mots de passe faux en 15 minutes, une adresse ou un compte attend.
const MAX_LOGIN_FAILURES: u32 = 10;
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Taille maximale d'une requête (200 fiches).
const MAX_BODY_BYTES: usize = 32 * 1024 * 1024;
const MAX_BODY_CHARS: usize = 1_000_000;
const MAX_TITLE_CHARS: usize = 500;

#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
    limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            limiter: Arc::new(RateLimiter::new(MAX_LOGIN_FAILURES, LOGIN_WINDOW)),
        }
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/info", get(info))
        .route("/api/v1/login", post(login))
        .route("/api/v1/logout", post(logout))
        .route("/api/v1/sync", post(sync))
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

/// Une fiche envoyée doit être raisonnable : l'app ne produit jamais le contraire.
fn invalid_entry(entry: &SyncEntry) -> Option<String> {
    let id_ok = (1..=64).contains(&entry.id.len())
        && entry
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !id_ok {
        return Some("Fiche invalide : identifiant inattendu.".into());
    }
    if entry.title.chars().count() > MAX_TITLE_CHARS {
        return Some(format!("Fiche « {} » : titre trop long.", entry.id));
    }
    if entry.body.chars().count() > MAX_BODY_CHARS {
        return Some(format!(
            "Fiche « {} » : contenu trop long ({MAX_BODY_CHARS} caractères au plus).",
            entry.title
        ));
    }
    if entry.tags.len() > 50 || entry.tags.iter().any(|tag| tag.chars().count() > 64) {
        return Some(format!("Fiche « {} » : trop de tags.", entry.title));
    }
    if entry.created_at < 0 || entry.updated_at < 0 {
        return Some(format!("Fiche « {} » : date invalide.", entry.title));
    }
    None
}
