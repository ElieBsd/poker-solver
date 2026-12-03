use server::{AppState, Config, SolverCache, build_app, open_db};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let config = Config::from_env();
    let db = open_db(&config.database_url)
        .await
        .expect("ouverture de la base");
    let listener = tokio::net::TcpListener::bind(&config.bind)
        .await
        .expect("écoute sur BIND");
    println!("server {} sur {}", server::ENGINE_VERSION, config.bind);
    let state = AppState {
        db,
        config: Arc::new(config),
        solver: Arc::new(SolverCache::new()),
    };
    axum::serve(listener, build_app(state))
        .await
        .expect("serveur");
}
