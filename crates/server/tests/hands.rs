mod common;
use axum::http::StatusCode;
use common::TestApp;
use serde_json::{Value, json};
use server::AuthMode;

const L: Option<&str> = Some("moi@example.com");

async fn app() -> TestApp {
    common::spawn(AuthMode::Tailscale, &[]).await
}

/// Session « HU » : 2 joueurs (héros au siège 0), tapis 3 600 puis 3 600 / 8 000, niveau 200/400.
async fn hu_session(app: &TestApp) -> i64 {
    let (st, s) = app
        .post(
            "/api/sessions",
            json!({
                "name": "HU",
                "players": ["Héros", "Léa"],
                "hero_index": 0,
                "start_stack": 3600,
                "levels": [{"sb": 200, "bb": 400}],
            }),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let id = s["id"].as_i64().unwrap();
    let (st, _) = app
        .patch(
            &format!("/api/sessions/{id}"),
            json!({"stacks": [3600, 8000]}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    id
}

async fn post_hand(app: &TestApp, session: i64, line: &str, draft: bool) -> (StatusCode, Value) {
    app.post(
        &format!("/api/sessions/{session}/hands"),
        json!({"line": line, "draft": draft}),
        L,
    )
    .await
}

async fn session(app: &TestApp, id: i64) -> Value {
    let (st, v) = app.get(&format!("/api/sessions/{id}"), L).await;
    assert_eq!(st, StatusCode::OK);
    v
}

fn action_ev(decision: &Value, action: &str) -> f64 {
    decision["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["action"] == action)
        .unwrap()["ev_bb"]
        .as_f64()
        .unwrap()
}

#[tokio::test]
async fn main_b_end_to_end() {
    let app = app().await;
    let sid = hu_session(&app).await;
    // Le contexte que le front passera à `parse_line` est celui que renvoie la session.
    let ctx: engine::notation::SessionCtx =
        serde_json::from_value(session(&app, sid).await["ctx"].clone()).unwrap();
    assert!(engine::notation::parse_line(&ctx, "s k9s a").can_save);

    let (st, h) = post_hand(&app, sid, "s k9s a", false).await;
    assert_eq!(st, StatusCode::CREATED, "{h}");
    assert_eq!(h["canonical"], "s K9s a");
    assert_eq!(h["is_draft"], false);
    assert_eq!(h["session_id"], sid);
    assert_eq!(h["seq"], 1);
    let d = h["decisions"].as_array().unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0]["node"], "SbOpen");
    assert_eq!(d[0]["best"], json!(["jam"]));
    assert_eq!(d[0]["quality"], "ApproxModel");
    assert_eq!(d[0]["played"], "jam");
    assert_eq!(d[0]["seat"], 0);
    assert_eq!(d[0]["hero_class"], "K9s");
    assert_eq!(d[0]["street"], "Preflop");
    assert!((action_ev(&d[0], "jam") - 0.5576).abs() < 1e-3, "{}", d[0]);

    // La lecture redonne exactement la même main.
    let (st, again) = app.get(&format!("/api/hands/{}", h["id"]), L).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(again, h);

    let s = session(&app, sid).await;
    assert_eq!(s["ctx"]["stacks"], json!([4000, 7600]));
    assert_eq!(s["stacks_estimated"], json!([false, false]));
    assert_eq!(s["ctx"]["default_button"], 1);
    let hands = s["hands"].as_array().unwrap();
    assert_eq!(hands.len(), 1);
    assert_eq!(hands[0]["headline"]["best"], json!(["jam"]));
    assert_eq!(hands[0]["headline"]["quality"], "ApproxModel");
    assert!(hands[0]["headline"]["ev_loss_bb"].as_f64().unwrap().abs() < 1e-9);
}

#[tokio::test]
async fn invalid_line_is_422() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let (st, body) = post_hand(&app, sid, "s aj a", false).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["diagnostics"][0]["code"], "suited_manquant");
    assert_eq!(session(&app, sid).await["hand_count"], 0);
}

#[tokio::test]
async fn draft_stores_anything() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let before = session(&app, sid).await;
    let (st, h) = post_hand(&app, sid, "s aj ???", true).await;
    assert_eq!(st, StatusCode::CREATED, "{h}");
    assert_eq!(h["is_draft"], true);
    assert_eq!(h["notation"], "s aj ???");
    assert_eq!(h["record"], Value::Null);
    assert_eq!(h["decisions"], json!([]));
    let after = session(&app, sid).await;
    assert_eq!(after["ctx"], before["ctx"]);
    assert_eq!(after["stacks_estimated"], before["stacks_estimated"]);
    assert_eq!(after["hand_count"], 1);
    assert_eq!(after["hands"][0]["headline"], Value::Null);
}

