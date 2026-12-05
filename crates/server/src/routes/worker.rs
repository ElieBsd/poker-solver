//! Routes des ouvriers (`/api/worker/…`, spec 1.2 § 10.3) : jeton porteur seul (pas d'en-tête
//! Tailscale), revendication en long-polling, heartbeat, fin, échec, remise en file et
//! téléversement vérifié des solutions.

use super::{ApiJson, ApiPath, internal, invalid};
use crate::app::AppState;
use crate::error::ApiError;
use crate::jobs::{self, NewSolution, preflop_key};
use crate::library::load_all;
use crate::models::{
    ClaimedJob, CompleteBody, FailBody, Heartbeat, HeartbeatReply, JobAction, JobState, JobView,
    UploadReply, WorkerHello,
};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Extension, Request, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use engine::preflop::{PreflopSolution, sha256_hex};
use sqlx::SqliteConnection;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::time::Instant;

/// Nom de l'ouvrier authentifié (celui de son jeton dans `WORKER_TOKENS`).
#[derive(Clone, Debug)]
pub struct WorkerName(pub String);

/// Taille maximale d'un téléversement (une vraie solution pèse moins de 1 Mo).
pub const UPLOAD_LIMIT: usize = 16 << 20;

/// Exige `Authorization: Bearer <jeton>` d'un ouvrier de `WORKER_TOKENS` ; 401 sinon.
pub async fn require_token(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let given = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let name = given
        .and_then(|t| token_owner(&state.config.worker_tokens, t))
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Jeton d'ouvrier requis."))?;
    req.extensions_mut().insert(WorkerName(name));
    Ok(next.run(req).await)
}

/// Nom associé au jeton ; compare tous les jetons sans s'arrêter au premier égal, et chacun en
/// temps constant pour une longueur donnée.
fn token_owner(tokens: &[(String, String)], given: &str) -> Option<String> {
    let mut owner = None;
    for (name, token) in tokens {
        if same_bytes(token.as_bytes(), given.as_bytes()) && owner.is_none() {
            owner = Some(name.clone());
        }
    }
    owner
}

fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn conflict() -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "Ce job n'est plus attribué à cet ouvrier.",
    )
}

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Job inconnu.")
}

/// `POST /api/worker/claim` : job compatible le plus prioritaire, puis le plus ancien ; attend
/// jusqu'à `CLAIM_WAIT_S` (réveil par `jobs_notify` ou à l'expiration d'un bail), puis 204.
pub async fn claim(
    State(state): State<AppState>,
    Extension(WorkerName(me)): Extension<WorkerName>,
    ApiJson(hello): ApiJson<WorkerHello>,
) -> Result<Response, ApiError> {
    if hello.name != me {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Nom d'ouvrier différent de celui de son jeton.",
        ));
    }
    let same_key = hello.solver_key == *state.solver_key;
    let deadline = Instant::now() + Duration::from_secs_f64(state.config.claim_wait_s);
    let mut first = true;
    loop {
        // Inscrit avant de lire la file : un job créé entre-temps réveille quand même.
        let notified = state.jobs_notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        let (job, next_expiry) = {
            let mut tx = state.db.begin().await.map_err(internal)?;
            let requeued = jobs::requeue_expired(&mut tx).await.map_err(internal)?;
            if first {
                jobs::upsert_worker(&mut tx, &me, &hello)
                    .await
                    .map_err(internal)?;
            }
            let job = if same_key {
                jobs::try_claim(
                    &mut tx,
                    &me,
                    &hello,
                    &state.solver_key,
                    state.config.lease_s,
                )
                .await
                .map_err(internal)?
            } else {
                None
            };
            let next_expiry = jobs::next_expiry_s(&mut tx).await.map_err(internal)?;
            tx.commit().await.map_err(internal)?;
            if requeued > 0 {
                state.jobs_notify.notify_waiters();
            }
            (job, next_expiry)
        };
        first = false;
        if let Some(job) = job {
            return Ok(Json::<ClaimedJob>(job).into_response());
        }
        let now = Instant::now();
        if now >= deadline {
            let mut conn = state.db.acquire().await.map_err(internal)?;
            jobs::touch_worker(&mut conn, &me).await.map_err(internal)?;
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let mut wait = deadline - now;
        if let Some(s) = next_expiry {
            wait = wait.min(Duration::from_secs_f64(s.max(0.0) + 0.01));
        }
        let _ = tokio::time::timeout(wait, notified).await;
    }
}

