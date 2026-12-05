pub mod app;
pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod jobs;
pub mod library;
pub mod models;
pub mod reanalyze;
pub mod routes;
pub mod session_state;
pub mod solver_cache;

pub use app::{AppState, build_app};
pub use config::{AuthMode, Config};
pub use db::open_db;
pub use error::ApiError;
pub use jobs::prepare_solutions_dir;
pub use solver_cache::SolverCache;

/// Version de la crate et hash git court (calculé par `build.rs`, « unknown » sans git).
pub const ENGINE_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("ENGINE_GIT_HASH"));
