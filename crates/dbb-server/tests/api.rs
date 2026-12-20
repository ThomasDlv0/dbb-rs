//! Tests de l'API avec une vraie base PostgreSQL.
//!
//! Ils demandent `DBB_TEST_DATABASE_URL` (une base jetable : chaque test y crée son
//! propre schéma). Sans cette variable, ils sont ignorés.

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode};
use axum::Router;
use dbb_server::files::{content_hash, FileStore};
use dbb_server::{api, auth, db};
use dbb_types::{
    EntryKind, FavoritesRequest, FavoritesResponse, SourcesRequest, SourcesResponse, SyncEntry,
    SyncFavorite, SyncRequest, SyncResponse, SyncSource, SOURCE_SYNC_MAX_BYTES, SYNC_BATCH,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use tower::ServiceExt;

const PASSWORD: &str = "un mot de passe solide";

struct TestServer {
    app: Router,
    pool: PgPool,
    files: PathBuf,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.files);
    }
}

/// Un serveur branché sur un schéma PostgreSQL rien qu'à lui.
async fn server() -> Option<TestServer> {
    server_with_quota(api::DEFAULT_QUOTA_BYTES).await
}

async fn server_with_quota(quota: u64) -> Option<TestServer> {
    let Some(url) = std::env::var("DBB_TEST_DATABASE_URL")
        .ok()
        .filter(|url| !url.is_empty())
    else {
        eprintln!("DBB_TEST_DATABASE_URL absent : test ignoré");
        return None;
    };
    let schema = format!("test_{:016x}", rand::random::<u64>());
    let files = std::env::temp_dir().join(format!("dbb-{schema}"));
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .expect("base de test");
    admin
        .execute(format!("CREATE SCHEMA {schema}").as_str())
        .await
        .unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .after_connect(move |conn, _| {
            let schema = schema.clone();
            Box::pin(async move {
                conn.execute(format!("SET search_path TO {schema}").as_str())
                    .await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .unwrap();
    db::migrate(&pool).await.unwrap();
    // Une deuxième fois ne doit rien changer.
    db::migrate(&pool).await.unwrap();
    let state = api::AppState::new(pool.clone(), FileStore::new(&files)).with_quota(quota);
    let app = api::router(state).layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 4242))));
    Some(TestServer { app, pool, files })
}

