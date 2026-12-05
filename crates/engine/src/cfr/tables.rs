//! Tables partagées du MCCFR : regrets cumulés et sommes de stratégie en `f32`, rangés en bits
//! dans des `AtomicU32` que tous les fils lisent et écrivent sans verrou ni `unsafe`.
//!
//! Une addition est une boucle de comparaison-échange sur les bits : aucune addition n'est
//! perdue, mais un fil peut lire les regrets d'un ensemble pendant qu'un autre les modifie
//! (courses tolérées, à la Hogwild/Pluribus). Avec un seul fil, le calcul est déterministe.

use super::game::{InfosetLayout, Strategy};
use std::sync::atomic::{AtomicU32, Ordering};

/// Regrets cumulés et sommes de stratégie, indexés comme la disposition du jeu.
#[derive(Debug)]
pub struct AtomicTables {
    pub regrets: Vec<AtomicU32>,
    pub strategy_sum: Vec<AtomicU32>,
}

impl AtomicTables {
    /// Tables à zéro.
    pub fn new(layout: &InfosetLayout) -> Self {
        let zeros = || (0..layout.table_len()).map(|_| AtomicU32::new(0)).collect();
        AtomicTables {
            regrets: zeros(),
            strategy_sum: zeros(),
        }
    }

    /// Octets occupés par les deux tables (`f32`).
    pub fn memory_bytes(layout: &InfosetLayout) -> u64 {
        2 * 4 * layout.table_len() as u64
    }

    /// Stratégie moyenne : sommes normalisées par ensemble, uniforme si la somme est nulle.
    pub fn average(&self, layout: &InfosetLayout) -> Strategy {
        let mut probs = vec![0.0; layout.table_len()];
        for r in layout.ranges() {
            let total: f64 = self.strategy_sum[r.clone()].iter().map(load).sum();
            let k = r.len() as f64;
            for (p, x) in probs[r.clone()].iter_mut().zip(&self.strategy_sum[r]) {
                *p = if total > 0.0 {
                    load(x) / total
                } else {
                    1.0 / k
                };
            }
        }
        Strategy { probs }
    }
}

/// Valeur d'une case.
pub(crate) fn load(x: &AtomicU32) -> f64 {
    f64::from(f32::from_bits(x.load(Ordering::Relaxed)))
}

/// Ajoute `delta` (arrondi en `f32`) à une case, sans perdre d'addition concurrente.
pub(crate) fn add(x: &AtomicU32, delta: f64) {
    let delta = delta as f32;
    if delta == 0.0 {
        return;
    }
    let _ = x.try_update(Ordering::Relaxed, Ordering::Relaxed, |bits| {
        Some((f32::from_bits(bits) + delta).to_bits())
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_average() {
        let layout = InfosetLayout::from_counts(&[2, 3]);
        assert_eq!(AtomicTables::memory_bytes(&layout), 40);
        let t = AtomicTables::new(&layout);
        assert_eq!(t.regrets.len(), 5);
        add(&t.strategy_sum[0], 1.0);
        add(&t.strategy_sum[1], 3.0);
        add(&t.strategy_sum[1], 0.0);
        add(&t.regrets[4], -2.5);
        assert_eq!(load(&t.regrets[4]), -2.5);
        let s = t.average(&layout);
        assert_eq!(s.infoset(&layout, 0), [0.25, 0.75]);
        assert_eq!(s.infoset(&layout, 1), [1.0 / 3.0; 3]);
    }

    #[test]
    fn concurrent_adds_are_not_lost() {
        let x = AtomicU32::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..10_000 {
                        add(&x, 1.0);
                    }
                });
            }
        });
        assert_eq!(load(&x), 40_000.0);
    }
}
