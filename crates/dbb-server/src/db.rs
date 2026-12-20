//! Base PostgreSQL du serveur : comptes, ordinateurs connectés, fiches, sources et favoris.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dbb_types::{
    normalize_tags, EntryKind, FavoritesRequest, FavoritesResponse, SourcesRequest,
    SourcesResponse, SyncEntry, SyncFavorite, SyncRequest, SyncResponse, SyncSource,
    SOURCE_SYNC_MAX_BYTES, SYNC_BATCH,
};
use sqlx::postgres::{PgConnection, PgPool, PgPoolOptions, PgRow};
use sqlx::Row;

/// Évolutions du schéma, appliquées une seule fois et dans l'ordre. Ne jamais modifier
/// une migration déjà déployée : en ajouter une nouvelle à la fin.
const MIGRATIONS: &[&str] = &[
    // 1 : comptes, ordinateurs connectés, fiches.
    r#"
    CREATE TABLE users (
        id            BIGSERIAL PRIMARY KEY,
        username      TEXT   NOT NULL UNIQUE,
        password_hash TEXT   NOT NULL,
        -- Dernière révision attribuée aux fiches du compte : chaque modification
        -- reçue prend la suivante, ce qui permet à chaque ordinateur de demander
        -- « ce qui a changé depuis la révision N ».
        revision      BIGINT NOT NULL DEFAULT 0,
        created_at    BIGINT NOT NULL
    );

    CREATE TABLE devices (
        id           BIGSERIAL PRIMARY KEY,
        user_id      BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
        -- Empreinte SHA-256 du jeton : le jeton lui-même n'est jamais stocké.
        token_hash   TEXT   NOT NULL UNIQUE,
        name         TEXT   NOT NULL,
        created_at   BIGINT NOT NULL,
        last_seen_at BIGINT NOT NULL
    );

    CREATE TABLE entries (
        user_id    BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
        id         TEXT   NOT NULL,
        kind       TEXT   NOT NULL,
        title      TEXT   NOT NULL,
        body       TEXT   NOT NULL,
        tags       TEXT[] NOT NULL,
        created_at BIGINT NOT NULL,
        updated_at BIGINT NOT NULL,
        -- Suppression : la fiche reste, pour que les autres ordinateurs la suppriment.
        deleted_at BIGINT,
        revision   BIGINT NOT NULL,
        PRIMARY KEY (user_id, id)
    );

    CREATE INDEX entries_by_revision ON entries (user_id, revision);
    "#,
    // 2 : sources des fiches, et les fichiers déjà reçus (leur contenu est sur le disque).
    r#"
    CREATE TABLE sources (
        user_id    BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
        id         TEXT   NOT NULL,
        entry_id   TEXT   NOT NULL,
        name       TEXT   NOT NULL,
        size       BIGINT NOT NULL,
        -- Empreinte SHA-256 du contenu.
        hash       TEXT   NOT NULL,
        created_at BIGINT NOT NULL,
        updated_at BIGINT NOT NULL,
        deleted_at BIGINT,
        revision   BIGINT NOT NULL,
        PRIMARY KEY (user_id, id)
    );

    CREATE INDEX sources_by_revision ON sources (user_id, revision);
    CREATE INDEX sources_by_hash ON sources (user_id, hash);

    CREATE TABLE files (
        user_id    BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
        hash       TEXT   NOT NULL,
        size       BIGINT NOT NULL,
        created_at BIGINT NOT NULL,
        PRIMARY KEY (user_id, hash)
    );
    "#,
    // 3 : favoris. À part des fiches, que les DBB plus anciens échangent sans les connaître.
    r#"
    CREATE TABLE favorites (
        user_id    BIGINT  NOT NULL REFERENCES users (id) ON DELETE CASCADE,
        entry_id   TEXT    NOT NULL,
        -- Faux si l'étoile a été retirée : les autres ordinateurs doivent l'apprendre.
        favorite   BOOLEAN NOT NULL,
        updated_at BIGINT  NOT NULL,
        revision   BIGINT  NOT NULL,
        PRIMARY KEY (user_id, entry_id)
    );

    CREATE INDEX favorites_by_revision ON favorites (user_id, revision);
    "#,
];

