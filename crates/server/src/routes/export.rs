//! `GET /api/export` : toutes les sessions, mains et décisions en un JSON.

use super::hands::load_decisions;
use super::internal;
use super::sessions::ctx_from_row;
use crate::ENGINE_VERSION;
use crate::app::AppState;
use crate::error::ApiError;
use crate::models::{Export, ExportHand, ExportSession};
use axum::Json;
use axum::extract::State;
use sqlx::Row;

pub async fn export(State(state): State<AppState>) -> Result<Json<Export>, ApiError> {
    let mut conn = state.db.acquire().await.map_err(internal)?;
    let session_rows = sqlx::query("SELECT * FROM sessions ORDER BY created_at, id")
        .fetch_all(&mut *conn)
        .await
        .map_err(internal)?;
    let mut sessions = Vec::with_capacity(session_rows.len());
    for s in &session_rows {
        let id: i64 = s.get("id");
        let (ctx, stacks_estimated) = ctx_from_row(s)?;
        let hand_rows = sqlx::query("SELECT * FROM hands WHERE session_id = ? ORDER BY seq, id")
            .bind(id)
            .fetch_all(&mut *conn)
            .await
            .map_err(internal)?;
        let mut hands = Vec::with_capacity(hand_rows.len());
        for h in &hand_rows {
            let hand_id: i64 = h.get("id");
            hands.push(ExportHand {
                id: hand_id,
                seq: h.get::<i64, _>("seq") as u32,
                created_at: h.get("created_at"),
                notation: h.get("notation"),
                canonical: h.get("canonical"),
                ctx: super::from_json(&h.get::<String, _>("ctx_json"))?,
                is_draft: h.get::<bool, _>("is_draft"),
                record: h
                    .get::<Option<String>, _>("record_json")
                    .as_deref()
                    .map(super::from_json)
                    .transpose()?,
                engine_version: h.get("engine_version"),
                decisions: load_decisions(&mut conn, hand_id).await?,
            });
        }
        sessions.push(ExportSession {
            id,
            name: s.get("name"),
            created_at: s.get("created_at"),
            ctx,
            stacks_estimated,
            hands,
        });
    }
    Ok(Json(Export {
        engine_version: ENGINE_VERSION.to_string(),
        sessions,
    }))
}
