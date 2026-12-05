//! File de jobs, API des ouvriers, téléversement des solutions, vue d'état (spec 1.2 § 10).

mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode};
use common::{TestApp, spawn_with, test_config};
use engine::preflop::{
    DEPTHS, PreflopSolution, SolveSpec, Stability, TreeConfig, min_ram_mb, sha256_hex, solver_key,
};
use serde_json::{Value, json};
use server::{AuthMode, open_db};
use std::time::{Duration, Instant};

const L: Option<&str> = Some("moi@example.com");
const A: Option<&str> = Some("jeton-a");
const B: Option<&str> = Some("jeton-b");

/// Deux ouvriers `a` et `b`, abstraction triviale, attente de revendication 1 s.
async fn app_with_lease(lease_s: f64) -> TestApp {
    let mut c = test_config(AuthMode::Tailscale, &[]);
    c.worker_tokens = vec![
        ("a".into(), "jeton-a".into()),
        ("b".into(), "jeton-b".into()),
    ];
    c.lease_s = lease_s;
    c.claim_wait_s = 1.0;
    spawn_with(c).await
}

async fn app() -> TestApp {
    app_with_lease(1.0).await
}

fn key() -> String {
    solver_key("trivial", &TreeConfig::v1())
}

fn job_key(depth: f64) -> String {
    format!("preflop:{}:{depth}", key())
}

fn hello(name: &str, ram_mb: u32) -> Value {
    json!({
        "name": name,
        "ram_mb": ram_mb,
        "threads": 4,
        "arch": "aarch64",
        "solver_key": key(),
        "kinds": ["preflop", "selftest"],
    })
}

async fn claim(app: &TestApp, token: Option<&str>, hello: Value) -> (StatusCode, Value) {
    app.worker_post("/api/worker/claim", token, hello).await
}

/// Revendication qui doit rendre un job.
async fn claim_ok(app: &TestApp, token: Option<&str>, name: &str) -> Value {
    let (st, job) = claim(app, token, hello(name, 64_000)).await;
    assert_eq!(st, StatusCode::OK, "{job}");
    job
}

async fn create(app: &TestApp, body: Value) -> Vec<Value> {
    let (st, v) = app.post("/api/jobs", body, L).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    v.as_array().expect("liste de jobs").clone()
}

async fn status(app: &TestApp) -> Value {
    let (st, v) = app.get("/api/status", L).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    v
}