/// Se connecte à PostgreSQL. Au démarrage des conteneurs, la base peut mettre quelques
/// secondes à accepter les connexions : on réessaie pendant une minute.
pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    let mut attempt = 0;
    loop {
        let result = PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(10))
            .connect(url)
            .await;
        match result {
            Ok(pool) => return Ok(pool),
            Err(err) if attempt < 30 => {
                attempt += 1;
                tracing::warn!("PostgreSQL ne répond pas encore ({err}), nouvel essai…");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(err) => return Err(err),
        }
    }
}

/// Applique les migrations manquantes, une instance du serveur à la fois.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(2026121501)")
        .execute(&mut *tx)
        .await?;
    sqlx::raw_sql("CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL)")
        .execute(&mut *tx)
        .await?;
    let applied: Option<i32> = sqlx::query_scalar("SELECT max(version) FROM schema_version")
        .fetch_one(&mut *tx)
        .await?;
    let applied = applied.unwrap_or(0).max(0) as usize;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
        sqlx::raw_sql(sql).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO schema_version (version) VALUES ($1)")
            .bind((index + 1) as i32)
            .execute(&mut *tx)
            .await?;
        tracing::info!("base mise à jour : migration {}", index + 1);
    }
    tx.commit().await
}

// ---------------------------------------------------------------------------------------
// Comptes
// ---------------------------------------------------------------------------------------

/// Un compte, pour `dbb-server user list`.
pub struct UserSummary {
    pub username: String,
    pub created_at: i64,
    pub entries: i64,
    /// Fichiers gardés pour ses sources, et leur taille en octets.
    pub files: i64,
    pub file_bytes: i64,
    pub devices: i64,
    pub last_seen_at: Option<i64>,
}

/// Crée un compte. Renvoie faux si l'identifiant est déjà pris.
pub async fn create_user(
    pool: &PgPool,
    username: &str,
    password_hash: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO users (username, password_hash, created_at) VALUES ($1, $2, $3)
         ON CONFLICT (username) DO NOTHING",
    )
    .bind(username)
    .bind(password_hash)
    .bind(now_ms())
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Change le mot de passe et déconnecte tous les ordinateurs du compte. Renvoie faux si
/// le compte n'existe pas.
pub async fn set_password(
    pool: &PgPool,
    username: &str,
    password_hash: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let user_id: Option<i64> =
        sqlx::query_scalar("UPDATE users SET password_hash = $2 WHERE username = $1 RETURNING id")
            .bind(username)
            .bind(password_hash)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(user_id) = user_id else {
        return Ok(false);
    };
    sqlx::query("DELETE FROM devices WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

/// Supprime un compte avec ses fiches. Renvoie faux s'il n'existe pas.
pub async fn delete_user(pool: &PgPool, username: &str) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM users WHERE username = $1")
        .bind(username)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn list_users(pool: &PgPool) -> Result<Vec<UserSummary>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT u.username, u.created_at,
                (SELECT count(*) FROM entries e WHERE e.user_id = u.id AND e.deleted_at IS NULL),
                (SELECT count(*) FROM devices d WHERE d.user_id = u.id),
                (SELECT max(d.last_seen_at) FROM devices d WHERE d.user_id = u.id),
                (SELECT count(*) FROM files f WHERE f.user_id = u.id),
                (SELECT coalesce(sum(f.size), 0)::BIGINT FROM files f WHERE f.user_id = u.id)
         FROM users u
         ORDER BY u.username",
    )
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(UserSummary {
                username: row.try_get(0)?,
                created_at: row.try_get(1)?,
                entries: row.try_get(2)?,
                devices: row.try_get(3)?,
                last_seen_at: row.try_get(4)?,
                files: row.try_get(5)?,
                file_bytes: row.try_get(6)?,
            })
        })
        .collect()
}

/// Identifiant et empreinte du mot de passe d'un compte.
pub async fn find_user(
    pool: &PgPool,
    username: &str,
) -> Result<Option<(i64, String)>, sqlx::Error> {
    sqlx::query_as("SELECT id, password_hash FROM users WHERE username = $1")
        .bind(username)
        .fetch_optional(pool)
        .await
}

// ---------------------------------------------------------------------------------------
// Ordinateurs connectés
// ---------------------------------------------------------------------------------------

/// Un ordinateur connecté à un compte, retrouvé grâce à son jeton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Device {
    pub id: i64,
    pub user_id: i64,
}

