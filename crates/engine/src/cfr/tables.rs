//! Tables partagées du MCCFR : regrets cumulés en `f32` (bits dans des `AtomicU32`) et sommes de
//! stratégie en `f64` (bits dans des `AtomicU64`), que tous les fils lisent et écrivent sans
//! verrou ni `unsafe`.
//!
//! Une addition partagée est une boucle de comparaison-échange sur les bits : aucune addition
//! n'est perdue, mais un fil peut lire les regrets d'un ensemble pendant qu'un autre les modifie
//! (courses tolérées, à la Hogwild/Pluribus). Avec un seul fil, l'addition est une simple
//! lecture-écriture (même arithmétique, donc mêmes bits) et le calcul est déterministe.
//!
//! Sommes de stratégie en `f64` (écart à la spec § 7.2, `decisions.md` du 2026-12-05, tâche 7) :
//! avec la pondération linéaire, la dernière visite d'un ensemble pèse 2/n de sa somme ; en `f32`,
//! à partir d'environ 10⁹ itérations préflop, les incréments s'arrondissent à l'ulp près ou se
//! perdent et la stratégie moyenne dérive de plusieurs points.

use super::game::{InfosetLayout, Strategy};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Regrets cumulés et sommes de stratégie, indexés comme la disposition du jeu.
#[derive(Debug)]
pub struct AtomicTables {
    /// Bits de `f32`.
    pub regrets: Vec<AtomicU32>,
    /// Bits de `f64`.
    pub strategy_sum: Vec<AtomicU64>,
}

impl AtomicTables {
    /// Tables à zéro.
    pub fn new(layout: &InfosetLayout) -> Self {
        let n = layout.table_len();
        AtomicTables {
            regrets: (0..n).map(|_| AtomicU32::new(0)).collect(),
            strategy_sum: (0..n).map(|_| AtomicU64::new(0)).collect(),
        }
    }

    /// Octets occupés par les deux tables (regrets `f32`, sommes `f64`).
    pub fn memory_bytes(layout: &InfosetLayout) -> u64 {
        (4 + 8) * layout.table_len() as u64
    }

    /// Stratégie moyenne : sommes normalisées par ensemble, uniforme si la somme est nulle.
    pub fn average(&self, layout: &InfosetLayout) -> Strategy {
        let mut probs = vec![0.0; layout.table_len()];
        for r in layout.ranges() {
            let total: f64 = self.strategy_sum[r.clone()].iter().map(load_sum).sum();
            let k = r.len() as f64;
            for (p, x) in probs[r.clone()].iter_mut().zip(&self.strategy_sum[r]) {
                *p = if total > 0.0 {
                    load_sum(x) / total
                } else {
                    1.0 / k
                };
            }
        }
        Strategy { probs }
    }
}

/// Valeur d'un regret.
pub(crate) fn load(x: &AtomicU32) -> f64 {
    f64::from(f32::from_bits(x.load(Ordering::Relaxed)))
}

/// Valeur d'une somme de stratégie.
pub(crate) fn load_sum(x: &AtomicU64) -> f64 {
    f64::from_bits(x.load(Ordering::Relaxed))
}

/// Ajoute `delta` (arrondi en `f32`) à un regret. `exclusive` : aucun autre fil n'écrit dans les
/// tables (simple lecture-écriture) ; sinon comparaison-échange, sans perdre d'addition.
pub(crate) fn add(x: &AtomicU32, delta: f64, exclusive: bool) {
    let delta = delta as f32;
    if delta == 0.0 {
        return;
    }
    let sum = |bits: u32| (f32::from_bits(bits) + delta).to_bits();
    if exclusive {
        x.store(sum(x.load(Ordering::Relaxed)), Ordering::Relaxed);
    } else {
        let _ = x.try_update(Ordering::Relaxed, Ordering::Relaxed, |b| Some(sum(b)));
    }
}

/// Ajoute `delta` à une somme de stratégie (comme `add`, en `f64`).
pub(crate) fn add_sum(x: &AtomicU64, delta: f64, exclusive: bool) {
    if delta == 0.0 {
        return;
    }
    let sum = |bits: u64| (f64::from_bits(bits) + delta).to_bits();
    if exclusive {
        x.store(sum(x.load(Ordering::Relaxed)), Ordering::Relaxed);
    } else {
        let _ = x.try_update(Ordering::Relaxed, Ordering::Relaxed, |b| Some(sum(b)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_average() {
        let layout = InfosetLayout::from_counts(&[2, 3]);
        assert_eq!(AtomicTables::memory_bytes(&layout), 60);
        let t = AtomicTables::new(&layout);
        assert_eq!(t.regrets.len(), 5);
        assert_eq!(t.strategy_sum.len(), 5);
        add_sum(&t.strategy_sum[0], 1.0, false);
        add_sum(&t.strategy_sum[1], 3.0, true);
        add_sum(&t.strategy_sum[1], 0.0, false);
        add(&t.regrets[4], -2.5, false);
        add(&t.regrets[3], 1.5, true);
        assert_eq!(load(&t.regrets[4]), -2.5);
        assert_eq!(load(&t.regrets[3]), 1.5);
        let s = t.average(&layout);
        assert_eq!(s.infoset(&layout, 0), [0.25, 0.75]);
        assert_eq!(s.infoset(&layout, 1), [1.0 / 3.0; 3]);
    }

    #[test]
    fn sums_keep_small_increments() {
        // 2²⁴ + 1 n'existe pas en f32 : une somme f32 perdrait l'incrément, pas une somme f64.
        let x = AtomicU64::new(0);
        add_sum(&x, 16_777_216.0, true);
        add_sum(&x, 1.0, false);
        assert_eq!(load_sum(&x), 16_777_217.0);
        let r = AtomicU32::new(0);
        add(&r, 16_777_216.0, true);
        add(&r, 1.0, true);
        assert_eq!(load(&r), 16_777_216.0);
    }

    #[test]
    fn concurrent_adds_are_not_lost() {
        let x = AtomicU32::new(0);
        let y = AtomicU64::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..10_000 {
                        add(&x, 1.0, false);
                        add_sum(&y, 1.0, false);
                    }
                });
            }
        });
        assert_eq!(load(&x), 40_000.0);
        assert_eq!(load_sum(&y), 40_000.0);
    }
}