impl TestServer {
    async fn call(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = request
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value)
    }

    async fn add_user(&self, username: &str) {
        assert!(
            db::create_user(&self.pool, username, &auth::hash_password(PASSWORD))
                .await
                .unwrap()
        );
    }

    async fn login(&self, username: &str, device: &str) -> String {
        let (status, body) = self
            .call(
                "POST",
                "/api/v1/login",
                None,
                Some(json!({ "username": username, "password": PASSWORD, "device": device })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["token"].as_str().unwrap().to_string()
    }

    async fn sync(&self, token: &str, since: i64, changes: Vec<SyncEntry>) -> SyncResponse {
        let request = SyncRequest { since, changes };
        let (status, body) = self
            .call(
                "POST",
                "/api/v1/sync",
                Some(token),
                Some(serde_json::to_value(&request).unwrap()),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_value(body).unwrap()
    }
}

impl TestServer {
    /// Envoie ou demande un fichier.
    async fn file(
        &self,
        method: &str,
        hash: &str,
        token: Option<&str>,
        content: &[u8],
    ) -> (StatusCode, Vec<u8>) {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api/v1/files/{hash}"));
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = request.body(Body::from(content.to_vec())).unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, bytes.to_vec())
    }

    async fn sync_sources(
        &self,
        token: &str,
        since: i64,
        changes: Vec<SyncSource>,
    ) -> SourcesResponse {
        let request = SourcesRequest { since, changes };
        let (status, body) = self
            .call(
                "POST",
                "/api/v1/sources",
                Some(token),
                Some(serde_json::to_value(&request).unwrap()),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_value(body).unwrap()
    }

    async fn sync_favorites(
        &self,
        token: &str,
        since: i64,
        changes: Vec<SyncFavorite>,
    ) -> FavoritesResponse {
        let (status, body) = self.post_favorites(Some(token), since, changes).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_value(body).unwrap()
    }

    async fn post_favorites(
        &self,
        token: Option<&str>,
        since: i64,
        changes: Vec<SyncFavorite>,
    ) -> (StatusCode, Value) {
        let request = serde_json::to_value(FavoritesRequest { since, changes }).unwrap();
        self.call("POST", "/api/v1/favorites", token, Some(request))
            .await
    }

    /// Les fichiers vraiment présents sur le disque, tous comptes confondus.
    fn files_on_disk(&self) -> Vec<String> {
        let Ok(users) = std::fs::read_dir(&self.files) else {
            return Vec::new();
        };
        users
            .flat_map(|user| std::fs::read_dir(user.unwrap().path()).unwrap())
            .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }
}

fn source(id: &str, content: &[u8], updated_at: i64) -> SyncSource {
    SyncSource {
        id: id.into(),
        entry_id: "fiche-1".into(),
        name: format!("{id}.pdf"),
        size: content.len() as u64,
        hash: content_hash(content),
        created_at: 1,
        updated_at,
        deleted_at: None,
    }
}

fn removed(source: &SyncSource) -> SyncSource {
    SyncSource {
        updated_at: source.updated_at + 1,
        deleted_at: Some(source.updated_at + 1),
        ..source.clone()
    }
}

fn star(entry_id: &str, favorite: bool, updated_at: i64) -> SyncFavorite {
    SyncFavorite {
        entry_id: entry_id.into(),
        favorite,
        updated_at,
    }
}

fn entry(id: &str, title: &str, updated_at: i64) -> SyncEntry {
    SyncEntry {
        id: id.into(),
        kind: EntryKind::Fix,
        title: title.into(),
        body: "## Problème\n\nLe port 80 est pris.".into(),
        tags: vec!["Nginx".into(), "linux".into()],
        created_at: 1,
        updated_at,
        deleted_at: None,
    }
}

fn titles(response: &SyncResponse) -> Vec<&str> {
    response.entries.iter().map(|e| e.title.as_str()).collect()
}

#[tokio::test]
async fn info_identifies_a_dbb_server() {
    let Some(server) = server().await else { return };
    let (status, body) = server.call("GET", "/api/v1/info", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "dbb");
    assert_eq!(body["api"], 1);
}

#[tokio::test]
async fn login_gives_a_token_only_with_the_right_password() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;

    for (username, password) in [("thomas", "faux mot de passe"), ("personne", PASSWORD)] {
        let (status, body) = server
            .call(
                "POST",
                "/api/v1/login",
                None,
                Some(json!({ "username": username, "password": password, "device": "Mac" })),
            )
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"], "Identifiant ou mot de passe incorrect.");
    }

    // L'identifiant ne tient pas compte des majuscules.
    let token = server.login("Thomas", "MacBook").await;
    assert!(token.starts_with("dbb_"));
    server.sync(&token, 0, vec![]).await;

    // Sans jeton, ou avec un faux : refusé.
    let (status, _) = server
        .call(
            "POST",
            "/api/v1/sync",
            None,
            Some(json!({ "since": 0, "changes": [] })),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = server
        .call(
            "POST",
            "/api/v1/sync",
            Some("dbb_faux"),
            Some(json!({ "since": 0, "changes": [] })),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Déconnexion : le jeton ne marche plus.
    let (status, _) = server
        .call("POST", "/api/v1/logout", Some(&token), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, body) = server
        .call(
            "POST",
            "/api/v1/sync",
            Some(&token),
            Some(json!({ "since": 0, "changes": [] })),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["error"].as_str().unwrap().contains("reconnecte-toi"));
}

#[tokio::test]
async fn entries_go_from_one_computer_to_another() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    let pc = server.login("thomas", "PC du travail").await;

    // Le Mac envoie deux fiches.
    let sent = server
        .sync(
            &mac,
            0,
            vec![entry("a", "Port 80 occupé", 100), entry("b", "Docker", 100)],
        )
        .await;
    assert_eq!(sent.cursor, 2);
    assert_eq!(sent.entries.len(), 2);

    // Le PC les reçoit, tags normalisés.
    let received = server.sync(&pc, 0, vec![]).await;
    assert_eq!(titles(&received), vec!["Port 80 occupé", "Docker"]);
    assert_eq!(received.entries[0].tags, vec!["nginx", "linux"]);
    assert!(!received.has_more);
    let pc_cursor = received.cursor;

    // Le PC modifie « a » ; le Mac reçoit seulement ce changement.
    server
        .sync(
            &pc,
            pc_cursor,
            vec![entry("a", "Port 80 occupé par Apache", 200)],
        )
        .await;
    let update = server.sync(&mac, sent.cursor, vec![]).await;
    assert_eq!(titles(&update), vec!["Port 80 occupé par Apache"]);

    // Le Mac envoie une version plus ancienne de « a » : le serveur garde la sienne.
    let stale = server
        .sync(
            &mac,
            update.cursor,
            vec![entry("a", "Vieille version", 150)],
        )
        .await;
    assert!(stale.entries.is_empty());
    assert_eq!(stale.cursor, update.cursor);

    // Suppression sur le Mac : le PC la reçoit.
    let mut deleted = entry("b", "Docker", 300);
    deleted.deleted_at = Some(300);
    server.sync(&mac, update.cursor, vec![deleted]).await;
    let removal = server.sync(&pc, pc_cursor + 1, vec![]).await;
    assert_eq!(removal.entries.len(), 1);
    assert_eq!(removal.entries[0].deleted_at, Some(300));

    // Renvoyer la même version ne crée pas de révision.
    let again = server
        .sync(
            &pc,
            removal.cursor,
            vec![entry("a", "Port 80 occupé par Apache", 200)],
        )
        .await;
    assert!(again.entries.is_empty());
    assert_eq!(again.cursor, removal.cursor);
}

#[tokio::test]
async fn accounts_do_not_see_each_other() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    server.add_user("camille").await;
    let thomas = server.login("thomas", "Mac").await;
    let camille = server.login("camille", "PC").await;
    server
        .sync(&thomas, 0, vec![entry("a", "À moi", 100)])
        .await;
    // Même identifiant de fiche dans un autre compte : aucune collision.
    server
        .sync(&camille, 0, vec![entry("a", "À Camille", 100)])
        .await;
    assert_eq!(
        titles(&server.sync(&camille, 0, vec![]).await),
        vec!["À Camille"]
    );
    assert_eq!(
        titles(&server.sync(&thomas, 0, vec![]).await),
        vec!["À moi"]
    );
}

#[tokio::test]
async fn large_exchanges_come_in_batches() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    let pc = server.login("thomas", "PC").await;
    let all: Vec<SyncEntry> = (0..250)
        .map(|i| entry(&format!("e{i:03}"), &format!("Fiche {i}"), 100 + i))
        .collect();
    server.sync(&mac, 0, all[..SYNC_BATCH].to_vec()).await;
    server.sync(&mac, 0, all[SYNC_BATCH..].to_vec()).await;

    let first = server.sync(&pc, 0, vec![]).await;
    assert_eq!(first.entries.len(), SYNC_BATCH);
    assert!(first.has_more);
    let rest = server.sync(&pc, first.cursor, vec![]).await;
    assert_eq!(rest.entries.len(), 50);
    assert!(!rest.has_more);
    assert_eq!(rest.cursor, 250);

    // Plus de 200 fiches d'un coup : refusé.
    let (status, _) = server
        .call(
            "POST",
            "/api/v1/sync",
            Some(&mac),
            Some(
                serde_json::to_value(SyncRequest {
                    since: 0,
                    changes: all,
                })
                .unwrap(),
            ),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_computer_ahead_of_the_server_starts_over() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    server.sync(&mac, 0, vec![entry("a", "Une", 100)]).await;
    // Curseur plus grand que la dernière révision : la base a été restaurée.
    let response = server.sync(&mac, 9_999, vec![]).await;
    assert_eq!(titles(&response), vec!["Une"]);
    assert_eq!(response.cursor, 1);
}

#[tokio::test]
async fn invalid_entries_are_refused() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    let mut bad = entry("a/../b", "Identifiant bizarre", 100);
    let (status, body) = server
        .call(
            "POST",
            "/api/v1/sync",
            Some(&mac),
            Some(
                serde_json::to_value(SyncRequest {
                    since: 0,
                    changes: vec![bad.clone()],
                })
                .unwrap(),
            ),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("identifiant"));

    bad.id = "ok".into();
    bad.title = "x".repeat(501);
    let (status, _) = server
        .call(
            "POST",
            "/api/v1/sync",
            Some(&mac),
            Some(
                serde_json::to_value(SyncRequest {
                    since: 0,
                    changes: vec![bad],
                })
                .unwrap(),
            ),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn too_many_wrong_passwords_block_the_login() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    for _ in 0..10 {
        let (status, _) = server
            .call(
                "POST",
                "/api/v1/login",
                None,
                Some(json!({ "username": "thomas", "password": "essai", "device": "?" })),
            )
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    // Même avec le bon mot de passe, il faut attendre.
    let (status, body) = server
        .call(
            "POST",
            "/api/v1/login",
            None,
            Some(json!({ "username": "thomas", "password": PASSWORD, "device": "Mac" })),
        )
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(body["error"].as_str().unwrap().contains("quart d'heure"));
}

#[tokio::test]
async fn changing_the_password_disconnects_computers() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    assert!(db::set_password(
        &server.pool,
        "thomas",
        &auth::hash_password("nouveau mot de passe")
    )
    .await
    .unwrap());
    let (status, _) = server
        .call(
            "POST",
            "/api/v1/sync",
            Some(&mac),
            Some(json!({ "since": 0, "changes": [] })),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let users = db::list_users(&server.pool).await.unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].devices, 0);
    assert!(db::delete_user(&server.pool, "thomas").await.unwrap());
    assert!(!db::delete_user(&server.pool, "thomas").await.unwrap());
}

