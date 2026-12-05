//! Analyse d'une main (spec 1.1 § 7, spec 1.2 § 9) : une entrée par décision du héros, dans l'ordre
//! de la main (actions implicites comprises). Décisions préflop d'un tête-à-tête (2 joueurs, ou 3
//! quand le bouton passe d'abord) : arbre préflop de la bibliothèque, ou modèle tapis/passe pour
//! `SbOpen` et `BbVsJam` sous 5 bb et en repli ; tout le reste est « sans référence », avec la
//! raison.

mod translate;

use crate::classes::{class_index, class_label};
use crate::notation::HandRecord;
use crate::preflop::{LibNode, Library, Seat};
use crate::pushfold::{PushFoldError, PushFoldParams, PushFoldSolution, solve_pushfold};
use crate::rules::{Action, Street};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use translate::{HuLine, Spot, Step};

/// Sous ce tapis (bb) : tapis/passe exact pour `SbOpen` et `BbVsJam`, arbre de 5 bb sinon.
pub const TREE_MIN_BB: f64 = 5.0;
/// Au-delà de ce tapis (bb) : arbre de 150 bb.
pub const TREE_MAX_BB: f64 = 150.0;
/// Profondeur pas encore calculée : repli tapis/passe (`ApproxModel`) jusqu'à ce tapis (bb).
pub const JAMFOLD_APPROX_MAX_BB: f64 = 12.0;
/// Écart d'EV (bb) en dessous duquel deux actions sont jugées indifférentes.
pub const INDIFFERENCE_EPS_BB: f64 = 0.01;
/// Une profondeur de la bibliothèque est lue au centième de bb.
const DEPTH_EPS: f64 = 0.005;

const REASON_OUTSIDE_TREE: &str = "Situation préflop hors de l'arbre.";
const REASON_POSTFLOP: &str = "Décision postflop : analyse prévue au jalon 1.3.";
const REASON_THREE: &str =
    "Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2.";
const NOTE_OUT_OF_MODEL: &str =
    "Ton coup n'existe pas dans le modèle tapis/passe : pas d'EV perdue calculée.";
const DETAIL_BELOW: &str = "Tapis effectif sous 5 bb : arbre de 5 bb.";
const DETAIL_ABOVE: &str = "Tapis effectif au-delà de 150 bb : arbre de 150 bb.";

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
    ApproxTree,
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
    /// Préflop tête-à-tête : `fold`, `check`, `limp`, `call`, `jam` ou `raise:<total en bb>`
    /// (montant réel, hors arbre compris) ; ailleurs `jam`, `fold`, `call`, `check`, `raise` ou
    /// `bet`.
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
    /// Lignes d'infobulle de « Approché (arbre préflop) » après la phrase de base (spec § 9.6).
    pub details: Vec<String>,
    /// Stabilité (bb) de la ou des solutions lues, la plus grande ; `None` si non mesurée.
    pub stability_bb: Option<f64>,
    /// Chemin dans l'arbre du nœud lu (celui de poids ≥ 0,5 quand deux nœuds sont mélangés).
    pub tree_path: Option<String>,
}

/// Bibliothèque de solutions préflop vue par l'analyse (`Library::node` et `Library::depths`).
pub trait PreflopSource {
    fn node(&self, stack_bb: f64, path: &str) -> Option<LibNode>;
    /// Profondeurs calculées, croissantes.
    fn depths(&self) -> Vec<f64>;
}

impl PreflopSource for Library {
    fn node(&self, stack_bb: f64, path: &str) -> Option<LibNode> {
        Library::node(self, stack_bb, path)
    }
    fn depths(&self) -> Vec<f64> {
        Library::depths(self)
    }
}

/// Aucune profondeur calculée.
pub struct NoLibrary;

impl PreflopSource for NoLibrary {
    fn node(&self, _: f64, _: &str) -> Option<LibNode> {
        None
    }
    fn depths(&self) -> Vec<f64> {
        Vec::new()
    }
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

/// Montant en bb à deux décimales au plus, virgule décimale (« 2 », « 2,5 », « 0,33 », « 16,1 ») :
/// tailles de relance et petite blinde des textes de la spec § 9.6.
pub fn fmt_amount_fr(x: f64) -> String {
    let s = format!("{:.2}", x.abs());
    let s = s
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",");
    if x < 0.0 && s != "0" {
        format!("\u{2212}{s}")
    } else {
        s
    }
}

