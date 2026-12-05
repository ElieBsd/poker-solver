//! Ligne préflop réelle vue comme un tête-à-tête SB contre BB (spec § 9.1) et sa traduction dans
//! l'arbre de la bibliothèque (spec § 9.3) : mapping pseudo-harmonique des relances, mélange des
//! deux nœuds encadrant la dernière action adverse, arrondi au nœud de poids ≥ 0,5 sinon.

use super::{NodeKind, PreflopSource, fmt_amount_fr, fmt_bb_fr};
use crate::classes::N_CLASSES;
use crate::notation::HandRecord;
use crate::preflop::{LibNode, Seat, pseudo_harmonic, raise_id};
use crate::rules::{Action, Street};

/// Deux fractions de pot égales à cette précision désignent la même taille.
const SAME_X: f64 = 1e-9;

/// Coup réel, classé comme dans l'arbre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Move {
    Fold,
    Check,
    /// Limp ou call.
    Passive,
    /// Tapis, ou relance qui couvre le tapis effectif.
    Jam,
    /// Relance dimensionnée : fraction du pot `x` et total en bb.
    Raise {
        x: f64,
        total_bb: f64,
    },
}

/// Une action préflop du tête-à-tête.
#[derive(Clone, Debug)]
pub(super) struct Step {
    /// Rang de l'action dans la street préflop de la main.
    pub pos: usize,
    pub seat: Seat,
    pub mv: Move,
    /// Identifiant du coup réel (`fold`, `check`, `limp`, `call`, `jam`, `raise:2.5`).
    pub played: String,
    /// Nœud d'après la seule structure de la ligne (sans arbre).
    pub structural: Option<NodeKind>,
}

/// Tête-à-tête entre les blindes : la main à 2 joueurs, ou à 3 quand le bouton passe d'abord.
pub(super) struct HuLine {
    pub sb_seat: usize,
    pub bb_seat: usize,
    /// Tapis effectif (jetons) : le plus petit des deux tapis de départ des blindes.
    pub eff_chips: u32,
    pub steps: Vec<Step>,
}

impl HuLine {
    /// `None` : main à 3 joueurs où le bouton entre dans le coup (ou n'agit pas en premier).
    pub fn new(record: &HandRecord) -> Option<HuLine> {
        let n = record.players.len();
        let preflop = record
            .streets
            .iter()
            .find(|s| s.street == Street::Preflop)
            .map_or(&[][..], |s| &s.actions[..]);
        let (sb_seat, bb_seat, skip) = match n {
            2 => (record.button, 1 - record.button.min(1), 0),
            3 => {
                let b = record.button;
                let first = preflop.first()?;
                if first.seat != b || first.action != Action::Fold {
                    return None;
                }
                ((b + 1) % 3, (b + 2) % 3, 1)
            }
            _ => return None,
        };
        let stack = |s: usize| record.start_stacks.get(s).copied().unwrap_or(0);
        let eff_chips = stack(sb_seat).min(stack(bb_seat));
        let bb = record.bb.max(1);
        let mut put = [record.sb.min(stack(sb_seat)), bb.min(stack(bb_seat))];
        let mut steps: Vec<Step> = Vec::new();
        for (pos, a) in preflop.iter().enumerate().skip(skip) {
            let seat = if a.seat == sb_seat {
                Seat::Sb
            } else if a.seat == bb_seat {
                Seat::Bb
            } else {
                return None;
            };
            let me = seat.index();
            let current = put[0].max(put[1]);
            let to_call = current.saturating_sub(put[me]);
            let pot = put[0] + put[1];
            let first = steps.is_empty();
            let mv = match a.action {
                Action::Fold => Move::Fold,
                Action::Check => Move::Check,
                // Tapis de la SB en première action (spec 1.1 § 7.1) : toute première action non
                // passée qui atteint le tapis effectif, même normalisée en call par `rules`.
                _ if first && a.to >= eff_chips => Move::Jam,
                Action::Call => Move::Passive,
                Action::AllIn => Move::Jam,
                Action::RaiseTo(t) if t >= eff_chips => Move::Jam,
                Action::RaiseTo(t) => Move::Raise {
                    x: f64::from(t.saturating_sub(current)) / f64::from((pot + to_call).max(1)),
                    total_bb: f64::from(t) / f64::from(bb),
                },
            };
            let played = match mv {
                Move::Fold => "fold".to_string(),
                Move::Check => "check".to_string(),
                Move::Passive if first => "limp".to_string(),
                Move::Passive => "call".to_string(),
                Move::Jam => "jam".to_string(),
                Move::Raise { total_bb, .. } => raise_id(total_bb),
            };
            let structural = structural_kind(&steps);
            steps.push(Step {
                pos,
                seat,
                mv,
                played,
                structural,
            });
            put[me] = put[me].max(a.to);
        }
        Some(HuLine {
            sb_seat,
            bb_seat,
            eff_chips,
            steps,
        })
    }

