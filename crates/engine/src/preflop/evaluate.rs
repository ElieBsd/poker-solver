//! Évaluation d'une solution préflop (décision 2 du plan) et stabilité (spec § 7.4).
//!
//! 1. Valeurs de continuation `CV[entrée][i][j]` : gain moyen de la SB en entrant au flop par
//!    l'entrée `e` avec les classes `i` (SB) et `j` (BB), estimé par parties simulées sous la
//!    stratégie moyenne. Chaque couple de classes reçoit `max(1, samples × W[i][j] / 1 624 350)`
//!    tirages (combos compatibles et board tirés uniformément) avec son propre générateur, dérivé
//!    de la graine et du couple : le résultat ne dépend pas du nombre de fils.
//! 2. Évaluation exacte de l'arbre préflop, comme le tapis/passe du jalon 1.1 : valeur de la SB
//!    pour chaque couple (i, j) à chaque nœud (passe : gain du nœud ; tapis payé :
//!    `S (2 E[i][j] − 1)` ; flop : `CV`), poids d'atteinte de chaque classe de chaque siège, puis
//!    EV de chaque action pour le joueur qui parle : moyenne sur les classes adverses `j` pondérée
//!    par `W[c][j] × atteinte_adverse(j)` (poids `W` seuls si la portée adverse est nulle).
//!
//! Sans flop dans l'arbre (tapis/passe), l'évaluation est exacte.

use super::game::{Deal, PreflopGame};
use super::tree::{PfNode, Seat};
use crate::abstraction::par_map;
use crate::analysis::NodeKind;
use crate::cards::Card;
use crate::cfr::{Game, Rng, Strategy};
use crate::classes::{N_CLASSES, class_combos, class_size, removal_weights};
use crate::equity::equity;
use serde::{Deserialize, Serialize};

const N: usize = N_CLASSES;
/// Somme des poids de retrait : 1 326 × 1 225 couples ordonnés de combos compatibles.
const TOTAL_PAIRS: f64 = 1_624_350.0;
const TOTAL_COMBOS: f64 = 1_326.0;
/// Nœuds dont la stabilité est mesurée (spec § 7.4) : leur joueur les atteint avec toutes ses
/// classes.
const MEASURED: [NodeKind; 3] = [NodeKind::SbOpen, NodeKind::BbVsLimp, NodeKind::BbVsOpen];

/// Un nœud de décision préflop évalué. `freq` et `ev` : `[classe × action]` (169 lignes, une
/// colonne par action) ; EV en bb pour le joueur qui parle, par rapport au début de la main ;
/// `reach[siège]` : poids d'atteinte de ses 169 classes (produit de ses propres fréquences sur le
/// chemin).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeEval {
    pub path: String,
    pub kind: NodeKind,
    pub actor: Seat,
    pub actions: Vec<String>,
    pub freq: Vec<f32>,
    pub ev: Vec<f32>,
    pub reach: [Vec<f32>; 2],
}

/// Nœuds de décision préflop, dans l'ordre de l'arbre (racine d'abord).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    pub nodes: Vec<NodeEval>,
}

/// Écart maximal entre deux évaluations : EV (bb) et fréquences (points de pourcentage).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stability {
    pub ev_bb: f64,
    pub freq_pts: f64,
}

impl Stability {
    /// Écart infini : pas encore de comparaison possible.
    pub const UNKNOWN: Stability = Stability {
        ev_bb: f64::INFINITY,
        freq_pts: f64::INFINITY,
    };

    /// Les deux écarts sont sous les seuils (bornes comprises).
    pub fn within(&self, limit: &Stability) -> bool {
        self.ev_bb <= limit.ev_bb && self.freq_pts <= limit.freq_pts
    }
}

impl Evaluation {
    /// Nœud de chemin `path` (`""` = racine).
    pub fn node(&self, path: &str) -> Option<&NodeEval> {
        self.nodes.iter().find(|n| n.path == path)
    }

    /// Valeur de la main pour la SB (bb), sous la stratégie évaluée : moyenne des EV de la racine
    /// pondérée par les fréquences et par la probabilité de chaque classe.
    pub fn sb_value(&self) -> f64 {
        let root = &self.nodes[0];
        let w = removal_weights();
        let k = root.n_actions();
        (0..N)
            .map(|c| {
                let p: f64 = w[c].iter().map(|&x| f64::from(x)).sum::<f64>() / TOTAL_PAIRS;
                let v: f64 = (0..k)
                    .map(|a| f64::from(root.freq[c * k + a]) * f64::from(root.ev[c * k + a]))
                    .sum();
                p * v
            })
            .sum()
    }
}

