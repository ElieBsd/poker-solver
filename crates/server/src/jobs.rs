//! File de jobs en SQLite (spec 1.2 § 10.2) : requêtes de création, revendication, baux et vue
//! d'état. Les handlers (`routes/jobs.rs`, `routes/worker.rs`, `routes/status.rs`) les enchaînent
//! dans de courtes transactions sur l'unique connexion.
//!
//! Dates : texte ISO 8601 UTC à la milliseconde, toutes prises à l'horloge de SQLite (`now!()`),
//! comparées comme chaînes (même format partout).

use crate::models::{
    ClaimedJob, DepthState, DepthView, JobState, JobView, WorkerHello, WorkerView,
};
use engine::preflop::{DEPTHS, SolveSpec, Stability, TreeConfig};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection};
use std::io;
use std::path::Path;

/// Expression SQL de l'instant présent.
macro_rules! now {
    () => {
        "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')"
    };
}

/// Expression SQL de l'échéance d'un bail ; lier `lease_modifier(lease_s)`.
macro_rules! lease_until {
    () => {
        "strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)"
    };
}

/// Bail expiré à la cinquième tentative : échec définitif.
pub const MAX_ATTEMPTS: i64 = 5;
/// Priorités (spec § 10.1) : 0 interactif (`selftest`, demandé depuis la page « État »),
/// 2 bibliothèque (profondeurs).
pub const PRIORITY_INTERACTIVE: i64 = 0;
pub const PRIORITY_LIBRARY: i64 = 2;
/// RAM demandée pour un `selftest` (indexeurs exhaustifs et river jouet, bien en dessous).
pub const SELFTEST_RAM_MB: u32 = 1024;
/// Jobs finis montrés par la vue d'état.
const FINISHED_SHOWN: i64 = 20;
/// Graine des calculs de la bibliothèque.
pub const LIBRARY_SEED: u64 = 20_261_205;

/// Clé d'idempotence d'un job `preflop` : `preflop:{solver_key}:{profondeur}` (`5`, `27.5`).
pub fn preflop_key(solver_key: &str, depth_bb: f64) -> String {
    format!("preflop:{solver_key}:{depth_bb}")
}

/// Spécification d'un job de la bibliothèque (défauts de la tâche 10). `threads` vaut 1 :
/// l'ouvrier le remplace par son propre nombre de fils.
pub fn library_spec(depth_bb: f64) -> SolveSpec {
    SolveSpec {
        depth_bb,
        tree: TreeConfig::v1(),
        seed: LIBRARY_SEED,
        threads: 1,
        first_check: 1_000_000,
        max_iterations: 10_000_000_000,
        max_seconds: 43_200.0,
        stop: Stability {
            ev_bb: 0.02,
            freq_pts: 1.0,
        },
        eval_samples: 10_000_000,
        checkpoint_every_s: 600.0,
    }
}

fn lease_modifier(lease_s: f64) -> String {
    format!("+{lease_s:.3} seconds")
}

/// Crée `SOLUTIONS_DIR` au besoin et efface les `*.tmp` laissés par un téléversement interrompu.
pub fn prepare_solutions_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "tmp") {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Remet en file les jobs dont le bail a expiré (échec définitif à la cinquième tentative), en
/// gardant leur dernier détenteur (`take_back`). Renvoie le nombre de jobs touchés.
pub async fn requeue_expired(conn: &mut SqliteConnection) -> sqlx::Result<u64> {
    let r = sqlx::query(concat!(
        "UPDATE jobs SET \
           state = CASE WHEN attempts >= ? THEN 'failed' ELSE 'queued' END, \
           error = CASE WHEN attempts >= ? THEN 'Bail expiré à la cinquième tentative.' \
                   ELSE error END, \
           lease_until = NULL, updated_at = ",
        now!(),
        " WHERE state = 'running' AND lease_until < ",
        now!()
    ))
    .bind(MAX_ATTEMPTS)
    .bind(MAX_ATTEMPTS)
    .execute(&mut *conn)
    .await?;
    Ok(r.rows_affected())
}

/// Secondes avant l'expiration du prochain bail, s'il y a un job en cours.
pub async fn next_expiry_s(conn: &mut SqliteConnection) -> sqlx::Result<Option<f64>> {
    sqlx::query_scalar(
        "SELECT (julianday(MIN(lease_until)) - julianday('now')) * 86400.0 \
         FROM jobs WHERE state = 'running'",
    )
    .fetch_one(&mut *conn)
    .await
}

pub async fn upsert_worker(
    conn: &mut SqliteConnection,
    name: &str,
    hello: &WorkerHello,
) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "INSERT INTO workers (name, ram_mb, threads, arch, solver_key, last_seen) \
         VALUES (?, ?, ?, ?, ?, ",
        now!(),
        ") ON CONFLICT(name) DO UPDATE SET ram_mb = excluded.ram_mb, \
           threads = excluded.threads, arch = excluded.arch, \
           solver_key = excluded.solver_key, last_seen = excluded.last_seen"
    ))
    .bind(name)
    .bind(hello.ram_mb)
    .bind(hello.threads)
    .bind(&hello.arch)
    .bind(&hello.solver_key)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Met à jour `last_seen` d'un ouvrier déjà connu (sans effet avant sa première revendication).