#[tokio::test]
async fn source_files_go_from_one_computer_to_another() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    server.add_user("lea").await;
    let mac = server.login("thomas", "Mac").await;
    let pc = server.login("thomas", "PC").await;
    let lea = server.login("lea", "Portable").await;

    let content = b"%PDF-1.7 cours".to_vec();
    let pdf = source("cours", &content, 10);
    let response = server.sync_sources(&mac, 0, vec![pdf.clone()]).await;
    assert_eq!(response.missing, vec![pdf.hash.clone()]);

    // Pas encore reçu ; un contenu différent de celui annoncé est refusé.
    let (status, _) = server.file("GET", &pdf.hash, Some(&pc), b"").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = server
        .file("PUT", &pdf.hash, Some(&mac), b"autre chose")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Un autre compte ne peut ni l'envoyer, ni déposer un fichier que rien n'attend.
    let (status, _) = server.file("PUT", &pdf.hash, Some(&lea), &content).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(server.files_on_disk().is_empty());

    for _ in 0..2 {
        let (status, _) = server.file("PUT", &pdf.hash, Some(&mac), &content).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    assert_eq!(server.files_on_disk(), vec![pdf.hash.clone()]);

    let response = server.sync_sources(&pc, 0, vec![]).await;
    assert_eq!(response.sources, vec![pdf.clone()]);
    assert!(response.missing.is_empty());
    let (status, received) = server.file("GET", &pdf.hash, Some(&pc), b"").await;
    assert_eq!((status, received), (StatusCode::OK, content));

    // Ni un autre compte, ni un inconnu, ni une adresse bricolée.
    let (status, _) = server.file("GET", &pdf.hash, Some(&lea), b"").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = server.file("GET", &pdf.hash, None, b"").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = server
        .file("GET", "..%2F..%2Fetc%2Fpasswd", Some(&pc), b"")
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_file_is_erased_with_its_last_source() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;

    // Le même fichier joint à deux fiches : un seul exemplaire.
    let (one, two) = (source("un", b"schema", 10), source("deux", b"schema", 10));
    let first = server
        .sync_sources(&mac, 0, vec![one.clone(), two.clone()])
        .await;
    assert_eq!(first.missing, vec![one.hash.clone()]);
    server.file("PUT", &one.hash, Some(&mac), b"schema").await;

    server
        .sync_sources(&mac, first.cursor, vec![removed(&one)])
        .await;
    assert_eq!(server.files_on_disk(), vec![one.hash.clone()]);
    let last = server.sync_sources(&mac, 0, vec![removed(&two)]).await;
    assert!(server.files_on_disk().is_empty());
    assert!(last
        .sources
        .iter()
        .all(|source| source.deleted_at.is_some()));
    assert!(last.missing.is_empty());

    // Une version plus ancienne ne ressuscite pas la source.
    server.sync_sources(&mac, 0, vec![two]).await;
    let (status, _) = server.file("PUT", &one.hash, Some(&mac), b"schema").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_file_lost_by_the_server_is_asked_again() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    let image = source("schema", b"image", 10);
    server.sync_sources(&mac, 0, vec![image.clone()]).await;
    server.file("PUT", &image.hash, Some(&mac), b"image").await;

    std::fs::remove_dir_all(&server.files).unwrap();
    let (status, _) = server.file("GET", &image.hash, Some(&mac), b"").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let response = server.sync_sources(&mac, 0, vec![]).await;
    assert_eq!(response.missing, vec![image.hash]);
}

