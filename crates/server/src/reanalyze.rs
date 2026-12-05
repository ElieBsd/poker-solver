//! Ré-analyse de fond (spec 1.2 § 9.8) : les décisions sont un cache recalculable. Une tâche tokio
//! ré-analyse toutes les mains non brouillons avec la bibliothèque du moment, à chaque solution
//! acceptée, au démarrage si `settings.analysis_solver_key` n'est pas la `solver_key` courante, et
//! sur `POST /api/reanalyze`. L'état des sessions n'est jamais touché.
//!
//! Demandes regroupées : une demande arrivée pendant un passage en provoque UN autre après lui
//! (`Notify` garde au plus un réveil en attente). L'unique connexion n'est jamais tenue pendant
//! l'analyse : lecture d'un lot, analyse main par main dans `spawn_blocking`, puis une courte
//! transaction par main qui relit `notation` et `is_draft` ; si la ligne a changé entre-temps, la
//! main est ré-analysée avec sa nouvelle ligne (une main devenue brouillon ou supprimée est
//! laissée). Une main dont l'analyse panique est notée et laissée, le passage continue ; seules
//! les erreurs de la base l'interrompent.

use crate::app::AppState;
use crate::error::ApiError;
use crate::routes::hands::insert_decisions;
use crate::routes::internal;
use engine::analysis::{DecisionAnalysis, analyse_hand};
use engine::notation::{SessionCtx, parse_line};
use engine::preflop::Library;
use sqlx::Row;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use tokio::sync::{Notify, RwLock, RwLockWriteGuard};

/// Clé de `settings` : `solver_key` avec laquelle toutes les mains ont été analysées (effacée au
/// début d'un passage, écrite à sa fin : un passage interrompu est refait au démarrage).
pub const SETTING_KEY: &str = "analysis_solver_key";
/// Mains lues par requête.
const BATCH: i64 = 64;
/// Tentatives par main (ligne modifiée pendant son analyse), au-delà : laissée en l'état (la
/// modification l'a déjà analysée).
const MAX_ATTEMPTS: usize = 10;

/// Demandes et avancement de la ré-analyse. `requested` / `done` : numéros de demande ; la
/// ré-analyse est au repos quand toutes les demandes ont été servies.
#[derive(Default)]
pub struct Reanalysis {
    wake: Notify,
    requested: AtomicU64,
    done: AtomicU64,
    retried: AtomicU64,
    waiting_writes: AtomicU64,
    hold: RwLock<()>,
    /// Crochet de test : id de la main dont l'analyse panique (0 : aucune).
    panic_on: AtomicI64,
}

impl Reanalysis {
    pub fn new() -> Self {
        Self::default()
    }

    /// Demande un passage (regroupé avec ceux déjà en attente).
    pub fn request(&self) {
        self.requested.fetch_add(1, Ordering::SeqCst);
        self.wake.notify_one();
    }

    /// Toutes les demandes ont été servies (aucun passage en cours ni en attente).
    pub fn is_idle(&self) -> bool {
        self.done.load(Ordering::SeqCst) >= self.requested.load(Ordering::SeqCst)
    }

    /// Mains ré-analysées une seconde fois parce que leur ligne a changé pendant l'analyse.
    pub fn retried(&self) -> u64 {
        self.retried.load(Ordering::SeqCst)
    }

    /// Crochet de test : tant que le verrou rendu est tenu, le passage s'arrête avant d'écrire
    /// chaque main (déjà lue et analysée).
    #[doc(hidden)]
    pub async fn hold_writes(&self) -> RwLockWriteGuard<'_, ()> {
        self.hold.write().await
    }

    /// Crochet de test : l'analyse de la main `id` panique (comme un bogue de l'analyse).
    #[doc(hidden)]
    pub fn panic_on_hand(&self, id: i64) {
        self.panic_on.store(id, Ordering::SeqCst);
    }

    /// Crochet de test : mains analysées qui attendent `hold_writes`.
    #[doc(hidden)]
    pub fn waiting_writes(&self) -> u64 {
        self.waiting_writes.load(Ordering::SeqCst)
    }
}

/// Lance la tâche de fond (une par `AppState`).
pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        let r = state.reanalysis.clone();
        loop {
            r.wake.notified().await;
            // Lu après le réveil et avant l'instantané de la bibliothèque : toute demande
            // numérotée jusqu'ici a été faite après le changement qu'elle signale.
            let target = r.requested.load(Ordering::SeqCst);
            if let Err(e) = run(&state).await {
                eprintln!("ré-analyse interrompue : {}", e.message);
            }
            r.done.store(target, Ordering::SeqCst);
        }
    });
}