    pub fn step(&self, pos: usize) -> Option<&Step> {
        self.steps.iter().find(|s| s.pos == pos)
    }
}

/// Nœud du joueur qui parle après `before`, d'après la seule suite des coups réels.
fn structural_kind(before: &[Step]) -> Option<NodeKind> {
    let Some(first) = before.first() else {
        return Some(NodeKind::SbOpen);
    };
    if let Some(i) = before.iter().position(|s| s.mv == Move::Jam) {
        return Some(if i == 0 && before.len() == 1 {
            NodeKind::BbVsJam
        } else {
            NodeKind::VsJam
        });
    }
    let raises = before
        .iter()
        .filter(|s| matches!(s.mv, Move::Raise { .. }))
        .count();
    match (first.mv == Move::Passive, raises) {
        (true, 0) => Some(NodeKind::BbVsLimp),
        (true, 1) => Some(NodeKind::SbVsIso),
        (true, 2) => Some(NodeKind::BbVsLimpReraise),
        (false, 1) => Some(NodeKind::BbVsOpen),
        (false, 2) => Some(NodeKind::SbVs3bet),
        (false, 3) => Some(NodeKind::BbVs4bet),
        _ => None,
    }
}

/// Action candidate d'un nœud de l'arbre : fraction du pot et total en bb.
#[derive(Clone, Debug)]
struct Cand {
    id: String,
    x: f64,
    total: f64,
}

/// Coup réel placé dans un nœud : action `a` avec le poids `f`, `b` avec `1 − f`.
#[derive(Clone, Debug)]
pub(super) struct Placed {
    a: Cand,
    b: Option<Cand>,
    f: f64,
}

impl Placed {
    fn exact(a: Cand) -> Placed {
        Placed { a, b: None, f: 1.0 }
    }

    /// Action de poids ≥ 0,5 (égalité : A).
    fn major(&self) -> &Cand {
        match &self.b {
            Some(b) if self.f < 0.5 => b,
            _ => &self.a,
        }
    }

    /// Actions encadrantes et poids vers A, si le coup est rapproché de deux tailles.
    pub fn between(&self) -> Option<(&str, &str, f64)> {
        self.b
            .as_ref()
            .map(|b| (self.a.id.as_str(), b.id.as_str(), self.f))
    }

    /// Identifiant de l'action exacte de l'arbre.
    pub fn exact_id(&self) -> Option<&str> {
        self.b.is_none().then_some(self.a.id.as_str())
    }

    /// « tailles {a} et {b} bb ».
    pub fn sizes_text(&self) -> String {
        let b = self.b.as_ref().map_or(self.a.total, |b| b.total);
        format!(
            "tailles {} et {} bb",
            fmt_amount_fr(self.a.total),
            fmt_amount_fr(b)
        )
    }
}