pub async fn touch_worker(conn: &mut SqliteConnection, name: &str) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "UPDATE workers SET last_seen = ",
        now!(),
        " WHERE name = ?"
    ))
    .bind(name)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Attribue à `worker` le job `queued` compatible (type déclaré, `min_ram_mb ≤ ram_mb`, job
/// `preflop` de la `solver_key` courante) de plus petite priorité, puis le plus ancien. L'appelant
/// a vérifié que l'ouvrier a la `solver_key` courante.
pub async fn try_claim(
    conn: &mut SqliteConnection,
    worker: &str,
    hello: &WorkerHello,
    solver_key: &str,
    lease_s: f64,
) -> sqlx::Result<Option<ClaimedJob>> {
    let prefix = format!("preflop:{solver_key}:");
    let kinds = serde_json::to_string(&hello.kinds).expect("liste de chaînes");
    let id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM jobs WHERE state = 'queued' \
           AND kind IN (SELECT value FROM json_each(?)) \
           AND min_ram_mb <= ? \
           AND (kind <> 'preflop' OR substr(key, 1, ?) = ?) \
         ORDER BY priority, created_at, id LIMIT 1",
    )
    .bind(kinds)
    .bind(hello.ram_mb)
    .bind(prefix.len() as i64)
    .bind(&prefix)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(id) = id else { return Ok(None) };
    let row = sqlx::query(concat!(
        "UPDATE jobs SET state = 'running', worker = ?, attempts = attempts + 1, \
           lease_until = ",
        lease_until!(),
        ", heartbeat_at = ",
        now!(),
        ", progress_json = NULL, error = NULL, updated_at = ",
        now!(),
        " WHERE id = ? RETURNING id, key, kind, spec_json"
    ))
    .bind(worker)
    .bind(lease_modifier(lease_s))
    .bind(id)
    .fetch_one(&mut *conn)
    .await?;
    let spec: String = row.get("spec_json");
    Ok(Some(ClaimedJob {
        id: row.get("id"),
        key: row.get("key"),
        kind: row.get("kind"),
        spec: serde_json::from_str(&spec).map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
    }))
}

