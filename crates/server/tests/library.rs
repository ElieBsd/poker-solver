//! Bibliothèque préflop en mémoire : chargement au démarrage, rechargement au téléversement,
//! `GET /api/preflop/node`, analyse des mains sur la bibliothèque (spec 1.2 § 8.3, § 9).

mod common;

use axum::http::StatusCode;
use common::{TestApp, spawn_on, spawn_with, test_config};
use engine::preflop::{DEPTHS, PreflopSolution, TreeConfig, sha256_hex, solver_key};
use serde_json::{Value, json};
use server::jobs::{NewSolution, insert_solution};
use server::{AuthMode, Config, open_db};

const L: Option<&str> = Some("moi@example.com");
const TOKEN: &str = "jeton";

fn config() -> Config {
    let mut c = test_config(AuthMode::Tailscale, &[]);
    c.worker_tokens = vec![("mac".into(), TOKEN.into())];
    c
}

async fn app() -> TestApp {
    spawn_with(config()).await
}

fn uniform(depth: f64) -> PreflopSolution {
    PreflopSolution::uniform(depth, &TreeConfig::v1(), "trivial")
}

/// Session HU (héros au siège 0), niveau 200/400, tapis donnés.
async fn hu_session(app: &TestApp, stacks: [u32; 2]) -> i64 {
    let (st, s) = app
        .post(
            "/api/sessions",
            json!({
                "name": "HU",
                "players": ["Héros", "Léa"],
                "hero_index": 0,
                "start_stack": stacks[0],
                "levels": [{"sb": 200, "bb": 400}],
            }),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{s}");
    let id = s["id"].as_i64().unwrap();
    let (st, _) = app
        .patch(&format!("/api/sessions/{id}"), json!({"stacks": stacks}), L)
        .await;
    assert_eq!(st, StatusCode::OK);
    id
}

async fn node(app: &TestApp, query: &str) -> (StatusCode, Value) {
    app.get(&format!("/api/preflop/node?{query}"), L).await
}

#[tokio::test]
async fn preflop_node_view() {
    let app = app().await;
    // Bibliothèque vide : 404 JSON.
    let (st, v) = node(&app, "stack_bb=13.4&sb_post=0.5&path=").await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{v}");
    assert_eq!(v["error"], "Nœud absent de la bibliothèque.");

    for d in [13.0, 14.0] {
        assert_eq!(
            app.upload_solution(TOKEN, &uniform(d)).await,
            StatusCode::CREATED
        );
    }
    let (st, v) = node(&app, "stack_bb=13.4&sb_post=0.5&path=").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["kind"], "SbOpen");
    assert_eq!(v["actor"], "Sb");
    let actions = v["actions"].as_array().unwrap();
    let k = actions.len();
    assert!(k >= 2, "{v}");
    for field in ["freq", "ev"] {
        let rows = v[field].as_array().unwrap();
        assert_eq!(rows.len(), 169, "{field}");
        assert!(rows.iter().all(|r| r.as_array().unwrap().len() == k));
    }
    assert!((v["freq"][0][0].as_f64().unwrap() - 1.0 / k as f64).abs() < 1e-6);
    assert_eq!(v["ev"][168][k - 1], 0.0);
    assert_eq!(v["reach_sb"].as_array().unwrap().len(), 169);
    assert_eq!(v["reach_bb"].as_array().unwrap().len(), 169);
    assert_eq!(v["reach_bb"][7], 1.0);
    assert_eq!(v["depths"], json!([13.0, 14.0]));
    assert_eq!(v["interpolated"], true);
    // Solution `uniform` : stabilité non mesurée.
    assert_eq!(v["stability_bb"], Value::Null);

    // Lecture directe d'un nœud enfant ; `sb_post` facultatif.
    let child = actions[1].as_str().unwrap().to_string();
    let (st, c) = node(&app, &format!("stack_bb=14&path={child}")).await;
    assert_eq!(st, StatusCode::OK, "{c}");
    assert_eq!(c["depths"], json!([14.0]));
    assert_eq!(c["interpolated"], false);
    assert_eq!(c["actor"], "Bb");

    // Nœud absent, profondeur hors bibliothèque, paramètres illisibles.
    let (st, v) = node(&app, "stack_bb=13.4&path=raise:99").await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(v["error"], "Nœud absent de la bibliothèque.");
    assert_eq!(
        node(&app, "stack_bb=40&path=").await.0,
        StatusCode::NOT_FOUND
    );
    for q in [
        "path=",
        "stack_bb=abc&path=",
        "stack_bb=NaN&path=",
        "stack_bb=-3&path=",
    ] {
        assert_eq!(
            node(&app, q).await.0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{q}"
        );
    }
    // Sans en-tête de connexion : 401.
    assert_eq!(
        app.get("/api/preflop/node?stack_bb=13&path=", None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

/// Tapis effectif hors de [5, 150] bb : arbre de 5 bb ou de 150 bb, comme l'analyse.
#[tokio::test]
async fn node_outside_the_grid_reads_the_bounds() {
    let app = app().await;
    app.upload_solution(TOKEN, &uniform(5.0)).await;
    app.upload_solution(TOKEN, &uniform(150.0)).await;
    let (st, v) = node(&app, "stack_bb=3&path=").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["depths"], json!([5.0]));
    let (st, v) = node(&app, "stack_bb=400&path=").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["depths"], json!([150.0]));
}

#[tokio::test]
async fn hand_analysed_with_library() {
    let app = app().await;
    app.upload_solution(TOKEN, &uniform(9.0)).await;
    let sid = hu_session(&app, [3600, 8000]).await;
    let (st, h) = app
        .post(
            &format!("/api/sessions/{sid}/hands"),
            json!({"line": "s k9s a"}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{h}");
    let d = &h["decisions"][0];
    assert_eq!(d["node"], "SbOpen");
    assert_eq!(d["quality"], "ApproxTree", "{d}");
    assert_eq!(d["tree_path"], "");
    assert!((d["stack_bb"].as_f64().unwrap() - 9.0).abs() < 1e-9);
    // Une EV par action de l'arbre de 9 bb, la grille se lit à la même adresse.
    let (st, v) = node(&app, "stack_bb=9&sb_post=0.5&path=").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        d["actions"].as_array().unwrap().len(),
        v["actions"].as_array().unwrap().len()
    );
}

/// Ligne `solutions` et fichier écrits directement (comme un téléversement passé).
async fn store(db: &sqlx::SqlitePool, dir: &std::path::Path, s: &PreflopSolution) -> String {
    let bytes = s.encode();
    store_bytes(db, dir, s, &bytes, Some(&bytes)).await
}

/// `row` : solution décrite par la ligne ; `file` : octets écrits (aucun : fichier manquant).
async fn store_bytes(
    db: &sqlx::SqlitePool,
    dir: &std::path::Path,
    row: &PreflopSolution,
    sha_of: &[u8],
    file: Option<&[u8]>,
) -> String {
    let sha = sha256_hex(sha_of);
    let name = format!("{sha}.pfsol");
    std::fs::create_dir_all(dir).unwrap();
    if let Some(b) = file {
        std::fs::write(dir.join(&name), b).unwrap();
    }
    let h = &row.header;
    let mut conn = db.acquire().await.unwrap();
    insert_solution(
        &mut conn,
        &NewSolution {
            sha256: &sha,
            solver_key: &h.solver_key,
            depth_bb: h.depth_bb,
            tree_json: "{}",
            path: &name,
            size: 1,
            stability_json: "{}",
            iterations: 0,
            duration_s: None,
            worker: "t",
        },
    )
    .await
    .unwrap();
    sha
}

/// Solution `uniform` marquée : EV de la première case de la racine.
fn marked(depth: f64, abstraction: &str, mark: f32) -> PreflopSolution {
    let mut s = PreflopSolution::uniform(depth, &TreeConfig::v1(), abstraction);
    s.nodes[0].ev[0] = mark;
    s
}

/// Chargement au démarrage : solutions de la `solver_key` courante seulement, la plus récente
/// lisible de chaque profondeur ; fichiers manquants, illisibles ou incohérents ignorés.
#[tokio::test]
async fn startup_loads_latest_valid_solution_per_depth() {
    let c = config();
    let db = open_db(&c.database_url).await.unwrap();
    let dir = c.solutions_dir.clone();
    // 20 bb : deux solutions, la plus récente gagne.
    store(&db, &dir, &marked(20.0, "trivial", 1.0)).await;
    store(&db, &dir, &marked(20.0, "trivial", 2.0)).await;
    // 13 bb : la plus récente est corrompue, la précédente est lue.
    store(&db, &dir, &marked(13.0, "trivial", 3.0)).await;
    let bad = marked(13.0, "trivial", 4.0);
    store_bytes(&db, &dir, &bad, b"corrompu", Some(b"corrompu")).await;
    // 14 bb : fichier manquant.
    let missing = marked(14.0, "trivial", 5.0);
    store_bytes(&db, &dir, &missing, &missing.encode(), None).await;
    // 30 bb : fichier d'une autre profondeur que sa ligne (en-tête à 31 bb).
    let other_depth = marked(31.0, "trivial", 6.0);
    store_bytes(
        &db,
        &dir,
        &marked(30.0, "trivial", 6.0),
        &other_depth.encode(),
        Some(&other_depth.encode()),
    )
    .await;
    // 40 bb : en-tête incohérent (solver_key qui ne suit pas l'abstraction).
    let mut forged = marked(40.0, "trivial", 7.0);
    forged.header.abstraction_id = "autre".into();
    store(&db, &dir, &forged).await;
    // 50 bb : autre solver_key.
    store(&db, &dir, &marked(50.0, "autre", 8.0)).await;

    let app = spawn_on(db, c).await;
    let lib = app.state.library.get();
    assert_eq!(lib.depths(), vec![13.0, 20.0]);
    assert_eq!(lib.node(20.0, "").unwrap().ev[0], 2.0);
    assert_eq!(lib.node(13.0, "").unwrap().ev[0], 3.0);
}

/// Téléversements : nouvelle solution d'une profondeur déjà chargée (remplace), rejouée (rien ne
/// change), fichier perdu puis réécrit (relu).
#[tokio::test]
async fn upload_reloads_library() {
    let app = app().await;
    let first = marked(20.0, "trivial", 1.0);
    let second = marked(20.0, "trivial", 2.0);
    assert_eq!(
        app.upload_solution(TOKEN, &first).await,
        StatusCode::CREATED
    );
    assert_eq!(app.state.library.get().node(20.0, "").unwrap().ev[0], 1.0);
    assert_eq!(
        app.upload_solution(TOKEN, &second).await,
        StatusCode::CREATED
    );
    assert_eq!(app.state.library.get().node(20.0, "").unwrap().ev[0], 2.0);
    // L'ancienne rejouée : déjà connue, la plus récente reste.
    assert_eq!(app.upload_solution(TOKEN, &first).await, StatusCode::OK);
    assert_eq!(app.state.library.get().node(20.0, "").unwrap().ev[0], 2.0);
    assert_eq!(app.state.library.get().depths(), vec![20.0]);
}

/// Fichier perdu (absent au démarrage : la solution précédente de la profondeur est lue) puis
/// réécrit par un téléversement rejoué : le dossier est relu, la plus récente est chargée.
#[tokio::test]
async fn rewritten_file_is_reloaded() {
    let c = config();
    let db = open_db(&c.database_url).await.unwrap();
    let dir = c.solutions_dir.clone();
    store(&db, &dir, &marked(20.0, "trivial", 1.0)).await;
    let lost = marked(20.0, "trivial", 2.0);
    store_bytes(&db, &dir, &lost, &lost.encode(), None).await;
    let app = spawn_on(db, c).await;
    assert_eq!(app.state.library.get().node(20.0, "").unwrap().ev[0], 1.0);
    assert_eq!(app.upload_solution(TOKEN, &lost).await, StatusCode::OK);
    assert_eq!(app.state.library.get().node(20.0, "").unwrap().ev[0], 2.0);
    app.wait_reanalysis().await;
}

/// Mesure de substitution (critère § 14.7, la vraie mesure du conteneur est la tâche 17) : 46
/// solutions `uniform` (tableaux pleins, même taille en mémoire qu'une vraie solution) chargées.
#[tokio::test]
#[ignore = "mesure"]
async fn container_memory_proxy() {
    let app = app().await;
    for d in DEPTHS {
        app.upload_solution(TOKEN, &uniform(d)).await;
    }
    assert_eq!(app.state.library.get().depths(), DEPTHS.to_vec());
    let bytes = app.state.library.approx_bytes();
    let t = std::time::Instant::now();
    let reloaded = server::library::load_all(
        &app.state.db,
        &app.state.config.solutions_dir,
        &solver_key("trivial", &TreeConfig::v1()),
    )
    .await;
    let load_ms = t.elapsed().as_secs_f64() * 1e3;
    let files: u64 = std::fs::read_dir(&app.solutions_dir)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    println!(
        "46 solutions : {:.1} Mo en mémoire (estimation), {:.1} Ko de fichiers, relues en {:.1} ms",
        bytes as f64 / 1e6,
        files as f64 / 1e3,
        load_ms
    );
    assert_eq!(reloaded.len(), 46);
    assert!(bytes < 50_000_000, "{bytes}");
}