/// Transaction d'une route sur un job : remet en file les baux expirés et note l'ouvrier vu.
async fn begin_job_tx(
    state: &AppState,
    me: &str,
) -> Result<(sqlx::Transaction<'static, sqlx::Sqlite>, u64), ApiError> {
    let mut tx = state.db.begin().await.map_err(internal)?;
    let requeued = jobs::requeue_expired(&mut tx).await.map_err(internal)?;
    jobs::touch_worker(&mut tx, me).await.map_err(internal)?;
    Ok((tx, requeued))
}

async fn view(conn: &mut SqliteConnection, id: i64) -> Result<JobView, ApiError> {
    jobs::job_view(conn, id)
        .await
        .map_err(internal)?
        .ok_or_else(not_found)
}

/// Fin d'une transaction de `begin_job_tx` : valide (remises en file comprises, même si la route
/// répond par une erreur), réveille les revendications si des jobs sont revenus en file.
async fn end_job_tx<T>(
    state: &AppState,
    tx: sqlx::Transaction<'static, sqlx::Sqlite>,
    requeued: u64,
    result: Result<T, ApiError>,
) -> Result<T, ApiError> {
    tx.commit().await.map_err(internal)?;
    if requeued > 0 {
        state.jobs_notify.notify_waiters();
    }
    result
}

/// Le job existe (404 sinon) et l'ouvrier le détient (409 sinon), au besoin après l'avoir repris
/// (`take_back` : bail expiré, personne d'autre ne l'a revendiqué) ; renvoie son état.
async fn held(
    conn: &mut SqliteConnection,
    id: i64,
    me: &str,
    lease_s: f64,
) -> Result<jobs::Holding, ApiError> {
    jobs::take_back(conn, id, me, lease_s)
        .await
        .map_err(internal)?;
    let job = jobs::holding(conn, id)
        .await
        .map_err(internal)?
        .ok_or_else(not_found)?;
    if job.held_by(me) {
        Ok(job)
    } else {
        Err(conflict())
    }
}

/// `POST /api/worker/jobs/{id}/heartbeat` : `continue` (bail prolongé, progression notée) tant que
/// l'ouvrier détient le job, `cancel` sinon (annulé, repris par un autre, fini).
pub async fn heartbeat(
    State(state): State<AppState>,
    Extension(WorkerName(me)): Extension<WorkerName>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<Heartbeat>,
) -> Result<Json<HeartbeatReply>, ApiError> {
    let (mut tx, requeued) = begin_job_tx(&state, &me).await?;
    let result = match held(&mut tx, id, &me, state.config.lease_s).await {
        Ok(_) => jobs::extend_lease(&mut tx, id, &body.progress, state.config.lease_s)
            .await
            .map(|()| JobAction::Continue)
            .map_err(internal),
        Err(e) if e.status == StatusCode::CONFLICT => Ok(JobAction::Cancel),
        Err(e) => Err(e),
    };
    let action = end_job_tx(&state, tx, requeued, result).await?;
    Ok(Json(HeartbeatReply { action }))
}

/// `POST /api/worker/jobs/{id}/complete` : `preflop` = `sha256` d'une solution déjà téléversée,
/// de la clé du job ; `selftest` = `result`. 409 si l'ouvrier ne détient plus le job.
pub async fn complete(
    State(state): State<AppState>,
    Extension(WorkerName(me)): Extension<WorkerName>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<CompleteBody>,
) -> Result<Json<JobView>, ApiError> {
    let (mut tx, requeued) = begin_job_tx(&state, &me).await?;
    let result = complete_held(&mut tx, id, &me, &body, state.config.lease_s).await;
    end_job_tx(&state, tx, requeued, result).await.map(Json)
}

