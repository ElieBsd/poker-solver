//! Bibliothèque de solutions en mémoire : lecture d'un nœud à une profondeur quelconque (lecture
//! directe, interpolation linéaire entre profondeurs calculées, jamais à travers un changement de
//! structure, spec § 9.4) et poids de la traduction pseudo-harmonique (spec § 9.3).

use super::evaluate::NodeEval;
use super::solution::PreflopSolution;
use super::tree::Seat;
use crate::analysis::NodeKind;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct LibNode {
    pub kind: NodeKind,
    pub actor: Seat,
    pub actions: Vec<String>,
    pub freq: Vec<f64>,
    pub ev: Vec<f64>,
    pub reach: [Vec<f64>; 2],
    pub depths: (f64, Option<f64>),
    pub interpolated: bool,
    pub stability_bb: f64,
}

pub struct Library {
    by_depth: BTreeMap<i64, Arc<PreflopSolution>>,
}

/// Poids vers A de la traduction pseudo-harmonique (spec § 9.3) : `x` entre les tailles voisines
/// `a < b` ; 1 en `a`, 0 en `b`.
pub fn pseudo_harmonic(x: f64, a: f64, b: f64) -> f64 {
    (b - x) * (1.0 + a) / ((b - a) * (1.0 + x))
}

/// Clé de profondeur : centièmes de bb (les profondeurs de la grille sont des multiples de 0,5).
fn key(depth_bb: f64) -> i64 {
    (depth_bb * 100.0).round() as i64
}

fn find<'a>(s: &'a PreflopSolution, path: &str) -> Option<&'a NodeEval> {
    s.nodes.iter().find(|n| n.path == path)
}

fn widen(v: &[f32]) -> Vec<f64> {
    v.iter().map(|&x| f64::from(x)).collect()
}

fn lerp(a: &[f32], b: &[f32], t: f64) -> Vec<f64> {
    a.iter()
        .zip(b)
        .map(|(&x, &y)| f64::from(x) * (1.0 - t) + f64::from(y) * t)
        .collect()
}

fn lib_node(n: &NodeEval, depth: f64, stability_bb: f64) -> LibNode {
    LibNode {
        kind: n.kind,
        actor: n.actor,
        actions: n.actions.clone(),
        freq: widen(&n.freq),
        ev: widen(&n.ev),
        reach: [widen(&n.reach[0]), widen(&n.reach[1])],
        depths: (depth, None),
        interpolated: false,
        stability_bb,
    }
}

impl Library {
    /// Une solution par profondeur : si plusieurs ont la même, la dernière du vecteur gagne (les
    /// en-têtes n'ont pas de date ; l'appelant range les solutions de la plus ancienne à la plus
    /// récente).
    pub fn new(solutions: Vec<Arc<PreflopSolution>>) -> Library {
        let mut by_depth = BTreeMap::new();
        for s in solutions {
            by_depth.insert(key(s.header.depth_bb), s);
        }
        Library { by_depth }
    }

    /// Profondeurs calculées, croissantes.
    pub fn depths(&self) -> Vec<f64> {
        self.by_depth.keys().map(|&k| k as f64 / 100.0).collect()
    }

