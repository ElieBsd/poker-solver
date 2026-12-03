//! Solveur tapis/passe heads-up (spec § 6) : regret matching+ sur deux actions par classe et
//! par joueur, mises à jour simultanées, moyenne pondérée par le numéro d'itération.

use crate::classes::{N_CLASSES, class_size, removal_weights};
use crate::equity::equity;
use serde::{Deserialize, Serialize};

const N: usize = N_CLASSES;
/// Somme des poids de retrait : 1 326 × 1 225 couples ordonnés de combos compatibles.
const TOTAL_PAIRS: f64 = 1_624_350.0;
const TOTAL_COMBOS: f64 = 1_326.0;
const MAX_STACK_BB: f64 = 500.0;
const MAX_ITERATIONS: u32 = 50_000;
const CHECK_EVERY: u32 = 100;
/// 1e-7 et non 1e-6 (spec § 6.2) : voir `docs/contexte/decisions.md`.
const TARGET_EXPLOITABILITY_BB: f64 = 1e-7;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PushFoldParams {
    /// Tapis effectif en bb.
    pub stack_bb: f64,
    /// Mise de la petite blinde en bb (0,5 en standard).
    pub sb_post_bb: f64,
}

/// Équilibre tapis/passe. Tableaux indexés par classe (0..169), EV en bb par rapport au début
/// de la main ; les fréquences et EV sont celles de la stratégie moyenne.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PushFoldSolution {
    pub stack_bb: f64,
    pub sb_post_bb: f64,
    /// Fréquence de tapis de la petite blinde.
    pub jam: Vec<f32>,
    /// Fréquence de call de la grosse blinde face au tapis.
    pub call: Vec<f32>,
    /// EV du tapis (SB) contre la stratégie de call.
    pub ev_jam: Vec<f32>,
    /// EV du call (BB), conditionnelle au tapis, contre la range de tapis ; 0 si la classe
    /// ne peut jamais faire face à un tapis.
    pub ev_call: Vec<f32>,
    pub ev_fold_sb: f32,
    pub ev_fold_bb: f32,
    /// Valeur de la main pour la SB (bb par main, sous la stratégie moyenne).
    pub sb_value_bb: f64,
    /// (gain de meilleure réponse SB + gain de meilleure réponse BB) / 2, en bb par main.
    pub exploitability_bb: f64,
    pub iterations: u32,
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PushFoldError {
    #[error(
        "paramètres hors domaine : tapis {stack_bb} bb, petite blinde {sb_post_bb} bb \
         (attendu 0 < petite blinde < tapis ≤ 500)"
    )]
    OutOfDomain { stack_bb: f64, sb_post_bb: f64 },
}

impl PushFoldSolution {
    /// Part des 1 326 combos que la SB pousse.
    pub fn jam_share(&self) -> f64 {
        combo_share(&self.jam)
    }

    /// Part des 1 326 combos avec lesquels la BB paie un tapis.
    pub fn call_share(&self) -> f64 {
        combo_share(&self.call)
    }
}

fn combo_share(freq: &[f32]) -> f64 {
    freq.iter()
        .enumerate()
        .map(|(i, &f)| f64::from(f) * f64::from(class_size(i)))
        .sum::<f64>()
        / TOTAL_COMBOS
}

/// Jeu tapis/passe pour un couple (S, q). Matrices N×N à plat, ligne = classe de la SB.
struct Game {
    /// `P[i][j] = W[i][j] / 1 624 350`.
    p: Vec<f64>,
    /// `A[i][j] = S × (2 E[i][j] − 1)` : gain de la SB quand la BB paie.
    a: Vec<f64>,
    /// `M[i][j] = P[i][j] × (A[i][j] − g)` et sa transposée : l'écart tapis − passe de la SB
    /// vaut `M · call + (g − f) × p_row`, l'écart call − passe de la BB vaut `−Mᵀ · jam`.
    m: Vec<f64>,
    mt: Vec<f64>,
    /// `Σ_j P[i][j]` : probabilité que la SB reçoive la classe i.
    p_row: Vec<f64>,
    /// Gain de la SB quand la BB passe : `min(1, S)`.
    g: f64,
    /// Gain de la SB quand elle passe : `−min(q, S)`.
    f: f64,
    /// `S ≤ 1` : la BB a tout engagé et paie toujours.
    forced_call: bool,
}

