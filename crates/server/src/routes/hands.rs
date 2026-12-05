//! Mains : enregistrer, lire, modifier, supprimer (spec § 8 et § 9).
//!
//! Le pool n'a qu'UNE connexion : on ne la tient jamais pendant l'analyse. Ordre suivi par
//! `create` et `update` : lecture courte (contexte), `parse_line`, analyse dans
//! `spawn_blocking` (bibliothèque préflop du moment), puis une transaction qui relit ce dont elle
//! a besoin (`seq`, dernière main, état de session) et écrit main, décisions et état de session.
//! Si la bibliothèque a changé pendant ce temps, une ré-analyse est demandée : la ré-analyse
//! déclenchée par ce changement a pu passer sur la main avant son écriture.

use super::sessions::load_ctx;
use super::{ApiJson, ApiPath, enum_from_name, enum_name, from_json, internal, to_json};
use crate::ENGINE_VERSION;
use crate::app::AppState;
use crate::error::ApiError;
use crate::models::{DecisionHeadline, HandInput, HandView, InvalidLine};
use crate::session_state::{SessionState, next_state, session_end};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use engine::analysis::{DecisionAnalysis, analyse_hand};
use engine::notation::{HandRecord, SessionCtx, parse_line};
use engine::preflop::Library;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection};
use std::collections::HashMap;
use std::sync::Arc;

fn hand_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Main introuvable.")
}

fn session_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Session introuvable.")
}

/// Ligne lue et analysée, prête à écrire.
struct Prepared {
    notation: String,
    canonical: String,
    is_draft: bool,
    /// Enregistrement seulement si la ligne est enregistrable (spec § 8 : nul pour un
    /// brouillon invalide).
    record: Option<HandRecord>,
    decisions: Vec<DecisionAnalysis>,
    /// Bibliothèque de l'analyse.
    library: Arc<Library>,
}

impl Prepared {
    /// À appeler après l'écriture : bibliothèque remplacée depuis l'analyse → ré-analyse.
    fn reanalyse_if_stale(&self, state: &AppState) {
        if !self.decisions.is_empty() && !Arc::ptr_eq(&self.library, &state.library.get()) {
            state.reanalysis.request();
        }
    }
}

/// `parse_line`, puis analyse (hors brouillon) dans `spawn_blocking`, sans connexion tenue.
async fn prepare(
    state: &AppState,
    ctx: &SessionCtx,
    input: HandInput,
) -> Result<Prepared, Response> {
    let parsed = parse_line(ctx, &input.line);
    let record = parsed.record.filter(|_| parsed.can_save);
    if !input.draft && record.is_none() {
        let body = InvalidLine {
            diagnostics: parsed.diagnostics,
        };
        return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response());
    }
    let library = state.library.get();
    let decisions = match (&record, input.draft) {
        (Some(r), false) => {
            let (r, solver, lib) = (r.clone(), state.solver.clone(), library.clone());
            tokio::task::spawn_blocking(move || {
                let mut source = &*solver;
                analyse_hand(&r, &mut source, &*lib)
            })
            .await
            .map_err(|e| internal(e).into_response())?
        }
        _ => Vec::new(),
    };
    Ok(Prepared {
        notation: input.line,
        canonical: parsed.canonical,
        is_draft: input.draft,
        record,
        decisions,
        library,
    })
}