async fn complete_held(
    conn: &mut SqliteConnection,
    id: i64,
    me: &str,
    body: &CompleteBody,
    lease_s: f64,
) -> Result<JobView, ApiError> {
    let solution = match body.sha256.as_deref() {
        Some(sha) => jobs::solution_by_sha(conn, sha).await.map_err(internal)?,
        None => None,
    };
    // Déjà terminé avec cette solution (réglé par son téléversement) : rejouer ne change rien.
    let current = jobs::holding(conn, id)
        .await
        .map_err(internal)?
        .ok_or_else(not_found)?;
    if current.state == JobState::Done
        && current.solution_id.is_some()
        && current.solution_id == solution.as_ref().map(|s| s.0)
    {
        return view(conn, id).await;
    }
    let job = held(conn, id, me, lease_s).await?;
    if job.kind == "preflop" {
        if body.sha256.is_none() {
            return Err(invalid("sha256 requis pour un job preflop."));
        }
        let (solution_id, key, depth) =
            solution.ok_or_else(|| invalid("Solution inconnue : la téléverser d'abord."))?;
        if preflop_key(&key, depth) != job.key {
            return Err(invalid(
                "Solution d'une autre profondeur ou d'une autre solver_key que le job.",
            ));
        }
        jobs::finish(conn, id, Some(solution_id), None)
            .await
            .map_err(internal)?;
    } else {
        let result = body
            .result
            .as_ref()
            .ok_or_else(|| invalid("result requis pour ce job."))?;
        jobs::finish(conn, id, None, Some(result))
            .await
            .map_err(internal)?;
    }
    view(conn, id).await
}

/// `POST /api/worker/jobs/{id}/fail` : échec définitif, message gardé.
pub async fn fail(
    State(state): State<AppState>,
    Extension(WorkerName(me)): Extension<WorkerName>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<FailBody>,
) -> Result<Json<JobView>, ApiError> {
    let (mut tx, requeued) = begin_job_tx(&state, &me).await?;
    let result = match held(&mut tx, id, &me, state.config.lease_s).await {
        Ok(_) => match jobs::fail(&mut tx, id, &body.error).await {
            Ok(()) => view(&mut tx, id).await,
            Err(e) => Err(internal(e)),
        },
        Err(e) => Err(e),
    };
    end_job_tx(&state, tx, requeued, result).await.map(Json)
}