impl NodeEval {
    pub fn n_actions(&self) -> usize {
        self.actions.len()
    }

    /// Part des 1 326 combos du joueur qui parle qui jouent l'action `action` (toutes ses classes,
    /// atteintes ou non, comme les parts du jalon 1.1).
    pub fn share(&self, action: &str) -> f64 {
        let k = self.n_actions();
        let a = self
            .actions
            .iter()
            .position(|x| x == action)
            .unwrap_or_else(|| panic!("action {action} absente de {:?}", self.path));
        (0..N)
            .map(|c| f64::from(self.freq[c * k + a]) * f64::from(class_size(c)))
            .sum::<f64>()
            / TOTAL_COMBOS
    }
}

/// Stabilité de `b` par rapport à `a` : écarts maximaux d'EV et de fréquences sur les nœuds
/// `SbOpen`, `BbVsLimp` et `BbVsOpen` de `a`, toutes classes et toutes actions. Un nœud mesuré
/// absent de `b` ou d'actions différentes rend `Stability::UNKNOWN`.
pub fn stability(a: &Evaluation, b: &Evaluation) -> Stability {
    let mut out = Stability {
        ev_bb: 0.0,
        freq_pts: 0.0,
    };
    let measured = |n: &&NodeEval| MEASURED.contains(&n.kind);
    if a.nodes.iter().filter(measured).count() != b.nodes.iter().filter(measured).count() {
        return Stability::UNKNOWN;
    }
    for na in a.nodes.iter().filter(measured) {
        let Some(nb) = b.node(&na.path).filter(|nb| nb.actions == na.actions) else {
            return Stability::UNKNOWN;
        };
        let gap = |x: &[f32], y: &[f32]| {
            x.iter()
                .zip(y)
                .map(|(&p, &q)| (f64::from(p) - f64::from(q)).abs())
                .fold(0.0, f64::max)
        };
        out.ev_bb = out.ev_bb.max(gap(&na.ev, &nb.ev));
        out.freq_pts = out.freq_pts.max(100.0 * gap(&na.freq, &nb.freq));
    }
    out
}

/// Évalue la stratégie moyenne `avg` de `game` (voir l'en-tête du module) ; `samples` tirages
/// pour les valeurs de continuation (sans objet si l'arbre n'a pas de flop), `threads` fils.
pub fn evaluate(
    game: &PreflopGame,
    avg: &Strategy,
    samples: u64,
    seed: u64,
    threads: usize,
) -> Evaluation {
    let cv = continuation_values(game, avg, samples, seed, threads);
    let tree = &game.tree;
    let w = removal_weights();
    let freq = |node: usize, c: usize| avg.infoset(game.layout(), game.pre_infoset(node, c));

    // Valeur de la SB par couple (i, j), du bas vers le haut (un enfant a un indice plus grand
    // que son parent).
    let mut value: Vec<Vec<f64>> = vec![Vec::new(); tree.nodes.len()];
    for n in (0..tree.nodes.len()).rev() {
        value[n] = match &tree.nodes[n] {
            PfNode::Fold { sb_gain, .. } => vec![*sb_gain; N * N],
            PfNode::AllIn { pot_each } => (0..N * N)
                .map(|ij| pot_each * (2.0 * f64::from(equity(ij / N, ij % N)) - 1.0))
                .collect(),
            PfNode::Flop { entry, .. } => cv[*entry].clone(),
            PfNode::Decision {
                actor, children, ..
            } => {
                let probs: Vec<&[f64]> = (0..N).map(|c| freq(n, c)).collect();
                let mut v = vec![0.0; N * N];
                for (a, &child) in children.iter().enumerate() {
                    for (ij, x) in v.iter_mut().enumerate() {
                        let c = if *actor == Seat::Sb { ij / N } else { ij % N };
                        *x += probs[c][a] * value[child][ij];
                    }
                }
                v
            }
        };
    }

    // Poids d'atteinte, du haut vers le bas.
    let mut reach: Vec<[Vec<f64>; 2]> = vec![[Vec::new(), Vec::new()]; tree.nodes.len()];
    reach[0] = [vec![1.0; N], vec![1.0; N]];
    let mut nodes = Vec::new();
    for n in 0..tree.nodes.len() {
        let PfNode::Decision {
            kind,
            actor,
            path,
            actions,
            children,
        } = &tree.nodes[n]
        else {
            continue;
        };
        let (p, q) = (actor.index(), actor.other().index());
        let k = actions.len();
        for (a, &child) in children.iter().enumerate() {
            let mut r = reach[n].clone();
            for (c, x) in r[p].iter_mut().enumerate() {
                *x *= freq(n, c)[a];
            }
            reach[child] = r;
        }
        let mut f = vec![0.0f32; N * k];
        let mut ev = vec![0.0f32; N * k];
        for c in 0..N {
            let mut weights: Vec<f64> = (0..N)
                .map(|j| f64::from(w[c][j]) * reach[n][q][j])
                .collect();
            if weights.iter().sum::<f64>() <= 0.0 {
                weights = (0..N).map(|j| f64::from(w[c][j])).collect();
            }
            let total: f64 = weights.iter().sum();
            // Valeur pour le joueur qui parle, couple (classe de la SB, classe de la BB).
            let (sign, pair): (f64, fn(usize, usize) -> usize) = match actor {
                Seat::Sb => (1.0, |c, j| c * N + j),
                Seat::Bb => (-1.0, |c, j| j * N + c),
            };
            let probs = freq(n, c);
            for (a, &child) in children.iter().enumerate() {
                let v: f64 = (0..N).map(|j| weights[j] * value[child][pair(c, j)]).sum();
                ev[c * k + a] = (sign * v / total) as f32;
                f[c * k + a] = probs[a] as f32;
            }
        }
        nodes.push(NodeEval {
            path: path.clone(),
            kind: *kind,
            actor: *actor,
            actions: actions.iter().map(|a| a.id()).collect(),
            freq: f,
            ev,
            reach: reach[n]
                .clone()
                .map(|r| r.into_iter().map(|x| x as f32).collect()),
        });
    }
    Evaluation { nodes }
}