/// Un `Err` mémorisé reste `Err` : le solveur n'est appelé qu'une fois par main.
type Solved = Result<Arc<PushFoldSolution>, PushFoldError>;

/// Ce qui ne dépend que de la main : tête-à-tête, tapis effectif, profondeur lue.
struct HandCtx<'a> {
    line: HuLine,
    hero_seat: Seat,
    /// Tapis effectif `S` (bb).
    stack_bb: f64,
    /// Petite blinde (bb).
    sb_post_bb: f64,
    /// Profondeur lue dans la bibliothèque : `S` ramené dans [5, 150].
    depth: f64,
    library: &'a dyn PreflopSource,
    /// Parcours de la ligne dans l'arbre (calculé à la première décision qui en a besoin).
    walk: Option<Vec<Option<Spot>>>,
    solved: Option<Solved>,
    class: usize,
}

impl HandCtx<'_> {
    /// Profondeur entre la plus petite et la plus grande profondeur calculée (spec § 9.4).
    fn depth_computed(&self) -> bool {
        let ds = self.library.depths();
        let lo = ds.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = ds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        lo - DEPTH_EPS <= self.depth && self.depth <= hi + DEPTH_EPS
    }

    fn spot(&mut self, step: &Step) -> Option<Spot> {
        let (library, depth, steps, hero) =
            (self.library, self.depth, &self.line.steps, self.hero_seat);
        let walk = self
            .walk
            .get_or_insert_with(|| translate::walk(library, depth, steps, hero));
        let i = steps.iter().position(|s| s.pos == step.pos)?;
        walk.get(i).cloned().flatten()
    }

    /// Décision préflop du tête-à-tête (spec § 9.2).
    fn preflop(&mut self, d: &mut DecisionAnalysis, step: &Step, solver: &mut dyn PushFoldSource) {
        let s = self.stack_bb;
        let jam_fold = matches!(step.structural, Some(NodeKind::SbOpen | NodeKind::BbVsJam));
        if s < TREE_MIN_BB && jam_fold {
            self.pushfold(d, step, solver, Quality::Exact);
        } else if self.depth_computed() {
            match self.spot(step) {
                Some(spot) => self.tree(d, step, &spot),
                None => d.reason = Some(REASON_OUTSIDE_TREE.into()),
            }
        } else if jam_fold && s <= JAMFOLD_APPROX_MAX_BB {
            self.pushfold(d, step, solver, Quality::ApproxModel);
        } else {
            d.node = step.structural;
            d.reason = Some(format!(
                "Profondeur de {} bb pas encore calculée : voir la page État.",
                fmt_bb_fr(self.depth)
            ));
        }
    }

    /// Modèle tapis/passe du jalon 1.1 (`SbOpen` : tapis ou passer ; `BbVsJam` : payer ou passer).
    fn pushfold(
        &mut self,
        d: &mut DecisionAnalysis,
        step: &Step,
        solver: &mut dyn PushFoldSource,
        quality: Quality,
    ) {
        let params = PushFoldParams {
            stack_bb: self.stack_bb,
            sb_post_bb: self.sb_post_bb,
        };
        let sol = self.solved.get_or_insert_with(|| solver.get(params));
        // Hors domaine du solveur (par exemple petite blinde ≥ tapis effectif).
        let Ok(sol) = sol else {
            d.reason = Some(REASON_OUTSIDE_TREE.into());
            return;
        };
        let c = self.class;
        let pair = match step.structural {
            Some(NodeKind::SbOpen) => [
                ("jam", sol.ev_jam[c] as f64, sol.jam[c] as f64),
                ("fold", sol.ev_fold_sb as f64, 1.0 - sol.jam[c] as f64),
            ],
            Some(NodeKind::BbVsJam) => [
                ("call", sol.ev_call[c] as f64, sol.call[c] as f64),
                ("fold", sol.ev_fold_bb as f64, 1.0 - sol.call[c] as f64),
            ],
            _ => {
                d.reason = Some(REASON_OUTSIDE_TREE.into());
                return;
            }
        };
        d.node = step.structural;
        d.actions = pair
            .iter()
            .map(|&(action, ev_bb, gto_freq)| ActionEv {
                action: action.to_string(),
                ev_bb,
                gto_freq,
            })
            .collect();
        let evs = pair.map(|(a, ev, _)| (a, ev));
        d.best = best_actions(&evs);
        let best_ev = evs[0].1.max(evs[1].1);
        match evs.iter().find(|e| e.0 == d.played) {
            Some(e) => d.ev_loss_bb = Some((best_ev - e.1).max(0.0)),
            None => d.note = Some(NOTE_OUT_OF_MODEL.into()),
        }
        d.quality = quality;
        d.exploitability_bb = Some(sol.exploitability_bb);
    }

    /// Nœud de l'arbre préflop (spec § 9.3 à 9.7).
    fn tree(&self, d: &mut DecisionAnalysis, step: &Step, spot: &Spot) {
        let n = &spot.node;
        let k = n.actions.len();
        let c = self.class;
        d.node = Some(n.kind);
        d.actions = n
            .actions
            .iter()
            .enumerate()
            .map(|(j, a)| ActionEv {
                action: a.clone(),
                ev_bb: n.ev[c * k + j],
                gto_freq: n.freq[c * k + j],
            })
            .collect();
        let evs: Vec<(&str, f64)> = d
            .actions
            .iter()
            .map(|a| (a.action.as_str(), a.ev_bb))
            .collect();
        d.best = best_actions(&evs);
        let best_ev = evs.iter().map(|e| e.1).fold(f64::NEG_INFINITY, f64::max);
        let ev_of = |id: &str| evs.iter().find(|e| e.0 == id).map(|e| e.1);
        // Coup absent du nœud (passer quand le check est gratuit, relance face à un tapis…) :
        // pas d'EV perdue.
        if let Some(placed) = spot.state.place(n, step.mv) {
            let played_ev = match (placed.exact_id(), placed.between()) {
                (Some(id), _) => {
                    d.played = id.to_string();
                    ev_of(id)
                }
                (None, Some((a, b, f))) => {
                    d.note = Some(format!(
                        "Ton coup est rapproché des {} de l'arbre : EV perdue approchée.",
                        placed.sizes_text()
                    ));
                    ev_of(a).zip(ev_of(b)).map(|(a, b)| f * a + (1.0 - f) * b)
                }
                (None, None) => None,
            };
            d.ev_loss_bb = played_ev.map(|ev| (best_ev - ev).max(0.0));
        }
        d.quality = Quality::ApproxTree;
        d.tree_path = Some(spot.path.clone());
        d.stability_bb = n.stability_bb.is_finite().then_some(n.stability_bb);
        d.details = translate::interpolation_line(n)
            .into_iter()
            .chain(spot.translations.iter().cloned())
            .collect();
        if self.stack_bb < TREE_MIN_BB {
            d.details.push(DETAIL_BELOW.into());
        } else if self.stack_bb > TREE_MAX_BB {
            d.details.push(DETAIL_ABOVE.into());
        }
        if (self.sb_post_bb - 0.5).abs() > 1e-9 {
            d.details.push(format!(
                "Petite blinde de {} bb : arbre calculé avec 0,5 bb.",
                fmt_amount_fr(self.sb_post_bb)
            ));
        }
    }
}

