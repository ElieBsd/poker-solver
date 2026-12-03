pub mod app;
pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod routes;

pub use app::{AppState, build_app};
pub use config::{AuthMode, Config};
pub use db::open_db;
pub use error::ApiError;

/// Version de la crate et hash git court (calculé par `build.rs`, « unknown » sans git).
pub const ENGINE_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("ENGINE_GIT_HASH"));

/// Cache de solutions tapis/passe : remplacé à la tâche 9.
pub struct SolverCache;