pub async fn create(
    State(state): State<AppState>,
    ApiPath(session_id): ApiPath<i64>,
    ApiJson(input): ApiJson<HandInput>,
) -> Result<(StatusCode, Json<HandView>), Response> {
    let ctx = {
        let mut conn = state.db.acquire().await.map_err(internal)?;
        load_ctx(&mut conn, session_id)
            .await?
            .ok_or_else(session_not_found)?
            .0
    };
    // Héros éliminé ou joueur seul : plus de nouvelle main, un brouillon reste possible.
    if let (Some(end), false) = (session_end(&ctx), input.draft) {
        return Err(ApiError::new(StatusCode::CONFLICT, end).into());
    }
    let prepared = prepare(&state, &ctx, input).await?;

    let mut tx = state.db.begin().await.map_err(internal)?;
    let Some(current) = load_state(&mut tx, session_id).await? else {
        return Err(session_not_found().into());
    };
    let seq: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) + 1 FROM hands WHERE session_id = ?")
            .bind(session_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(internal)?;
    let id = sqlx::query(
        "INSERT INTO hands (session_id, seq, created_at, notation, canonical, ctx_json, \
                            record_json, is_draft, n_players, saw_flop_3way, engine_version) \
         VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(session_id)
    .bind(seq)
    .bind(&prepared.notation)
    .bind(&prepared.canonical)
    .bind(to_json(&ctx)?)
    .bind(prepared.record.as_ref().map(to_json).transpose()?)
    .bind(prepared.is_draft)
    .bind(ctx.players.len() as i64)
    .bind(saw_flop_3way(&prepared))
    .bind(ENGINE_VERSION)
    .execute(&mut *tx)
    .await
    .map_err(internal)?
    .last_insert_rowid();
    insert_decisions(&mut tx, id, &prepared.decisions).await?;
    // Une nouvelle main est toujours la dernière de sa session.
    if let (Some(record), false) = (&prepared.record, prepared.is_draft) {
        save_state(&mut tx, session_id, &next_state(&current, record)).await?;
    }
    let view = load_hand(&mut tx, id).await?.ok_or_else(hand_not_found)?;
    tx.commit().await.map_err(internal)?;
    prepared.reanalyse_if_stale(&state);
    Ok((StatusCode::CREATED, Json(view)))
}

pub async fn get(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<HandView>, ApiError> {
    let mut conn = state.db.acquire().await.map_err(internal)?;
    load_hand(&mut conn, id)
        .await?
        .map(Json)
        .ok_or_else(hand_not_found)
}

/// Ré-analyse avec le contexte d'origine de la main (`ctx_json`). L'état de session n'est
/// recalculé que si aucune main enregistrée (non brouillon) ne la suit dans la session.
pub async fn update(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(input): ApiJson<HandInput>,
) -> Result<Json<HandView>, Response> {
    let ctx: SessionCtx = {
        let mut conn = state.db.acquire().await.map_err(internal)?;
        let ctx_json: Option<String> =
            sqlx::query_scalar("SELECT ctx_json FROM hands WHERE id = ?")
                .bind(id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(internal)?;
        from_json(&ctx_json.ok_or_else(hand_not_found)?)?
    };
    let prepared = prepare(&state, &ctx, input).await?;

    let mut tx = state.db.begin().await.map_err(internal)?;
    let Some(row) = sqlx::query("SELECT session_id, seq FROM hands WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?
    else {
        return Err(hand_not_found().into());
    };
    let (session_id, seq): (i64, i64) = (row.get("session_id"), row.get("seq"));
    sqlx::query(
        "UPDATE hands SET notation = ?, canonical = ?, record_json = ?, is_draft = ?, \
                          saw_flop_3way = ?, engine_version = ? WHERE id = ?",
    )
    .bind(&prepared.notation)
    .bind(&prepared.canonical)
    .bind(prepared.record.as_ref().map(to_json).transpose()?)
    .bind(prepared.is_draft)
    .bind(saw_flop_3way(&prepared))
    .bind(ENGINE_VERSION)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;
    sqlx::query("DELETE FROM decisions WHERE hand_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    insert_decisions(&mut tx, id, &prepared.decisions).await?;
    if let (Some(record), false) = (&prepared.record, prepared.is_draft) {
        let later: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM hands WHERE session_id = ? AND seq > ? AND is_draft = 0",
        )
        .bind(session_id)
        .bind(seq)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;
        if later == 0 {
            let current = load_state(&mut tx, session_id)
                .await?
                .ok_or_else(session_not_found)?;
            save_state(&mut tx, session_id, &next_state(&current, record)).await?;
        }
    }
    let view = load_hand(&mut tx, id).await?.ok_or_else(hand_not_found)?;
    tx.commit().await.map_err(internal)?;
    prepared.reanalyse_if_stale(&state);
    Ok(Json(view))
}

/// Supprime la main et ses décisions (cascade) ; l'état de session n'est pas touché.
pub async fn delete(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query("DELETE FROM hands WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(hand_not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

fn saw_flop_3way(p: &Prepared) -> bool {
    p.record.as_ref().is_some_and(|r| r.saw_flop_3way)
}

async fn load_state(
    conn: &mut SqliteConnection,
    session_id: i64,
) -> Result<Option<SessionState>, ApiError> {
    let Some((ctx, stacks_estimated)) = load_ctx(conn, session_id).await? else {
        return Ok(None);
    };
    Ok(Some(SessionState {
        players: ctx.players,
        hero: ctx.hero,
        level_index: ctx.level_index,
        levels: ctx.levels,
        stacks: ctx.stacks,
        stacks_estimated,
        next_button: ctx.default_button,
    }))
}

/// N'écrit que les colonnes que `next_state` modifie (joueurs et héros compris : un joueur
/// éliminé quitte la table).
async fn save_state(
    conn: &mut SqliteConnection,
    session_id: i64,
    s: &SessionState,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE sessions SET players_json = ?, hero_index = ?, level_index = ?, stacks_json = ?, \
                             stacks_estimated_json = ?, next_button = ? WHERE id = ?",
    )
    .bind(to_json(&s.players)?)
    .bind(s.hero as i64)
    .bind(s.level_index as i64)
    .bind(to_json(&s.stacks)?)
    .bind(to_json(&s.stacks_estimated)?)
    .bind(s.next_button as i64)
    .bind(session_id)
    .execute(&mut *conn)
    .await
    .map_err(internal)?;
    Ok(())
}

pub(crate) async fn insert_decisions(
    conn: &mut SqliteConnection,
    hand_id: i64,
    decisions: &[DecisionAnalysis],
) -> Result<(), ApiError> {
    for d in decisions {
        sqlx::query(
            "INSERT INTO decisions (hand_id, idx, street, seat, played, node_kind, stack_bb, \
                                    sb_post_bb, hero_class, quality, reason, note, best_json, \
                                    ev_loss_bb, actions_json, exploitability_bb, details_json, \
                                    stability_bb, tree_path, engine_version) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(hand_id)
        .bind(d.idx as i64)
        .bind(enum_name(&d.street)?)
        .bind(d.seat as i64)
        .bind(&d.played)
        .bind(d.node.as_ref().map(enum_name).transpose()?)
        .bind(d.stack_bb)
        .bind(d.sb_post_bb)
        .bind(&d.hero_class)
        .bind(enum_name(&d.quality)?)
        .bind(&d.reason)
        .bind(&d.note)
        .bind(to_json(&d.best)?)
        .bind(d.ev_loss_bb)
        .bind(to_json(&d.actions)?)
        .bind(d.exploitability_bb)
        .bind(to_json(&d.details)?)
        .bind(d.stability_bb)
        .bind(&d.tree_path)
        .bind(ENGINE_VERSION)
        .execute(&mut *conn)
        .await
        .map_err(internal)?;
    }
    Ok(())
}

fn json_list<T: serde::de::DeserializeOwned>(s: Option<String>) -> Result<Vec<T>, ApiError> {
    s.map_or(Ok(Vec::new()), |s| from_json(&s))
}

fn decision_from_row(r: &SqliteRow) -> Result<DecisionAnalysis, ApiError> {
    Ok(DecisionAnalysis {
        idx: r.get::<i64, _>("idx") as usize,
        street: enum_from_name(&r.get::<String, _>("street"))?,
        seat: r.get::<i64, _>("seat") as usize,
        played: r.get("played"),
        node: r
            .get::<Option<String>, _>("node_kind")
            .as_deref()
            .map(enum_from_name)
            .transpose()?,
        stack_bb: r.get("stack_bb"),
        sb_post_bb: r.get("sb_post_bb"),
        hero_class: r.get("hero_class"),
        actions: json_list(r.get("actions_json"))?,
        best: json_list(r.get("best_json"))?,
        ev_loss_bb: r.get("ev_loss_bb"),
        quality: enum_from_name(&r.get::<String, _>("quality"))?,
        reason: r.get("reason"),
        note: r.get("note"),
        exploitability_bb: r.get("exploitability_bb"),
        details: json_list(r.get("details_json"))?,
        stability_bb: r.get("stability_bb"),
        tree_path: r.get("tree_path"),
    })
}

pub(crate) async fn load_decisions(
    conn: &mut SqliteConnection,
    hand_id: i64,
) -> Result<Vec<DecisionAnalysis>, ApiError> {
    sqlx::query("SELECT * FROM decisions WHERE hand_id = ? ORDER BY idx, id")
        .bind(hand_id)
        .fetch_all(&mut *conn)
        .await
        .map_err(internal)?
        .iter()
        .map(decision_from_row)
        .collect()
}

/// Résumé de la décision principale de chaque main d'une session : la première décision dont
/// le nœud n'est pas nul, à défaut la première.
pub(crate) async fn load_headlines(
    conn: &mut SqliteConnection,
    session_id: i64,
) -> Result<HashMap<i64, DecisionHeadline>, ApiError> {
    let rows = sqlx::query(
        "SELECT d.hand_id, d.node_kind, d.best_json, d.ev_loss_bb, d.quality \
         FROM decisions d JOIN hands h ON h.id = d.hand_id \
         WHERE h.session_id = ? ORDER BY d.hand_id, d.idx, d.id",
    )
    .bind(session_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(internal)?;
    // hand_id → (résumé, décision avec nœud)
    let mut picked: HashMap<i64, (DecisionHeadline, bool)> = HashMap::new();
    for r in &rows {
        let has_node = r.get::<Option<String>, _>("node_kind").is_some();
        let hand_id: i64 = r.get("hand_id");
        if picked.get(&hand_id).is_some_and(|(_, n)| *n || !has_node) {
            continue;
        }
        let headline = DecisionHeadline {
            best: json_list(r.get("best_json"))?,
            ev_loss_bb: r.get("ev_loss_bb"),
            quality: enum_from_name(&r.get::<String, _>("quality"))?,
        };
        picked.insert(hand_id, (headline, has_node));
    }
    Ok(picked.into_iter().map(|(k, (h, _))| (k, h)).collect())
}

pub(crate) async fn load_hand(
    conn: &mut SqliteConnection,
    id: i64,
) -> Result<Option<HandView>, ApiError> {
    let Some(r) = sqlx::query("SELECT * FROM hands WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(internal)?
    else {
        return Ok(None);
    };
    let (session_id, seq): (i64, i64) = (r.get("session_id"), r.get("seq"));
    let prev_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM hands WHERE session_id = ? AND seq < ? ORDER BY seq DESC, id DESC LIMIT 1",
    )
    .bind(session_id)
    .bind(seq)
    .fetch_optional(&mut *conn)
    .await
    .map_err(internal)?;
    let next_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM hands WHERE session_id = ? AND seq > ? ORDER BY seq, id LIMIT 1",
    )
    .bind(session_id)
    .bind(seq)
    .fetch_optional(&mut *conn)
    .await
    .map_err(internal)?;
    Ok(Some(HandView {
        id,
        session_id,
        seq: seq as u32,
        created_at: r.get("created_at"),
        notation: r.get("notation"),
        canonical: r.get("canonical"),
        ctx: from_json(&r.get::<String, _>("ctx_json"))?,
        is_draft: r.get::<bool, _>("is_draft"),
        record: r
            .get::<Option<String>, _>("record_json")
            .as_deref()
            .map(from_json)
            .transpose()?,
        decisions: load_decisions(conn, id).await?,
        prev_id,
        next_id,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_db;
    use engine::analysis::{ActionEv, NodeKind, Quality};
    use engine::rules::Street;

    fn decision(idx: usize) -> DecisionAnalysis {
        DecisionAnalysis {
            idx,
            street: Street::Preflop,
            seat: 1,
            played: "call".into(),
            node: Some(NodeKind::BbVsOpen),
            stack_bb: Some(40.0),
            sb_post_bb: Some(0.5),
            hero_class: "AJo".into(),
            actions: vec![ActionEv {
                action: "raise:10.5".into(),
                // Mélange f·A + (1 − f)·B : mantisse complète, relue au bit près.
                ev_bb: 3.0 / 7.0 * 1.169_614_298 + 4.0 / 7.0 * 1.989_614_231,
                gto_freq: 0.25,
            }],
            best: vec!["raise:10.5".into()],
            ev_loss_bb: Some(0.1 + 0.2),
            quality: Quality::ApproxTree,
            reason: None,
            note: Some(
                "Ton coup est rapproché des tailles 2 et 3 bb de l'arbre : EV perdue approchée."
                    .into(),
            ),
            exploitability_bb: None,
            details: vec![
                "Relance de 2,5 bb rapprochée des tailles 2 et 3 bb de l'arbre.".into(),
                "Petite blinde de 0,33 bb : arbre calculé avec 0,5 bb.".into(),
            ],
            stability_bb: Some(0.034),
            tree_path: Some("raise:3".into()),
        }
    }

    #[tokio::test]
    async fn decisions_round_trip_with_tree_fields() {
        let pool = open_db("sqlite::memory:").await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        sqlx::query(
            "INSERT INTO sessions (name, created_at, players_json, hero_index, levels_json, \
                                   level_index, stacks_json, stacks_estimated_json, next_button) \
             VALUES ('s', 'now', '[]', 0, '[]', 0, '[]', '[]', 0)",
        )
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO hands (session_id, seq, created_at, notation, canonical, ctx_json, \
                                n_players, engine_version) \
             VALUES (1, 1, 'now', '', '', '{}', 2, 'v')",
        )
        .execute(&mut *conn)
        .await
        .unwrap();
        // Décision du jalon 1.1 (champs de l'arbre vides) et décision sur l'arbre.
        let mut plain = decision(0);
        plain.details = Vec::new();
        plain.stability_bb = None;
        plain.tree_path = None;
        let written = vec![plain, decision(1)];
        insert_decisions(&mut conn, 1, &written).await.unwrap();
        assert_eq!(load_decisions(&mut conn, 1).await.unwrap(), written);
        // Ligne écrite par le jalon 1.1 : colonnes de l'arbre nulles (pas même `[]`).
        sqlx::query(
            "INSERT INTO decisions (hand_id, idx, street, seat, played, quality, hero_class, \
                                    reason, engine_version) \
             VALUES (1, 2, 'Preflop', 0, 'jam', 'NoReference', 'K9s', 'r', 'v')",
        )
        .execute(&mut *conn)
        .await
        .unwrap();
        let old = load_decisions(&mut conn, 1).await.unwrap().pop().unwrap();
        assert_eq!(old.idx, 2);
        assert!(old.details.is_empty() && old.actions.is_empty() && old.best.is_empty());
        assert_eq!((old.stability_bb, old.tree_path.as_deref()), (None, None));
        assert_eq!((old.node, old.quality), (None, Quality::NoReference));
    }
}