/// Valeurs d'action pour un couple de stratégies (formules de la spec § 6.2, termes du plan).
struct Values {
    /// Valeur du tapis / de la passe de la SB, par classe (non normalisée : pondérée par P).
    vj: Vec<f64>,
    vf: Vec<f64>,
    /// Valeur du call / de la passe de la BB, par classe (pondérée par P et par le tapis).
    vc: Vec<f64>,
    vb: Vec<f64>,
}

impl Game {
    fn new(s: f64, q: f64) -> Self {
        let w = removal_weights();
        let g = s.min(1.0);
        let mut p = vec![0.0; N * N];
        let mut a = vec![0.0; N * N];
        let mut m = vec![0.0; N * N];
        let mut mt = vec![0.0; N * N];
        for i in 0..N {
            for j in 0..N {
                let pij = f64::from(w[i][j]) / TOTAL_PAIRS;
                let aij = s * (2.0 * f64::from(equity(i, j)) - 1.0);
                p[i * N + j] = pij;
                a[i * N + j] = aij;
                m[i * N + j] = pij * (aij - g);
                mt[j * N + i] = pij * (aij - g);
            }
        }
        let p_row = (0..N).map(|i| p[i * N..(i + 1) * N].iter().sum()).collect();
        Self {
            p,
            a,
            m,
            mt,
            p_row,
            g,
            f: -q.min(s),
            forced_call: s <= 1.0,
        }
    }

    fn values(&self, jam: &[f64], call: &[f64]) -> Values {
        let (mut vj, mut vf) = (vec![0.0; N], vec![0.0; N]);
        let (mut vc, mut vb) = (vec![0.0; N], vec![0.0; N]);
        for i in 0..N {
            for j in 0..N {
                let (pij, aij) = (self.p[i * N + j], self.a[i * N + j]);
                vj[i] += pij * (call[j] * aij + (1.0 - call[j]) * self.g);
                vc[j] += pij * jam[i] * -aij;
                vb[j] += pij * jam[i] * -self.g;
            }
            vf[i] = self.f * self.p_row[i];
        }
        Values { vj, vf, vc, vb }
    }

    /// Valeur de la SB et exploitabilité du couple de stratégies.
    fn evaluate(&self, jam: &[f64], call: &[f64]) -> (f64, f64) {
        let Values { vj, vf, vc, vb } = self.values(jam, call);
        let v: f64 = (0..N)
            .map(|i| jam[i] * vj[i] + (1.0 - jam[i]) * vf[i])
            .sum();
        let sb_best: f64 = (0..N).map(|i| vj[i].max(vf[i])).sum();
        // Mains où la SB passe : la BB gagne −f sans décision.
        let bb_uncontested: f64 = (0..N)
            .map(|i| (1.0 - jam[i]) * self.p_row[i] * -self.f)
            .sum();
        let bb_best: f64 = if self.forced_call {
            vc.iter().sum::<f64>()
        } else {
            vc.iter().zip(&vb).map(|(c, b)| c.max(*b)).sum::<f64>()
        } + bb_uncontested;
        (v, ((sb_best - v) + (bb_best + v)) / 2.0)
    }
}

/// Une étape de regret matching+ pour une décision binaire : `diff` = valeur de l'action
/// « agressive » (tapis ou call) moins valeur de la passe. Met à jour regrets et stratégie.
fn rm_plus_step(strategy: &mut [f64], r_act: &mut [f64], r_fold: &mut [f64], diff: &[f64]) {
    for k in 0..N {
        let (x, d) = (strategy[k], diff[k]);
        // valeur_action − valeur_courante, pour chacune des deux actions.
        r_act[k] = (r_act[k] + (1.0 - x) * d).max(0.0);
        r_fold[k] = (r_fold[k] - x * d).max(0.0);
        let total = r_act[k] + r_fold[k];
        strategy[k] = if total > 0.0 { r_act[k] / total } else { 0.5 };
    }
}