/// Coup joué hors tête-à-tête préflop (jalon 1.1) : `raise` si la street était déjà ouverte.
fn generic_played(action: Action, opened: bool) -> &'static str {
    match action {
        Action::Fold => "fold",
        Action::Check => "check",
        Action::Call => "call",
        Action::AllIn => "jam",
        Action::RaiseTo(_) if opened => "raise",
        Action::RaiseTo(_) => "bet",
    }
}

pub fn analyse_hand(
    record: &HandRecord,
    solver: &mut dyn PushFoldSource,
    library: &dyn PreflopSource,
) -> Vec<DecisionAnalysis> {
    let class = class_index(record.hero_cards[0], record.hero_cards[1]);
    let hero_class = class_label(class).to_string();
    let bb = f64::from(record.bb.max(1));
    let mut hand = HuLine::new(record)
        .filter(|l| record.hero == l.sb_seat || record.hero == l.bb_seat)
        .map(|line| {
            let stack_bb = f64::from(line.eff_chips) / bb;
            HandCtx {
                hero_seat: if record.hero == line.sb_seat {
                    Seat::Sb
                } else {
                    Seat::Bb
                },
                line,
                stack_bb,
                sb_post_bb: f64::from(record.sb) / bb,
                depth: stack_bb.clamp(TREE_MIN_BB, TREE_MAX_BB),
                library,
                walk: None,
                solved: None,
                class,
            }
        });
    let mut out = Vec::new();
    for street in &record.streets {
        // Une relance ou un tapis a déjà ouvert l'action sur cette street.
        let mut bet_open = street.street == Street::Preflop;
        for (pos, a) in street.actions.iter().enumerate() {
            let opened = bet_open;
            if matches!(a.action, Action::RaiseTo(_) | Action::AllIn) {
                bet_open = true;
            }
            if a.seat != record.hero {
                continue;
            }
            let step = match &hand {
                Some(h) if street.street == Street::Preflop => h.line.step(pos).cloned(),
                _ => None,
            };
            let mut d = DecisionAnalysis {
                idx: out.len(),
                street: street.street,
                seat: a.seat,
                played: step.as_ref().map_or_else(
                    || generic_played(a.action, opened).to_string(),
                    |s| s.played.clone(),
                ),
                node: None,
                stack_bb: hand.as_ref().map(|h| h.stack_bb),
                sb_post_bb: hand.as_ref().map(|h| h.sb_post_bb),
                hero_class: hero_class.clone(),
                actions: Vec::new(),
                best: Vec::new(),
                ev_loss_bb: None,
                quality: Quality::NoReference,
                reason: None,
                note: None,
                exploitability_bb: None,
                details: Vec::new(),
                stability_bb: None,
                tree_path: None,
            };
            match (&mut hand, step) {
                (None, _) => d.reason = Some(REASON_THREE.into()),
                (Some(_), _) if street.street != Street::Preflop => {
                    d.reason = Some(REASON_POSTFLOP.into())
                }
                (Some(h), Some(step)) => h.preflop(&mut d, &step, solver),
                (Some(_), None) => d.reason = Some(REASON_OUTSIDE_TREE.into()),
            }
            out.push(d);
        }
    }
    out
}

