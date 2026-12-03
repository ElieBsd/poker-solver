use crate::auth::require_login;
use crate::config::Config;
use crate::error::ApiError;
use crate::routes::{export, hands, pushfold, sessions};
use crate::{ENGINE_VERSION, SolverCache};
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{get, post};
use axum::{Json, Router};
use std::path::Path;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub config: Arc<Config>,
    pub solver: Arc<SolverCache>,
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
        .fallback(api_not_found)
        .layer(from_fn_with_state(state.clone(), require_login));
    let api = Router::new().route("/health", get(health)).merge(protected);

    let web_dir = Path::new(&state.config.web_dir);
    let statics = ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html")));
    Router::new()
        .nest("/api", api)
        .fallback_service(statics)
        .with_state(state)
}
