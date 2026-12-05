//! CFR en parcours complet (vanilla, CFR+, DCFR), tables `f64`.

use super::game::{Game, InfosetLayout, MAX_SEATS, NodeType, Strategy};

/// Variante de CFR.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Variant {
    Vanilla,
    CfrPlus,
    Dcfr { alpha: f64, beta: f64, gamma: f64 },
}

impl Variant {
    /// DCFR avec les paramètres de la spec § 7.2 (α = 1,5 ; β = 0 ; γ = 2).
    pub const DCFR_DEFAULT: Variant = Variant::Dcfr {
        alpha: 1.5,
        beta: 0.0,
        gamma: 2.0,
    };
}

/// Résout `g` par `iterations` itérations de la variante `v` ; rend la stratégie moyenne.
///
/// - `Vanilla` : mises à jour simultanées (un parcours par itération pour tous les sièges),
///   moyenne uniforme.
/// - `CfrPlus` : mises à jour alternées (un parcours par siège), regrets cumulés ramenés à 0
///   après chaque parcours, moyenne pondérée par `t`.
/// - `Dcfr` : mises à jour alternées ; au début de l'itération `t ≥ 2`, regrets positifs
///   multipliés par `(t−1)^α / ((t−1)^α + 1)`, négatifs par `(t−1)^β / ((t−1)^β + 1)`, somme de
///   stratégie par `((t−1)/t)^γ` (Brown et Sandholm, 2019).
pub fn solve_full<G: Game>(g: &G, v: Variant, iterations: u64) -> Strategy {
    let layout = g.layout();
    let n = g.num_players();
    assert!((2..=MAX_SEATS).contains(&n), "2 ou 3 sièges");
    let len = layout.table_len();
    let mut cfr = FullCfr {
        game: g,
        regrets: vec![0.0; len],
        sums: vec![0.0; len],
        current: vec![0.0; len],
        stack: Vec::new(),
    };
    let root = g.root();
    for t in 1..=iterations {
        match v {
            Variant::Vanilla => {
                cfr.refresh_current();
                cfr.traverse(&root, [1.0; MAX_SEATS], 1.0, None, 1.0);
            }
            Variant::CfrPlus => {
                for p in 0..n {
                    cfr.refresh_current();
                    cfr.traverse(&root, [1.0; MAX_SEATS], 1.0, Some(p), t as f64);
                    for r in &mut cfr.regrets {
                        *r = r.max(0.0);
                    }
                }
            }
            Variant::Dcfr { alpha, beta, gamma } => {
                if t >= 2 {
                    let prev = (t - 1) as f64;
                    let (pa, pb) = (prev.powf(alpha), prev.powf(beta));
                    let (pos, neg) = (pa / (pa + 1.0), pb / (pb + 1.0));
                    for r in &mut cfr.regrets {
                        *r *= if *r > 0.0 { pos } else { neg };
                    }
                    let keep = (prev / t as f64).powf(gamma);
                    for x in &mut cfr.sums {
                        *x *= keep;
                    }
                }
                for p in 0..n {
                    cfr.refresh_current();
                    cfr.traverse(&root, [1.0; MAX_SEATS], 1.0, Some(p), 1.0);
                }
            }
        }
    }
    average_strategy(layout, &cfr.sums)
}

/// Stratégie moyenne : sommes normalisées par ensemble, uniforme si la somme est nulle.
fn average_strategy(layout: &InfosetLayout, sums: &[f64]) -> Strategy {
    let mut probs = vec![0.0; sums.len()];
    for r in layout.ranges() {
        let total: f64 = sums[r.clone()].iter().sum();
        let k = r.len() as f64;
        for (p, &x) in probs[r.clone()].iter_mut().zip(&sums[r]) {
            *p = if total > 0.0 { x / total } else { 1.0 / k };
        }
    }
    Strategy { probs }
}

/// Correspondance des regrets : proportionnelle aux regrets positifs, uniforme s'il n'y en a pas.
pub(crate) fn regret_matching(regrets: &[f64], out: &mut [f64]) {
    let total: f64 = regrets.iter().map(|&r| r.max(0.0)).sum();
    let k = regrets.len() as f64;
    for (o, &r) in out.iter_mut().zip(regrets) {
        *o = if total > 0.0 {
            r.max(0.0) / total
        } else {
            1.0 / k
        };
    }
}

struct FullCfr<'g, G: Game> {
    game: &'g G,
    regrets: Vec<f64>,
    sums: Vec<f64>,
    /// Stratégie courante (correspondance des regrets), figée pendant un parcours.
    current: Vec<f64>,
    /// Pile des valeurs d'action du siège qui parle, partagée par la récursion.
    stack: Vec<f64>,
}

impl<G: Game> FullCfr<'_, G> {
    fn refresh_current(&mut self) {
        for r in self.game.layout().ranges() {
            regret_matching(&self.regrets[r.clone()], &mut self.current[r]);
        }
    }

    /// Valeurs de `s` pour chaque siège sous la stratégie courante. `reach[q]` : probabilité que
    /// le siège `q` joue vers `s` ; `chance` : celle du hasard. Met à jour regrets et sommes de
    /// stratégie aux nœuds du siège `update` (de tous les sièges si `None`), la somme de
    /// stratégie pondérée par `weight`.
    fn traverse(
        &mut self,
        s: &G::State,
        reach: [f64; MAX_SEATS],
        chance: f64,
        update: Option<usize>,
        weight: f64,
    ) -> [f64; MAX_SEATS] {
        let g = self.game;
        match g.node_type(s) {
            NodeType::Terminal => {
                let mut v = [0.0; MAX_SEATS];
                for (q, x) in v.iter_mut().enumerate().take(g.num_players()) {
                    *x = g.payoff(s, q);
                }
                v
            }
            NodeType::Chance => {
                let mut v = [0.0; MAX_SEATS];
                for (child, p) in g.chance_outcomes(s) {
                    let c = self.traverse(&child, reach, chance * p, update, weight);
                    for (x, y) in v.iter_mut().zip(c) {
                        *x += p * y;
                    }
                }
                v
            }
            NodeType::Player(p) => {
                let range = g.layout().range(g.infoset(s));
                debug_assert_eq!(
                    range.len(),
                    g.num_actions(s),
                    "disposition et jeu divergent"
                );
                let base = self.stack.len();
                let mut v = [0.0; MAX_SEATS];
                for a in 0..range.len() {
                    let pa = self.current[range.start + a];
                    let mut r = reach;
                    r[p] *= pa;
                    let c = self.traverse(&g.next(s, a), r, chance, update, weight);
                    self.stack.push(c[p]);
                    for (x, y) in v.iter_mut().zip(c) {
                        *x += pa * y;
                    }
                }
                if update.is_none_or(|u| u == p) {
                    let others: f64 = chance
                        * (0..g.num_players())
                            .filter(|&q| q != p)
                            .map(|q| reach[q])
                            .product::<f64>();
                    for a in 0..range.len() {
                        let i = range.start + a;
                        self.regrets[i] += others * (self.stack[base + a] - v[p]);
                        self.sums[i] += weight * reach[p] * self.current[i];
                    }
                }
                self.stack.truncate(base);
                v
            }
        }
    }
}