#[cfg(test)]
mod tree_tests;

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
        analyse_hand(&rec, &mut DirectSolver, &NoLibrary)
    }

    fn ev(d: &DecisionAnalysis, a: &str) -> f64 {
        d.actions.iter().find(|x| x.action == a).unwrap().ev_bb
    }

    const OUTSIDE: &str = "Situation préflop hors de l'arbre.";

    #[test]
    fn main_b_is_a_jam() {
        let rec = parse_line(&ctx_b(), "s k9s a").record.unwrap();
        let d = &analyse_hand(&rec, &mut DirectSolver, &NoLibrary)[0];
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
    fn exact_below_five() {
        let d = &analyse(&hu([1800, 8000], 0), "s k9s a")[0];
        assert_eq!(d.quality, Quality::Exact);
        assert!((d.stack_bb.unwrap() - 4.5).abs() < 1e-9);
        // 5 bb : arbre de la bibliothèque ; sans bibliothèque, repli du jalon 1.1 (spec § 9.2).
        let d = &analyse(&hu([2000, 8000], 0), "s k9s a")[0];
        assert_eq!(d.quality, Quality::ApproxModel);
    }

    #[test]
    fn no_reference_above_twelve() {
        let d = &analyse(&hu([8000, 8000], 0), "s k9s a")[0];
        assert_eq!(d.quality, Quality::NoReference);
        assert_eq!(d.node, Some(NodeKind::SbOpen));
        assert!(d.actions.is_empty());
        assert_eq!(
            d.reason.as_deref(),
            Some("Profondeur de 20 bb pas encore calculée : voir la page État.")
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
        let d = &analyse_hand(&rec, &mut Refusing, &NoLibrary)[0];
        assert_eq!(d.quality, Quality::NoReference);
        assert_eq!(d.reason.as_deref(), Some(OUTSIDE));
        assert!(d.actions.is_empty() && d.node.is_none());
    }

    #[test]
    fn bb_after_limp_without_library() {
        let d = &analyse(&hu([4000, 4000], 1), "g k2s c x")[0];
        assert_eq!(d.node, Some(NodeKind::BbVsLimp));
        assert_eq!(d.played, "check");
        assert_eq!(d.quality, Quality::NoReference);
        assert_eq!(
            d.reason.as_deref(),
            Some("Profondeur de 10 bb pas encore calculée : voir la page État.")
        );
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
                Some("Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2.")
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
    fn missing_depth_reason_never_reads_twelve() {
        // m4810 à 200/400 : S = 12,025 bb, au-delà du repli tapis/passe (≤ 12 bb).
        let mut c = ctx_b();
        c.stacks = vec![4810, 8000];
        let d = analyse(&c, "s k9s a");
        assert_eq!(
            d[0].reason.as_deref(),
            Some("Profondeur de 12,03 bb pas encore calculée : voir la page État.")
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
