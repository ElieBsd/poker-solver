//! Ré-analyse de fond (spec 1.2 § 9.8, critère § 14.6) : après chaque solution acceptée, au
//! démarrage si la `solver_key` a changé, et sur demande (`POST /api/reanalyze`).

mod common;

use axum::http::StatusCode;
use common::{TestApp, spawn_on, test_config};
use engine::analysis::{DirectSolver, analyse_hand};
use engine::notation::{SessionCtx, parse_line};
use engine::preflop::{Library, PreflopSolution, TreeConfig, sha256_hex, solver_key};
use serde_json::{Value, json};
use server::jobs::{NewSolution, insert_solution};
use server::{AuthMode, Config, open_db};
use std::sync::Arc;
use std::time::{Duration, Instant};

const L: Option<&str> = Some("moi@example.com");
const TOKEN: &str = "jeton";
const MISSING_20: &str = "Profondeur de 20 bb pas encore calculée : voir la page État.";

fn config(abstraction: &str) -> Config {
    let mut c = test_config(AuthMode::Tailscale, &[]);
    c.worker_tokens = vec![("mac".into(), TOKEN.into())];
    c.solver_abstraction = abstraction.into();
    c
}

async fn start(db: &sqlx::SqlitePool, c: Config) -> TestApp {
    let app = spawn_on(db.clone(), c).await;
    app.wait_reanalysis().await;
    app
}

fn uniform(depth: f64, abstraction: &str) -> PreflopSolution {
    PreflopSolution::uniform(depth, &TreeConfig::v1(), abstraction)
}

