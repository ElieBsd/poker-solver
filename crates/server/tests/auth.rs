mod common;

use axum::http::StatusCode;
use common::spawn;
use server::AuthMode;

#[tokio::test]
async fn health_is_public() {
    let app = spawn(AuthMode::Tailscale, &["a@b.c"]).await;
    let (status, body) = app.get("/api/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert!(!body["engine_version"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn api_requires_login() {
    let app = spawn(AuthMode::Tailscale, &[]).await;
    let (status, body) = app.get("/api/sessions", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn unknown_login_is_refused() {
    let app = spawn(AuthMode::Tailscale, &["a@b.c"]).await;
    let (status, _) = app.get("/api/sessions", Some("x@y.z")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn known_login_passes() {
    let app = spawn(AuthMode::Tailscale, &["a@b.c"]).await;
    let (status, body) = app.get("/api/sessions", Some("a@b.c")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::json!([]));
}

#[tokio::test]
async fn login_comparison_ignores_case() {
    // Tailscale garde la casse du fournisseur d'identité (`Name@github`) ; `.env` peut l'écrire
    // en minuscules, ou l'inverse.
    let app = spawn(AuthMode::Tailscale, &["name@github"]).await;
    let (status, _) = app.get("/api/sessions", Some("Name@GitHub")).await;
    assert_eq!(status, StatusCode::OK);
    let app = spawn(AuthMode::Tailscale, &["Name@github"]).await;
    let (status, _) = app.get("/api/sessions", Some("name@github")).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn empty_allow_list_accepts_any_login() {
    let app = spawn(AuthMode::Tailscale, &[]).await;
    let (status, _) = app.get("/api/sessions", Some("whoever@x.y")).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn dev_mode_skips_auth() {
    let app = spawn(AuthMode::Dev, &["a@b.c"]).await;
    let (status, _) = app.get("/api/sessions", None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_api_route_is_json_404() {
    let app = spawn(AuthMode::Tailscale, &[]).await;
    let (status, body) = app.get("/api/nope", Some("a@b.c")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn unauthenticated_unknown_api_route_is_refused_not_leaked() {
    let app = spawn(AuthMode::Tailscale, &[]).await;
    let (status, _) = app.get("/api/nope", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn migrations_create_the_four_tables() {
    use server::open_db;
    let db = open_db("sqlite::memory:").await.unwrap();
    for t in ["sessions", "hands", "decisions", "settings"] {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE name = ?")
            .bind(t)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(n, 1, "table {t}");
    }
}
