mod common;
use axum::http::StatusCode;
use serde_json::{Value, json};
use server::AuthMode;

const L: Option<&str> = Some("moi@example.com");

fn new_session(name: &str) -> Value {
    json!({
        "name": name,
        "players": ["Héros", "Léa", "Marc"],
        "hero_index": 0,
        "start_stack": 5000,
        "levels": [{"sb": 50, "bb": 100}, {"sb": 100, "bb": 200}],
    })
}

#[tokio::test]
async fn create_and_read() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (st, created) = app
        .post("/api/sessions", new_session("Vendredi chez Marc"), L)
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();
    let (st, v) = app.get(&format!("/api/sessions/{id}"), L).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["name"], "Vendredi chez Marc");
    assert_eq!(v["ctx"]["stacks"], json!([5000, 5000, 5000]));
    assert_eq!(v["ctx"]["players"], json!(["Héros", "Léa", "Marc"]));
    assert_eq!(v["ctx"]["hero"], 0);
    assert_eq!(v["ctx"]["level_index"], 0);
    assert_eq!(v["ctx"]["default_button"], 0);
    assert_eq!(v["ctx"]["levels"][1], json!({"sb": 100, "bb": 200}));
    assert_eq!(v["stacks_estimated"], json!([false, false, false]));
    assert_eq!(v["hands"], json!([]));
    assert_eq!(v["hand_count"], 0);
    assert_eq!(v["flops_3way"], 0);
    assert!(v["created_at"].as_str().unwrap().ends_with('Z'));
}

#[tokio::test]
async fn list_counts_hands() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (_, a) = app.post("/api/sessions", new_session("Première"), L).await;
    let (_, b) = app.post("/api/sessions", new_session("Seconde"), L).await;
    let (st, list) = app.get("/api/sessions", L).await;
    assert_eq!(st, StatusCode::OK);
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2);
    // Créées dans la même seconde : la plus récente (id le plus grand) d'abord.
    assert_eq!(list[0]["id"], b["id"]);
    assert_eq!(list[1]["id"], a["id"]);
    assert_eq!(list[0]["name"], "Seconde");
    assert_eq!(list[0]["hand_count"], 0);
    assert!(list[0]["created_at"].is_string());
}

#[tokio::test]
async fn patch_level_and_stacks() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (_, c) = app.post("/api/sessions", new_session("S"), L).await;
    let path = format!("/api/sessions/{}", c["id"]);
    let (st, v) = app
        .patch(
            &path,
            json!({"level_index": 1, "stacks": [6400, 4150, 9800], "name": " Renommée "}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["name"], "Renommée");
    let (_, v) = app.get(&path, L).await;
    assert_eq!(v["ctx"]["level_index"], 1);
    assert_eq!(v["ctx"]["stacks"], json!([6400, 4150, 9800]));
    assert_eq!(v["stacks_estimated"], json!([false, false, false]));
}

#[tokio::test]
async fn patch_levels_keeps_index_valid() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (_, c) = app.post("/api/sessions", new_session("S"), L).await;
    let path = format!("/api/sessions/{}", c["id"]);
    app.patch(&path, json!({"level_index": 1}), L).await;
    // Réduire la liste sous le niveau courant : refusé, rien n'est modifié.
    let (st, body) = app
        .patch(&path, json!({"levels": [{"sb": 10, "bb": 20}]}), L)
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["error"].is_string());
    let (_, v) = app.get(&path, L).await;
    assert_eq!(v["ctx"]["levels"].as_array().unwrap().len(), 2);
    // Avec un niveau courant compatible dans le même PATCH : accepté.
    let (st, v) = app
        .patch(
            &path,
            json!({"levels": [{"sb": 10, "bb": 20}], "level_index": 0}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["ctx"]["levels"], json!([{"sb": 10, "bb": 20}]));
}