/// Session HU à 20 bb (8 000 / 8 000, niveau 200/400), héros au siège 0.
async fn session_20bb(app: &TestApp) -> i64 {
    let (st, s) = app
        .post(
            "/api/sessions",
            json!({
                "name": "HU",
                "players": ["Héros", "Léa"],
                "hero_index": 0,
                "start_stack": 8000,
                "levels": [{"sb": 200, "bb": 400}],
            }),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{s}");
    s["id"].as_i64().unwrap()
}

async fn post_hand(app: &TestApp, sid: i64, line: &str, draft: bool) -> Value {
    let (st, h) = app
        .post(
            &format!("/api/sessions/{sid}/hands"),
            json!({"line": line, "draft": draft}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{h}");
    h
}

async fn hand(app: &TestApp, id: &Value) -> Value {
    let (st, h) = app.get(&format!("/api/hands/{id}"), L).await;
    assert_eq!(st, StatusCode::OK, "{h}");
    h
}

async fn session(app: &TestApp, id: i64) -> Value {
    let (st, v) = app.get(&format!("/api/sessions/{id}"), L).await;
    assert_eq!(st, StatusCode::OK);
    v
}

async fn analysed_key(db: &sqlx::SqlitePool) -> Option<String> {
    sqlx::query_scalar("SELECT value FROM settings WHERE key = 'analysis_solver_key'")
        .fetch_optional(db)
        .await
        .unwrap()
}

#[tokio::test]
async fn reanalysis_after_upload() {
    let c = config("trivial");
    let db = open_db(&c.database_url).await.unwrap();
    let app = start(&db, c).await;
    let sid = session_20bb(&app).await;
    let h = post_hand(&app, sid, "s k9s 800", false).await;
    let d = &h["decisions"][0];
    assert_eq!(d["quality"], "NoReference", "{d}");
    assert_eq!(d["reason"], MISSING_20);
    let draft = post_hand(&app, sid, "s k9s 800", true).await;
    assert_eq!(draft["decisions"], json!([]));
    let before = session(&app, sid).await;

    app.upload_solution(TOKEN, &uniform(20.0, "trivial")).await;
    // Sans action de l'utilisateur : la main change de badge.
    app.wait_reanalysis().await;
    let after = hand(&app, &h["id"]).await;
    let d = &after["decisions"][0];
    assert_eq!(d["quality"], "ApproxTree", "{d}");
    assert_eq!(d["node"], "SbOpen");
    assert_eq!(d["played"], "raise:2");
    assert_eq!(d["reason"], Value::Null);
    // Le reste de la main n'a pas bougé ; brouillon sans décision ; session intacte.
    for f in ["notation", "canonical", "ctx", "record", "is_draft", "seq"] {
        assert_eq!(after[f], h[f], "{f}");
    }
    assert_eq!(hand(&app, &draft["id"]).await["decisions"], json!([]));
    let now = session(&app, sid).await;
    for f in ["ctx", "stacks_estimated", "hand_count", "ended"] {
        assert_eq!(now[f], before[f], "{f}");
    }
    assert_eq!(now["hands"][1]["headline"]["quality"], "ApproxTree");
    assert_eq!(
        analysed_key(&db).await.as_deref(),
        Some(solver_key("trivial", &TreeConfig::v1()).as_str())
    );
}

#[tokio::test]
async fn reanalyze_route() {
    let c = config("trivial");
    let db = open_db(&c.database_url).await.unwrap();
    let app = start(&db, c).await;
    let sid = session_20bb(&app).await;
    let h = post_hand(&app, sid, "s k9s 800", false).await;
    // Décisions effacées à la main : la ré-analyse demandée les recalcule.
    sqlx::query("DELETE FROM decisions")
        .execute(&db)
        .await
        .unwrap();
    let (st, _) = app.post("/api/reanalyze", json!({}), L).await;
    assert_eq!(st, StatusCode::ACCEPTED);
    app.wait_reanalysis().await;
    assert_eq!(hand(&app, &h["id"]).await["decisions"], h["decisions"]);
    // Derrière l'en-tête de connexion.
    assert_eq!(
        app.post("/api/reanalyze", json!({}), None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

/// Solution écrite directement dans le dossier et la table (comme par un serveur précédent).
async fn store(db: &sqlx::SqlitePool, dir: &std::path::Path, s: &PreflopSolution) {
    let bytes = s.encode();
    let sha = sha256_hex(&bytes);
    let name = format!("{sha}.pfsol");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(&name), &bytes).unwrap();
    let mut conn = db.acquire().await.unwrap();
    insert_solution(
        &mut conn,
        &NewSolution {
            sha256: &sha,
            solver_key: &s.header.solver_key,
            depth_bb: s.header.depth_bb,
            tree_json: "{}",
            path: &name,
            size: bytes.len() as i64,
            stability_json: "{}",
            iterations: 0,
            duration_s: None,
            worker: "t",
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn reanalysis_on_key_change() {
    let c = config("trivial");
    let dir = c.solutions_dir.clone();
    let db = open_db(&c.database_url).await.unwrap();
    let first = start(&db, c.clone()).await;
    let key_a = solver_key("trivial", &TreeConfig::v1());
    assert_eq!(analysed_key(&db).await.as_deref(), Some(key_a.as_str()));
    let sid = session_20bb(&first).await;
    let h = post_hand(&first, sid, "s k9s 800", false).await;
    assert_eq!(h["decisions"][0]["quality"], "NoReference");

    // Même clé au redémarrage : aucune ré-analyse.
    let again = spawn_on(db.clone(), c.clone()).await;
    assert!(again.state.reanalysis.is_idle());

    // Nouvelle abstraction : sa solution de 20 bb existe déjà, les mains sont ré-analysées au
    // démarrage.
    store(&db, &dir, &uniform(20.0, "autre")).await;
    let mut c2 = config("autre");
    c2.solutions_dir = dir.clone();
    let second = spawn_on(db.clone(), c2).await;
    assert_eq!(second.state.library.get().depths(), vec![20.0]);
    second.wait_reanalysis().await;
    assert_eq!(
        hand(&second, &h["id"]).await["decisions"][0]["quality"],
        "ApproxTree"
    );
    let key_b = solver_key("autre", &TreeConfig::v1());
    assert_eq!(analysed_key(&db).await.as_deref(), Some(key_b.as_str()));
    drop((first, again));
}

/// Une main modifiée pendant la ré-analyse (entre sa lecture et l'écriture de ses décisions) :
/// les décisions finales sont celles de la nouvelle ligne.
#[tokio::test]
async fn concurrent_edit_wins() {
    let c = config("trivial");
    let db = open_db(&c.database_url).await.unwrap();
    let app = start(&db, c).await;
    let sid = session_20bb(&app).await;
    let h = post_hand(&app, sid, "s k9s 800", false).await;
    let ctx: SessionCtx = serde_json::from_value(h["ctx"].clone()).unwrap();

    // Écritures de la ré-analyse suspendues ; la main est lue et analysée, puis attend.
    let hold = app.state.reanalysis.hold_writes().await;
    let solution = uniform(20.0, "trivial");
    app.upload_solution(TOKEN, &solution).await;
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.state.reanalysis.waiting_writes() == 0 {
        assert!(
            Instant::now() < deadline,
            "ré-analyse jamais arrivée à l'écriture"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (st, edited) = app
        .put(
            &format!("/api/hands/{}", h["id"]),
            json!({"line": "s k9s a", "draft": false}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{edited}");
    drop(hold);
    app.wait_reanalysis().await;
    assert!(app.state.reanalysis.retried() >= 1);

    let fin = hand(&app, &h["id"]).await;
    assert_eq!(fin["notation"], "s k9s a");
    let rec = parse_line(&ctx, "s k9s a").record.unwrap();
    let lib = Library::new(vec![Arc::new(solution)]);
    let expected = serde_json::to_value(analyse_hand(&rec, &mut DirectSolver, &lib)).unwrap();
    assert_eq!(fin["decisions"], expected);
    assert_eq!(fin["decisions"][0]["played"], "jam");
    assert_eq!(fin["decisions"], edited["decisions"]);
}

/// Une main dont l'analyse panique (bogue de la traduction ou de l'interpolation) est notée et
/// laissée : les mains suivantes sont ré-analysées, le passage se termine et la clé analysée est
/// écrite (pas de nouveau passage à chaque démarrage).
#[tokio::test]
async fn panicking_hand_is_skipped() {
    let c = config("trivial");
    let db = open_db(&c.database_url).await.unwrap();
    let app = start(&db, c).await;
    // Deux sessions identiques (la seconde main d'une session aurait d'autres tapis) ; la main
    // qui panique est lue la première.
    let bad = post_hand(&app, session_20bb(&app).await, "s k9s 800", false).await;
    let good = post_hand(&app, session_20bb(&app).await, "s k9s 800", false).await;
    assert!(bad["id"].as_i64() < good["id"].as_i64());
    app.state
        .reanalysis
        .panic_on_hand(bad["id"].as_i64().unwrap());
    app.upload_solution(TOKEN, &uniform(20.0, "trivial")).await;
    app.wait_reanalysis().await;
    assert_eq!(
        hand(&app, &good["id"]).await["decisions"][0]["quality"],
        "ApproxTree"
    );
    // La main en échec garde ses décisions précédentes.
    assert_eq!(hand(&app, &bad["id"]).await["decisions"], bad["decisions"]);
    assert_eq!(
        analysed_key(&db).await.as_deref(),
        Some(solver_key("trivial", &TreeConfig::v1()).as_str())
    );
}
