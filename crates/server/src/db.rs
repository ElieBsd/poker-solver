use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use std::str::FromStr;

/// Ouvre la base (WAL, clés étrangères) et applique les migrations.
///
/// Une seule connexion : SQLite n'admet qu'un écrivain, et chaque connexion à
/// `sqlite::memory:` serait une base distincte (tests). Pas de délai
/// d'inactivité, sinon la base en mémoire disparaîtrait avec la connexion.
pub async fn open_db(url: &str) -> sqlx::Result<sqlx::SqlitePool> {
    let options = SqliteConnectOptions::from_str(url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}
