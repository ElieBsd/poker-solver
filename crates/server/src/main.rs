use server::{AppState, Config, build_app, open_db, prepare_solutions_dir};

#[tokio::main]
async fn main() {
    let config = Config::from_env().unwrap_or_else(|e| {
        eprintln!("configuration invalide : {e}");
        std::process::exit(1);
    });
    if let Err(e) = prepare_solutions_dir(&config.solutions_dir) {
        eprintln!(
            "dossier des solutions {} inutilisable (SOLUTIONS_DIR) : {e}",
            config.solutions_dir.display()
        );
        std::process::exit(1);
    }
    let db = open_db(&config.database_url)
        .await
        .expect("ouverture de la base");
    let listener = tokio::net::TcpListener::bind(&config.bind)
        .await
        .expect("écoute sur BIND");
    let state = AppState::start(db, config).await;
    println!(
        "server {} sur {} (solver_key {}, solutions dans {}, profondeurs chargées : {:?})",
        server::ENGINE_VERSION,
        state.config.bind,
        state.solver_key,
        state.config.solutions_dir.display(),
        state.library.get().depths()
    );
    axum::serve(listener, build_app(state))
        .await
        .expect("serveur");
}