    /// Nœud `path` à la profondeur `stack_bb` : lecture directe, interpolation linéaire entre les
    /// deux profondeurs calculées qui encadrent `stack_bb` si le nœud y a les mêmes actions, sinon
    /// profondeur la plus proche (égalité : la plus petite). `None` hors de `[min, max]` calculés
    /// ou si le nœud n'existe pas. `stability_bb` : écart d'EV de la solution (maximum des deux
    /// quand interpolé) ; `f64::INFINITY` si elle n'a pas été mesurée.
    pub fn node(&self, stack_bb: f64, path: &str) -> Option<LibNode> {
        let k = key(stack_bb);
        let stab = |s: &PreflopSolution| s.header.stability.ev_bb;
        if let Some(s) = self.by_depth.get(&k) {
            return find(s, path).map(|n| lib_node(n, k as f64 / 100.0, stab(s)));
        }
        let (k1, s1) = self.by_depth.range(..k).next_back()?;
        let (k2, s2) = self.by_depth.range(k..).next()?;
        let (d1, d2) = (*k1 as f64 / 100.0, *k2 as f64 / 100.0);
        let (n1, n2) = (find(s1, path), find(s2, path));
        if let (Some(a), Some(b)) = (n1, n2)
            && a.actions == b.actions
            && a.kind == b.kind
            && a.actor == b.actor
        {
            let t = (stack_bb - d1) / (d2 - d1);
            return Some(LibNode {
                kind: a.kind,
                actor: a.actor,
                actions: a.actions.clone(),
                freq: lerp(&a.freq, &b.freq, t),
                ev: lerp(&a.ev, &b.ev, t),
                reach: [
                    lerp(&a.reach[0], &b.reach[0], t),
                    lerp(&a.reach[1], &b.reach[1], t),
                ],
                depths: (d1, Some(d2)),
                interpolated: true,
                stability_bb: stab(s1).max(stab(s2)),
            });
        }
        // Plus proche ; égalité vers la plus petite.
        if k - k1 <= k2 - k {
            n1.map(|n| lib_node(n, d1, stab(s1)))
        } else {
            n2.map(|n| lib_node(n, d2, stab(s2)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preflop::evaluate::Stability;
    use crate::preflop::solution::SolutionHeader;
    use crate::preflop::tree::TreeConfig;

    fn node(path: &str, kind: NodeKind, actions: &[&str], ev0: f32) -> NodeEval {
        let k = actions.len();
        let mut ev = vec![0.0; 169 * k];
        ev[0] = ev0;
        let mut freq = vec![1.0 / k as f32; 169 * k];
        freq[0] = 0.25;
        NodeEval {
            path: path.into(),
            kind,
            actor: Seat::Bb,
            actions: actions.iter().map(|s| s.to_string()).collect(),
            freq,
            ev,
            reach: [vec![ev0; 169], vec![1.0; 169]],
        }
    }

    fn sol(depth: f64, stab: f64, nodes: Vec<NodeEval>) -> Arc<PreflopSolution> {
        Arc::new(PreflopSolution {
            header: SolutionHeader {
                format: 1,
                solver_key: "k".into(),
                depth_bb: depth,
                sb_post_bb: 0.5,
                tree: TreeConfig::v1(),
                iterations: 1,
                duration_s: 1.0,
                stability: Stability {
                    ev_bb: stab,
                    freq_pts: 0.0,
                },
                worker: "t".into(),
                abstraction_id: "t".into(),
                seed: 0,
            },
            nodes,
        })
    }

    fn open(ev0: f32, actions: &[&str]) -> NodeEval {
        node("raise:2", NodeKind::BbVsOpen, actions, ev0)
    }

    #[test]
    fn pseudo_harmonic_values() {
        assert!((pseudo_harmonic(0.2, 0.0, 0.25) - 1.0 / 6.0).abs() < 1e-12);
        assert_eq!(pseudo_harmonic(0.0, 0.0, 0.25), 1.0);
        assert_eq!(pseudo_harmonic(0.25, 0.0, 0.25), 0.0);
    }

    #[test]
    fn interpolates_between_depths() {
        let acts = ["fold", "call"];
        let lib = Library::new(vec![
            sol(13.0, 0.01, vec![open(1.0, &acts)]),
            sol(14.0, 0.03, vec![open(2.0, &acts)]),
        ]);
        let n = lib.node(13.4, "raise:2").unwrap();
        assert!(n.interpolated);
        assert_eq!(n.depths, (13.0, Some(14.0)));
        assert!((n.ev[0] - 1.4).abs() < 1e-6, "{}", n.ev[0]);
        assert!((n.reach[0][5] - 1.4).abs() < 1e-6);
        assert!((n.freq[0] - 0.25).abs() < 1e-9);
        assert_eq!(n.stability_bb, 0.03);
        let direct = lib.node(14.0, "raise:2").unwrap();
        assert!(!direct.interpolated);
        assert_eq!(direct.depths, (14.0, None));
        assert_eq!(direct.ev[0], 2.0);
    }

    #[test]
    fn no_interpolation_across_structure() {
        let without = vec![open(1.0, &["fold", "call"])];
        let with = vec![
            open(2.0, &["fold", "call", "raise:7"]),
            node(
                "raise:2/raise:7",
                NodeKind::SbVs3bet,
                &["fold", "call"],
                3.0,
            ),
        ];
        let lib = Library::new(vec![sol(19.0, 0.0, without), sol(20.0, 0.0, with)]);
        let n = lib.node(19.6, "raise:2").unwrap();
        assert!(!n.interpolated);
        assert_eq!(n.depths, (20.0, None));
        assert_eq!(n.actions.len(), 3);
        // Égalité de distance : la plus petite.
        let n = lib.node(19.5, "raise:2").unwrap();
        assert_eq!(n.depths, (19.0, None));
        // Nœud absent de la profondeur la plus proche : `None`, même s'il existe à l'autre (on ne
        // mélange jamais deux arbres le long d'une ligne ; l'analyse marche dans l'arbre le plus
        // proche).
        assert!(lib.node(19.4, "raise:2/raise:7").is_none());
        let n = lib.node(19.6, "raise:2/raise:7").unwrap();
        assert_eq!(n.depths, (20.0, None));
        assert!(!n.interpolated);
        // Nœud absent des deux.
        assert!(lib.node(19.6, "raise:9").is_none());
    }

    #[test]
    fn holes_and_bounds() {
        let acts = ["fold", "call"];
        let lib = Library::new(vec![
            sol(5.0, 0.0, vec![open(1.0, &acts)]),
            sol(10.0, 0.0, vec![open(2.0, &acts)]),
        ]);
        let n = lib.node(7.0, "raise:2").unwrap();
        assert!(n.interpolated);
        assert_eq!(n.depths, (5.0, Some(10.0)));
        assert!((n.ev[0] - 1.4).abs() < 1e-6);
        assert!(lib.node(4.0, "raise:2").is_none());
        assert!(lib.node(11.0, "raise:2").is_none());
        assert_eq!(lib.depths(), vec![5.0, 10.0]);
        assert!(Library::new(vec![]).node(10.0, "").is_none());
    }

    #[test]
    fn latest_solution_per_depth_wins() {
        let acts = ["fold", "call"];
        let lib = Library::new(vec![
            sol(10.0, 0.0, vec![open(1.0, &acts)]),
            sol(10.0, 0.0, vec![open(9.0, &acts)]),
        ]);
        assert_eq!(lib.depths(), vec![10.0]);
        assert_eq!(lib.node(10.0, "raise:2").unwrap().ev[0], 9.0);
    }

    #[test]
    fn unknown_stability_is_infinite() {
        let acts = ["fold", "call"];
        let lib = Library::new(vec![
            sol(10.0, f64::INFINITY, vec![open(1.0, &acts)]),
            sol(11.0, 0.5, vec![open(1.0, &acts)]),
        ]);
        assert!(
            lib.node(10.0, "raise:2")
                .unwrap()
                .stability_bb
                .is_infinite()
        );
        assert!(
            lib.node(10.5, "raise:2")
                .unwrap()
                .stability_bb
                .is_infinite()
        );
    }
}