/// Résout le jeu tapis/passe heads-up (spec § 6).
pub fn solve_pushfold(params: PushFoldParams) -> Result<PushFoldSolution, PushFoldError> {
    let PushFoldParams {
        stack_bb: s,
        sb_post_bb: q,
    } = params;
    if !(s.is_finite() && q.is_finite() && q > 0.0 && q < s && s <= MAX_STACK_BB) {
        return Err(PushFoldError::OutOfDomain {
            stack_bb: s,
            sb_post_bb: q,
        });
    }
    let game = Game::new(s, q);

    let mut jam = vec![0.5; N];
    let mut call = vec![if game.forced_call { 1.0 } else { 0.5 }; N];
    let (mut r_jam, mut r_fold_sb) = (vec![0.0; N], vec![0.0; N]);
    let (mut r_call, mut r_fold_bb) = (vec![0.0; N], vec![0.0; N]);
    let (mut jam_sum, mut call_sum, mut weight) = (vec![0.0; N], vec![0.0; N], 0.0);
    let (mut diff_sb, mut diff_bb) = (vec![0.0; N], vec![0.0; N]);
    let (mut jam_avg, mut call_avg) = (vec![0.0; N], vec![0.0; N]);
    let (mut value, mut exploitability) = (0.0, f64::INFINITY);
    let mut iterations = 0;

    for t in 1..=MAX_ITERATIONS {
        // Écarts d'action des deux joueurs, calculés avant toute mise à jour (simultanée).
        // Formes « axpy » (sans réduction) pour que la boucle interne se vectorise.
        for i in 0..N {
            diff_sb[i] = (game.g - game.f) * game.p_row[i];
            diff_bb[i] = 0.0;
        }
        for k in 0..N {
            let (c, row_t) = (call[k], &game.mt[k * N..(k + 1) * N]);
            for (d, x) in diff_sb.iter_mut().zip(row_t) {
                *d += x * c;
            }
            let (j, row) = (jam[k], &game.m[k * N..(k + 1) * N]);
            for (d, x) in diff_bb.iter_mut().zip(row) {
                *d -= x * j;
            }
        }
        rm_plus_step(&mut jam, &mut r_jam, &mut r_fold_sb, &diff_sb);
        if !game.forced_call {
            rm_plus_step(&mut call, &mut r_call, &mut r_fold_bb, &diff_bb);
        }
        let tw = f64::from(t);
        for k in 0..N {
            jam_sum[k] += tw * jam[k];
            call_sum[k] += tw * call[k];
        }
        weight += tw;

        if t % CHECK_EVERY == 0 {
            for k in 0..N {
                jam_avg[k] = jam_sum[k] / weight;
                call_avg[k] = if game.forced_call {
                    1.0
                } else {
                    call_sum[k] / weight
                };
            }
            (value, exploitability) = game.evaluate(&jam_avg, &call_avg);
            iterations = t;
            if exploitability <= TARGET_EXPLOITABILITY_BB {
                break;
            }
        }
    }

    let Values { vj, vc, .. } = game.values(&jam_avg, &call_avg);
    let ev_jam = (0..N).map(|i| (vj[i] / game.p_row[i]) as f32).collect();
    let ev_call = (0..N)
        .map(|j| {
            let reach: f64 = (0..N).map(|i| game.p[i * N + j] * jam_avg[i]).sum();
            if reach > 0.0 {
                (vc[j] / reach) as f32
            } else {
                0.0
            }
        })
        .collect();
    Ok(PushFoldSolution {
        stack_bb: s,
        sb_post_bb: q,
        jam: jam_avg.iter().map(|&x| x as f32).collect(),
        call: call_avg.iter().map(|&x| x as f32).collect(),
        ev_jam,
        ev_call,
        ev_fold_sb: game.f as f32,
        ev_fold_bb: -game.g as f32,
        sb_value_bb: value,
        exploitability_bb: exploitability,
        iterations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::class_from_label;

    fn s(stack: f64) -> PushFoldSolution {
        solve_pushfold(PushFoldParams {
            stack_bb: stack,
            sb_post_bb: 0.5,
        })
        .unwrap()
    }
    fn i(l: &str) -> usize {
        class_from_label(l).unwrap()
    }

    #[test]
    fn values_and_ranges_match_spec_table() {
        for (stack, value, jam, call) in [
            (2.0, 0.00955, 89.47, 100.00),
            (5.0, 0.05620, 71.48, 62.07),
            (7.0, 0.01686, 66.31, 48.61),
            (10.0, -0.04537, 58.28, 37.38),
            (15.0, -0.12723, 45.65, 28.55),
            (20.0, -0.18319, 40.23, 21.72),
            (25.0, -0.22929, 36.35, 17.35),
        ] {
            let r = s(stack);
            assert!(r.exploitability_bb <= 1e-6, "S={stack}");
            assert!((r.sb_value_bb - value).abs() < 5e-4, "S={stack}");
            assert!((100.0 * r.jam_share() - jam).abs() < 0.3, "S={stack}");
            assert!((100.0 * r.call_share() - call).abs() < 0.3, "S={stack}");
        }
    }

    #[test]
    fn per_hand_controls() {
        let r = s(9.0);
        assert!(r.jam[i("K9s")] > 0.99 && (r.ev_jam[i("K9s")] - 0.5576).abs() < 3e-3);
        assert!(
            (r.ev_jam[i("AA")] - 2.9327).abs() < 3e-3 && (r.ev_call[i("AA")] - 6.2400).abs() < 3e-3
        );
        assert!(r.jam[i("72o")] < 0.01 && (r.ev_jam[i("72o")] + 0.9756).abs() < 3e-3);
        assert_eq!((r.ev_fold_sb, r.ev_fold_bb), (-0.5, -1.0));
        assert!(s(10.0).call[i("K2s")] > 0.99 && (s(10.0).ev_call[i("K2s")] + 0.7949).abs() < 3e-3);
        assert!(s(12.0).call[i("K2s")] < 0.01 && (s(12.0).ev_call[i("K2s")] + 1.2160).abs() < 3e-3);
        assert!(s(19.0).jam[i("K2s")] > 0.99 && s(20.0).jam[i("K2s")] < 0.01);
        assert!(s(15.0).call[i("A2o")] > 0.99 && s(19.0).call[i("A2o")] < 0.01);
    }

    #[test]
    fn stack_below_one_big_blind_forces_the_call() {
        let r = s(0.8);
        assert!(r.call.iter().all(|&c| c == 1.0));
        assert!(r.jam.iter().all(|&j| j > 0.99));
        assert!(r.sb_value_bb.abs() < 1e-6);
        assert!((r.ev_jam[i("72o")] + 0.2467).abs() < 3e-3);
    }

    #[test]
    fn out_of_domain_is_an_error() {
        for (stack, post) in [
            (0.5, 0.5),
            (0.3, 0.5),
            (f64::NAN, 0.5),
            (501.0, 0.5),
            (10.0, 0.0),
        ] {
            assert!(
                solve_pushfold(PushFoldParams {
                    stack_bb: stack,
                    sb_post_bb: post
                })
                .is_err()
            );
        }
    }

    #[test]
    fn non_standard_small_blind_shifts_the_fold_ev() {
        let r = solve_pushfold(PushFoldParams {
            stack_bb: 10.0,
            sb_post_bb: 0.25,
        })
        .unwrap();
        assert_eq!(r.ev_fold_sb, -0.25);
        assert!(r.jam_share() < s(10.0).jam_share());
    }

    #[test]
    #[ignore]
    fn timing() {
        let t = std::time::Instant::now();
        let r = s(10.0);
        println!("s(10.0) : {:?}, {} itérations", t.elapsed(), r.iterations);
    }
}
