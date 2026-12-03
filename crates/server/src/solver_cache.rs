//! Cache mémoire des solutions tapis/passe (spec § 9), partagé par `/api/pushfold` et l'analyse
//! des mains.

use engine::analysis::PushFoldSource;
use engine::pushfold::{PushFoldError, PushFoldParams, PushFoldSolution, solve_pushfold};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Nombre maximal de solutions gardées (environ 3 Ko chacune).
pub const CACHE_CAPACITY: usize = 256;

type Key = (i64, i64);

/// Clé : (S × 100, q × 10 000) arrondis. On résout AUX VALEURS ARRONDIES, de sorte qu'une
/// solution ne dépend pas de l'ordre des appels. Plein, le cache est vidé avant d'insérer.
pub struct SolverCache {
    entries: Mutex<HashMap<Key, Arc<PushFoldSolution>>>,
    capacity: usize,
}

impl SolverCache {
    pub fn new() -> Self {
        Self::with_capacity(CACHE_CAPACITY)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            capacity: capacity.max(1),
        }
    }

    /// Solution aux paramètres arrondis (S à 0,01 bb, q à 0,0001 bb). Bloquant : à appeler
    /// depuis `spawn_blocking`. Le verrou n'est pas tenu pendant la résolution (deux appels
    /// simultanés sur la même clé peuvent résoudre deux fois, sans conséquence).
    pub fn solve(&self, p: PushFoldParams) -> Result<Arc<PushFoldSolution>, PushFoldError> {
        if !p.stack_bb.is_finite() || !p.sb_post_bb.is_finite() {
            return solve_pushfold(p).map(Arc::new);
        }
        let key: Key = (
            (p.stack_bb * 100.0).round() as i64,
            (p.sb_post_bb * 10_000.0).round() as i64,
        );
        if let Some(s) = self.lock().get(&key) {
            return Ok(s.clone());
        }
        let rounded = PushFoldParams {
            stack_bb: key.0 as f64 / 100.0,
            sb_post_bb: key.1 as f64 / 10_000.0,
        };
        let solution = Arc::new(solve_pushfold(rounded)?);
        let mut entries = self.lock();
        if entries.len() >= self.capacity && !entries.contains_key(&key) {
            entries.clear();
        }
        Ok(entries.entry(key).or_insert(solution).clone())
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Key, Arc<PushFoldSolution>>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for SolverCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PushFoldSource for &SolverCache {
    fn get(&mut self, p: PushFoldParams) -> Result<Arc<PushFoldSolution>, PushFoldError> {
        self.solve(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(stack_bb: f64, sb_post_bb: f64) -> PushFoldParams {
        PushFoldParams {
            stack_bb,
            sb_post_bb,
        }
    }

    #[test]
    fn rounded_key_shares_the_solution() {
        let cache = SolverCache::new();
        let a = cache.solve(p(1.0, 0.5)).unwrap();
        let b = cache.solve(p(1.004, 0.50004)).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(a.stack_bb, 1.0);
        // Résolu à la valeur arrondie, quel que soit le premier appel.
        let c = SolverCache::new().solve(p(0.996, 0.5)).unwrap();
        assert_eq!(c.stack_bb, 1.0);
    }

    #[test]
    fn full_cache_is_cleared() {
        let cache = SolverCache::with_capacity(2);
        cache.solve(p(0.8, 0.5)).unwrap();
        cache.solve(p(0.9, 0.5)).unwrap();
        assert_eq!(cache.lock().len(), 2);
        cache.solve(p(1.0, 0.5)).unwrap();
        assert_eq!(cache.lock().len(), 1);
    }

    #[test]
    fn errors_are_not_cached() {
        let cache = SolverCache::new();
        assert!(cache.solve(p(0.3, 0.5)).is_err());
        assert!(cache.solve(p(f64::NAN, 0.5)).is_err());
        assert!(cache.lock().is_empty());
    }
}
