//! Routes du navigateur sur la file : `POST /api/jobs` (création idempotente par clé) et
//! `POST /api/jobs/{id}/cancel` (spec 1.2 § 10.3).

use super::{ApiJson, ApiPath, internal, invalid, to_json};
use crate::app::AppState;
use crate::error::ApiError;
use crate::jobs::{self, PRIORITY_INTERACTIVE, PRIORITY_LIBRARY, SELFTEST_RAM_MB, preflop_key};
use crate::models::{JobState, JobView, NewJobs};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use engine::preflop::{DEPTHS, TreeConfig, min_ram_mb};
use sqlx::SqliteConnection;

/// Crée les jobs manquants et renvoie ceux créés ou remis en file (liste vide : rien à faire).
/// `preflop` : une clé `preflop:{solver_key}:{profondeur}` par profondeur (les 46 par défaut) ;
/// une profondeur déjà calculée (avant tout) ou un job en file, en cours ou fini est ignoré ; un
/// job `failed` ou `cancelled` repart de zéro. `selftest` : un seul en file ou en cours à la fois.
pub async fn create(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<NewJobs>,
) -> Result<Json<Vec<JobView>>, ApiError> {
    let ids = match body.kind.as_str() {
        "preflop" => create_preflop(&state, body.depths.unwrap_or_else(|| DEPTHS.to_vec())).await?,
        "selftest" => create_selftest(&state).await?,
        _ => return Err(invalid("Type de job inconnu (preflop ou selftest).")),
    };
    let mut conn = state.db.acquire().await.map_err(internal)?;
    let mut views = Vec::with_capacity(ids.len());
    for id in ids {
        views.extend(jobs::job_view(&mut conn, id).await.map_err(internal)?);
    }
    if !views.is_empty() {
        state.jobs_notify.notify_waiters();
    }
    Ok(Json(views))
}

async fn create_preflop(state: &AppState, depths: Vec<f64>) -> Result<Vec<i64>, ApiError> {
    if depths
        .iter()
        .any(|d| !(d.is_finite() && (5.0..=150.0).contains(d)))
    {
        return Err(invalid("Profondeurs entre 5 et 150 bb."));
    }
    let abstraction = state.config.solver_abstraction.clone();
    let planned = tokio::task::spawn_blocking(move || {
        let tree = TreeConfig::v1();
        depths
            .into_iter()
            .map(|d| (d, min_ram_mb(d, &tree, &abstraction)))
            .collect::<Vec<_>>()
    })
    .await
    .map_err(internal)?;
    let mut tx = state.db.begin().await.map_err(internal)?;
    let mut ids = Vec::new();
    for (depth, ram) in planned {
        let key = preflop_key(&state.solver_key, depth);
        // Profondeur déjà calculée : ni création ni remise en file.
        if computed(&mut tx, &state.solver_key, depth).await? {
            continue;
        }
        let id = match jobs::find_by_key(&mut tx, &key).await.map_err(internal)? {
            Some((id, JobState::Failed | JobState::Cancelled)) => {
                jobs::requeue(&mut tx, id).await.map_err(internal)?;
                Some(id)
            }
            Some(_) => None,
            None => {
                let spec = to_json(&jobs::library_spec(depth))?;
                let id = jobs::insert_job(&mut tx, &key, "preflop", PRIORITY_LIBRARY, &spec, ram)
                    .await
                    .map_err(internal)?;
                Some(id)
            }
        };
        ids.extend(id);
    }
    tx.commit().await.map_err(internal)?;
    Ok(ids)
}

async fn computed(
    conn: &mut SqliteConnection,
    solver_key: &str,
    depth: f64,
) -> Result<bool, ApiError> {
    jobs::depth_computed(conn, solver_key, depth)
        .await
        .map_err(internal)
}

async fn create_selftest(state: &AppState) -> Result<Vec<i64>, ApiError> {
    let mut tx = state.db.begin().await.map_err(internal)?;
    let Some(n) = jobs::selftest_slot(&mut tx).await.map_err(internal)? else {
        return Ok(Vec::new());
    };
    let id = jobs::insert_job(
        &mut tx,
        &format!("selftest:{}", n + 1),
        "selftest",
        PRIORITY_INTERACTIVE,
        "{}",
        SELFTEST_RAM_MB,
    )
    .await
    .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(vec![id])
}

/// Annule un job en file ou en cours (l'ouvrier l'apprend au heartbeat suivant) ; déjà annulé :
/// inchangé ; fini ou échoué : 409.
pub async fn cancel(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<JobView>, ApiError> {
    let mut tx = state.db.begin().await.map_err(internal)?;
    let job = jobs::holding(&mut tx, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Job inconnu."))?;
    match job.state {
        JobState::Queued | JobState::Running => {
            jobs::cancel(&mut tx, id).await.map_err(internal)?
        }
        JobState::Cancelled => {}
        JobState::Done | JobState::Failed => {
            return Err(ApiError::new(StatusCode::CONFLICT, "Calcul déjà terminé."));
        }
    }
    let view = jobs::job_view(&mut tx, id).await.map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    view.map(Json).ok_or_else(|| internal("job disparu"))
}