/// Mises engagées (bb, SB puis BB) dans l'arbre et tapis de l'arbre.
#[derive(Clone, Copy, Debug)]
pub(super) struct TreeState {
    pub put: [f64; 2],
    pub depth: f64,
}

impl TreeState {
    fn candidates(&self, node: &LibNode) -> Vec<Cand> {
        let me = node.actor.index();
        let facing = self.put[1 - me];
        let pot = self.put[0] + self.put[1];
        let denom = (pot + (facing - self.put[me]).max(0.0)).max(f64::MIN_POSITIVE);
        let mut out: Vec<Cand> = node
            .actions
            .iter()
            .filter_map(|id| {
                let total = match id.as_str() {
                    "check" | "call" | "limp" => facing,
                    "jam" => self.depth,
                    other => other.strip_prefix("raise:")?.parse().ok()?,
                };
                let x = if total <= facing {
                    0.0
                } else {
                    (total - facing) / denom
                };
                Some(Cand {
                    id: id.clone(),
                    x,
                    total,
                })
            })
            .collect();
        out.sort_by(|a, b| a.x.total_cmp(&b.x));
        out
    }

    /// Place le coup réel dans le nœud ; `None` si le nœud n'a rien de tel.
    pub fn place(&self, node: &LibNode, mv: Move) -> Option<Placed> {
        let by_id = |id: &str| {
            self.candidates(node)
                .into_iter()
                .find(|c| c.id == id)
                .map(Placed::exact)
        };
        match mv {
            Move::Fold => node.actions.iter().any(|a| a == "fold").then(|| {
                Placed::exact(Cand {
                    id: "fold".into(),
                    x: 0.0,
                    total: 0.0,
                })
            }),
            Move::Check | Move::Passive => ["check", "call", "limp"].into_iter().find_map(by_id),
            Move::Jam => by_id("jam"),
            Move::Raise { x, .. } => {
                let cands = self.candidates(node);
                if let Some(c) = cands.iter().find(|c| (c.x - x).abs() <= SAME_X) {
                    return Some(Placed::exact(c.clone()));
                }
                let a = cands.iter().rev().find(|c| c.x < x);
                let b = cands.iter().find(|c| c.x > x);
                match (a, b) {
                    (Some(a), Some(b)) => Some(Placed {
                        a: a.clone(),
                        b: Some(b.clone()),
                        f: pseudo_harmonic(x, a.x, b.x).clamp(0.0, 1.0),
                    }),
                    (Some(c), None) | (None, Some(c)) => Some(Placed::exact(c.clone())),
                    (None, None) => None,
                }
            }
        }
    }

    /// Mises après l'action `c` de `actor`.
    fn after(&self, actor: Seat, c: &Cand) -> TreeState {
        let mut next = *self;
        if c.id != "fold" {
            next.put[actor.index()] = c.total;
        }
        next
    }
}

/// Nœud de décision du héros, lu dans la bibliothèque (éventuellement mélangé).
#[derive(Clone, Debug)]
pub(super) struct Spot {
    pub node: LibNode,
    /// Chemin du nœud de poids ≥ 0,5.
    pub path: String,
    pub state: TreeState,
    /// Lignes « Relance de {x} bb rapprochée… » des coups traduits avant cette décision.
    pub translations: Vec<String>,
}

/// Mêmes actions à la position près de leur taille (`raise:7` et `raise:10.5` : un 3-bet).
fn same_shape(a: &LibNode, b: &LibNode) -> bool {
    let kind = |id: &str| id.split(':').next().unwrap_or("").to_string();
    a.kind == b.kind
        && a.actor == b.actor
        && a.actions.len() == b.actions.len()
        && a.actions
            .iter()
            .zip(&b.actions)
            .all(|(x, y)| kind(x) == kind(y))
}

fn mix(a: &[f64], b: &[f64], f: f64) -> Vec<f64> {
    a.iter()
        .zip(b)
        .map(|(x, y)| f * x + (1.0 - f) * y)
        .collect()
}

