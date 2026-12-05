//! `GET /api/status` : `solver_key`, ouvriers, jobs récents, état des 46 profondeurs, dernier
//! `selftest` (page « État », spec 1.2 § 11.2). Remet d'abord en file les baux expirés.

use super::internal;
use crate::app::AppState;
use crate::error::ApiError;
use crate::jobs;
use crate::models::StatusView;
use axum::Json;
use axum::extract::State;

pub async fn get(State(state): State<AppState>) -> Result<Json<StatusView>, ApiError> {
    let mut tx = state.db.begin().await.map_err(internal)?;
    let requeued = jobs::requeue_expired(&mut tx).await.map_err(internal)?;
    let (workers, jobs, depths, last_selftest) = jobs::status_parts(&mut tx, &state.solver_key)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    if requeued > 0 {
        state.jobs_notify.notify_waiters();
    }
    Ok(Json(StatusView {
        solver_key: state.solver_key.to_string(),
        workers,
        jobs,
        depths,
        last_selftest,
    }))
}