/// Rend à son dernier détenteur un job remis en file à l'expiration de son bail et que personne
/// n'a repris (ouvrier en veille) : en cours, nouveau bail, tentatives inchangées. Renvoie `true`
/// si le job a été repris.
pub async fn take_back(
    conn: &mut SqliteConnection,
    id: i64,
    worker: &str,
    lease_s: f64,
) -> sqlx::Result<bool> {
    let r = sqlx::query(concat!(
        "UPDATE jobs SET state = 'running', lease_until = ",
        lease_until!(),
        ", heartbeat_at = ",
        now!(),
        ", updated_at = ",
        now!(),
        " WHERE id = ? AND state = 'queued' AND worker = ?"
    ))
    .bind(lease_modifier(lease_s))
    .bind(id)
    .bind(worker)
    .execute(&mut *conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Termine le job de clé `key` avec une solution téléversée par `uploader` : en file, échoué,
/// annulé, ou en cours chez un autre ouvrier (qui l'apprend à son heartbeat). Un job en cours chez
/// `uploader` lui reste (il enverra `complete`). Renvoie le nombre de jobs terminés.
pub async fn settle_with_solution(
    conn: &mut SqliteConnection,
    key: &str,
    solution_id: i64,
    uploader: &str,
) -> sqlx::Result<u64> {
    let r = sqlx::query(concat!(
        "UPDATE jobs SET state = 'done', solution_id = ?, lease_until = NULL, error = NULL, \
           updated_at = ",
        now!(),
        " WHERE key = ? AND (state IN ('queued', 'failed', 'cancelled') \
           OR (state = 'running' AND worker <> ?))"
    ))
    .bind(solution_id)
    .bind(key)
    .bind(uploader)
    .execute(&mut *conn)
    .await?;
    Ok(r.rows_affected())
}

/// État d'un job et ouvrier qui le détient (ou l'a détenu en dernier).
pub struct Holding {
    pub key: String,
    pub kind: String,
    pub state: JobState,
    pub worker: Option<String>,
    pub solution_id: Option<i64>,
}

impl Holding {
    /// Job en cours, attribué à `worker`.
    pub fn held_by(&self, worker: &str) -> bool {
        self.state == JobState::Running && self.worker.as_deref() == Some(worker)
    }
}

pub async fn holding(conn: &mut SqliteConnection, id: i64) -> sqlx::Result<Option<Holding>> {
    let row = sqlx::query("SELECT key, kind, state, worker, solution_id FROM jobs WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(|r| {
        Ok(Holding {
            key: r.get("key"),
            kind: r.get("kind"),
            state: parse_state(r.get("state"))?,
            worker: r.get("worker"),
            solution_id: r.get("solution_id"),
        })
    })
    .transpose()
}

/// Prolonge le bail et enregistre la progression.
pub async fn extend_lease(
    conn: &mut SqliteConnection,
    id: i64,
    progress: &serde_json::Value,
    lease_s: f64,
) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "UPDATE jobs SET progress_json = ?, heartbeat_at = ",
        now!(),
        ", lease_until = ",
        lease_until!(),
        ", updated_at = ",
        now!(),
        " WHERE id = ?"
    ))
    .bind(progress.to_string())
    .bind(lease_modifier(lease_s))
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Fin d'un job `preflop` (`solution_id`) ou `selftest` (`result`).
pub async fn finish(
    conn: &mut SqliteConnection,
    id: i64,
    solution_id: Option<i64>,
    result: Option<&serde_json::Value>,
) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "UPDATE jobs SET state = 'done', solution_id = ?, result_json = ?, lease_until = NULL, \
           updated_at = ",
        now!(),
        " WHERE id = ?"
    ))
    .bind(solution_id)
    .bind(result.map(|r| r.to_string()))
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Échec déclaré par l'ouvrier : définitif (le relancer depuis la page « État »).
pub async fn fail(conn: &mut SqliteConnection, id: i64, error: &str) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "UPDATE jobs SET state = 'failed', error = ?, lease_until = NULL, updated_at = ",
        now!(),
        " WHERE id = ?"
    ))
    .bind(error)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Arrêt propre : le job revient en file et la tentative n'est pas comptée.
pub async fn release(conn: &mut SqliteConnection, id: i64) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "UPDATE jobs SET state = 'queued', worker = NULL, lease_until = NULL, \
           attempts = MAX(attempts - 1, 0), updated_at = ",
        now!(),
        " WHERE id = ?"
    ))
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Annulation depuis la page « État » (job en file ou en cours).
pub async fn cancel(conn: &mut SqliteConnection, id: i64) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "UPDATE jobs SET state = 'cancelled', lease_until = NULL, updated_at = ",
        now!(),
        " WHERE id = ?"
    ))
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Remet en file un job `failed` ou `cancelled`, tentatives à zéro.
pub async fn requeue(conn: &mut SqliteConnection, id: i64) -> sqlx::Result<()> {
    sqlx::query(concat!(
        "UPDATE jobs SET state = 'queued', attempts = 0, worker = NULL, lease_until = NULL, \
           heartbeat_at = NULL, progress_json = NULL, error = NULL, updated_at = ",
        now!(),
        " WHERE id = ?"
    ))
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn insert_job(
    conn: &mut SqliteConnection,
    key: &str,
    kind: &str,
    priority: i64,
    spec_json: &str,
    min_ram_mb: u32,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(concat!(
        "INSERT INTO jobs (key, kind, priority, spec_json, min_ram_mb, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ",
        now!(),
        ", ",
        now!(),
        ") RETURNING id"
    ))
    .bind(key)
    .bind(kind)
    .bind(priority)
    .bind(spec_json)
    .bind(min_ram_mb)
    .fetch_one(&mut *conn)
    .await
}

/// Id et état du job de clé `key`.
pub async fn find_by_key(
    conn: &mut SqliteConnection,
    key: &str,
) -> sqlx::Result<Option<(i64, JobState)>> {
    let row = sqlx::query("SELECT id, state FROM jobs WHERE key = ?")
        .bind(key)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(|r| Ok((r.get("id"), parse_state(r.get("state"))?)))
        .transpose()
}

/// Une solution de cette profondeur existe pour `solver_key`.
pub async fn depth_computed(
    conn: &mut SqliteConnection,
    solver_key: &str,
    depth_bb: f64,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM solutions WHERE solver_key = ? AND abs(depth_bb - ?) < 1e-9)",
    )
    .bind(solver_key)
    .bind(depth_bb)
    .fetch_one(&mut *conn)
    .await
}