/// `f·A + (1 − f)·B` sur les EV, fréquences et atteintes ; actions et chemin de `major`.
fn blend(major: &LibNode, a: &LibNode, b: &LibNode, f: f64) -> LibNode {
    LibNode {
        freq: mix(&a.freq, &b.freq, f),
        ev: mix(&a.ev, &b.ev, f),
        reach: [
            mix(&a.reach[0], &b.reach[0], f),
            mix(&a.reach[1], &b.reach[1], f),
        ],
        interpolated: a.interpolated || b.interpolated,
        stability_bb: a.stability_bb.max(b.stability_bb),
        ..major.clone()
    }
}

/// Nœud lu, seulement si ses tableaux ont une ligne par classe et une colonne par action.
fn read(library: &dyn PreflopSource, depth: f64, path: &str) -> Option<LibNode> {
    library.node(depth, path).filter(|n| {
        let cells = n.actions.len() * N_CLASSES;
        n.ev.len() == cells && n.freq.len() == cells
    })
}

fn child(path: &str, id: &str) -> String {
    if path.is_empty() {
        id.to_string()
    } else {
        format!("{path}/{id}")
    }
}

/// Parcourt la ligne dans l'arbre lu à `depth` : un nœud par action réelle (`None` dès que la
/// ligne sort de l'arbre). `hero` : siège heads-up du héros (seules les actions adverses
/// juste avant une décision du héros sont mélangées).
pub(super) fn walk(
    library: &dyn PreflopSource,
    depth: f64,
    steps: &[Step],
    hero: Seat,
) -> Vec<Option<Spot>> {
    let mut out = Vec::with_capacity(steps.len());
    let mut path = String::new();
    let mut state = TreeState {
        put: [0.5, 1.0],
        depth,
    };
    // Chemins des deux nœuds encadrant la dernière action adverse, et poids vers le premier.
    let mut pending: Option<(String, String, f64)> = None;
    let mut translations: Vec<String> = Vec::new();
    let mut alive = true;
    for step in steps {
        let node = if alive {
            read(library, depth, &path).filter(|n| n.actor == step.seat)
        } else {
            None
        };
        let Some(node) = node else {
            alive = false;
            out.push(None);
            continue;
        };
        state.depth = if node.interpolated {
            depth
        } else {
            node.depths.0
        };
        let shown = match pending.take() {
            Some((pa, pb, f)) => {
                let (na, nb) = (read(library, depth, &pa), read(library, depth, &pb));
                match (na, nb) {
                    (Some(a), Some(b)) if same_shape(&a, &b) => blend(&node, &a, &b, f),
                    _ => node.clone(),
                }
            }
            None => node.clone(),
        };
        out.push(Some(Spot {
            node: shown,
            path: path.clone(),
            state,
            translations: translations.clone(),
        }));
        let Some(placed) = state.place(&node, step.mv) else {
            alive = false;
            continue;
        };
        if let (Some(b), Move::Raise { total_bb, .. }) = (&placed.b, step.mv) {
            translations.push(format!(
                "Relance de {} bb rapprochée des {} de l'arbre.",
                fmt_amount_fr(total_bb),
                placed.sizes_text()
            ));
            if step.seat != hero {
                pending = Some((child(&path, &placed.a.id), child(&path, &b.id), placed.f));
            }
        }
        let major = placed.major().clone();
        state = state.after(node.actor, &major);
        path = child(&path, &major.id);
    }
    out
}

/// « Tapis effectif entre deux profondeurs calculées ({a} et {b} bb) : EV interpolées. »
pub(super) fn interpolation_line(node: &LibNode) -> Option<String> {
    let (a, b) = (node.depths.0, node.depths.1?);
    node.interpolated.then(|| {
        format!(
            "Tapis effectif entre deux profondeurs calculées ({} et {} bb) : EV interpolées.",
            fmt_bb_fr(a),
            fmt_bb_fr(b)
        )
    })
}
