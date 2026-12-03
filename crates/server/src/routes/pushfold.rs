//! `GET /api/pushfold?stack_bb=&sb_post=` : solution tapis/passe complète, via le cache.

use super::{internal, invalid};
use crate::app::AppState;
use crate::error::ApiError;
use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use engine::pushfold::{PushFoldParams, PushFoldSolution};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct PushFoldQuery {
    pub stack_bb: f64,
    #[serde(default = "default_sb_post")]
    pub sb_post: f64,
}

fn default_sb_post() -> f64 {
    0.5
}

/// Paramètres illisibles ou hors domaine : 422 `{"error": …}` (et non le 400 texte d'axum).
pub async fn chart(
    State(state): State<AppState>,
    query: Result<Query<PushFoldQuery>, QueryRejection>,
) -> Result<Json<PushFoldSolution>, ApiError> {
    let Query(q) = query.map_err(|_| {
        invalid(
            "Paramètres invalides : stack_bb (nombre, requis) et sb_post (nombre, 0,5 par défaut).",
        )
    })?;
    let params = PushFoldParams {
        stack_bb: q.stack_bb,
        sb_post_bb: q.sb_post,
    };
    let solver = state.solver.clone();
    let solution = tokio::task::spawn_blocking(move || solver.solve(params))
        .await
        .map_err(internal)?
        .map_err(|e| invalid(&e.to_string()))?;
    Ok(Json(PushFoldSolution::clone(&solution)))
}