pub async fn add_device(
    pool: &PgPool,
    user_id: i64,
    token_hash: &str,
    name: &str,
) -> Result<(), sqlx::Error> {
    let now = now_ms();
    sqlx::query(
        "INSERT INTO devices (user_id, token_hash, name, created_at, last_seen_at)
         VALUES ($1, $2, $3, $4, $4)",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(name)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Retrouve l'ordinateur d'après l'empreinte de son jeton, et note sa visite (au plus une
/// fois par heure, pour ne pas écrire à chaque échange).
pub async fn find_device(pool: &PgPool, token_hash: &str) -> Result<Option<Device>, sqlx::Error> {
    let row: Option<(i64, i64, i64)> =
        sqlx::query_as("SELECT id, user_id, last_seen_at FROM devices WHERE token_hash = $1")
            .bind(token_hash)
            .fetch_optional(pool)
            .await?;
    let Some((id, user_id, last_seen_at)) = row else {
        return Ok(None);
    };
    let now = now_ms();
    if now - last_seen_at > 3_600_000 {
        sqlx::query("UPDATE devices SET last_seen_at = $2 WHERE id = $1")
            .bind(id)
            .bind(now)
            .execute(pool)
            .await?;
    }
    Ok(Some(Device { id, user_id }))
}

pub async fn remove_device(pool: &PgPool, device: Device) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM devices WHERE id = $1")
        .bind(device.id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------
// Synchronisation
// ---------------------------------------------------------------------------------------

/// Verrouille le compte le temps d'un échange et renvoie sa dernière révision. Ses échanges
/// passent l'un après l'autre, si bien que les révisions deviennent visibles dans l'ordre où
/// elles sont attribuées, et qu'aucun ordinateur ne peut en manquer une.
async fn lock_account(tx: &mut PgConnection, user_id: i64) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT revision FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(tx)
        .await
}

async fn save_revision(
    tx: &mut PgConnection,
    user_id: i64,
    revision: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET revision = $2 WHERE id = $1")
        .bind(user_id)
        .bind(revision)
        .execute(tx)
        .await?;
    Ok(())
}

/// D'où reprendre. Un ordinateur « en avance » sur le serveur (base restaurée depuis une
/// sauvegarde) reprend tout depuis le début.
fn resume_from(since: i64, revision: i64) -> i64 {
    if since > revision {
        0
    } else {
        since.max(0)
    }
}

/// Les lignes à renvoyer, où reprendre au prochain échange, et s'il en reste : la requête en
/// demande une de plus que [`SYNC_BATCH`] pour le savoir.
fn page(rows: &[PgRow], revision: i64) -> Result<(&[PgRow], i64, bool), sqlx::Error> {
    let has_more = rows.len() > SYNC_BATCH;
    let rows = &rows[..rows.len().min(SYNC_BATCH)];
    let cursor = match rows.last() {
        Some(last) if has_more => last.try_get("revision")?,
        _ => revision,
    };
    Ok((rows, cursor, has_more))
}

/// Enregistre les fiches envoyées (la plus récente gagne), puis renvoie celles modifiées
/// depuis la révision `since`.
pub async fn sync(
    pool: &PgPool,
    user_id: i64,
    request: &SyncRequest,
) -> Result<SyncResponse, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let start = lock_account(&mut tx, user_id).await?;
    let mut revision = start;

    for change in &request.changes {
        let next = revision + 1;
        let stored = sqlx::query(
            "INSERT INTO entries
                (user_id, id, kind, title, body, tags, created_at, updated_at, deleted_at, revision)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (user_id, id) DO UPDATE SET
                kind = EXCLUDED.kind,
                title = EXCLUDED.title,
                body = EXCLUDED.body,
                tags = EXCLUDED.tags,
                created_at = EXCLUDED.created_at,
                updated_at = EXCLUDED.updated_at,
                deleted_at = EXCLUDED.deleted_at,
                revision = EXCLUDED.revision
             WHERE entries.updated_at < EXCLUDED.updated_at",
        )
        .bind(user_id)
        .bind(&change.id)
        .bind(change.kind.as_str())
        .bind(&change.title)
        .bind(&change.body)
        .bind(normalize_tags(&change.tags))
        .bind(change.created_at)
        .bind(change.updated_at)
        .bind(change.deleted_at)
        .bind(next)
        .execute(&mut *tx)
        .await?;
        // Une version plus ancienne que celle du serveur est ignorée : l'ordinateur
        // recevra la version du serveur dans la réponse.
        if stored.rows_affected() > 0 {
            revision = next;
        }
    }
    if revision != start {
        save_revision(&mut tx, user_id, revision).await?;
    }

    let since = resume_from(request.since, revision);
    let rows = sqlx::query(
        "SELECT id, kind, title, body, tags, created_at, updated_at, deleted_at, revision
         FROM entries
         WHERE user_id = $1 AND revision > $2
         ORDER BY revision
         LIMIT $3",
    )
    .bind(user_id)
    .bind(since)
    .bind(SYNC_BATCH as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let (rows, cursor, has_more) = page(&rows, revision)?;
    let entries = rows.iter().map(entry_from_row).collect::<Result<_, _>>()?;
    Ok(SyncResponse {
        entries,
        cursor,
        has_more,
    })
}

fn entry_from_row(row: &PgRow) -> Result<SyncEntry, sqlx::Error> {
    let kind: String = row.try_get("kind")?;
    Ok(SyncEntry {
        id: row.try_get("id")?,
        kind: EntryKind::parse(&kind).unwrap_or_default(),
        title: row.try_get("title")?,
        body: row.try_get("body")?,
        tags: row.try_get("tags")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        deleted_at: row.try_get("deleted_at")?,
    })
}

/// Enregistre les sources envoyées (la plus récente gagne), puis renvoie celles modifiées
/// depuis la révision `since` et les fichiers qui manquent au serveur. Renvoie aussi les
/// empreintes des fichiers devenus inutiles, à effacer du disque.
pub async fn sync_sources(
    pool: &PgPool,
    user_id: i64,
    request: &SourcesRequest,
) -> Result<(SourcesResponse, Vec<String>), sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Même compteur de révisions que les fiches.
    let start = lock_account(&mut tx, user_id).await?;
    let mut revision = start;
    for change in &request.changes {
        let next = revision + 1;
        let stored = sqlx::query(
            "INSERT INTO sources
                (user_id, id, entry_id, name, size, hash, created_at, updated_at, deleted_at,
                 revision)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (user_id, id) DO UPDATE SET
                entry_id = EXCLUDED.entry_id,
                name = EXCLUDED.name,
                size = EXCLUDED.size,
                hash = EXCLUDED.hash,
                created_at = EXCLUDED.created_at,
                updated_at = EXCLUDED.updated_at,
                deleted_at = EXCLUDED.deleted_at,
                revision = EXCLUDED.revision
             WHERE sources.updated_at < EXCLUDED.updated_at",
        )
        .bind(user_id)
        .bind(&change.id)
        .bind(&change.entry_id)
        .bind(&change.name)
        .bind(change.size as i64)
        .bind(&change.hash)
        .bind(change.created_at)
        .bind(change.updated_at)
        .bind(change.deleted_at)
        .bind(next)
        .execute(&mut *tx)
        .await?;
        if stored.rows_affected() > 0 {
            revision = next;
        }
    }
    let mut useless = Vec::new();
    if revision != start {
        save_revision(&mut tx, user_id, revision).await?;
        useless = sqlx::query_scalar(
            "DELETE FROM files f
             WHERE f.user_id = $1 AND NOT EXISTS (
                SELECT 1 FROM sources s
                WHERE s.user_id = f.user_id AND s.hash = f.hash AND s.deleted_at IS NULL)
             RETURNING f.hash",
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;
    }

    let since = resume_from(request.since, revision);
    let rows = sqlx::query(
        "SELECT id, entry_id, name, size, hash, created_at, updated_at, deleted_at, revision
         FROM sources
         WHERE user_id = $1 AND revision > $2
         ORDER BY revision
         LIMIT $3",
    )
    .bind(user_id)
    .bind(since)
    .bind(SYNC_BATCH as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    let missing: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT s.hash
         FROM sources s
         WHERE s.user_id = $1 AND s.deleted_at IS NULL AND s.size <= $2
           AND NOT EXISTS (
                SELECT 1 FROM files f WHERE f.user_id = s.user_id AND f.hash = s.hash)
         LIMIT 1000",
    )
    .bind(user_id)
    .bind(SOURCE_SYNC_MAX_BYTES as i64)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let (rows, cursor, has_more) = page(&rows, revision)?;
    let sources = rows.iter().map(source_from_row).collect::<Result<_, _>>()?;
    let response = SourcesResponse {
        sources,
        cursor,
        has_more,
        missing,
    };
    Ok((response, useless))
}

fn source_from_row(row: &PgRow) -> Result<SyncSource, sqlx::Error> {
    Ok(SyncSource {
        id: row.try_get("id")?,
        entry_id: row.try_get("entry_id")?,
        name: row.try_get("name")?,
        size: row.try_get::<i64, _>("size")?.max(0) as u64,
        hash: row.try_get("hash")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        deleted_at: row.try_get("deleted_at")?,
    })
}

/// Enregistre les étoiles envoyées (la plus récente gagne), puis renvoie celles changées
/// depuis la révision `since`.
pub async fn sync_favorites(
    pool: &PgPool,
    user_id: i64,
    request: &FavoritesRequest,
) -> Result<FavoritesResponse, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Même compteur de révisions que les fiches.
    let start = lock_account(&mut tx, user_id).await?;
    let mut revision = start;
    for change in &request.changes {
        let next = revision + 1;
        let stored = sqlx::query(
            "INSERT INTO favorites (user_id, entry_id, favorite, updated_at, revision)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (user_id, entry_id) DO UPDATE SET
                favorite = EXCLUDED.favorite,
                updated_at = EXCLUDED.updated_at,
                revision = EXCLUDED.revision
             WHERE favorites.updated_at < EXCLUDED.updated_at",
        )
        .bind(user_id)
        .bind(&change.entry_id)
        .bind(change.favorite)
        .bind(change.updated_at)
        .bind(next)
        .execute(&mut *tx)
        .await?;
        if stored.rows_affected() > 0 {
            revision = next;
        }
    }
    if revision != start {
        save_revision(&mut tx, user_id, revision).await?;
    }

    let rows = sqlx::query(
        "SELECT entry_id, favorite, updated_at, revision
         FROM favorites
         WHERE user_id = $1 AND revision > $2
         ORDER BY revision
         LIMIT $3",
    )
    .bind(user_id)
    .bind(resume_from(request.since, revision))
    .bind(SYNC_BATCH as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let (rows, cursor, has_more) = page(&rows, revision)?;
    let favorites = rows
        .iter()
        .map(favorite_from_row)
        .collect::<Result<_, _>>()?;
    Ok(FavoritesResponse {
        favorites,
        cursor,
        has_more,
    })
}

fn favorite_from_row(row: &PgRow) -> Result<SyncFavorite, sqlx::Error> {
    Ok(SyncFavorite {
        entry_id: row.try_get("entry_id")?,
        favorite: row.try_get("favorite")?,
        updated_at: row.try_get("updated_at")?,
    })
}

/// Le serveur a-t-il déjà ce fichier pour ce compte ?
pub async fn has_file(pool: &PgPool, user_id: i64, hash: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM files WHERE user_id = $1 AND hash = $2)")
        .bind(user_id)
        .bind(hash)
        .fetch_one(pool)
        .await
}

/// Une source de ce compte attend-elle ce fichier ? Le serveur ne garde rien d'autre.
pub async fn wants_file(pool: &PgPool, user_id: i64, hash: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM sources WHERE user_id = $1 AND hash = $2 AND deleted_at IS NULL)",
    )
    .bind(user_id)
    .bind(hash)
    .fetch_one(pool)
    .await
}

/// Place occupée par les fichiers d'un compte, en octets.
pub async fn file_bytes(pool: &PgPool, user_id: i64) -> Result<u64, sqlx::Error> {
    let bytes: i64 =
        sqlx::query_scalar("SELECT coalesce(sum(size), 0)::BIGINT FROM files WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(pool)
            .await?;
    Ok(bytes.max(0) as u64)
}

pub async fn record_file(
    pool: &PgPool,
    user_id: i64,
    hash: &str,
    size: u64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO files (user_id, hash, size, created_at) VALUES ($1, $2, $3, $4)
         ON CONFLICT (user_id, hash) DO NOTHING",
    )
    .bind(user_id)
    .bind(hash)
    .bind(size as i64)
    .bind(now_ms())
    .execute(pool)
    .await?;
    Ok(())
}

/// Le fichier n'est plus sur le disque : un ordinateur qui l'a encore le renverra.
pub async fn forget_file(pool: &PgPool, user_id: i64, hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM files WHERE user_id = $1 AND hash = $2")
        .bind(user_id)
        .bind(hash)
        .execute(pool)
        .await?;
    Ok(())
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}