#[tokio::test]
async fn draft_then_complete() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let (_, draft) = post_hand(&app, sid, "s aj ???", true).await;
    let (st, h) = app
        .put(
            &format!("/api/hands/{}", draft["id"]),
            json!({"line": "s k9s a", "draft": false}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{h}");
    assert_eq!(h["is_draft"], false);
    assert_eq!(h["decisions"].as_array().unwrap().len(), 1);
    let s = session(&app, sid).await;
    assert_eq!(s["ctx"]["stacks"], json!([4000, 7600]));
    assert_eq!(s["ctx"]["default_button"], 1);
}

#[tokio::test]
async fn undetermined_result_flags_stacks() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let (st, _) = post_hand(&app, sid, "s asks a c", false).await;
    assert_eq!(st, StatusCode::CREATED);
    let s = session(&app, sid).await;
    assert_eq!(s["stacks_estimated"], json!([true, true]));
    assert_eq!(s["ctx"]["stacks"], json!([3600, 8000]));
    assert_eq!(s["ctx"]["default_button"], 1);
}

#[tokio::test]
async fn editing_an_old_hand_keeps_session_state() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let (_, first) = post_hand(&app, sid, "s k9s a", false).await;
    let (st, _) = post_hand(&app, sid, "ajo", false).await;
    assert_eq!(st, StatusCode::CREATED);
    let before = session(&app, sid).await;
    let (st, h) = app
        .put(
            &format!("/api/hands/{}", first["id"]),
            json!({"line": "s k9s f", "draft": false}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{h}");
    let d = &h["decisions"][0];
    assert_eq!(d["played"], "fold");
    assert!(
        (d["ev_loss_bb"].as_f64().unwrap() - 1.0576).abs() < 1e-3,
        "{d}"
    );
    let after = session(&app, sid).await;
    assert_eq!(after["ctx"]["stacks"], before["ctx"]["stacks"]);
    assert_eq!(
        after["ctx"]["default_button"],
        before["ctx"]["default_button"]
    );
    assert_eq!(after["stacks_estimated"], before["stacks_estimated"]);
}

#[tokio::test]
async fn editing_uses_the_stored_context() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let (_, first) = post_hand(&app, sid, "s k9s a", false).await;
    post_hand(&app, sid, "ajo", false).await;
    let (st, h) = app
        .put(
            &format!("/api/hands/{}", first["id"]),
            json!({"line": "s k9s a", "draft": false}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(h["record"]["start_stacks"], json!([3600, 8000]));
}

#[tokio::test]
async fn delete_cascades() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let (_, h) = post_hand(&app, sid, "s k9s a", false).await;
    let before = session(&app, sid).await;
    let path = format!("/api/hands/{}", h["id"]);
    let (st, _) = app.delete(&path, L).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (st, body) = app.get(&path, L).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
    let (st, _) = app.delete(&path, L).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    // Supprimer ne touche pas l'état de la session.
    let after = session(&app, sid).await;
    assert_eq!(after["ctx"], before["ctx"]);
    assert_eq!(after["hand_count"], 0);
    // Plus aucune décision : l'export n'en contient aucune.
    let (_, export) = app.get("/api/export", L).await;
    assert_eq!(export["sessions"][0]["hands"], json!([]));
}

#[tokio::test]
async fn prev_next() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let mut ids = Vec::new();
    for line in ["s k9s a", "ajo", "s 72o f"] {
        let (st, h) = post_hand(&app, sid, line, false).await;
        assert_eq!(st, StatusCode::CREATED, "{line} {h}");
        ids.push(h["id"].as_i64().unwrap());
    }
    let (_, second) = app.get(&format!("/api/hands/{}", ids[1]), L).await;
    assert_eq!(second["seq"], 2);
    assert_eq!(second["prev_id"], ids[0]);
    assert_eq!(second["next_id"], ids[2]);
    let (_, first) = app.get(&format!("/api/hands/{}", ids[0]), L).await;
    assert_eq!(first["prev_id"], Value::Null);
    let (_, third) = app.get(&format!("/api/hands/{}", ids[2]), L).await;
    assert_eq!(third["next_id"], Value::Null);
}

#[tokio::test]
async fn three_way_flop_counter() {
    let app = app().await;
    let (_, s) = app
        .post(
            "/api/sessions",
            json!({
                "name": "3",
                "players": ["Héros", "Léa", "Marc"],
                "hero_index": 0,
                "start_stack": 5000,
                "levels": [{"sb": 100, "bb": 200}],
            }),
            L,
        )
        .await;
    let sid = s["id"].as_i64().unwrap();
    let (st, h) = post_hand(&app, sid, "b asjd 450 c c kh7s2d", false).await;
    assert_eq!(st, StatusCode::CREATED, "{h}");
    assert_eq!(session(&app, sid).await["flops_3way"], 1);
}