/// `CV[entrée][i × 169 + j]` (vide si l'arbre n'a pas de flop).
fn continuation_values(
    game: &PreflopGame,
    avg: &Strategy,
    samples: u64,
    seed: u64,
    threads: usize,
) -> Vec<Vec<f64>> {
    let entries = game.tree.entries.len();
    if entries == 0 {
        return Vec::new();
    }
    let w = removal_weights();
    let combos: Vec<Vec<(Card, Card)>> = (0..N).map(class_combos).collect();
    // Une ligne `i` par tâche : `entries × 169` sommes moyennes.
    let rows = par_map((0..N).collect(), threads, |i| {
        let mut out = vec![0.0; entries * N];
        for j in 0..N {
            let pair = (i * N + j) as u64;
            let mut rng =
                Rng::seeded(seed.wrapping_add((pair + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            let n = ((samples as f64 * f64::from(w[i][j]) / TOTAL_PAIRS).round() as u64).max(1);
            let mut sums = vec![0.0; entries];
            for _ in 0..n {
                let deal = sample_deal(game, &combos[i], &combos[j], &mut rng);
                for (e, s) in sums.iter_mut().enumerate() {
                    *s += game.play_postflop(e, &deal, avg, &mut rng);
                }
            }
            for (e, s) in sums.into_iter().enumerate() {
                out[e * N + j] = s / n as f64;
            }
        }
        out
    });
    (0..entries)
        .map(|e| {
            rows.iter()
                .flat_map(|row| row[e * N..(e + 1) * N].iter().copied())
                .collect()
        })
        .collect()
}

/// Donne tirée uniformément parmi les couples de combos compatibles des deux classes, board
/// uniforme parmi les 48 cartes restantes.
fn sample_deal(
    game: &PreflopGame,
    sb: &[(Card, Card)],
    bb: &[(Card, Card)],
    rng: &mut Rng,
) -> Deal {
    let bit = |c: Card| 1u64 << c.0;
    let (a, b, mut used) = loop {
        let a = sb[rng.below(sb.len() as u64) as usize];
        let b = bb[rng.below(bb.len() as u64) as usize];
        let (ma, mb) = (bit(a.0) | bit(a.1), bit(b.0) | bit(b.1));
        if ma & mb == 0 {
            break (a, b, ma | mb);
        }
    };
    let mut board = [Card(0); 5];
    for c in &mut board {
        loop {
            let x = Card(rng.below(52) as u8);
            if used & bit(x) == 0 {
                used |= bit(x);
                *c = x;
                break;
            }
        }
    }
    game.deal([[a.0, a.1], [b.0, b.1]], board)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstraction::{Bucketer, TrivialAbstraction};
    use crate::cfr::{Game, Mccfr, MccfrOptions};
    use crate::preflop::TreeConfig;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;

    fn trivial() -> Arc<dyn Bucketer> {
        Arc::new(TrivialAbstraction)
    }

    /// Tapis/passe à `s` bb, MCCFR 10⁷ itérations, 1 fil : valeur de la SB, parts de tapis et
    /// de call (combos sur 1 326) contre le solveur exact du jalon 1.1 (spec § 13.3).
    fn jam_fold_control(s: f64, value: f64, jam: f64, call: f64) {
        let g = PreflopGame::new(s, &TreeConfig::jam_fold(), trivial());
        let opts = MccfrOptions {
            threads: 1,
            seed: 20261205,
            linear: true,
        };
        let start = Instant::now();
        let mut m = Mccfr::new(&g, opts);
        m.run(10_000_000, &AtomicBool::new(false));
        let e = evaluate(&g, &m.tables().average(g.layout()), 0, 1, 1);
        let (v, j, c) = (
            e.sb_value(),
            100.0 * e.node("").unwrap().share("jam"),
            100.0 * e.node("jam").unwrap().share("call"),
        );
        eprintln!(
            "tapis/passe S = {s} : valeur SB {v:+.5} bb, tapis {j:.2} %, call {c:.2} %, {:?}",
            start.elapsed()
        );
        assert!((v - value).abs() <= 0.001, "valeur SB {v}");
        assert!((j - jam).abs() <= 1.0, "tapis {j} %");
        assert!((c - call).abs() <= 1.0, "call {c} %");
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn jam_fold_tree_matches_exact_s5() {
        jam_fold_control(5.0, 0.05620, 71.48, 62.07);
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn jam_fold_tree_matches_exact_s10() {
        jam_fold_control(10.0, -0.04537, 58.28, 37.38);
    }

    #[test]
    fn jam_fold_evaluation_is_exact() {
        // Stratégie uniforme sur le tapis/passe à 10 bb : valeur calculée à la main.
        let g = PreflopGame::new(10.0, &TreeConfig::jam_fold(), trivial());
        let e = evaluate(&g, &Strategy::uniform(g.layout()), 0, 1, 1);
        assert_eq!(e.nodes.len(), 2);
        let root = e.node("").unwrap();
        assert_eq!(root.kind, NodeKind::SbOpen);
        assert_eq!(root.actions, ["fold", "jam"]);
        assert!(root.reach.iter().all(|r| r.iter().all(|&x| x == 1.0)));
        let vs = e.node("jam").unwrap();
        assert_eq!((vs.kind, vs.actor), (NodeKind::BbVsJam, Seat::Bb));
        assert!(vs.reach[0].iter().all(|&x| x == 0.5));
        let w = crate::classes::removal_weights();
        let eq = |i: usize, j: usize| f64::from(crate::equity::equity(i, j));
        // EV du tapis de la SB avec AA : moitié passe (+1), moitié call (S (2E − 1)).
        let ev_jam_aa: f64 = (0..169)
            .map(|j| f64::from(w[0][j]) * (0.5 + 0.5 * 10.0 * (2.0 * eq(0, j) - 1.0)))
            .sum::<f64>()
            / (0..169).map(|j| f64::from(w[0][j])).sum::<f64>();
        assert!((f64::from(root.ev[1]) - ev_jam_aa).abs() < 1e-5);
        assert_eq!(root.ev[0], -0.5);
        // EV de la passe de la BB : −1 ; du call avec 72o : moyenne sur la portée de tapis.
        let k = crate::classes::class_from_label("72o").unwrap();
        assert_eq!(vs.ev[2 * k], -1.0);
        let ev_call: f64 = (0..169)
            .map(|i| f64::from(w[i][k]) * -10.0 * (2.0 * eq(i, k) - 1.0))
            .sum::<f64>()
            / (0..169).map(|i| f64::from(w[i][k])).sum::<f64>();
        assert!((f64::from(vs.ev[2 * k + 1]) - ev_call).abs() < 1e-5);
        assert_eq!(root.share("jam"), 0.5);
        // Valeur de la SB : moitié passe (−0,5), moitié tapis.
        let total: f64 = 1_624_350.0;
        let v: f64 = (0..169)
            .flat_map(|i| (0..169).map(move |j| (i, j)))
            .map(|(i, j)| {
                f64::from(w[i][j])
                    * (0.5 * -0.5 + 0.5 * (0.5 + 0.5 * 10.0 * (2.0 * eq(i, j) - 1.0)))
            })
            .sum::<f64>()
            / total;
        assert!(
            (e.sb_value() - v).abs() < 1e-6,
            "{} contre {v}",
            e.sb_value()
        );
    }

    #[test]
    fn strategies_are_distributions() {
        let g = PreflopGame::new(10.0, &TreeConfig::v1(), trivial());
        let opts = MccfrOptions {
            threads: 1,
            seed: 5,
            linear: true,
        };
        let mut m = Mccfr::new(&g, opts);
        m.run(100_000, &AtomicBool::new(false));
        let e = evaluate(&g, &m.tables().average(g.layout()), 100_000, 2, 2);
        assert_eq!(
            e.nodes.len(),
            g.tree.decision_count(crate::rules::Street::Preflop) as usize
        );
        for n in &e.nodes {
            let k = n.n_actions();
            assert_eq!(n.freq.len(), 169 * k);
            assert_eq!(n.ev.len(), 169 * k);
            for c in 0..169 {
                let f = &n.freq[c * k..(c + 1) * k];
                assert!(f.iter().all(|&x| x >= 0.0), "{} {c} : {f:?}", n.path);
                let sum: f64 = f.iter().map(|&x| f64::from(x)).sum();
                assert!((sum - 1.0).abs() <= 1e-6, "{} {c} : somme {sum}", n.path);
                assert!(n.ev[c * k..(c + 1) * k].iter().all(|x| x.is_finite()));
            }
            for r in &n.reach {
                assert!(r.iter().all(|&x| (0.0..=1.0 + 1e-6).contains(&x)));
            }
        }
    }

    #[test]
    fn evaluation_ignores_thread_count() {
        let g = PreflopGame::new(6.0, &TreeConfig::v1(), trivial());
        let opts = MccfrOptions {
            threads: 1,
            seed: 9,
            linear: true,
        };
        let mut m = Mccfr::new(&g, opts);
        m.run(2_000, &AtomicBool::new(false));
        let avg = m.tables().average(g.layout());
        let a = evaluate(&g, &avg, 30_000, 4, 1);
        let b = evaluate(&g, &avg, 30_000, 4, 3);
        assert_eq!(a, b);
        let c = evaluate(&g, &avg, 30_000, 5, 3);
        assert_ne!(a, c, "autre graine, autres tirages");
    }

    /// Évaluation à la main : un nœud par `kind`, une classe, deux actions.
    fn hand_made(kinds: &[(NodeKind, &str)], ev: f32, freq: f32) -> Evaluation {
        let nodes = kinds
            .iter()
            .map(|&(kind, path)| {
                let mut e = vec![0.0f32; 169 * 2];
                let mut f = vec![0.5f32; 169 * 2];
                e[2 * 7 + 1] = ev;
                f[2 * 7] = freq;
                f[2 * 7 + 1] = 1.0 - freq;
                NodeEval {
                    path: path.into(),
                    kind,
                    actor: Seat::Sb,
                    actions: vec!["fold".into(), "call".into()],
                    freq: f,
                    ev: e,
                    reach: [vec![1.0; 169], vec![1.0; 169]],
                }
            })
            .collect();
        Evaluation { nodes }
    }

    #[test]
    fn stability_metric() {
        let kinds = [
            (NodeKind::SbOpen, ""),
            (NodeKind::BbVsLimp, "limp"),
            (NodeKind::BbVsOpen, "raise:2"),
            (NodeKind::SbVs3bet, "raise:2/raise:7"),
        ];
        let a = hand_made(&kinds, 0.0, 0.5);
        // Écart d'EV de 0,03 sur `BbVsLimp`.
        let mut b = a.clone();
        b.nodes[1].ev[2 * 7 + 1] = 0.03;
        let s = stability(&a, &b);
        assert!((s.ev_bb - 0.03).abs() < 1e-7, "{s:?}");
        assert_eq!(s.freq_pts, 0.0);
        assert_eq!(stability(&b, &a), s);
        // Écart sur `SbVs3bet` ignoré.
        let mut c = a.clone();
        c.nodes[3].ev[2 * 7 + 1] = 5.0;
        c.nodes[3].freq[2 * 7] = 0.0;
        assert_eq!(
            stability(&a, &c),
            Stability {
                ev_bb: 0.0,
                freq_pts: 0.0
            }
        );
        // Fréquences en points : 0,5 → 0,52 sur `BbVsOpen`.
        let mut d = a.clone();
        d.nodes[2].freq[2 * 7] = 0.52;
        d.nodes[2].freq[2 * 7 + 1] = 0.48;
        let s = stability(&a, &d);
        assert!((s.freq_pts - 2.0).abs() < 1e-5, "{s:?}");
        assert_eq!(s.ev_bb, 0.0);
        // Nœud mesuré absent de l'une des deux : pas comparable.
        let mut short = a.clone();
        short.nodes.remove(1);
        assert_eq!(stability(&a, &short).ev_bb, f64::INFINITY);
        assert!(s.within(&Stability {
            ev_bb: 0.02,
            freq_pts: 2.0 + 1e-5
        }));
        assert!(!s.within(&Stability {
            ev_bb: 0.02,
            freq_pts: 1.0
        }));
    }
}
