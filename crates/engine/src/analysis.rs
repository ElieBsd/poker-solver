//! Analyse d'une main (spec § 7) : une entrée par décision du héros, dans l'ordre de la main
//! (actions implicites comprises). Seuls deux nœuds préflop heads-up sont couverts par le modèle
//! tapis/passe ; tout le reste est « sans référence », avec la raison.

use crate::classes::{class_index, class_label};
use crate::notation::HandRecord;
use crate::pushfold::{PushFoldError, PushFoldParams, PushFoldSolution, solve_pushfold};
use crate::rules::{Action, Street};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Au plus ce tapis (bb) : qualité `Exact`.
pub const JAMFOLD_EXACT_MAX_BB: f64 = 7.0;
/// Au plus ce tapis (bb) : qualité `ApproxModel` ; au-delà, pas de référence.
pub const JAMFOLD_APPROX_MAX_BB: f64 = 12.0;
/// Écart d'EV (bb) en dessous duquel deux actions sont jugées indifférentes.
pub const INDIFFERENCE_EPS_BB: f64 = 0.01;

const REASON_BEYOND: &str =
    "au-delà de 12 bb, le modèle tapis/passe ne s'applique plus (arbres complets au jalon 1.2).";
const REASON_OUTSIDE: &str = "Situation préflop hors du modèle tapis/passe (jalon 1.2).";
const REASON_POSTFLOP: &str = "Décision postflop : analyse prévue au jalon 1.3.";
const REASON_THREE: &str = "Main à 3 joueurs : analyse prévue en V2.";
const NOTE_OUT_OF_MODEL: &str =
    "Ton coup n'existe pas dans le modèle tapis/passe : pas d'EV perdue calculée.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum NodeKind {
    /// SB, première action.
    SbOpen,
    /// BB après un limp.
    BbVsLimp,
    /// SB après limp puis relance de la BB.
    SbVsIso,
    /// BB après limp, relance, sur-relance.
    BbVsLimpReraise,
    /// BB face à une ouverture de la SB.
    BbVsOpen,
    /// SB face au 3-bet.
    SbVs3bet,
    /// BB face au 4-bet.
    BbVs4bet,
    /// BB face au tapis de la SB en première action.
    BbVsJam,
    /// Tout autre joueur face à un tapis.
    VsJam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Quality {
    Exact,
    ApproxModel,
    NoReference,
}

/// EV (bb, par rapport au début de la main) et fréquence d'équilibre d'une action du modèle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ActionEv {
    pub action: String,
    pub ev_bb: f64,
    pub gto_freq: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DecisionAnalysis {
    /// Rang de la décision parmi celles du héros.
    pub idx: usize,
    pub street: Street,
    pub seat: usize,
    /// `jam`, `fold`, `call`, `check`, `limp`, `raise` ou `bet`.
    pub played: String,
    pub node: Option<NodeKind>,
    pub stack_bb: Option<f64>,
    pub sb_post_bb: Option<f64>,
    pub hero_class: String,
    pub actions: Vec<ActionEv>,
    pub best: Vec<String>,
    pub ev_loss_bb: Option<f64>,
    pub quality: Quality,
    pub reason: Option<String>,
    pub note: Option<String>,
    pub exploitability_bb: Option<f64>,
}

/// Fournisseur de solutions tapis/passe (le serveur y branche son cache, tâche 9).
pub trait PushFoldSource {
    fn get(&mut self, p: PushFoldParams) -> Result<Arc<PushFoldSolution>, PushFoldError>;
}

/// Résout à chaque appel, sans cache.
pub struct DirectSolver;

impl PushFoldSource for DirectSolver {
    fn get(&mut self, p: PushFoldParams) -> Result<Arc<PushFoldSolution>, PushFoldError> {
        solve_pushfold(p).map(Arc::new)
    }
}

/// Actions d'EV maximale, à `INDIFFERENCE_EPS_BB` près (strictement), meilleure en tête.
pub fn best_actions(evs: &[(&str, f64)]) -> Vec<String> {
    let max = evs.iter().map(|e| e.1).fold(f64::NEG_INFINITY, f64::max);
    let mut kept: Vec<&(&str, f64)> = evs
        .iter()
        .filter(|e| max - e.1 < INDIFFERENCE_EPS_BB)
        .collect();
    kept.sort_by(|a, b| b.1.total_cmp(&a.1));
    kept.iter().map(|e| e.0.to_string()).collect()
}

