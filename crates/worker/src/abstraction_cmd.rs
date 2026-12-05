//! `worker abstraction build` et `worker abstraction verify` (spec 1.2 § 6.2) : tables de buckets
//! dans `<données>/abstraction/`, construites une fois sur le Mac (pipeline de la tâche 3).

use crate::{DataDir, check_tables};
use engine::abstraction::{
    AbstractionConfig, BuildProgress, build as build_tables, estimate_build_seconds,
};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Au-delà de 30 minutes estimées, l'utilisateur confirme (`--yes`) : spec § 6.2 et § 12.
pub const CONFIRM_ABOVE_S: f64 = 1_800.0;
/// Intervalle des lignes d'avancement.
const REPORT_EVERY: Duration = Duration::from_secs(10);

pub fn needs_confirmation(estimate_s: f64, yes: bool) -> bool {
    estimate_s > CONFIRM_ABOVE_S && !yes
}

#[derive(Debug, PartialEq, Eq)]
pub enum Built {
    /// Estimation au-delà de 30 minutes sans `--yes` : rien de construit.
    NeedsConfirmation,
    /// Tables écrites ; identifiant.
    Done(String),
}

/// Estime, puis construit (reprend une construction interrompue : étapes déjà écrites gardées).
pub fn build(data: &DataDir, threads: usize, yes: bool) -> Result<Built, String> {
    let cfg = AbstractionConfig::expected();
    println!("Estimation de la durée de construction…");
    let estimate = estimate_build_seconds(&cfg, threads);
    println!(
        "Tables {} / {} / {} buckets (flop / turn / river) : durée estimée {} avec {threads} \
         fil(s), environ 1,1 Go de mémoire au plus fort.",
        cfg.flop,
        cfg.turn,
        cfg.river,
        crate::solve::duration(estimate)
    );
    if needs_confirmation(estimate, yes) {
        println!("Plus de 30 minutes : relancer avec --yes pour confirmer.");
        return Ok(Built::NeedsConfirmation);
    }
    let out = data.abstraction();
    let state: Mutex<Option<(String, Instant)>> = Mutex::new(None);
    let progress = |p: &BuildProgress| {
        let mut s = state.lock().expect("avancement");
        let new_stage = s.as_ref().is_none_or(|(stage, _)| *stage != p.stage);
        let due = s.as_ref().is_some_and(|(_, t)| t.elapsed() >= REPORT_EVERY);
        if new_stage || due || p.done == p.total {
            let pct = if p.total > 0 {
                100.0 * p.done as f64 / p.total as f64
            } else {
                0.0
            };
            println!("{} : {} %", p.stage, crate::fr(pct, 1));
            *s = Some((p.stage.clone(), Instant::now()));
        }
    };
    let started = Instant::now();
    let id = build_tables(&cfg, &out, threads, &progress)
        .map_err(|e| format!("Construction impossible : {e}."))?;
    println!(
        "Tables écrites dans {} en {} : identifiant {id}.",
        out.display(),
        crate::solve::duration(started.elapsed().as_secs_f64())
    );
    let expected = AbstractionConfig::expected_id();
    if id == expected {
        println!("Identifiant égal à celui attendu (crates/engine/data/abstraction.json).");
    } else {
        println!(
            "Identifiant attendu : {expected}. Pour calculer avec ces tables : recopier {id} dans le \
             champ « id » de crates/engine/data/abstraction.json, commiter, puis recompiler le \
             serveur et l'ouvrier."
        );
    }
    Ok(Built::Done(id))
}

/// Recalcule les empreintes des tables du dossier de données et compare l'identifiant à celui de
/// `crates/engine/data/abstraction.json` (compilé dans le binaire).
pub fn verify(data: &DataDir) -> Result<String, String> {
    let tables = check_tables(data)?;
    let id = engine::abstraction::Bucketer::id(&tables).to_string();
    println!(
        "Tables conformes dans {} : identifiant {id}, celui de crates/engine/data/abstraction.json.",
        data.abstraction().display()
    );
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_above_thirty_minutes() {
        assert!(!needs_confirmation(1_800.0, false));
        assert!(needs_confirmation(1_800.5, false));
        assert!(!needs_confirmation(10_000.0, true));
    }
}