async fn job(app: &TestApp, id: i64) -> Value {
    let s = status(app).await;
    s["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|j| j["id"] == id)
        .unwrap_or_else(|| panic!("job {id} absent de {s}"))
        .clone()
}

async fn heartbeat(app: &TestApp, token: Option<&str>, id: i64) -> (StatusCode, Value) {
    app.worker_post(
        &format!("/api/worker/jobs/{id}/heartbeat"),
        token,
        json!({"progress": {"iterations": 1000}}),
    )
    .await
}

/// Solution uniforme cohérente (abstraction triviale, arbre `v1`) : (SHA-256, octets).
fn solution(depth: f64) -> (String, Vec<u8>) {
    solution_with(depth, |_| {})
}

fn solution_with(depth: f64, edit: impl FnOnce(&mut PreflopSolution)) -> (String, Vec<u8>) {
    let mut s = PreflopSolution::uniform(depth, &TreeConfig::v1(), "trivial");
    edit(&mut s);
    let bytes = s.encode();
    (sha256_hex(&bytes), bytes)
}

async fn upload(app: &TestApp, sha: &str, bytes: Vec<u8>) -> (StatusCode, Value) {
    app.worker_put_bytes(&format!("/api/worker/solutions/{sha}"), A, bytes)
        .await
}

fn files(app: &TestApp) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(&app.solutions_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

async fn count(app: &TestApp, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(&app.state.db)
        .await
        .unwrap()
}

#[tokio::test]
async fn worker_routes_need_token() {
    let app = app().await;
    let (sha, bytes) = solution(5.0);
    let routes = [
        (Method::POST, "/api/worker/claim".to_string()),
        (Method::POST, "/api/worker/jobs/1/heartbeat".to_string()),
        (Method::POST, "/api/worker/jobs/1/complete".to_string()),
        (Method::POST, "/api/worker/jobs/1/fail".to_string()),
        (Method::POST, "/api/worker/jobs/1/release".to_string()),
        (Method::PUT, format!("/api/worker/solutions/{sha}")),
    ];
    for (method, path) in &routes {
        for auth in [None, Some("Bearer nope"), Some("Bearer "), Some("jeton-a")] {
            let mut headers = vec![("content-type", "application/json")];
            if let Some(a) = auth {
                headers.push(("authorization", a));
            }
            // L'en-tête Tailscale ne remplace pas le jeton.
            headers.push(("Tailscale-User-Login", "moi@example.com"));
            let (st, body) = app
                .request(method.clone(), path, &headers, Body::from("{}"))
                .await;
            assert_eq!(st, StatusCode::UNAUTHORIZED, "{method} {path} {auth:?}");
            let body: Value = serde_json::from_slice(&body).unwrap();
            assert!(body["error"].is_string());
        }
    }
    // Bon jeton, sans en-tête Tailscale : accepté.
    let (st, _) = claim(&app, A, hello("a", 64_000)).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (st, _) = upload(&app, &sha, bytes).await;
    assert_eq!(st, StatusCode::CREATED);
    // Le nom déclaré doit être celui du jeton.
    let (st, _) = claim(&app, A, hello("b", 64_000)).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Sans WORKER_TOKENS, personne n'entre.
    let empty = common::spawn(AuthMode::Dev, &[]).await;
    let (st, _) = claim(&empty, A, hello("a", 64_000)).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn create_jobs_is_idempotent() {
    let app = app().await;
    let created = create(&app, json!({"kind": "preflop", "depths": [5, 10]})).await;
    assert_eq!(created.len(), 2);
    assert_eq!(created[0]["key"], job_key(5.0));
    assert_eq!(created[1]["key"], job_key(10.0));
    assert_eq!(created[0]["state"], "queued");
    assert_eq!(created[0]["priority"], 2);
    assert_eq!(
        created[0]["min_ram_mb"],
        min_ram_mb(5.0, &TreeConfig::v1(), "trivial")
    );
    assert!(
        create(&app, json!({"kind": "preflop", "depths": [5, 10]}))
            .await
            .is_empty()
    );
    assert_eq!(count(&app, "jobs").await, 2);
    // Sans profondeurs : les 46, moins les deux déjà en file.
    let rest = create(&app, json!({"kind": "preflop"})).await;
    assert_eq!(rest.len(), 44);
    assert_eq!(count(&app, "jobs").await, 46);

    // La spec du job est une `SolveSpec` (défauts de la tâche 10), relue à l'identique.
    let job = claim_ok(&app, A, "a").await;
    assert_eq!(job["key"], job_key(5.0));
    assert_eq!(job["kind"], "preflop");
    let spec: SolveSpec = serde_json::from_value(job["spec"].clone()).unwrap();
    assert_eq!(spec.depth_bb, 5.0);
    assert_eq!(spec.tree, TreeConfig::v1());
    assert_eq!(spec.first_check, 1_000_000);
    assert_eq!(spec.max_iterations, 10_000_000_000);
    assert_eq!(spec.max_seconds, 43_200.0);
    assert_eq!(
        spec.stop,
        Stability {
            ev_bb: 0.02,
            freq_pts: 1.0
        }
    );
    assert_eq!(spec.eval_samples, 10_000_000);
    assert_eq!(spec.checkpoint_every_s, 600.0);

    // Profondeur hors domaine, type inconnu : 422.
    let (st, _) = app
        .post("/api/jobs", json!({"kind": "preflop", "depths": [4]}), L)
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, _) = app.post("/api/jobs", json!({"kind": "autre"}), L).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    // Route du navigateur : en-tête Tailscale exigé.
    let (st, _) = app
        .post("/api/jobs", json!({"kind": "preflop"}), None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn claim_priority_then_age() {
    let app = app_with_lease(60.0).await;
    create(&app, json!({"kind": "preflop", "depths": [10]})).await;
    create(&app, json!({"kind": "preflop", "depths": [5]})).await;
    let selftest = create(&app, json!({"kind": "selftest"})).await;
    assert_eq!(selftest.len(), 1);
    assert_eq!(selftest[0]["priority"], 0);
    // Priorité 0 d'abord, puis le plus ancien des jobs de priorité 2.
    assert_eq!(claim_ok(&app, A, "a").await["kind"], "selftest");
    assert_eq!(claim_ok(&app, A, "a").await["key"], job_key(10.0));
    assert_eq!(claim_ok(&app, A, "a").await["key"], job_key(5.0));
    let (st, _) = claim(&app, A, hello("a", 64_000)).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn claim_waits_then_204() {
    let app = app().await;
    let t = Instant::now();
    let (st, _) = claim(&app, A, hello("a", 64_000)).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert!(
        t.elapsed() >= Duration::from_millis(950),
        "{:?}",
        t.elapsed()
    );

    // Un job créé pendant l'attente réveille l'ouvrier aussitôt.
    let t = Instant::now();
    let ((st, job), _) = tokio::join!(claim(&app, A, hello("a", 64_000)), async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        create(&app, json!({"kind": "preflop", "depths": [5]})).await
    });
    assert_eq!(st, StatusCode::OK);
    assert_eq!(job["key"], job_key(5.0));
    assert!(
        t.elapsed() < Duration::from_millis(800),
        "{:?}",
        t.elapsed()
    );
}

#[tokio::test]
async fn wrong_solver_key_gets_nothing() {
    let app = app().await;
    create(&app, json!({"kind": "preflop", "depths": [5]})).await;
    create(&app, json!({"kind": "selftest"})).await;
    let mut h = hello("a", 64_000);
    h["solver_key"] = json!("pf1-0123456789abcdef-00000000");
    let (st, _) = claim(&app, A, h).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let s = status(&app).await;
    assert_eq!(s["workers"][0]["name"], "a");
    assert_eq!(
        s["workers"][0]["solver_key"],
        "pf1-0123456789abcdef-00000000"
    );
    assert_eq!(claim_ok(&app, A, "a").await["kind"], "selftest");
}

#[tokio::test]
async fn ram_filter() {
    let app = app().await;
    create(&app, json!({"kind": "preflop", "depths": [5]})).await;
    let need = min_ram_mb(5.0, &TreeConfig::v1(), "trivial");
    let (st, _) = claim(&app, A, hello("a", need - 1)).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    // Types déclarés : un ouvrier qui ne fait que des `selftest` n'a rien.
    let mut h = hello("a", 64_000);
    h["kinds"] = json!(["selftest"]);
    let (st, _) = claim(&app, A, h).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (st, job) = claim(&app, A, hello("a", need)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(job["key"], job_key(5.0));
}

#[tokio::test]
async fn expired_lease_requeues() {
    let app = app().await;
    create(&app, json!({"kind": "preflop", "depths": [5]})).await;
    let first = claim_ok(&app, A, "a").await;
    let id = first["id"].as_i64().unwrap();
    assert_eq!(job(&app, id).await["attempts"], 1);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let again = claim_ok(&app, B, "b").await;
    assert_eq!(again["id"], id);
    let j = job(&app, id).await;
    assert_eq!(j["attempts"], 2);
    assert_eq!(j["worker"], "b");
    assert_eq!(j["state"], "running");
}

#[tokio::test]
async fn fifth_attempt_fails() {
    let app = app().await;
    create(&app, json!({"kind": "preflop", "depths": [5]})).await;
    let mut id = None;
    for attempt in 1..=5 {
        let j = claim_ok(&app, A, "a").await;
        assert_eq!(*id.get_or_insert(j["id"].clone()), j["id"], "{attempt}");
        tokio::time::sleep(Duration::from_millis(1100)).await;
    }
    let j = job(&app, id.unwrap().as_i64().unwrap()).await;
    assert_eq!(j["state"], "failed", "{j}");
    assert_eq!(j["attempts"], 5);
    assert!(j["error"].is_string());
    let (st, _) = claim(&app, A, hello("a", 64_000)).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn late_worker_is_cancelled() {
    let app = app().await;
    create(&app, json!({"kind": "preflop", "depths": [5]})).await;
    let id = claim_ok(&app, A, "a").await["id"].as_i64().unwrap();
    let (st, r) = heartbeat(&app, A, id).await;
    assert_eq!(
        (st, r["action"].as_str()),
        (StatusCode::OK, Some("continue"))
    );
    assert_eq!(job(&app, id).await["progress"]["iterations"], 1000);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(claim_ok(&app, B, "b").await["id"], id);

    // A est en retard : annulé au heartbeat, refusé à la fin, à l'échec, à la remise en file.
    let (st, r) = heartbeat(&app, A, id).await;
    assert_eq!((st, r["action"].as_str()), (StatusCode::OK, Some("cancel")));
    // La solution vient de B, détenteur (elle ne règle pas le job, que B terminera).
    let (sha, bytes) = solution(5.0);
    let (st, _) = app
        .worker_put_bytes(&format!("/api/worker/solutions/{sha}"), B, bytes)
        .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(job(&app, id).await["state"], "running");
    for (route, body) in [
        ("complete", json!({"sha256": sha})),
        ("fail", json!({"error": "x"})),
        ("release", json!({})),
    ] {
        let (st, _) = app
            .worker_post(&format!("/api/worker/jobs/{id}/{route}"), A, body)
            .await;
        assert_eq!(st, StatusCode::CONFLICT, "{route}");
    }
    let (st, r) = heartbeat(&app, B, id).await;
    assert_eq!(
        (st, r["action"].as_str()),
        (StatusCode::OK, Some("continue"))
    );

    // B termine : la solution doit être celle du job.
    let complete = |body: Value| {
        let app = &app;
        async move {
            app.worker_post(&format!("/api/worker/jobs/{id}/complete"), B, body)
                .await
        }
    };
    assert_eq!(
        complete(json!({})).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (other, other_bytes) = solution(6.0);
    assert_eq!(
        upload(&app, &other, other_bytes).await.0,
        StatusCode::CREATED
    );
    let (st, _) = complete(json!({"sha256": other})).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, _) = complete(json!({"sha256": "0".repeat(64)})).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, done) = complete(json!({"sha256": sha})).await;
    assert_eq!(st, StatusCode::OK, "{done}");
    assert_eq!(done["state"], "done");
    assert!(done["solution_id"].is_i64());
    let (st, r) = heartbeat(&app, B, id).await;
    assert_eq!((st, r["action"].as_str()), (StatusCode::OK, Some("cancel")));
    let (st, _) = heartbeat(&app, B, 9999).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn fail_and_release() {
    let app = app_with_lease(60.0).await;
    create(&app, json!({"kind": "preflop", "depths": [5, 6]})).await;
    let id5 = claim_ok(&app, A, "a").await["id"].as_i64().unwrap();
    let id6 = claim_ok(&app, A, "a").await["id"].as_i64().unwrap();
    // Remise en file (arrêt propre) : la tentative n'est pas comptée ; un ouvrier en attente
    // est réveillé.
    let ((st, j), _) = tokio::join!(claim(&app, B, hello("b", 64_000)), async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let (st, _) = app
            .worker_post(&format!("/api/worker/jobs/{id5}/release"), A, json!({}))
            .await;
        assert_eq!(st, StatusCode::OK);
    });
    assert_eq!(st, StatusCode::OK);
    assert_eq!(j["id"], id5);
    assert_eq!(job(&app, id5).await["attempts"], 1);
    // Échec déclaré par l'ouvrier : définitif, message gardé.
    let (st, j) = app
        .worker_post(
            &format!("/api/worker/jobs/{id6}/fail"),
            A,
            json!({"error": "spécification invalide"}),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(j["state"], "failed");
    assert_eq!(j["error"], "spécification invalide");
    // Le relancer depuis la page « État » le remet en file, tentatives à zéro.
    let again = create(&app, json!({"kind": "preflop", "depths": [5, 6]})).await;
    assert_eq!(again.len(), 1);
    assert_eq!(again[0]["id"], id6);
    assert_eq!(again[0]["state"], "queued");
    assert_eq!(again[0]["attempts"], 0);
    assert!(again[0]["error"].is_null());
}

#[tokio::test]
async fn cancel_from_status_page() {
    let app = app_with_lease(60.0).await;
    create(&app, json!({"kind": "preflop", "depths": [5, 6]})).await;
    let id5 = claim_ok(&app, A, "a").await["id"].as_i64().unwrap();
    let (st, j) = app
        .post(&format!("/api/jobs/{id5}/cancel"), json!({}), L)
        .await;
    assert_eq!(st, StatusCode::OK, "{j}");
    assert_eq!(j["state"], "cancelled");
    // L'ouvrier l'apprend au heartbeat suivant.
    let (_, r) = heartbeat(&app, A, id5).await;
    assert_eq!(r["action"], "cancel");
    // Un job en file s'annule aussi ; plus rien à revendiquer.
    let id6 = status(&app).await["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|j| j["key"] == job_key(6.0))
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    let (st, j) = app
        .post(&format!("/api/jobs/{id6}/cancel"), json!({}), L)
        .await;
    assert_eq!(
        (st, j["state"].as_str()),
        (StatusCode::OK, Some("cancelled"))
    );
    let (st, _) = claim(&app, A, hello("a", 64_000)).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    // Annuler deux fois ne change rien ; job inconnu : 404 ; sans en-tête : 401.
    let (st, _) = app
        .post(&format!("/api/jobs/{id6}/cancel"), json!({}), L)
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = app.post("/api/jobs/9999/cancel", json!({}), L).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = app
        .post(&format!("/api/jobs/{id6}/cancel"), json!({}), None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    // Recréer remet en file les deux.
    assert_eq!(
        create(&app, json!({"kind": "preflop", "depths": [5, 6]}))
            .await
            .len(),
        2
    );
}

#[tokio::test]
async fn upload_is_verified_and_idempotent() {
    let app = app().await;
    let (sha, bytes) = solution(20.0);

    // SHA-256 différent du corps, mal formé : 422.
    let (st, _) = upload(&app, &"0".repeat(64), bytes.clone()).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, _) = upload(&app, "xyz", bytes.clone()).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    // Fichier illisible au bon SHA : 422.
    let junk = b"pas une solution".to_vec();
    let (st, _) = upload(&app, &sha256_hex(&junk), junk).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    // En-tête incohérent (clé ≠ abstraction et arbre, profondeur hors domaine) : 422.
    for edit in [
        (|s: &mut PreflopSolution| s.header.abstraction_id = "none".into())
            as fn(&mut PreflopSolution),
        |s| s.header.depth_bb = 160.0,
    ] {
        let (bad_sha, bad) = solution_with(20.0, edit);
        let (st, body) = upload(&app, &bad_sha, bad).await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    // Solution cohérente d'une autre `solver_key` que celle du serveur : 409.
    let (other_sha, other) = solution_with(20.0, |s| {
        s.header.abstraction_id = "0123456789abcdef".into();
        s.header.solver_key = solver_key("0123456789abcdef", &TreeConfig::v1());
    });
    let (st, _) = upload(&app, &other_sha, other).await;
    assert_eq!(st, StatusCode::CONFLICT);
    // Corps au-delà de 16 Mo : refusé avant lecture complète.
    let huge = vec![0u8; (16 << 20) + 1];
    let (st, _) = upload(&app, &sha256_hex(&huge), huge).await;
    assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(count(&app, "solutions").await, 0);
    assert!(files(&app).is_empty(), "{:?}", files(&app));

    // Deux PUT identiques : une ligne, un fichier, aucun .tmp.
    let (st, first) = upload(&app, &sha, bytes.clone()).await;
    assert_eq!(st, StatusCode::CREATED, "{first}");
    assert_eq!(first["sha256"], sha);
    assert_eq!(first["created"], true);
    let (st, second) = upload(&app, &sha, bytes.clone()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(second["created"], false);
    assert_eq!(second["id"], first["id"]);
    assert_eq!(count(&app, "solutions").await, 1);
    let name = format!("{sha}.pfsol");
    assert_eq!(files(&app), std::slice::from_ref(&name));
    assert_eq!(std::fs::read(app.solutions_dir.join(&name)).unwrap(), bytes);

    // Manifeste tiré de l'en-tête.
    let row: (String, String, f64, String, i64, String) = sqlx::query_as(
        "SELECT kind, solver_key, depth_bb, path, size, worker FROM solutions WHERE sha256 = ?",
    )
    .bind(&sha)
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    assert_eq!(
        row,
        (
            "preflop".into(),
            key(),
            20.0,
            name.clone(),
            bytes.len() as i64,
            "uniform".into()
        )
    );

    // Fichier perdu (volume reconstruit) : le même PUT le réécrit, sans nouvelle ligne.
    std::fs::remove_file(app.solutions_dir.join(&name)).unwrap();
    let (st, _) = upload(&app, &sha, bytes.clone()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(files(&app), [name]);
    assert_eq!(count(&app, "solutions").await, 1);
}

#[tokio::test]
async fn upload_without_job() {
    let app = app().await;
    let (sha, bytes) = solution(5.0);
    let (st, _) = upload(&app, &sha, bytes).await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(count(&app, "jobs").await, 0);
    let s = status(&app).await;
    assert_eq!(s["depths"][0]["depth_bb"], 5.0);
    assert_eq!(s["depths"][0]["state"], "computed");
    // Une profondeur déjà calculée ne crée pas de job.
    let created = create(&app, json!({"kind": "preflop", "depths": [5, 6]})).await;
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["key"], job_key(6.0));
}

#[tokio::test]
async fn status_view() {
    let app = app_with_lease(60.0).await;
    let (sha, bytes) = solution(5.0);
    upload(&app, &sha, bytes).await;
    create(&app, json!({"kind": "preflop", "depths": [6, 7]})).await;
    claim_ok(&app, A, "a").await;

    let s = status(&app).await;
    assert_eq!(s["solver_key"], key());
    let depths = s["depths"].as_array().unwrap();
    assert_eq!(depths.len(), 46);
    for (d, expected) in depths.iter().zip(DEPTHS) {
        assert_eq!(d["depth_bb"], expected);
        let state = match expected {
            5.0 => "computed",
            6.0 => "running",
            _ => "missing",
        };
        assert_eq!(d["state"], state, "{expected}");
    }
    let w = &s["workers"][0];
    assert_eq!(
        (&w["name"], &w["threads"], &w["ram_mb"], &w["arch"]),
        (&json!("a"), &json!(4), &json!(64_000), &json!("aarch64"))
    );
    assert!(w["seen_ago_s"].as_f64().unwrap() >= 0.0);
    let jobs = s["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0]["state"], "running");
    assert_eq!(jobs[0]["depth_bb"], 6.0);
    assert_eq!(jobs[1]["state"], "queued");
    assert!(s["last_selftest"].is_null());

    // Un seul `selftest` en file ou en cours à la fois ; rapport gardé.
    let st1 = create(&app, json!({"kind": "selftest"})).await;
    assert!(create(&app, json!({"kind": "selftest"})).await.is_empty());
    assert_eq!(status(&app).await["last_selftest"]["state"], "queued");
    let id = claim_ok(&app, A, "a").await["id"].as_i64().unwrap();
    assert_eq!(st1[0]["id"], id);
    assert!(create(&app, json!({"kind": "selftest"})).await.is_empty());
    let (st, _) = app
        .worker_post(&format!("/api/worker/jobs/{id}/complete"), A, json!({}))
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let report = json!([{"name": "seven_card", "ok": true}]);
    let (st, _) = app
        .worker_post(
            &format!("/api/worker/jobs/{id}/complete"),
            A,
            json!({"result": report}),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let last = status(&app).await["last_selftest"].clone();
    assert_eq!(last["state"], "done");
    assert_eq!(last["result"], report);
    // Le précédent fini, un nouveau peut partir.
    assert_eq!(create(&app, json!({"kind": "selftest"})).await.len(), 1);
}

#[tokio::test]
async fn unique_seq_index() {
    let db = open_db("sqlite::memory:").await.unwrap();
    sqlx::query(
        "INSERT INTO sessions (id, name, created_at, players_json, hero_index, levels_json, \
         level_index, stacks_json, stacks_estimated_json, next_button) \
         VALUES (1, 's', 't', '[]', 0, '[]', 0, '[]', '[]', 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    let insert = || {
        sqlx::query(
            "INSERT INTO hands (session_id, seq, created_at, notation, canonical, ctx_json, \
             n_players, engine_version) VALUES (1, 1, 't', '', '', '{}', 2, 'v')",
        )
        .execute(&db)
    };
    insert().await.unwrap();
    assert!(insert().await.is_err());
}

#[tokio::test]
async fn lone_late_holder_takes_job_back() {
    let app = app().await;
    create(&app, json!({"kind": "preflop", "depths": [5]})).await;
    let id = claim_ok(&app, A, "a").await["id"].as_i64().unwrap();
    // L'ouvrier dort plus longtemps que son bail ; la page « État » remet le job en file, en
    // gardant son dernier détenteur.
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let j = job(&app, id).await;
    assert_eq!(
        (j["state"].as_str(), j["worker"].as_str()),
        (Some("queued"), Some("a"))
    );
    // Personne ne l'a repris : le heartbeat le lui rend, tentative non comptée.
    let (st, r) = heartbeat(&app, A, id).await;
    assert_eq!(
        (st, r["action"].as_str()),
        (StatusCode::OK, Some("continue"))
    );
    let j = job(&app, id).await;
    assert_eq!(
        (j["state"].as_str(), &j["attempts"]),
        (Some("running"), &json!(1))
    );
    // De même pour `complete` après une nouvelle expiration.
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let (sha, bytes) = solution(5.0);
    assert_eq!(upload(&app, &sha, bytes).await.0, StatusCode::CREATED);
    let (st, done) = app
        .worker_post(
            &format!("/api/worker/jobs/{id}/complete"),
            A,
            json!({"sha256": sha}),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{done}");
    assert_eq!(
        (done["state"].as_str(), &done["attempts"]),
        (Some("done"), &json!(1))
    );
}

#[tokio::test]
async fn upload_settles_pending_jobs() {
    let app = app_with_lease(60.0).await;
    create(&app, json!({"kind": "preflop", "depths": [5, 6, 7, 8]})).await;
    let id5 = claim_ok(&app, A, "a").await["id"].as_i64().unwrap();
    let id6 = claim_ok(&app, B, "b").await["id"].as_i64().unwrap();
    assert_eq!(job(&app, id6).await["key"], job_key(6.0));
    let id = |d: f64| {
        let app = &app;
        async move {
            status(app).await["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["key"] == job_key(d))
                .unwrap()["id"]
                .as_i64()
                .unwrap()
        }
    };
    let (id7, id8) = (id(7.0).await, id(8.0).await);
    app.post(&format!("/api/jobs/{id7}/cancel"), json!({}), L)
        .await;
    // Solutions téléversées par `a` (push-mirror) : jobs en file, annulés ou détenus par un autre
    // ouvrier → terminés avec leur solution ; celui que `a` détient reste à lui.
    for d in [5.0, 6.0, 7.0, 8.0] {
        let (sha, bytes) = solution(d);
        assert_eq!(upload(&app, &sha, bytes).await.0, StatusCode::CREATED);
    }
    for i in [id6, id7, id8] {
        let j = job(&app, i).await;
        assert_eq!(j["state"], "done", "{j}");
        assert!(j["solution_id"].is_i64());
    }
    assert_eq!(job(&app, id5).await["state"], "running");
    // `b` l'apprend au heartbeat ; sa fin avec la même solution est acceptée telle quelle.
    let (_, r) = heartbeat(&app, B, id6).await;
    assert_eq!(r["action"], "cancel");
    let (sha6, _) = solution(6.0);
    let (st, _) = app
        .worker_post(
            &format!("/api/worker/jobs/{id6}/complete"),
            B,
            json!({"sha256": sha6}),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (sha5, _) = solution(5.0);
    let (st, _) = app
        .worker_post(
            &format!("/api/worker/jobs/{id5}/complete"),
            A,
            json!({"sha256": sha5}),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    // Plus rien à calculer.
    let (st, _) = claim(&app, A, hello("a", 64_000)).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn create_after_computed_does_not_requeue() {
    let app = app().await;
    let id = create(&app, json!({"kind": "preflop", "depths": [5]})).await[0]["id"]
        .as_i64()
        .unwrap();
    app.post(&format!("/api/jobs/{id}/cancel"), json!({}), L)
        .await;
    // Ligne de solution posée directement (sans passer par le téléversement qui règle le job).
    sqlx::query(
        "INSERT INTO solutions (sha256, kind, solver_key, depth_bb, tree_json, path, size, \
         stability_json, iterations, worker, created_at) \
         VALUES ('x', 'preflop', ?, 5.0, '{}', 'x.pfsol', 1, '{}', 0, 'w', 't')",
    )
    .bind(key())
    .execute(&app.state.db)
    .await
    .unwrap();
    assert!(
        create(&app, json!({"kind": "preflop", "depths": [5]}))
            .await
            .is_empty()
    );
    assert_eq!(job(&app, id).await["state"], "cancelled");
}