/// Au démarrage : passage demandé si les mains n'ont pas été analysées avec la clé courante.
pub async fn request_if_key_changed(state: &AppState) {
    let analysed: Result<Option<String>, _> =
        sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
            .bind(SETTING_KEY)
            .fetch_optional(&state.db)
            .await;
    match analysed {
        Ok(Some(k)) if k == *state.solver_key => {}
        Ok(_) => state.reanalysis.request(),
        Err(e) => {
            eprintln!("ré-analyse : réglage illisible ({e}), passage demandé");
            state.reanalysis.request();
        }
    }
}

async fn run(state: &AppState) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM settings WHERE key = ?")
        .bind(SETTING_KEY)
        .execute(&state.db)
        .await
        .map_err(internal)?;
    let library = state.library.get();
    let mut after = 0i64;
    loop {
        let batch: Vec<(i64, String, String)> = sqlx::query(
            "SELECT id, notation, ctx_json FROM hands WHERE is_draft = 0 AND id > ? \
             ORDER BY id LIMIT ?",
        )
        .bind(after)
        .bind(BATCH)
        .fetch_all(&state.db)
        .await
        .map_err(internal)?
        .iter()
        .map(|r| (r.get("id"), r.get("notation"), r.get("ctx_json")))
        .collect();
        let Some(&(last, _, _)) = batch.last() else {
            break;
        };
        after = last;
        for (id, notation, ctx_json) in batch {
            hand(state, &library, id, notation, &ctx_json).await?;
        }
    }
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(SETTING_KEY)
    .bind(&*state.solver_key)
    .execute(&state.db)
    .await
    .map_err(internal)?;
    Ok(())
}

/// Résultat de l'analyse d'une main.
enum Analysed {
    Decisions(Vec<DecisionAnalysis>),
    /// Ligne non enregistrable.
    NotSavable,
    /// L'analyse a paniqué (message) : main laissée, passage poursuivi.
    Failed(String),
}

/// Analyse d'une ligne, sans connexion tenue.
async fn analyse(
    state: &AppState,
    library: &Arc<Library>,
    id: i64,
    ctx: &SessionCtx,
    notation: &str,
) -> Analysed {
    let parsed = parse_line(ctx, notation);
    let Some(record) = parsed.record.filter(|_| parsed.can_save) else {
        return Analysed::NotSavable;
    };
    let (solver, library) = (state.solver.clone(), library.clone());
    let panic_test = state.reanalysis.panic_on.load(Ordering::SeqCst) == id;
    let joined = tokio::task::spawn_blocking(move || {
        assert!(!panic_test, "crochet de test : analyse de la main {id}");
        let mut source = &*solver;
        analyse_hand(&record, &mut source, &*library)
    })
    .await;
    match joined {
        Ok(d) => Analysed::Decisions(d),
        Err(e) => Analysed::Failed(e.to_string()),
    }
}

async fn hand(
    state: &AppState,
    library: &Arc<Library>,
    id: i64,
    mut notation: String,
    ctx_json: &str,
) -> Result<(), ApiError> {
    let r = &state.reanalysis;
    let ctx: SessionCtx = match serde_json::from_str(ctx_json) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ré-analyse : main {id} ignorée, contexte illisible ({e})");
            return Ok(());
        }
    };
    for _ in 0..MAX_ATTEMPTS {
        let decisions = match analyse(state, library, id, &ctx, &notation).await {
            Analysed::Decisions(d) => d,
            Analysed::NotSavable => {
                eprintln!("ré-analyse : main {id} ignorée, ligne non enregistrable : {notation}");
                return Ok(());
            }
            // Une main dont l'analyse panique ne bloque pas les suivantes (ni les passages
            // suivants) : elle garde ses décisions précédentes.
            Analysed::Failed(e) => {
                eprintln!("ré-analyse : main {id} laissée, son analyse a échoué ({e})");
                return Ok(());
            }
        };
        r.waiting_writes.fetch_add(1, Ordering::SeqCst);
        let _gate = r.hold.read().await;
        r.waiting_writes.fetch_sub(1, Ordering::SeqCst);
        let mut tx = state.db.begin().await.map_err(internal)?;
        let now: Option<(String, bool)> =
            sqlx::query_as("SELECT notation, is_draft FROM hands WHERE id = ?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?;
        match now {
            // Supprimée ou devenue brouillon : plus rien à analyser.
            None | Some((_, true)) => return tx.rollback().await.map_err(internal),
            Some((current, false)) if current != notation => {
                tx.rollback().await.map_err(internal)?;
                r.retried.fetch_add(1, Ordering::SeqCst);
                notation = current;
            }
            Some(_) => {
                sqlx::query("DELETE FROM decisions WHERE hand_id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(internal)?;
                insert_decisions(&mut tx, id, &decisions).await?;
                return tx.commit().await.map_err(internal);
            }
        }
    }
    eprintln!("ré-analyse : main {id} laissée, modifiée {MAX_ATTEMPTS} fois pendant son analyse");
    Ok(())
}