#[tokio::test]
async fn validation() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let mut cases: Vec<Value> = Vec::new();
    let with = |k: &str, v: Value| {
        let mut s = new_session("S");
        s[k] = v;
        s
    };
    cases.push(with("players", json!(["Seul"])));
    cases.push(with("players", json!(["A", "B", "C", "D"])));
    cases.push(with("players", json!(["A", "B", "A"])));
    cases.push(with("players", json!(["A", " a ", "A "])));
    cases.push(with("players", json!(["A", "  ", "C"])));
    cases.push(with("name", json!("   ")));
    cases.push(with("hero_index", json!(3)));
    cases.push(with("start_stack", json!(0)));
    cases.push(with("levels", json!([])));
    cases.push(with("levels", json!([{"sb": 200, "bb": 100}])));
    cases.push(with("levels", json!([{"sb": 0, "bb": 100}])));
    cases.push(with("name", json!(42)));
    for body in cases {
        let (st, resp) = app.post("/api/sessions", body.clone(), L).await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(resp["error"].is_string(), "{body}");
    }
    // `sb == bb` est accepté.
    let (st, _) = app
        .post(
            "/api/sessions",
            with("levels", json!([{"sb": 100, "bb": 100}])),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);

    let (_, c) = app.post("/api/sessions", new_session("S"), L).await;
    let path = format!("/api/sessions/{}", c["id"]);
    for body in [
        json!({"level_index": 9}),
        json!({"stacks": [1, 2]}),
        json!({"stacks": [1, 2, 3, 4]}),
        json!({"stacks": [100, 0, 100]}),
        json!({"levels": []}),
        json!({"levels": [{"sb": 5, "bb": 1}]}),
        json!({"name": ""}),
    ] {
        let (st, resp) = app.patch(&path, body.clone(), L).await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(resp["error"].is_string(), "{body}");
    }
    // Corps non JSON : 4xx avec message.
    let (st, resp) = app.post("/api/sessions", json!("pas un objet"), L).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(resp["error"].is_string());
}

#[tokio::test]
async fn missing_session() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (st, body) = app.get("/api/sessions/999", L).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
    let (st, _) = app
        .patch("/api/sessions/999", json!({"name": "x"}), L)
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sessions_require_login() {
    let app = common::spawn(AuthMode::Tailscale, &[]).await;
    let (st, _) = app.post("/api/sessions", new_session("S"), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

/// Compteurs et ordre des mains, avec des lignes insérées directement (les routes de mains
/// arrivent à la tâche 9).
#[tokio::test]
async fn counts_come_from_hands_table() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use server::{AppState, Config, SolverCache, build_app, open_db};
    use std::sync::Arc;
    use tower::ServiceExt;

    let config = Config {
        database_url: "sqlite::memory:".into(),
        bind: "127.0.0.1:0".into(),
        web_dir: "does-not-exist".into(),
        auth_mode: AuthMode::Dev,
        allowed_logins: vec![],
    };
    let db = open_db(&config.database_url).await.unwrap();
    let app = build_app(AppState {
        db: db.clone(),
        config: Arc::new(config),
        solver: Arc::new(SolverCache::new()),
    });
    let req = |method: &str, uri: &str, body: Option<Value>| {
        let b = body.map_or(Body::empty(), |v| Body::from(v.to_string()));
        Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(b)
            .unwrap()
    };
    let resp = app
        .clone()
        .oneshot(req("POST", "/api/sessions", Some(new_session("S"))))
        .await
        .unwrap();
    let id = serde_json::from_slice::<Value>(&resp.into_body().collect().await.unwrap().to_bytes())
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    // (seq, brouillon, flop à 3)
    for (seq, draft, flop) in [(1, 0, 1), (2, 0, 0), (3, 1, 1)] {
        sqlx::query(
            "INSERT INTO hands (session_id, seq, created_at, notation, canonical, ctx_json, \
             is_draft, n_players, saw_flop_3way, engine_version) \
             VALUES (?, ?, 't', 'n', ?, '{}', ?, 3, ?, 'v')",
        )
        .bind(id)
        .bind(seq)
        .bind(format!("c{seq}"))
        .bind(draft)
        .bind(flop)
        .execute(&db)
        .await
        .unwrap();
    }
    let get = |uri: String| {
        let app = app.clone();
        async move {
            let r = app.oneshot(req("GET", &uri, None)).await.unwrap();
            serde_json::from_slice::<Value>(&r.into_body().collect().await.unwrap().to_bytes())
                .unwrap()
        }
    };
    let v = get(format!("/api/sessions/{id}")).await;
    assert_eq!(v["hand_count"], 3);
    assert_eq!(v["flops_3way"], 1, "les brouillons ne comptent pas");
    let seqs: Vec<i64> = v["hands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["seq"].as_i64().unwrap())
        .collect();
    assert_eq!(seqs, [3, 2, 1]);
    assert_eq!(v["hands"][0]["is_draft"], true);
    assert_eq!(v["hands"][0]["headline"], Value::Null);
    let list = get("/api/sessions".into()).await;
    assert_eq!(list[0]["hand_count"], 3);
}