/// `POST /api/worker/jobs/{id}/release` : arrêt propre, le job revient en file.
pub async fn release(
    State(state): State<AppState>,
    Extension(WorkerName(me)): Extension<WorkerName>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<JobView>, ApiError> {
    let (mut tx, requeued) = begin_job_tx(&state, &me).await?;
    let result = match held(&mut tx, id, &me, state.config.lease_s).await {
        Ok(_) => match jobs::release(&mut tx, id).await {
            Ok(()) => view(&mut tx, id).await,
            Err(e) => Err(internal(e)),
        },
        Err(e) => Err(e),
    };
    let v = end_job_tx(&state, tx, requeued, result).await?;
    // Revenu en file : réveille les revendications en attente.
    state.jobs_notify.notify_waiters();
    Ok(Json(v))
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Vérifie le corps : SHA-256, format, sens de l'en-tête (422 sinon).
fn check_upload(sha: &str, body: &[u8]) -> Result<PreflopSolution, ApiError> {
    if sha256_hex(body) != sha {
        return Err(invalid("SHA-256 différent de celui du fichier reçu."));
    }
    let solution = PreflopSolution::decode(body)
        .map_err(|e| invalid(&format!("Solution illisible : {e}.")))?;
    solution
        .validate()
        .map_err(|e| invalid(&format!("Solution refusée : {e}.")))?;
    Ok(solution)
}

/// Écrit `dir/{sha}.pfsol` s'il n'existe pas : fichier temporaire propre à l'appel, `sync_all`,
/// renommage atomique. Jamais de fichier partiel sous le nom final. Renvoie `true` si le fichier
/// a été écrit.
fn store_file(dir: &Path, name: &str, body: &[u8]) -> std::io::Result<bool> {
    use std::io::Write;
    static N: AtomicU64 = AtomicU64::new(0);
    let path = dir.join(name);
    if path.exists() {
        return Ok(false);
    }
    let tmp = dir.join(format!("{name}.{}.tmp", N.fetch_add(1, Ordering::Relaxed)));
    let written = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(body)?;
        f.sync_all()?;
        std::fs::rename(&tmp, &path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written.map(|()| true)
}

/// `PUT /api/worker/solutions/{sha256}` : fichier vérifié (SHA-256, format, en-tête : 422 ;
/// `solver_key` autre que celle du serveur : 409), écrit dans `SOLUTIONS_DIR`, ligne `solutions`.
/// Avec ou sans job (`worker push-mirror`). Rejouer la requête ne change rien (200 au lieu de 201)
/// sinon réécrire un fichier perdu.
pub async fn upload(
    State(state): State<AppState>,
    Extension(WorkerName(me)): Extension<WorkerName>,
    ApiPath(sha): ApiPath<String>,
    body: Bytes,
) -> Result<(StatusCode, Json<UploadReply>), ApiError> {
    if !is_sha256_hex(&sha) {
        return Err(invalid(
            "SHA-256 invalide (64 caractères hexadécimaux minuscules).",
        ));
    }
    let (sha_c, body_c) = (sha.clone(), body.clone());
    let solution = tokio::task::spawn_blocking(move || check_upload(&sha_c, &body_c))
        .await
        .map_err(internal)??;
    let h = &solution.header;
    if h.solver_key != *state.solver_key {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            format!(
                "Solution de solver_key {} : le serveur attend {}.",
                h.solver_key, state.solver_key
            ),
        ));
    }
    let name = format!("{sha}.pfsol");
    let size = i64::try_from(body.len()).unwrap_or(i64::MAX);
    let (dir, name_c) = (state.config.solutions_dir.clone(), name.clone());
    let written = tokio::task::spawn_blocking(move || store_file(&dir, &name_c, &body))
        .await
        .map_err(internal)?
        .map_err(internal)?;

    let finite = |x: f64| x.is_finite().then_some(x);
    let stability = serde_json::json!({
        "ev_bb": finite(h.stability.ev_bb),
        "freq_pts": finite(h.stability.freq_pts),
    });
    let tree_json = serde_json::to_string(&h.tree).map_err(internal)?;
    let row = NewSolution {
        sha256: &sha,
        solver_key: &h.solver_key,
        depth_bb: h.depth_bb,
        tree_json: &tree_json,
        path: &name,
        size,
        stability_json: &stability.to_string(),
        iterations: i64::try_from(h.iterations).unwrap_or(i64::MAX),
        duration_s: finite(h.duration_s),
        worker: &h.worker,
    };
    let mut tx = state.db.begin().await.map_err(internal)?;
    let (id, created) = jobs::insert_solution(&mut tx, &row)
        .await
        .map_err(internal)?;
    // Un job de cette profondeur en attente (ou chez un autre ouvrier) n'a plus rien à calculer.
    jobs::settle_with_solution(&mut tx, &preflop_key(&h.solver_key, h.depth_bb), id, &me)
        .await
        .map_err(internal)?;
    jobs::touch_worker(&mut tx, &me).await.map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    // Bibliothèque (spec § 8.3) : une nouvelle solution y entre directement ; un fichier perdu
    // puis réécrit fait relire tout le dossier (il manquait peut-être au démarrage) ; une
    // solution rejouée ne change rien. Puis ré-analyse de toutes les mains (spec § 9.8).
    let changed = if created {
        state.library.offer(id, std::sync::Arc::new(solution))
    } else if written {
        let loaded = load_all(&state.db, &state.config.solutions_dir, &state.solver_key).await;
        state.library.replace(loaded);
        true
    } else {
        false
    };
    if changed {
        state.reanalysis.request();
    }
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((
        status,
        Json(UploadReply {
            id,
            sha256: sha,
            created,
        }),
    ))
}
