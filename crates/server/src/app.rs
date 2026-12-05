use crate::auth::require_login;
use crate::config::Config;
use crate::error::ApiError;
use crate::routes::{export, hands, jobs, pushfold, sessions, status, worker};
use crate::{ENGINE_VERSION, SolverCache};
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use engine::preflop::{TreeConfig, solver_key};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Notify;
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub config: Arc<Config>,
    pub solver: Arc<SolverCache>,
    /// `solver_key` courante : abstraction `SOLVER_ABSTRACTION`, arbre `TreeConfig::v1()`.
    pub solver_key: Arc<str>,
    /// Réveille les revendications en attente quand un job entre en file.
    pub jobs_notify: Arc<Notify>,
}

impl AppState {
    pub fn new(db: sqlx::SqlitePool, config: Config) -> AppState {
        let key = solver_key(&config.solver_abstraction, &TreeConfig::v1());
        AppState {
            db,
            config: Arc::new(config),
            solver: Arc::new(SolverCache::new()),
            solver_key: key.into(),
            jobs_notify: Arc::new(Notify::new()),
        }
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok", "engine_version": ENGINE_VERSION }))
}

async fn api_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Route inconnue.")
}

pub fn build_app(state: AppState) -> Router {
    // Tout sous /api exige l'en-tête de connexion, sauf /api/health.
    let protected = Router::new()
        .route("/sessions", get(sessions::list).post(sessions::create))
        .route("/sessions/{id}", get(sessions::get).patch(sessions::patch))
        .route("/sessions/{id}/hands", post(hands::create))
        .route(
            "/hands/{id}",
            get(hands::get).put(hands::update).delete(hands::delete),
        )
        .route("/pushfold", get(pushfold::chart))
        .route("/export", get(export::export))
        .route("/status", get(status::get))
        .route("/jobs", post(jobs::create))
        .route("/jobs/{id}/cancel", post(jobs::cancel))
        .fallback(api_not_found)
        .layer(from_fn_with_state(state.clone(), require_login));
    // Ouvriers : jeton porteur seul (l'en-tête Tailscale manque aux appareils tagués).
    let workers = Router::new()
        .route("/claim", post(worker::claim))
        .route("/jobs/{id}/heartbeat", post(worker::heartbeat))
        .route("/jobs/{id}/complete", post(worker::complete))
        .route("/jobs/{id}/fail", post(worker::fail))
        .route("/jobs/{id}/release", post(worker::release))
        .route(
            "/solutions/{sha256}",
            put(worker::upload).layer(DefaultBodyLimit::max(worker::UPLOAD_LIMIT)),
        )
        .layer(from_fn_with_state(state.clone(), worker::require_token));
    let api = Router::new()
        .route("/health", get(health))
        .nest("/worker", workers)
        .merge(protected);

    let web_dir = Path::new(&state.config.web_dir);
    let statics = ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html")));
    Router::new()
        .nest("/api", api)
        .fallback_service(statics)
        .with_state(state)
}