#[tokio::test]
async fn files_have_a_maximum_size_and_total() {
    let Some(server) = server_with_quota(10).await else {
        return;
    };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;

    let huge = vec![0u8; SOURCE_SYNC_MAX_BYTES as usize + 1];
    let (small, big, enormous) = (
        source("petit", b"12345678", 10),
        source("grand", b"abcdefgh", 10),
        source("enorme", &huge, 10),
    );
    let changes = vec![small.clone(), big.clone(), enormous.clone()];
    let response = server.sync_sources(&mac, 0, changes).await;
    // Le trop gros n'est pas demandé, et refusé si on l'envoie quand même.
    assert!(!response.missing.contains(&enormous.hash));
    let (status, _) = server.file("PUT", &enormous.hash, Some(&mac), &huge).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = server
        .file("PUT", &small.hash, Some(&mac), b"12345678")
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, body) = server.file("PUT", &big.hash, Some(&mac), b"abcdefgh").await;
    assert_eq!(status, StatusCode::INSUFFICIENT_STORAGE);
    assert!(String::from_utf8_lossy(&body).contains("Plus de place"));
}

#[tokio::test]
async fn sources_do_not_disturb_older_apps() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    // Un DBB d'avant les sources ne connaît que /sync.
    let first = server
        .sync(&mac, 0, vec![entry("a", "Une fiche", 10)])
        .await;
    server
        .sync_sources(&mac, 0, vec![source("cours", b"x", 10)])
        .await;
    let second = server
        .sync(&mac, first.cursor, vec![entry("b", "Une autre", 20)])
        .await;
    assert_eq!(titles(&second), vec!["Une autre"]);
    assert!(!second.has_more);
    // Une source malformée est refusée.
    let bad = SourcesRequest {
        since: 0,
        changes: vec![SyncSource {
            id: "../x".into(),
            ..source("y", b"y", 1)
        }],
    };
    let (status, _) = server
        .call(
            "POST",
            "/api/v1/sources",
            Some(&mac),
            Some(serde_json::to_value(&bad).unwrap()),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn favorites_go_from_one_computer_to_another() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    server.add_user("lea").await;
    let mac = server.login("thomas", "Mac").await;
    let pc = server.login("thomas", "PC").await;
    let lea = server.login("lea", "Portable").await;

    let stars = vec![star("fiche-1", true, 10), star("fiche-2", true, 11)];
    let sent = server.sync_favorites(&mac, 0, stars.clone()).await;
    let received = server.sync_favorites(&pc, 0, vec![]).await;
    assert_eq!(received.favorites, stars);
    assert_eq!(received.cursor, sent.cursor);

    // Retirée sur le PC : le Mac l'apprend, et son clic plus ancien ne la remet pas.
    let removal = star("fiche-1", false, 20);
    server
        .sync_favorites(&pc, received.cursor, vec![removal.clone()])
        .await;
    let on_mac = server
        .sync_favorites(&mac, sent.cursor, vec![star("fiche-1", true, 15)])
        .await;
    assert_eq!(on_mac.favorites, vec![removal]);
    // Rien de neuf : rien à recevoir.
    let quiet = server.sync_favorites(&mac, on_mac.cursor, vec![]).await;
    assert_eq!((quiet.favorites.len(), quiet.has_more), (0, false));

    // Ni un autre compte, ni un inconnu.
    let other = server.sync_favorites(&lea, 0, vec![]).await;
    assert!(other.favorites.is_empty());
    let (status, _) = server.post_favorites(None, 0, vec![]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn favorites_do_not_disturb_older_apps() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    let old_pc = server.login("thomas", "PC en 0.5.1").await;

    let first = server
        .sync(&old_pc, 0, vec![entry("fiche-1", "Nginx", 10)])
        .await;
    server
        .sync_favorites(&mac, 0, vec![star("fiche-1", true, 20)])
        .await;
    // L'ancien DBB ne reçoit rien de plus, et continue d'échanger ses fiches.
    let quiet = server.sync(&old_pc, first.cursor, vec![]).await;
    assert_eq!((quiet.entries.len(), quiet.has_more), (0, false));
    let edited = server
        .sync(
            &old_pc,
            quiet.cursor,
            vec![entry("fiche-1", "Nginx : port 80", 30)],
        )
        .await;
    assert_eq!(titles(&edited), vec!["Nginx : port 80"]);
    // Modifier la fiche n'a pas touché à son étoile.
    let stars = server.sync_favorites(&mac, 0, vec![]).await;
    assert_eq!(stars.favorites, vec![star("fiche-1", true, 20)]);
}

#[tokio::test]
async fn favorites_come_in_batches_and_are_checked() {
    let Some(server) = server().await else { return };
    server.add_user("thomas").await;
    let mac = server.login("thomas", "Mac").await;
    let pc = server.login("thomas", "PC").await;

    let all: Vec<SyncFavorite> = (0..SYNC_BATCH + 5)
        .map(|index| star(&format!("fiche-{index}"), true, index as i64))
        .collect();
    let (status, _) = server.post_favorites(Some(&mac), 0, all.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    for batch in all.chunks(SYNC_BATCH) {
        server.sync_favorites(&mac, 0, batch.to_vec()).await;
    }
    let first = server.sync_favorites(&pc, 0, vec![]).await;
    assert_eq!((first.favorites.len(), first.has_more), (SYNC_BATCH, true));
    let last = server.sync_favorites(&pc, first.cursor, vec![]).await;
    assert_eq!((last.favorites.len(), last.has_more), (5, false));
    assert_eq!([first.favorites, last.favorites].concat(), all);

    for bad in [
        star("", true, 1),
        star("../fiche", true, 1),
        star("fiche-1", true, -1),
    ] {
        let (status, body) = server.post_favorites(Some(&mac), 0, vec![bad]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
}