/// Nombre de `selftest` déjà créés, ou `None` si l'un d'eux est en file ou en cours.
pub async fn selftest_slot(conn: &mut SqliteConnection) -> sqlx::Result<Option<i64>> {
    let busy: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM jobs WHERE kind = 'selftest' \
           AND state IN ('queued', 'running'))",
    )
    .fetch_one(&mut *conn)
    .await?;
    if busy {
        return Ok(None);
    }
    let n = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind = 'selftest'")
        .fetch_one(&mut *conn)
        .await?;
    Ok(Some(n))
}

fn parse_state(s: &str) -> sqlx::Result<JobState> {
    Ok(match s {
        "queued" => JobState::Queued,
        "running" => JobState::Running,
        "done" => JobState::Done,
        "failed" => JobState::Failed,
        "cancelled" => JobState::Cancelled,
        other => {
            return Err(sqlx::Error::Decode(
                format!("état de job inconnu : {other}").into(),
            ));
        }
    })
}

fn json_column(row: &SqliteRow, col: &str) -> sqlx::Result<Option<serde_json::Value>> {
    let text: Option<String> = row.get(col);
    text.map(|t| serde_json::from_str(&t).map_err(|e| sqlx::Error::Decode(Box::new(e))))
        .transpose()
}

fn job_view_of(row: &SqliteRow) -> sqlx::Result<JobView> {
    let kind: String = row.get("kind");
    let depth_bb = if kind == "preflop" {
        json_column(row, "spec_json")?
            .and_then(|s| s.get("depth_bb").and_then(serde_json::Value::as_f64))
    } else {
        None
    };
    Ok(JobView {
        id: row.get("id"),
        key: row.get("key"),
        kind,
        priority: row.get("priority"),
        state: parse_state(row.get("state"))?,
        attempts: row.get("attempts"),
        min_ram_mb: row.get("min_ram_mb"),
        worker: row.get("worker"),
        depth_bb,
        progress: json_column(row, "progress_json")?,
        result: json_column(row, "result_json")?,
        error: row.get("error"),
        solution_id: row.get("solution_id"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    })
}

pub async fn job_view(conn: &mut SqliteConnection, id: i64) -> sqlx::Result<Option<JobView>> {
    let row = sqlx::query("SELECT * FROM jobs WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    row.as_ref().map(job_view_of).transpose()
}

async fn job_views(conn: &mut SqliteConnection, sql: &'static str) -> sqlx::Result<Vec<JobView>> {
    let rows = sqlx::query(sql).fetch_all(&mut *conn).await?;
    rows.iter().map(job_view_of).collect()
}

/// Vue d'état (hors `solver_key`) : ouvriers, jobs, profondeurs, dernier `selftest`.
pub async fn status_parts(
    conn: &mut SqliteConnection,
    solver_key: &str,
) -> sqlx::Result<(
    Vec<WorkerView>,
    Vec<JobView>,
    Vec<DepthView>,
    Option<JobView>,
)> {
    let workers = sqlx::query(
        "SELECT name, ram_mb, threads, arch, solver_key, last_seen, \
           MAX(0.0, (julianday('now') - julianday(last_seen)) * 86400.0) AS ago \
         FROM workers ORDER BY last_seen DESC, name",
    )
    .fetch_all(&mut *conn)
    .await?
    .iter()
    .map(|r| WorkerView {
        name: r.get("name"),
        ram_mb: r.get("ram_mb"),
        threads: r.get("threads"),
        arch: r.get("arch"),
        solver_key: r.get("solver_key"),
        last_seen: r.get("last_seen"),
        seen_ago_s: r.get("ago"),
    })
    .collect();
    let mut jobs = job_views(
        conn,
        "SELECT * FROM jobs WHERE state IN ('running', 'queued') \
         ORDER BY state = 'queued', priority, created_at, id",
    )
    .await?;
    let finished: Vec<JobView> = {
        let rows = sqlx::query(
            "SELECT * FROM jobs WHERE state NOT IN ('running', 'queued') \
             ORDER BY updated_at DESC, id DESC LIMIT ?",
        )
        .bind(FINISHED_SHOWN)
        .fetch_all(&mut *conn)
        .await?;
        rows.iter().map(job_view_of).collect::<sqlx::Result<_>>()?
    };
    jobs.extend(finished);
    let last_selftest = job_views(
        conn,
        "SELECT * FROM jobs WHERE kind = 'selftest' ORDER BY id DESC LIMIT 1",
    )
    .await?
    .pop();

    let computed: Vec<f64> =
        sqlx::query_scalar("SELECT depth_bb FROM solutions WHERE solver_key = ?")
            .bind(solver_key)
            .fetch_all(&mut *conn)
            .await?;
    let running: Vec<String> =
        sqlx::query_scalar("SELECT key FROM jobs WHERE kind = 'preflop' AND state = 'running'")
            .fetch_all(&mut *conn)
            .await?;
    let depths = DEPTHS
        .iter()
        .map(|&d| {
            let state = if computed.iter().any(|&c| (c - d).abs() < 1e-9) {
                DepthState::Computed
            } else if running.contains(&preflop_key(solver_key, d)) {
                DepthState::Running
            } else {
                DepthState::Missing
            };
            DepthView { depth_bb: d, state }
        })
        .collect();
    Ok((workers, jobs, depths, last_selftest))
}

/// Ligne `solutions` : manifeste tiré de l'en-tête d'une solution.
pub struct NewSolution<'a> {
    pub sha256: &'a str,
    pub solver_key: &'a str,
    pub depth_bb: f64,
    pub tree_json: &'a str,
    pub path: &'a str,
    pub size: i64,
    pub stability_json: &'a str,
    pub iterations: i64,
    pub duration_s: Option<f64>,
    pub worker: &'a str,
}

/// Insère la ligne, sans effet si le SHA-256 est déjà connu ; renvoie l'id et `true` si la ligne
/// est nouvelle.
pub async fn insert_solution(
    conn: &mut SqliteConnection,
    s: &NewSolution<'_>,
) -> sqlx::Result<(i64, bool)> {
    let r = sqlx::query(concat!(
        "INSERT INTO solutions (sha256, kind, solver_key, depth_bb, tree_json, path, size, \
           stability_json, iterations, duration_s, worker, created_at) \
         VALUES (?, 'preflop', ?, ?, ?, ?, ?, ?, ?, ?, ?, ",
        now!(),
        ") ON CONFLICT(sha256) DO NOTHING"
    ))
    .bind(s.sha256)
    .bind(s.solver_key)
    .bind(s.depth_bb)
    .bind(s.tree_json)
    .bind(s.path)
    .bind(s.size)
    .bind(s.stability_json)
    .bind(s.iterations)
    .bind(s.duration_s)
    .bind(s.worker)
    .execute(&mut *conn)
    .await?;
    let id = sqlx::query_scalar("SELECT id FROM solutions WHERE sha256 = ?")
        .bind(s.sha256)
        .fetch_one(&mut *conn)
        .await?;
    Ok((id, r.rows_affected() == 1))
}

/// Id, `solver_key` et profondeur d'une solution connue.
pub async fn solution_by_sha(
    conn: &mut SqliteConnection,
    sha256: &str,
) -> sqlx::Result<Option<(i64, String, f64)>> {
    sqlx::query_as("SELECT id, solver_key, depth_bb FROM solutions WHERE sha256 = ?")
        .bind(sha256)
        .fetch_optional(&mut *conn)
        .await
}