#[tokio::test]
async fn level_override_persists() {
    let app = app().await;
    let (_, s) = app
        .post(
            "/api/sessions",
            json!({
                "name": "N",
                "players": ["Héros", "Léa"],
                "hero_index": 0,
                "start_stack": 3600,
                "levels": [{"sb": 100, "bb": 200}, {"sb": 200, "bb": 400}],
            }),
            L,
        )
        .await;
    let sid = s["id"].as_i64().unwrap();
    let (st, _) = post_hand(&app, sid, "n400 s k9s a", false).await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(session(&app, sid).await["ctx"]["level_index"], 1);
    // Un niveau absent de la session ne change pas le niveau courant.
    let (st, _) = post_hand(&app, sid, "n1000 s k9s a", false).await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(session(&app, sid).await["ctx"]["level_index"], 1);
}

#[tokio::test]
async fn export_contains_everything() {
    let app = app().await;
    let a = hu_session(&app).await;
    let b = hu_session(&app).await;
    post_hand(&app, a, "s k9s a", false).await;
    post_hand(&app, a, "ajo", false).await;
    post_hand(&app, b, "s asks a c", false).await;
    let (st, e) = app.get("/api/export", L).await;
    assert_eq!(st, StatusCode::OK);
    let sessions = e["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 2);
    let total: usize = sessions
        .iter()
        .map(|s| s["hands"].as_array().unwrap().len())
        .sum();
    assert_eq!(total, 3);
    let sa = sessions.iter().find(|s| s["id"] == a).unwrap();
    assert_eq!(sa["ctx"]["stacks"].as_array().unwrap().len(), 2);
    let h = &sa["hands"][0];
    assert_eq!(h["seq"], 1);
    assert_eq!(h["notation"], "s k9s a");
    assert_eq!(h["ctx"]["stacks"], json!([3600, 8000]));
    assert_eq!(h["decisions"][0]["node"], "SbOpen");
    assert!(h["record"].is_object());
    assert!(e["engine_version"].is_string());
}

#[tokio::test]
async fn missing_and_malformed() {
    let app = app().await;
    let (st, b) = post_hand(&app, 999, "s k9s a", false).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(b["error"].is_string());
    let (st, b) = app
        .put("/api/hands/999", json!({"line": "x", "draft": true}), L)
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(b["error"].is_string());
    let (st, b) = app.get("/api/hands/abc", L).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(b["error"].is_string());
    let (st, b) = app.get("/api/sessions/abc", L).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(b["error"].is_string());
    let (st, _) = app.get("/api/export", None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

/// Les décisions relues de la base sont exactement celles de `analyse_hand`, tous champs compris
/// (raison, note, siège, classe, petite blinde).
#[tokio::test]
async fn decisions_round_trip_losslessly() {
    use engine::analysis::{DecisionAnalysis, DirectSolver, NoLibrary, analyse_hand};
    use engine::notation::{HandRecord, SessionCtx, parse_line};
    let app = app().await;
    let sid = hu_session(&app).await;
    for line in ["s k9s c x kh7s2d x x", "s 72o f", "s k9s a"] {
        let ctx: SessionCtx =
            serde_json::from_value(session(&app, sid).await["ctx"].clone()).unwrap();
        let expected = analyse_hand(
            parse_line(&ctx, line).record.as_ref().unwrap(),
            &mut DirectSolver,
            &NoLibrary,
        );
        let (st, h) = post_hand(&app, sid, line, false).await;
        assert_eq!(st, StatusCode::CREATED, "{line} {h}");
        let got: Vec<DecisionAnalysis> = serde_json::from_value(h["decisions"].clone()).unwrap();
        assert_eq!(got, expected, "{line}");
        let record: HandRecord = serde_json::from_value(h["record"].clone()).unwrap();
        assert_eq!(Some(record), parse_line(&ctx, line).record, "{line}");
    }
}

/// Un brouillon plus récent n'empêche pas la ré-analyse de la dernière main enregistrée de
/// recalculer l'état de session (les brouillons n'ont aucun effet sur la session).
#[tokio::test]
async fn later_draft_does_not_block_state_update() {
    let app = app().await;
    let sid = hu_session(&app).await;
    let (_, first) = post_hand(&app, sid, "s k9s a", false).await;
    post_hand(&app, sid, "s aj", true).await;
    let (st, _) = app
        .put(
            &format!("/api/hands/{}", first["id"]),
            json!({"line": "s k9s f", "draft": false}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let s = session(&app, sid).await;
    assert_eq!(s["ctx"]["stacks"], json!([3400, 8200]));
    assert_eq!(s["ctx"]["default_button"], 1);
    assert_eq!(s["hands"][1]["headline"]["best"], json!(["jam"]));
}

/// Session à 3 joueurs (héros au siège 0), tapis 5 000, niveau 200/400.
async fn three_session(app: &TestApp) -> i64 {
    let (st, s) = app
        .post(
            "/api/sessions",
            json!({
                "name": "Trois",
                "players": ["Héros", "Léa", "Marc"],
                "hero_index": 0,
                "start_stack": 5000,
                "levels": [{"sb": 200, "bb": 400}],
            }),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    s["id"].as_i64().unwrap()
}

#[tokio::test]
async fn busted_player_leaves_and_play_goes_heads_up() {
    let app = app().await;
    let sid = three_session(&app).await;
    // Héros au bouton fait tapis, Léa (SB) paie et perd, Marc (BB) passe.
    let (st, h1) = post_hand(&app, sid, "b asks a c f ad kd 2c 3h 4s g", false).await;
    assert_eq!(st, StatusCode::CREATED, "{h1}");
    let s = session(&app, sid).await;
    assert_eq!(s["ctx"]["players"], json!(["Héros", "Marc"]));
    assert_eq!(s["ctx"]["hero"], 0);
    assert_eq!(s["ctx"]["stacks"], json!([10400, 4600]));
    assert_eq!(s["stacks_estimated"], json!([false, false]));
    // Léa (siège suivant) éliminée : Marc est au bouton, donc petite blinde du tête-à-tête.
    assert_eq!(s["ctx"]["default_button"], 1);
    assert_eq!(s["ended"], Value::Null);
    // La main éliminatoire garde son contexte à 3 joueurs.
    assert_eq!(h1["ctx"]["players"], json!(["Héros", "Léa", "Marc"]));

    // Main suivante en tête-à-tête : héros en grosse blinde face au tapis de Marc (11,5 bb).
    let (st, h2) = post_hand(&app, sid, "g k9s a c", false).await;
    assert_eq!(st, StatusCode::CREATED, "{h2}");
    assert_eq!(h2["ctx"]["players"], json!(["Héros", "Marc"]));
    let d = &h2["decisions"][0];
    assert_eq!(d["node"], "BbVsJam", "{d}");
    assert_eq!(d["quality"], "ApproxModel");
    assert!((d["stack_bb"].as_f64().unwrap() - 11.5).abs() < 1e-9);
    assert!(!d["actions"].as_array().unwrap().is_empty());

    // PATCH des tapis : un tapis par joueur restant.
    let (st, _) = app
        .patch(
            &format!("/api/sessions/{sid}"),
            json!({"stacks": [8000, 7000]}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = app
        .patch(
            &format!("/api/sessions/{sid}"),
            json!({"stacks": [5000, 5000, 5000]}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn busted_hero_ends_the_session() {
    let app = app().await;
    let sid = three_session(&app).await;
    let (st, h1) = post_hand(&app, sid, "b asks a c f ad kd 2c 3h 4s p", false).await;
    assert_eq!(st, StatusCode::CREATED, "{h1}");
    let s = session(&app, sid).await;
    assert_eq!(s["ended"], "Session terminée : le héros est éliminé.");
    assert_eq!(s["ctx"]["stacks"], json!([0, 10400, 4600]));

    // Nouvelle main refusée, message clair ; un brouillon reste possible.
    let (st, body) = post_hand(&app, sid, "b qq a c f", false).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(body["error"], "Session terminée : le héros est éliminé.");
    let (st, _) = post_hand(&app, sid, "b qq", true).await;
    assert_eq!(st, StatusCode::CREATED);

    // Corriger la dernière main enregistrée (le héros gagne) rouvre la session, à 2.
    let (st, _) = app
        .put(
            &format!("/api/hands/{}", h1["id"]),
            json!({"line": "b asks a c f ad kd 2c 3h 4s g"}),
            L,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let s = session(&app, sid).await;
    assert_eq!(s["ended"], Value::Null);
    assert_eq!(s["ctx"]["players"], json!(["Héros", "Marc"]));
    let (st, _) = post_hand(&app, sid, "g k9s a c", false).await;
    assert_eq!(st, StatusCode::CREATED);
}

#[tokio::test]
async fn last_player_standing_ends_the_session() {
    let app = app().await;
    let sid = hu_session(&app).await;
    // Le héros (SB, 3 600) fait tapis, Léa paie et perd 3 600 sur 8 000 : il en reste 4 400.
    // Puis Léa, de nouveau, perd tout.
    let (st, _) = post_hand(&app, sid, "s asks a c ad kd 2c 3h 4s g", false).await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, _) = post_hand(&app, sid, "g asks a c ad kd 2c 3h 4s g", false).await;
    assert_eq!(st, StatusCode::CREATED);
    let s = session(&app, sid).await;
    assert_eq!(s["ctx"]["stacks"], json!([11600, 0]));
    assert_eq!(s["ended"], "Session terminée : il reste un seul joueur.");
    let (st, body) = post_hand(&app, sid, "s qq a", false).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(body["error"], "Session terminée : il reste un seul joueur.");
}
