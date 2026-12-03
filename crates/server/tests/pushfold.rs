mod common;
use axum::http::StatusCode;
use server::AuthMode;

const L: Option<&str> = Some("moi@example.com");

#[tokio::test]
async fn chart() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (st, v) = app.get("/api/pushfold?stack_bb=10&sb_post=0.5", L).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["jam"].as_array().unwrap().len(), 169);
    assert_eq!(v["call"].as_array().unwrap().len(), 169);
    assert!(
        (v["sb_value_bb"].as_f64().unwrap() + 0.04537).abs() < 1e-4,
        "{}",
        v["sb_value_bb"]
    );
}

#[tokio::test]
async fn default_small_blind() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (_, with) = app.get("/api/pushfold?stack_bb=10&sb_post=0.5", L).await;
    let (st, without) = app.get("/api/pushfold?stack_bb=10", L).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(with, without);
}

#[tokio::test]
async fn out_of_domain() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    for q in [
        "stack_bb=0.3",
        "stack_bb=abc",
        "stack_bb=600",
        "stack_bb=10&sb_post=-1",
        "",
    ] {
        let (st, body) = app.get(&format!("/api/pushfold?{q}"), L).await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{q}");
        assert!(body["error"].is_string(), "{q}");
    }
}

#[tokio::test]
async fn cache_returns_the_same_solution() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (_, a) = app.get("/api/pushfold?stack_bb=10", L).await;
    let (_, b) = app.get("/api/pushfold?stack_bb=10.004", L).await;
    assert_eq!(a["iterations"], b["iterations"]);
    assert_eq!(a["jam"], b["jam"]);
    assert_eq!(a["call"], b["call"]);
    assert_eq!(a, b);
}

#[tokio::test]
async fn pushfold_requires_login() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (st, _) = app.get("/api/pushfold?stack_bb=10", None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}