/// Montant en bb à une décimale au plus, virgule décimale (« 9 », « 20,8 »), U+2212 pour le moins.
/// Une valeur non entière que l'arrondi rendrait entière prend les décimales nécessaires
/// (« 12,03 », jusqu'à six) : « Tapis effectif de 12 bb : au-delà de 12 bb » serait contradictoire.
pub fn fmt_bb_fr(x: f64) -> String {
    let a = x.abs();
    let looks_whole = |s: &str| {
        s.split('.')
            .nth(1)
            .is_none_or(|d| d.bytes().all(|b| b == b'0'))
    };
    let mut s = format!("{a:.1}");
    for digits in 2..=6 {
        if !(looks_whole(&s) && a.fract() != 0.0) {
            break;
        }
        s = format!("{a:.digits$}");
    }
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    let s = s.replace('.', ",");
    if x < 0.0 && s != "0" {
        format!("\u{2212}{s}")
    } else {
        s
    }
}

/// Un `Err` mémorisé reste `Err` : le solveur n'est appelé qu'une fois par main.
type Solved = Result<Arc<PushFoldSolution>, PushFoldError>;

pub fn analyse_hand(record: &HandRecord, solver: &mut dyn PushFoldSource) -> Vec<DecisionAnalysis> {
    let hero_class =
        class_label(class_index(record.hero_cards[0], record.hero_cards[1])).to_string();
    let heads_up = record.players.len() == 2;
    let eff_chips = record.start_stacks.iter().copied().min().unwrap_or(0);
    let bb = record.bb.max(1) as f64;
    let stack_bb = eff_chips as f64 / bb;
    let sb_post_bb = record.sb as f64 / bb;
    let sb_seat = record.button;
    let mut solved: Option<Solved> = None;
    let mut out = Vec::new();

    for street in &record.streets {
        // Une relance ou un tapis a déjà ouvert l'action sur cette street.
        let mut bet_open = street.street == Street::Preflop;
        let mut first_sb_action_jam: Option<bool> = None;
        for (pos, a) in street.actions.iter().enumerate() {
            let preflop_hu = heads_up && street.street == Street::Preflop;
            // Tapis de la SB (spec § 7.1) : `rules` normalise en `Call` un tapis qui ne peut pas
            // relancer ; toute première action non passée qui atteint le tapis effectif en est un.
            let is_sb_first = preflop_hu && a.seat == sb_seat && pos == 0;
            let sb_jam = preflop_hu
                && a.seat == sb_seat
                && pos == 0
                && a.action != Action::Fold
                && a.to >= eff_chips;
            if preflop_hu && pos == 0 && a.seat == sb_seat {
                first_sb_action_jam = Some(sb_jam);
            }
            let opened = bet_open;
            if matches!(a.action, Action::RaiseTo(_) | Action::AllIn) {
                bet_open = true;
            }
            if a.seat != record.hero {
                continue;
            }
            let played = match a.action {
                Action::Fold => "fold",
                Action::Check => "check",
                Action::Call if is_sb_first && !sb_jam => "limp",
                Action::Call if sb_jam => "jam",
                Action::Call => "call",
                Action::AllIn => "jam",
                Action::RaiseTo(_) if sb_jam => "jam",
                Action::RaiseTo(_) if opened => "raise",
                Action::RaiseTo(_) => "bet",
            };
            let mut d = DecisionAnalysis {
                idx: out.len(),
                street: street.street,
                seat: a.seat,
                played: played.to_string(),
                node: None,
                stack_bb: heads_up.then_some(stack_bb),
                sb_post_bb: heads_up.then_some(sb_post_bb),
                hero_class: hero_class.clone(),
                actions: Vec::new(),
                best: Vec::new(),
                ev_loss_bb: None,
                quality: Quality::NoReference,
                reason: None,
                note: None,
                exploitability_bb: None,
            };
            if !heads_up {
                d.reason = Some(REASON_THREE.into());
                out.push(d);
                continue;
            }
            if street.street != Street::Preflop {
                d.reason = Some(REASON_POSTFLOP.into());
                out.push(d);
                continue;
            }
            let node = if is_sb_first {
                Some(NodeKind::SbOpen)
            } else if a.seat != sb_seat && pos == 1 && first_sb_action_jam == Some(true) {
                Some(NodeKind::BbVsJam)
            } else {
                None
            };
            let Some(node) = node else {
                d.reason = Some(REASON_OUTSIDE.into());
                out.push(d);
                continue;
            };
            d.node = Some(node);
            if stack_bb > JAMFOLD_APPROX_MAX_BB {
                d.reason = Some(format!(
                    "Tapis effectif de {} bb : {REASON_BEYOND}",
                    fmt_bb_fr(stack_bb)
                ));
                out.push(d);
                continue;
            }
            let sol = solved.get_or_insert_with(|| {
                solver.get(PushFoldParams {
                    stack_bb,
                    sb_post_bb,
                })
            });
            let Ok(sol) = sol else {
                // Hors domaine du solveur (par exemple petite blinde ≥ tapis effectif).
                d.node = None;
                d.reason = Some(REASON_OUTSIDE.into());
                out.push(d);
                continue;
            };
            let c = class_index(record.hero_cards[0], record.hero_cards[1]);
            let (first, second) = match node {
                NodeKind::SbOpen => (
                    ("jam", sol.ev_jam[c] as f64, sol.jam[c] as f64),
                    ("fold", sol.ev_fold_sb as f64, 1.0 - sol.jam[c] as f64),
                ),
                NodeKind::BbVsJam => (
                    ("call", sol.ev_call[c] as f64, sol.call[c] as f64),
                    ("fold", sol.ev_fold_bb as f64, 1.0 - sol.call[c] as f64),
                ),
                other => unreachable!("nœud {other:?} hors du modèle tapis/passe"),
            };
            d.actions = [first, second]
                .iter()
                .map(|&(action, ev_bb, gto_freq)| ActionEv {
                    action: action.to_string(),
                    ev_bb,
                    gto_freq,
                })
                .collect();
            let evs = [(first.0, first.1), (second.0, second.1)];
            d.best = best_actions(&evs);
            let best_ev = first.1.max(second.1);
            match evs.iter().find(|e| e.0 == played) {
                Some(e) => d.ev_loss_bb = Some((best_ev - e.1).max(0.0)),
                None => d.note = Some(NOTE_OUT_OF_MODEL.into()),
            }
            d.quality = if stack_bb <= JAMFOLD_EXACT_MAX_BB {
                Quality::Exact
            } else {
                Quality::ApproxModel
            };
            d.exploitability_bb = Some(sol.exploitability_bb);
            out.push(d);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::{Level, SessionCtx, parse_line};

    fn ctx(stacks: [u32; 2], default_button: usize, level: Level) -> SessionCtx {
        SessionCtx {
            players: vec!["Héros".into(), "Marc".into()],
            hero: 0,
            stacks: stacks.to_vec(),
            levels: vec![level],
            level_index: 0,
            default_button,
        }
    }

    fn hu(stacks: [u32; 2], default_button: usize) -> SessionCtx {
        ctx(stacks, default_button, Level { sb: 200, bb: 400 })
    }

    fn ctx_b() -> SessionCtx {
        hu([3600, 8000], 0)
    }

    fn ctx_a() -> SessionCtx {
        SessionCtx {
            players: vec!["Héros".into(), "Léa".into(), "Marc".into()],
            hero: 0,
            stacks: vec![6400, 4150, 9800],
            levels: vec![Level { sb: 100, bb: 200 }],
            level_index: 0,
            default_button: 0,
        }
    }

    fn analyse(ctx: &SessionCtx, line: &str) -> Vec<DecisionAnalysis> {
        let r = parse_line(ctx, line);
        let rec = r
            .record
            .unwrap_or_else(|| panic!("{line} : {:?}", r.diagnostics));
        analyse_hand(&rec, &mut DirectSolver)
    }

    fn ev(d: &DecisionAnalysis, a: &str) -> f64 {
        d.actions.iter().find(|x| x.action == a).unwrap().ev_bb
    }

    const OUTSIDE: &str = "Situation préflop hors du modèle tapis/passe (jalon 1.2).";

    #[test]
    fn main_b_is_a_jam() {
        let rec = parse_line(&ctx_b(), "s k9s a").record.unwrap();
        let d = &analyse_hand(&rec, &mut DirectSolver)[0];
        assert_eq!(
            (d.node, d.quality),
            (Some(NodeKind::SbOpen), Quality::ApproxModel)
        );
        assert!((d.stack_bb.unwrap() - 9.0).abs() < 1e-9);
        assert_eq!((d.hero_class.as_str(), d.played.as_str()), ("K9s", "jam"));
        assert_eq!(d.best, vec!["jam"]);
        assert!((ev(d, "jam") - 0.5576).abs() < 3e-3 && (ev(d, "fold") + 0.5).abs() < 1e-9);
        assert!(d.ev_loss_bb.unwrap().abs() < 1e-9);
        assert!(d.exploitability_bb.unwrap() < 1e-6);
    }

    #[test]
    fn bb_calls_a_jam() {
        let d = &analyse(&hu([4000, 4000], 1), "g k2s a c")[0];
        assert_eq!(d.node, Some(NodeKind::BbVsJam));
        assert!((d.stack_bb.unwrap() - 10.0).abs() < 1e-9);
        assert_eq!(d.played, "call");
        assert!((ev(d, "call") + 0.7949).abs() < 3e-3);
        assert!((ev(d, "fold") + 1.0).abs() < 1e-9);
        assert_eq!(d.best, vec!["call"]);
        assert!(d.ev_loss_bb.unwrap().abs() < 1e-9);
    }

    #[test]
    fn bb_folds_a_call() {
        let d = &analyse(&hu([4000, 4000], 1), "g k2s a")[0];
        assert_eq!(d.played, "fold");
        assert!((d.ev_loss_bb.unwrap() - 0.2051).abs() < 3e-3);
    }

    #[test]
    fn limp_is_outside_the_model() {
        let d = &analyse(&ctx_b(), "s k9s c")[0];
        assert_eq!(d.node, Some(NodeKind::SbOpen));
        assert_eq!(d.played, "limp");
        assert_eq!(d.best, vec!["jam"]);
        assert_eq!(d.ev_loss_bb, None);
        assert_eq!(
            d.note.as_deref(),
            Some("Ton coup n'existe pas dans le modèle tapis/passe : pas d'EV perdue calculée.")
        );
    }

    #[test]
    fn exact_below_seven() {
        let d = &analyse(&hu([2000, 8000], 0), "s k9s a")[0];
        assert_eq!(d.quality, Quality::Exact);
        assert!((d.stack_bb.unwrap() - 5.0).abs() < 1e-9);
    }

    #[test]
    fn no_reference_above_twelve() {
        let d = &analyse(&hu([8000, 8000], 0), "s k9s a")[0];
        assert_eq!(d.quality, Quality::NoReference);
        assert!(d.actions.is_empty());
        assert_eq!(
            d.reason.as_deref(),
            Some(
                "Tapis effectif de 20 bb : au-delà de 12 bb, le modèle tapis/passe ne s'applique plus (arbres complets au jalon 1.2)."
            )
        );
    }

    #[test]
    fn effective_stack_is_the_smaller() {
        let d = &analyse(&hu([8000, 3600], 0), "s k9s a")[0];
        assert!((d.stack_bb.unwrap() - 9.0).abs() < 1e-9);
        assert_eq!(
            (d.node, d.quality),
            (Some(NodeKind::SbOpen), Quality::ApproxModel)
        );
    }

    #[test]
    fn covering_raise_counts_as_jam() {
        let d = &analyse(&hu([3600, 8000], 1), "g k2s 3600 c")[0];
        assert_eq!(d.node, Some(NodeKind::BbVsJam));
        assert!((d.stack_bb.unwrap() - 9.0).abs() < 1e-9);
    }

    #[test]
    fn short_sb_all_in_for_less_than_the_bb_is_a_jam() {
        // S = 1 : la SB a exactement la grosse blinde ; son tapis est normalisé en call.
        let d = &analyse(&hu([400, 8000], 0), "s k9s a")[0];
        assert_eq!(d.node, Some(NodeKind::SbOpen));
        assert_eq!(d.played, "jam");
        assert_eq!(d.quality, Quality::Exact);
        assert!((d.stack_bb.unwrap() - 1.0).abs() < 1e-9);
        // Idem avec un tapis plus court que la grosse blinde (S = 0,75, q = 0,5).
        let d = &analyse(&hu([300, 8000], 0), "s k9s a")[0];
        assert_eq!(d.node, Some(NodeKind::SbOpen));
        assert_eq!(d.played, "jam");
    }

    #[test]
    fn bb_all_in_after_posting_makes_the_sb_call_a_jam() {
        let d = &analyse(&hu([8000, 300], 0), "s k9s c")[0];
        assert_eq!(d.node, Some(NodeKind::SbOpen));
        assert_eq!(d.played, "jam");
        assert!((d.stack_bb.unwrap() - 0.75).abs() < 1e-9);
    }

    /// Source qui refuse tout : le domaine du solveur n'est pas atteignable depuis une main
    /// valide (une SB qui a une décision a au moins la grosse blinde en face), d'où la simulation.
    struct Refusing;

    impl PushFoldSource for Refusing {
        fn get(&mut self, p: PushFoldParams) -> Result<Arc<PushFoldSolution>, PushFoldError> {
            Err(PushFoldError::OutOfDomain {
                stack_bb: p.stack_bb,
                sb_post_bb: p.sb_post_bb,
            })
        }
    }

    #[test]
    fn solver_error_gives_no_reference() {
        let rec = parse_line(&ctx_b(), "s k9s a").record.unwrap();
        let d = &analyse_hand(&rec, &mut Refusing)[0];
        assert_eq!(d.quality, Quality::NoReference);
        assert_eq!(d.reason.as_deref(), Some(OUTSIDE));
        assert!(d.actions.is_empty() && d.node.is_none());
    }

    #[test]
    fn bb_after_limp_is_outside() {
        let d = &analyse(&hu([4000, 4000], 1), "g k2s c x")[0];
        assert_eq!(d.node, None);
        assert_eq!(d.quality, Quality::NoReference);
        assert_eq!(d.reason.as_deref(), Some(OUTSIDE));
    }

    #[test]
    fn postflop_decisions() {
        let ds = analyse(&hu([4000, 4000], 0), "s k9s c x 2h7d9c x 400");
        assert_eq!(ds.len(), 2);
        assert_eq!(
            (ds[0].node, ds[0].played.as_str()),
            (Some(NodeKind::SbOpen), "limp")
        );
        assert_eq!(ds[1].quality, Quality::NoReference);
        assert_eq!(ds[1].street, Street::Flop);
        assert_eq!(ds[1].played, "bet");
        assert_eq!(
            ds[1].reason.as_deref(),
            Some("Décision postflop : analyse prévue au jalon 1.3.")
        );
    }

    #[test]
    fn three_players() {
        let ds = analyse(&ctx_a(), "basjd450fckh7s2dx350c9sxxjc900cg");
        assert_eq!(ds.len(), 4);
        for d in &ds {
            assert_eq!(d.quality, Quality::NoReference);
            assert_eq!(
                d.reason.as_deref(),
                Some("Main à 3 joueurs : analyse prévue en V2.")
            );
        }
    }

    #[test]
    fn non_standard_small_blind() {
        let c = ctx([2700, 2700], 0, Level { sb: 100, bb: 300 });
        let d = &analyse(&c, "s k9s a")[0];
        assert!((d.sb_post_bb.unwrap() - 1.0 / 3.0).abs() < 1e-9);
        assert!((ev(d, "fold") + 1.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn no_decision_no_entry() {
        assert!(analyse(&hu([150, 8000], 0), "s k9s").is_empty());
    }

    #[test]
    fn indifference() {
        assert_eq!(
            best_actions(&[("jam", 0.105), ("fold", 0.100)]),
            vec!["jam", "fold"]
        );
        assert_eq!(
            best_actions(&[("jam", 0.115), ("fold", 0.100)]),
            vec!["jam"]
        );
        assert_eq!(
            best_actions(&[("fold", 0.100), ("jam", 0.115)]),
            vec!["jam"]
        );
    }

    #[test]
    fn fmt_bb_fr_one_decimal() {
        assert_eq!(fmt_bb_fr(9.0), "9");
        assert_eq!(fmt_bb_fr(20.75), "20,8");
        assert_eq!(fmt_bb_fr(-0.5), "\u{2212}0,5");
        // Une valeur non entière ne s'affiche jamais comme un entier : la raison ne dit pas
        // « 12 bb : au-delà de 12 bb ».
        assert_eq!(fmt_bb_fr(12.04), "12,04");
        assert_eq!(fmt_bb_fr(4810.0 / 400.0), "12,03");
        assert_eq!(fmt_bb_fr(12.0031), "12,003");
        assert_eq!(fmt_bb_fr(12.96), "12,96");
    }

    #[test]
    fn beyond_reason_never_reads_twelve() {
        // m4810 à 200/400 : S = 12,025 bb.
        let mut c = ctx_b();
        c.stacks = vec![4810, 8000];
        let d = analyse(&c, "s k9s a");
        assert_eq!(
            d[0].reason.as_deref(),
            Some(format!("Tapis effectif de 12,03 bb : {REASON_BEYOND}").as_str())
        );
    }

    #[test]
    fn serde_round_trip() {
        let d = analyse(&ctx_b(), "s k9s a");
        let s = serde_json::to_string(&d).unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<DecisionAnalysis>>(&s).unwrap(),
            d
        );
    }
}
