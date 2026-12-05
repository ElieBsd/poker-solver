//! Arbre préflop heads-up (spec § 5.2, § 5.3) et arbres postflop abstraits (spec § 5.4).
//!
//! Montants en bb (`f64`), « relance à X » = total engagé sur le préflop ; gains de la SB en bb
//! par rapport au début de la main. Un arbre est construit pour une profondeur `S` (tapis
//! effectif) et une `TreeConfig` ; chaque nœud `Flop` (call non tapis, ou limp puis check) porte
//! son propre arbre postflop, puisque l'information publique (suite d'actions) y diffère.

use crate::analysis::NodeKind;
use crate::cfr::{AtomicTables, InfosetLayout};
use crate::rules::Street;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Tolérance des comparaisons de tailles (règle des 40 %, « total ≥ S = tapis », 2/3 du tapis).
const EPS: f64 = 1e-9;
/// Classes de mains préflop : ensembles d'information par nœud de décision préflop.
const PREFLOP_CLASSES: u64 = 169;

/// Taille de relance : total en bb (ouvertures, isolement) ou multiplicateur de la relance
/// précédente (sur-isolement, 3-bet, 4-bet), active à partir de `min_depth` bb.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SizeRule {
    pub value: f64,
    pub min_depth: f64,
}

/// Tailles postflop (spec § 5.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostflopConfig {
    /// Mises en fraction du pot de début de street.
    pub bet_fracs: Vec<f64>,
    /// Relance à `raise_mult` × la mise, une fois par street.
    pub raise_mult: f64,
    /// Une mise ou relance qui engagerait plus de cette fraction du tapis restant devient le tapis.
    pub jam_above_frac_of_stack: f64,
    /// Mises ou relances par street, tapis compris.
    pub max_raises: u8,
}

/// Configuration d'arbre ; son empreinte (`hash`) entre dans la `solver_key`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeConfig {
    pub allow_limp: bool,
    /// Ouvertures de la SB (totaux).
    pub sb_opens: Vec<SizeRule>,
    /// Relances de la BB après un limp (totaux).
    pub bb_iso: Vec<SizeRule>,
    /// Sur-relances de la SB après limp et relance (multiplicateurs).
    pub sb_reiso_mult: Vec<SizeRule>,
    /// 3-bets de la BB face à une ouverture (multiplicateurs).
    pub bb_3bet_mult: Vec<SizeRule>,
    /// 4-bets de la SB face au 3-bet (multiplicateurs).
    pub sb_4bet_mult: Vec<SizeRule>,
    /// Règle des 40 % : une relance dimensionnée dont le total dépasse cette fraction de `S` est
    /// retirée.
    pub max_raise_frac: f64,
    pub postflop: PostflopConfig,
}

impl PostflopConfig {
    /// Spec § 5.4 : 50 % et 100 % du pot, relance × 3, tapis au-delà des 2/3, trois au plus.
    pub fn v1() -> PostflopConfig {
        PostflopConfig {
            bet_fracs: vec![0.5, 1.0],
            raise_mult: 3.0,
            jam_above_frac_of_stack: 2.0 / 3.0,
            max_raises: 3,
        }
    }
}

impl TreeConfig {
    /// Spec § 5.2 et § 5.4.
    pub fn v1() -> TreeConfig {
        TreeConfig {
            allow_limp: true,
            sb_opens: vec![rule(2.0, 0.0), rule(3.0, 15.0)],
            bb_iso: vec![rule(3.5, 0.0)],
            sb_reiso_mult: vec![rule(3.0, 30.0)],
            bb_3bet_mult: vec![rule(3.5, 20.0)],
            sb_4bet_mult: vec![rule(2.3, 30.0)],
            max_raise_frac: 0.4,
            postflop: PostflopConfig::v1(),
        }
    }

    /// Tapis/passe : SB passer ou tapis, BB passer ou payer.
    pub fn jam_fold() -> TreeConfig {
        TreeConfig {
            allow_limp: false,
            sb_opens: Vec::new(),
            bb_iso: Vec::new(),
            sb_reiso_mult: Vec::new(),
            bb_3bet_mult: Vec::new(),
            sb_4bet_mult: Vec::new(),
            ..TreeConfig::v1()
        }
    }

    /// Arbre de comparaison GTO Wizard à 10 bb (spec § 13.6) : SB {passer, limp, tapis} ; BB
    /// après limp {check, relance à 2,5, relance à 4, tapis} ; SB face à la relance {passer,
    /// payer, tapis}. Postflop de `v1`.
    pub fn gtow_10bb() -> TreeConfig {
        TreeConfig {
            allow_limp: true,
            bb_iso: vec![rule(2.5, 0.0), rule(4.0, 0.0)],
            ..TreeConfig::jam_fold()
        }
    }

    /// 8 premiers hex du SHA-256 du JSON de la configuration (ordre des champs fixe).
    pub fn hash(&self) -> String {
        let json = serde_json::to_vec(self).expect("configuration d'arbre sérialisable");
        Sha256::digest(&json)[..4]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

/// Action préflop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PfAction {
    Fold,
    Check,
    Call,
    Limp,
    /// Relance à ce total (bb).
    Raise(f64),
    Jam,
}

impl PfAction {
    /// `fold`, `check`, `call`, `limp`, `raise:2`, `raise:16.1`, `jam`.
    pub fn id(&self) -> String {
        match self {
            PfAction::Fold => "fold".into(),
            PfAction::Check => "check".into(),
            PfAction::Call => "call".into(),
            PfAction::Limp => "limp".into(),
            PfAction::Raise(total) => raise_id(*total),
            PfAction::Jam => "jam".into(),
        }
    }
}

/// `raise:{total}` : deux décimales au plus, zéros finaux retirés, point décimal.
pub fn raise_id(total_bb: f64) -> String {
    format!("raise:{}", amount_id(total_bb))
}

/// Montant à deux décimales au plus, sans zéros finaux (`2`, `16.1`, `24.15`).
fn amount_id(bb: f64) -> String {
    let s = format!("{bb:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn rule(value: f64, min_depth: f64) -> SizeRule {
    SizeRule { value, min_depth }
}

/// Arrondi au centième de bb : les tailles multipliées (7 × 2,3) gardent l'identifiant affiché.
fn round_cents(bb: f64) -> f64 {
    (bb * 100.0).round() / 100.0
}

/// Siège heads-up (siège 0 = SB, 1 = BB).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Seat {
    Sb,
    Bb,
}

impl Seat {
    pub fn other(self) -> Seat {
        match self {
            Seat::Sb => Seat::Bb,
            Seat::Bb => Seat::Sb,
        }
    }

    /// Siège du noyau CFR : 0 = SB, 1 = BB.
    pub fn index(self) -> usize {
        match self {
            Seat::Sb => 0,
            Seat::Bb => 1,
        }
    }
}

/// Gain de la SB quand `folder` passe après avoir engagé `committed` (bb, par siège).
fn fold_gain(folder: Seat, committed: [f64; 2]) -> f64 {
    match folder {
        Seat::Sb => -committed[0],
        Seat::Bb => committed[1],
    }
}

/// Nœud de l'arbre préflop.
#[derive(Clone, Debug, PartialEq)]
pub enum PfNode {
    Decision {
        kind: NodeKind,
        actor: Seat,
        /// Identifiants d'actions séparés par `/` ; racine `""`.
        path: String,
        actions: Vec<PfAction>,
        children: Vec<usize>,
    },
    /// Gain de la SB : −(mise de la SB) si elle passe, + mise de la BB si la BB passe.
    Fold { winner: Seat, sb_gain: f64 },
    /// Tapis payé : chacun a engagé `S`.
    AllIn { pot_each: f64 },
    /// Suite au flop : `entries[entry]`, chacun ayant engagé `pot_each`.
    Flop { entry: usize, pot_each: f64 },
}

/// Action postflop ; montants = total engagé sur la street par celui qui agit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PostAction {
    Fold,
    Check,
    Call,
    Bet(f64),
    Raise(f64),
    Jam,
}

impl PostAction {
    /// `fold`, `check`, `call`, `bet:1`, `raise:3`, `jam`.
    pub fn id(&self) -> String {
        match self {
            PostAction::Fold => "fold".into(),
            PostAction::Check => "check".into(),
            PostAction::Call => "call".into(),
            PostAction::Bet(x) => format!("bet:{}", amount_id(*x)),
            PostAction::Raise(x) => raise_id(*x),
            PostAction::Jam => "jam".into(),
        }
    }
}

/// Nœud d'un arbre postflop ; les indices des enfants sont dans le même arbre.
#[derive(Clone, Debug, PartialEq)]
pub enum PostNode {
    Decision {
        street: Street,
        actor: Seat,
        actions: Vec<PostAction>,
        children: Vec<u32>,
    },
    /// Gain de la SB, comme au préflop.
    Fold { sb_gain: f64 },
    /// Abattage après les cartes restantes ; chacun a engagé `pot_each`.
    Showdown { pot_each: f64 },
    /// Street suivante (la BB parle d'abord).
    NextStreet { child: u32 },
}

/// Arbre postflop d'une entrée de flop ; racine = nœud 0 (la BB au flop).
#[derive(Clone, Debug, PartialEq)]
pub struct PostflopTree {
    pub nodes: Vec<PostNode>,
    /// Mise de chacun en entrant au flop.
    pub pot_each: f64,
    /// Tapis restant de chacun en entrant au flop.
    pub stack_left: f64,
}

/// Arbre préflop d'une profondeur ; racine = nœud 0 (`SbOpen`).
#[derive(Clone, Debug, PartialEq)]
pub struct PreflopTree {
    pub depth_bb: f64,
    pub nodes: Vec<PfNode>,
    pub entries: Vec<PostflopTree>,
}

impl PreflopTree {
    pub fn build(depth_bb: f64, cfg: &TreeConfig) -> PreflopTree {
        assert!(
            depth_bb > 1.0,
            "profondeur {depth_bb} bb : au moins la grosse blinde"
        );
        let mut b = PfBuilder {
            s: depth_bb,
            cfg,
            nodes: Vec::new(),
            entries: Vec::new(),
        };
        b.decision(NodeKind::SbOpen, Seat::Sb, String::new(), [0.5, 1.0]);
        PreflopTree {
            depth_bb,
            nodes: b.nodes,
            entries: b.entries,
        }
    }

    /// Nœud atteint par un chemin d'identifiants d'actions (`""` = racine).
    pub fn node_by_path(&self, path: &str) -> Option<usize> {
        let mut i = 0;
        if path.is_empty() {
            return Some(i);
        }
        for id in path.split('/') {
            let PfNode::Decision {
                actions, children, ..
            } = &self.nodes[i]
            else {
                return None;
            };
            let k = actions.iter().position(|a| a.id() == id)?;
            i = children[k];
        }
        Some(i)
    }

    /// Nœuds de décision d'une street (préflop : arbre préflop ; sinon : toutes les entrées).
    pub fn decision_count(&self, street: Street) -> u64 {
        if street == Street::Preflop {
            self.preflop_decisions().count() as u64
        } else {
            self.postflop_decisions()
                .filter(|&(st, _)| st == street)
                .count() as u64
        }
    }

    /// Mémoire des tables MCCFR (regrets `f32`, sommes de stratégie `f64`) : 169 ensembles par nœud
    /// préflop, `buckets[street − flop]` par nœud postflop ; base de `min_ram_mb`. Calculée par
    /// `AtomicTables::memory_bytes` sur la disposition correspondante.
    pub fn memory_bytes(&self, buckets: [u16; 3]) -> u64 {
        let mut layout = InfosetLayout::default();
        for n in self.preflop_decisions() {
            layout.push(PREFLOP_CLASSES, n);
        }
        for (street, n) in self.postflop_decisions() {
            let k = match street {
                Street::Flop => buckets[0],
                Street::Turn => buckets[1],
                Street::River => buckets[2],
                Street::Preflop => unreachable!("nœud préflop dans un arbre postflop"),
            };
            layout.push(u64::from(k), n);
        }
        AtomicTables::memory_bytes(&layout)
    }

    /// Nombre d'actions de chaque nœud de décision préflop.
    fn preflop_decisions(&self) -> impl Iterator<Item = u8> + '_ {
        self.nodes.iter().filter_map(|n| match n {
            PfNode::Decision { actions, .. } => Some(actions.len() as u8),
            _ => None,
        })
    }

    /// Street et nombre d'actions de chaque nœud de décision postflop, toutes entrées comprises.
    fn postflop_decisions(&self) -> impl Iterator<Item = (Street, u8)> + '_ {
        self.entries
            .iter()
            .flat_map(|e| &e.nodes)
            .filter_map(|n| match n {
                PostNode::Decision {
                    street, actions, ..
                } => Some((*street, actions.len() as u8)),
                _ => None,
            })
    }
}

/// Construction de l'arbre préflop, en profondeur d'abord (parent avant ses enfants).
struct PfBuilder<'a> {
    s: f64,
    cfg: &'a TreeConfig,
    nodes: Vec<PfNode>,
    entries: Vec<PostflopTree>,
}

impl PfBuilder<'_> {
    /// Nœud de décision `kind` de `actor`, après `path`, mises préflop `committed` (SB, BB).
    fn decision(
        &mut self,
        kind: NodeKind,
        actor: Seat,
        path: String,
        committed: [f64; 2],
    ) -> usize {
        let facing = committed[actor.other().index()];
        let mut actions = Vec::new();
        match kind {
            NodeKind::SbOpen => {
                actions.push(PfAction::Fold);
                if self.cfg.allow_limp {
                    actions.push(PfAction::Limp);
                }
            }
            NodeKind::BbVsLimp => actions.push(PfAction::Check),
            _ => actions.extend([PfAction::Fold, PfAction::Call]),
        }
        let (rules, mult) = match kind {
            NodeKind::SbOpen => (&self.cfg.sb_opens[..], false),
            NodeKind::BbVsLimp => (&self.cfg.bb_iso[..], false),
            NodeKind::SbVsIso => (&self.cfg.sb_reiso_mult[..], true),
            NodeKind::BbVsOpen => (&self.cfg.bb_3bet_mult[..], true),
            NodeKind::SbVs3bet => (&self.cfg.sb_4bet_mult[..], true),
            _ => (&[][..], false),
        };
        let sizes = self.raise_sizes(rules, mult, facing);
        actions.extend(sizes.into_iter().map(PfAction::Raise));
        if !matches!(kind, NodeKind::BbVsJam | NodeKind::VsJam) {
            actions.push(PfAction::Jam);
        }

        let me = self.nodes.len();
        self.nodes.push(PfNode::Fold {
            winner: actor,
            sb_gain: 0.0,
        });
        let children = actions
            .iter()
            .map(|&a| {
                let child_path = if path.is_empty() {
                    a.id()
                } else {
                    format!("{path}/{}", a.id())
                };
                self.child(kind, actor, a, child_path, committed)
            })
            .collect();
        self.nodes[me] = PfNode::Decision {
            kind,
            actor,
            path,
            actions,
            children,
        };
        me
    }

    /// Totaux des relances dimensionnées actives à cette profondeur, croissants et sans doublon :
    /// au-dessus de la mise à payer, au plus `max_raise_frac × S` (règle des 40 %) et sous `S`
    /// (un total qui atteint `S` est le tapis, déjà présent).
    fn raise_sizes(&self, rules: &[SizeRule], mult: bool, facing: f64) -> Vec<f64> {
        let s = self.s;
        let cap = self.cfg.max_raise_frac * s;
        let mut sizes: Vec<f64> = rules
            .iter()
            .filter(|r| s + EPS >= r.min_depth)
            .map(|r| round_cents(if mult { facing * r.value } else { r.value }))
            .filter(|&t| t > facing + EPS && t <= cap + EPS && t < s - EPS)
            .collect();
        sizes.sort_by(f64::total_cmp);
        sizes.dedup_by(|a, b| (*a - *b).abs() <= EPS);
        sizes
    }

    fn child(
        &mut self,
        kind: NodeKind,
        actor: Seat,
        action: PfAction,
        path: String,
        committed: [f64; 2],
    ) -> usize {
        let other = actor.other();
        let mut after = committed;
        let node = match action {
            PfAction::Fold => PfNode::Fold {
                winner: other,
                sb_gain: fold_gain(actor, committed),
            },
            PfAction::Limp => return self.decision(NodeKind::BbVsLimp, other, path, [1.0, 1.0]),
            PfAction::Raise(total) => {
                after[actor.index()] = total;
                let next = match kind {
                    NodeKind::SbOpen => NodeKind::BbVsOpen,
                    NodeKind::BbVsLimp => NodeKind::SbVsIso,
                    NodeKind::SbVsIso => NodeKind::BbVsLimpReraise,
                    NodeKind::BbVsOpen => NodeKind::SbVs3bet,
                    NodeKind::SbVs3bet => NodeKind::BbVs4bet,
                    other => unreachable!("relance dimensionnée en {other:?}"),
                };
                return self.decision(next, other, path, after);
            }
            PfAction::Jam => {
                after[actor.index()] = self.s;
                let next = if kind == NodeKind::SbOpen {
                    NodeKind::BbVsJam
                } else {
                    NodeKind::VsJam
                };
                return self.decision(next, other, path, after);
            }
            PfAction::Call | PfAction::Check => {
                let pot_each = committed[other.index()];
                if pot_each >= self.s - EPS {
                    PfNode::AllIn { pot_each: self.s }
                } else {
                    let entry = self.entries.len();
                    self.entries.push(PostflopTree::build(
                        pot_each,
                        self.s - pot_each,
                        &self.cfg.postflop,
                    ));
                    PfNode::Flop { entry, pot_each }
                }
            }
        };
        self.nodes.push(node);
        self.nodes.len() - 1
    }
}

impl PostflopTree {
    /// Arbre postflop d'un pot où chacun a engagé `pot_each` et garde `stack_left`.
    pub fn build(pot_each: f64, stack_left: f64, cfg: &PostflopConfig) -> PostflopTree {
        let mut b = PostBuilder {
            cfg,
            stack: pot_each + stack_left,
            nodes: Vec::new(),
        };
        b.street(Street::Flop, pot_each);
        PostflopTree {
            nodes: b.nodes,
            pot_each,
            stack_left,
        }
    }
}

/// Situation d'une décision postflop.
#[derive(Clone, Copy)]
struct PostState {
    street: Street,
    /// Mise de chacun au début de la street.
    base: f64,
    /// Engagé sur la street (SB, BB).
    put: [f64; 2],
    actor: Seat,
    /// Mises ou relances sur la street, tapis compris.
    aggr: u8,
    /// La relance dimensionnée de la street a déjà eu lieu.
    raised: bool,
}

/// Construction d'un arbre postflop, en profondeur d'abord (parent avant ses enfants).
struct PostBuilder<'a> {
    cfg: &'a PostflopConfig,
    /// Tapis de départ de chacun (`S`).
    stack: f64,
    nodes: Vec<PostNode>,
}

impl PostBuilder<'_> {
    fn push(&mut self, node: PostNode) -> u32 {
        self.nodes.push(node);
        (self.nodes.len() - 1) as u32
    }

    /// Début de street : la BB parle d'abord.
    fn street(&mut self, street: Street, base: f64) -> u32 {
        self.decision(PostState {
            street,
            base,
            put: [0.0, 0.0],
            actor: Seat::Bb,
            aggr: 0,
            raised: false,
        })
    }

    /// Fin de street (check-check ou call non tapis) : street suivante, abattage à la river.
    fn end_street(&mut self, st: &PostState, base: f64) -> u32 {
        let next = match st.street {
            Street::Flop => Street::Turn,
            Street::Turn => Street::River,
            _ => return self.push(PostNode::Showdown { pot_each: base }),
        };
        let me = self.push(PostNode::NextStreet { child: 0 });
        let child = self.street(next, base);
        self.nodes[me as usize] = PostNode::NextStreet { child };
        me
    }

    /// Action à jouer pour engager `total` sur la street : `sized` si elle n'engage pas plus de
    /// `jam_above_frac_of_stack` du tapis restant, sinon le tapis.
    fn sized_or_jam(&self, st: &PostState, total: f64, sized: PostAction) -> PostAction {
        let me = st.actor.index();
        let remaining = self.stack - st.base - st.put[me];
        let added = total - st.put[me];
        if added > self.cfg.jam_above_frac_of_stack * remaining + EPS || added >= remaining - EPS {
            PostAction::Jam
        } else {
            sized
        }
    }

    fn decision(&mut self, st: PostState) -> u32 {
        let me = st.actor.index();
        let opp = st.actor.other().index();
        let all_in = self.stack - st.base;
        let to_call = st.put[opp] - st.put[me];
        let can_raise = st.aggr < self.cfg.max_raises && st.put[opp] < all_in - EPS;
        let mut actions = Vec::new();
        if to_call > EPS {
            actions.extend([PostAction::Fold, PostAction::Call]);
            if can_raise {
                if !st.raised {
                    let total = round_cents(self.cfg.raise_mult * st.put[opp]);
                    actions.push(self.sized_or_jam(&st, total, PostAction::Raise(total)));
                }
                actions.push(PostAction::Jam);
            }
        } else {
            actions.push(PostAction::Check);
            if can_raise {
                for &f in &self.cfg.bet_fracs {
                    let bet = round_cents(f * 2.0 * st.base);
                    if bet > EPS {
                        actions.push(self.sized_or_jam(&st, bet, PostAction::Bet(bet)));
                    }
                }
                actions.push(PostAction::Jam);
            }
        }
        let mut unique: Vec<PostAction> = Vec::with_capacity(actions.len());
        for a in actions {
            if !unique.contains(&a) {
                unique.push(a);
            }
        }
        let actions = unique;

        let idx = self.push(PostNode::Showdown { pot_each: 0.0 });
        let children = actions.iter().map(|&a| self.child(&st, a)).collect();
        self.nodes[idx as usize] = PostNode::Decision {
            street: st.street,
            actor: st.actor,
            actions,
            children,
        };
        idx
    }

    fn child(&mut self, st: &PostState, action: PostAction) -> u32 {
        let me = st.actor.index();
        let opp = st.actor.other().index();
        let all_in = self.stack - st.base;
        let mut next = *st;
        next.actor = st.actor.other();
        match action {
            PostAction::Fold => {
                let committed = [st.base + st.put[0], st.base + st.put[1]];
                self.push(PostNode::Fold {
                    sb_gain: fold_gain(st.actor, committed),
                })
            }
            PostAction::Check if st.actor == Seat::Bb => self.decision(next),
            PostAction::Check => self.end_street(st, st.base),
            PostAction::Call if st.put[opp] >= all_in - EPS => self.push(PostNode::Showdown {
                pot_each: self.stack,
            }),
            PostAction::Call => self.end_street(st, st.base + st.put[opp]),
            PostAction::Bet(x) | PostAction::Raise(x) => {
                next.put[me] = x;
                next.aggr += 1;
                next.raised |= matches!(action, PostAction::Raise(_));
                self.decision(next)
            }
            PostAction::Jam => {
                next.put[me] = all_in;
                next.aggr += 1;
                self.decision(next)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preflop::DEPTHS;

    fn decision(tree: &PreflopTree, path: &str) -> (NodeKind, Seat, String) {
        let i = tree
            .node_by_path(path)
            .unwrap_or_else(|| panic!("chemin {path:?}"));
        match &tree.nodes[i] {
            PfNode::Decision {
                kind,
                actor,
                path: p,
                actions,
                ..
            } => {
                assert_eq!(p, path);
                let ids: Vec<String> = actions.iter().map(PfAction::id).collect();
                (*kind, *actor, ids.join(" "))
            }
            other => panic!("{path:?} : pas une décision ({other:?})"),
        }
    }

    fn actions(s: f64, cfg: &TreeConfig, path: &str) -> String {
        decision(&PreflopTree::build(s, cfg), path).2
    }

    fn node(tree: &PreflopTree, path: &str) -> PfNode {
        tree.nodes[tree.node_by_path(path).unwrap()].clone()
    }

    #[test]
    fn depths_grid() {
        assert_eq!(DEPTHS.len(), 46);
        assert_eq!(DEPTHS[0], 5.0);
        assert_eq!(DEPTHS[20], 25.0);
        assert_eq!(DEPTHS[21], 27.5);
        assert_eq!(DEPTHS[30], 50.0);
        assert_eq!(DEPTHS[31], 55.0);
        assert_eq!(DEPTHS[40], 100.0);
        assert_eq!(DEPTHS[41], 110.0);
        assert_eq!(DEPTHS[45], 150.0);
        assert!(DEPTHS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn action_ids() {
        assert_eq!(raise_id(2.0), "raise:2");
        assert_eq!(raise_id(16.1), "raise:16.1");
        assert_eq!(raise_id(7.0 * 2.3), "raise:16.1");
        assert_eq!(raise_id(3.5), "raise:3.5");
        assert_eq!(raise_id(24.15), "raise:24.15");
        let ids: Vec<String> = [
            PfAction::Fold,
            PfAction::Check,
            PfAction::Call,
            PfAction::Limp,
            PfAction::Raise(10.5),
            PfAction::Jam,
        ]
        .iter()
        .map(PfAction::id)
        .collect();
        assert_eq!(ids, ["fold", "check", "call", "limp", "raise:10.5", "jam"]);
    }

    #[test]
    fn sb_open_actions() {
        let v1 = TreeConfig::v1();
        assert_eq!(actions(10.0, &v1, ""), "fold limp raise:2 jam");
        assert_eq!(actions(15.0, &v1, ""), "fold limp raise:2 raise:3 jam");
        // 2 = 0,4 × 5 : gardée (seule une taille qui dépasse 40 % est retirée).
        assert_eq!(actions(5.0, &v1, ""), "fold limp raise:2 jam");
        // 3,5 > 0,4 × 5.
        assert_eq!(actions(5.0, &v1, "limp"), "check jam");
        assert_eq!(actions(10.0, &v1, "limp"), "check raise:3.5 jam");
    }

    #[test]
    fn thresholds_and_forty_percent() {
        let v1 = TreeConfig::v1();
        assert_eq!(actions(20.0, &v1, "raise:2"), "fold call raise:7 jam");
        assert_eq!(actions(19.0, &v1, "raise:2"), "fold call jam");
        // 4-bet 16,1 > 0,4 × 30.
        assert_eq!(actions(30.0, &v1, "raise:2/raise:7"), "fold call jam");
        assert_eq!(
            actions(50.0, &v1, "raise:2/raise:7"),
            "fold call raise:16.1 jam"
        );
        assert_eq!(
            actions(30.0, &v1, "limp/raise:3.5"),
            "fold call raise:10.5 jam"
        );
        assert_eq!(actions(29.0, &v1, "limp/raise:3.5"), "fold call jam");
        assert_eq!(
            actions(30.0, &v1, "limp/raise:3.5/raise:10.5"),
            "fold call jam"
        );
        assert_eq!(
            actions(100.0, &v1, "raise:3/raise:10.5"),
            "fold call raise:24.15 jam"
        );
        assert_eq!(
            actions(100.0, &v1, "raise:3/raise:10.5/raise:24.15"),
            "fold call jam"
        );
        assert_eq!(actions(10.0, &v1, "jam"), "fold call");
        assert_eq!(actions(10.0, &v1, "limp/jam"), "fold call");
    }

    #[test]
    fn total_reaching_stack_is_the_jam() {
        // Sans règle des 40 %, une ouverture à 3 avec S = 3 (≥ S) est le tapis, sans doublon.
        let mut cfg = TreeConfig::v1();
        cfg.max_raise_frac = 1.0;
        cfg.sb_opens[1].min_depth = 0.0;
        assert_eq!(actions(3.0, &cfg, ""), "fold limp raise:2 jam");
        assert_eq!(actions(3.0 - 1e-12, &cfg, ""), "fold limp raise:2 jam");
        assert_eq!(actions(3.01, &cfg, ""), "fold limp raise:2 raise:3 jam");
    }

    #[test]
    fn terminal_gains() {
        let v1 = TreeConfig::v1();
        for s in [5.0, 10.0, 27.5, 150.0] {
            let t = PreflopTree::build(s, &v1);
            assert_eq!(
                node(&t, "fold"),
                PfNode::Fold {
                    winner: Seat::Bb,
                    sb_gain: -0.5
                }
            );
            assert_eq!(
                node(&t, "raise:2/fold"),
                PfNode::Fold {
                    winner: Seat::Sb,
                    sb_gain: 1.0
                }
            );
            assert_eq!(node(&t, "jam/call"), PfNode::AllIn { pot_each: s });
            assert_eq!(node(&t, "limp/jam/call"), PfNode::AllIn { pot_each: s });
            match node(&t, "limp/check") {
                PfNode::Flop { entry, pot_each } => {
                    assert_eq!(pot_each, 1.0);
                    assert_eq!(t.entries[entry].pot_each, 1.0);
                    assert_eq!(t.entries[entry].stack_left, s - 1.0);
                }
                other => panic!("{other:?}"),
            }
            match node(&t, "raise:2/call") {
                PfNode::Flop { entry, pot_each } => {
                    assert_eq!(pot_each, 2.0);
                    assert_eq!(t.entries[entry].stack_left, s - 2.0);
                }
                other => panic!("{other:?}"),
            }
        }
        let t = PreflopTree::build(30.0, &v1);
        // La BB passe face à la sur-relance : la SB gagne la relance de la BB.
        assert_eq!(
            node(&t, "limp/raise:3.5/raise:10.5/fold"),
            PfNode::Fold {
                winner: Seat::Sb,
                sb_gain: 3.5
            }
        );
        // La SB passe face à l'isolement : elle perd son limp.
        assert_eq!(
            node(&t, "limp/raise:3.5/fold"),
            PfNode::Fold {
                winner: Seat::Bb,
                sb_gain: -1.0
            }
        );
        // La SB passe face au tapis de la BB après une ouverture à 2.
        assert_eq!(
            node(&t, "raise:2/jam/fold"),
            PfNode::Fold {
                winner: Seat::Bb,
                sb_gain: -2.0
            }
        );
    }

    #[test]
    fn paths_and_kinds() {
        let v1 = TreeConfig::v1();
        let t = PreflopTree::build(50.0, &v1);
        let kind = |p: &str| {
            let (k, a, _) = decision(&t, p);
            (k, a)
        };
        assert_eq!(kind(""), (NodeKind::SbOpen, Seat::Sb));
        assert_eq!(kind("limp"), (NodeKind::BbVsLimp, Seat::Bb));
        assert_eq!(kind("jam"), (NodeKind::BbVsJam, Seat::Bb));
        assert_eq!(kind("limp/jam"), (NodeKind::VsJam, Seat::Sb));
        assert_eq!(kind("limp/raise:3.5"), (NodeKind::SbVsIso, Seat::Sb));
        assert_eq!(
            kind("limp/raise:3.5/raise:10.5"),
            (NodeKind::BbVsLimpReraise, Seat::Bb)
        );
        assert_eq!(kind("limp/raise:3.5/jam"), (NodeKind::VsJam, Seat::Bb));
        assert_eq!(kind("raise:2"), (NodeKind::BbVsOpen, Seat::Bb));
        assert_eq!(kind("raise:3"), (NodeKind::BbVsOpen, Seat::Bb));
        assert_eq!(kind("raise:2/raise:7"), (NodeKind::SbVs3bet, Seat::Sb));
        assert_eq!(
            kind("raise:2/raise:7/raise:16.1"),
            (NodeKind::BbVs4bet, Seat::Bb)
        );
        assert_eq!(
            kind("raise:2/raise:7/raise:16.1/jam"),
            (NodeKind::VsJam, Seat::Sb)
        );
        assert_eq!(t.node_by_path("raise:2/raise:8"), None);
        assert_eq!(t.node_by_path("fold/call"), None);
        assert_eq!(t.node_by_path("raise:2/"), None);
        assert_eq!(t.node_by_path(""), Some(0));
    }

    /// Entrée de flop atteinte par `path`.
    fn entry<'a>(t: &'a PreflopTree, path: &str) -> &'a PostflopTree {
        match node(t, path) {
            PfNode::Flop { entry, .. } => &t.entries[entry],
            other => panic!("{other:?}"),
        }
    }

    fn post_actions(tree: &PostflopTree, i: u32) -> (Street, Seat, Vec<PostAction>, Vec<u32>) {
        match &tree.nodes[i as usize] {
            PostNode::Decision {
                street,
                actor,
                actions,
                children,
            } => {
                assert_eq!(children.len(), actions.len());
                (*street, *actor, actions.clone(), children.clone())
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn postflop_rules() {
        use PostAction::*;
        let v1 = TreeConfig::v1();
        // Pot limpé à 10 bb : pot 2, tapis restants 9.
        let t = PreflopTree::build(10.0, &v1);
        let e = entry(&t, "limp/check");
        assert_eq!((e.pot_each, e.stack_left), (1.0, 9.0));
        let (street, actor, acts, kids) = post_actions(e, 0);
        assert_eq!((street, actor), (Street::Flop, Seat::Bb));
        assert_eq!(acts, [Check, Bet(1.0), Bet(2.0), Jam]);
        // La BB mise 1 : la SB peut relancer à 3 (3 ≤ 2/3 × 9).
        let (_, actor, acts, kids2) = post_actions(e, kids[1]);
        assert_eq!(actor, Seat::Sb);
        assert_eq!(acts, [Fold, Call, Raise(3.0), Jam]);
        // Relance unique par street : face à la relance, passer, payer ou tapis.
        let (_, actor, acts, kids3) = post_actions(e, kids2[2]);
        assert_eq!(actor, Seat::Bb);
        assert_eq!(acts, [Fold, Call, Jam]);
        // Face au tapis : passer ou payer ; payer = abattage (pas de street suivante).
        let (_, _, acts, kids4) = post_actions(e, kids3[2]);
        assert_eq!(acts, [Fold, Call]);
        assert_eq!(
            e.nodes[kids4[1] as usize],
            PostNode::Showdown { pot_each: 10.0 }
        );
        // La SB passe face au tapis de la BB : elle perd 1 + 3.
        assert_eq!(e.nodes[kids4[0] as usize], PostNode::Fold { sb_gain: -4.0 });
        // La BB passe face à la relance : la SB gagne 1 + 1.
        assert_eq!(e.nodes[kids3[0] as usize], PostNode::Fold { sb_gain: 2.0 });
        // La BB paie la relance : turn, pot de 4 chacun, la BB parle d'abord.
        let PostNode::NextStreet { child } = e.nodes[kids3[1] as usize] else {
            panic!("street suivante attendue")
        };
        let (street, actor, acts, _) = post_actions(e, child);
        assert_eq!((street, actor), (Street::Turn, Seat::Bb));
        // Pot 8, tapis restants 6 : 4 ≤ 4 gardée, 8 → tapis.
        assert_eq!(acts, [Check, Bet(4.0), Jam]);
        // Check, check : street suivante.
        let (_, actor, acts, kids5) = post_actions(e, kids[0]);
        assert_eq!(actor, Seat::Sb);
        assert_eq!(acts, [Check, Bet(1.0), Bet(2.0), Jam]);
        assert!(matches!(
            e.nodes[kids5[0] as usize],
            PostNode::NextStreet { .. }
        ));

        // Pot limpé à 5 bb : tapis restants 4.
        let t = PreflopTree::build(5.0, &v1);
        let e = entry(&t, "limp/check");
        assert_eq!((e.pot_each, e.stack_left), (1.0, 4.0));
        let (_, _, acts, kids) = post_actions(e, 0);
        // La mise de 100 % (2 ≤ 2/3 × 4) reste.
        assert_eq!(acts, [Check, Bet(1.0), Bet(2.0), Jam]);
        // Relance × 3 sur une mise de 1 : total 3 > 2/3 × 4, devient le tapis (sans doublon).
        let (_, _, acts, _) = post_actions(e, kids[1]);
        assert_eq!(acts, [Fold, Call, Jam]);
    }

    /// Situation d'un parcours de contrôle postflop : mise de chacun au début de la street,
    /// engagé sur la street (SB, BB), mises ou relances sur la street.
    #[derive(Clone, Copy)]
    struct Walk {
        street: Street,
        base: f64,
        put: [f64; 2],
        aggr: u8,
    }

    /// Parcourt un arbre postflop : au plus `max` mises ou relances par street, actions sans
    /// doublon, streets dans l'ordre ; gains de passe = jetons engagés par celui qui passe (signe
    /// du siège) ; abattage après un tapis payé avec `pot_each` = tapis, sinon avec la mise de
    /// chacun à la fin de la river.
    fn check_postflop(tree: &PostflopTree, i: u32, w: Walk, max: u8) {
        let stack = tree.pot_each + tree.stack_left;
        match &tree.nodes[i as usize] {
            PostNode::Decision {
                street,
                actor,
                actions,
                children,
            } => {
                assert_eq!(*street, w.street);
                let (me, opp) = (actor.index(), actor.other().index());
                for (k, a) in actions.iter().enumerate() {
                    assert!(!actions[..k].contains(a), "doublon {a:?}");
                    let mut next = w;
                    let child = &tree.nodes[children[k] as usize];
                    match *a {
                        PostAction::Fold => {
                            let committed = w.base + w.put[me];
                            let sb_gain = if *actor == Seat::Sb {
                                -committed
                            } else {
                                committed
                            };
                            assert_eq!(*child, PostNode::Fold { sb_gain }, "passe");
                            continue;
                        }
                        PostAction::Call if w.base + w.put[opp] >= stack - EPS => {
                            assert_eq!(*child, PostNode::Showdown { pot_each: stack });
                            continue;
                        }
                        PostAction::Call => next.put[me] = w.put[opp],
                        PostAction::Check => {}
                        PostAction::Bet(x) | PostAction::Raise(x) => {
                            next.put[me] = x;
                            next.aggr += 1;
                        }
                        PostAction::Jam => {
                            next.put[me] = stack - w.base;
                            next.aggr += 1;
                        }
                    }
                    assert!(next.aggr <= max, "{} mises ou relances", next.aggr);
                    if let PostNode::Showdown { pot_each } = child {
                        assert_eq!(w.street, Street::River, "abattage avant la river");
                        assert_eq!(next.put[0], next.put[1]);
                        assert!((pot_each - (w.base + next.put[0])).abs() <= EPS);
                    } else if let PostNode::NextStreet { .. } = child {
                        assert_eq!(next.put[0], next.put[1]);
                        next.base += next.put[0];
                        next.put = [0.0, 0.0];
                    }
                    check_postflop(tree, children[k], next, max);
                }
            }
            PostNode::NextStreet { child } => {
                let street = match w.street {
                    Street::Flop => Street::Turn,
                    Street::Turn => Street::River,
                    other => panic!("street suivante après {other:?}"),
                };
                let next = Walk {
                    street,
                    aggr: 0,
                    ..w
                };
                check_postflop(tree, *child, next, max);
            }
            // Contrôlés par le nœud parent.
            PostNode::Fold { .. } | PostNode::Showdown { .. } => {}
        }
    }

    fn check_entry(tree: &PostflopTree, max: u8) {
        let start = Walk {
            street: Street::Flop,
            base: tree.pot_each,
            put: [0.0, 0.0],
            aggr: 0,
        };
        check_postflop(tree, 0, start, max);
    }

    #[test]
    fn postflop_never_more_than_max_raises() {
        let v1 = TreeConfig::v1();
        for s in [5.0, 20.0, 100.0, 150.0] {
            let t = PreflopTree::build(s, &v1);
            assert!(!t.entries.is_empty());
            for e in &t.entries {
                check_entry(e, v1.postflop.max_raises);
            }
        }
        let mut cfg = TreeConfig::v1();
        cfg.postflop.max_raises = 1;
        let t = PreflopTree::build(100.0, &cfg);
        for e in &t.entries {
            check_entry(e, 1);
        }
    }

    #[test]
    fn jam_fold_tree() {
        let t = PreflopTree::build(10.0, &TreeConfig::jam_fold());
        assert_eq!(t.decision_count(Street::Preflop), 2);
        assert!(t.entries.is_empty());
        assert_eq!(t.decision_count(Street::Flop), 0);
        assert_eq!(decision(&t, "").2, "fold jam");
        assert_eq!(decision(&t, "jam").2, "fold call");
        assert_eq!(node(&t, "jam/call"), PfNode::AllIn { pot_each: 10.0 });
    }

    #[test]
    fn gtow_tree() {
        let g = TreeConfig::gtow_10bb();
        assert_eq!(actions(10.0, &g, ""), "fold limp jam");
        assert_eq!(actions(10.0, &g, "limp"), "check raise:2.5 raise:4 jam");
        assert_eq!(actions(10.0, &g, "limp/raise:2.5"), "fold call jam");
        assert_eq!(actions(10.0, &g, "limp/raise:4"), "fold call jam");
    }

    #[test]
    fn v1_hash_is_frozen() {
        // Changer cette empreinte change toutes les `solver_key` (solutions à recalculer) : à ne
        // faire qu'avec une nouvelle `SOLVER_VERSION`.
        assert_eq!(TreeConfig::v1().hash(), "8d722947");
    }

    #[test]
    fn hash_is_eight_hex_and_tracks_the_config() {
        let v1 = TreeConfig::v1();
        let h = v1.hash();
        assert_eq!(h.len(), 8);
        assert!(
            h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert_eq!(TreeConfig::v1().hash(), h);
        assert_ne!(TreeConfig::jam_fold().hash(), h);
        assert_ne!(TreeConfig::gtow_10bb().hash(), h);
        let mut c = TreeConfig::v1();
        c.postflop.max_raises = 2;
        assert_ne!(c.hash(), h);
    }

    #[test]
    fn decision_counts() {
        let v1 = TreeConfig::v1();
        let t = PreflopTree::build(100.0, &v1);
        // SbOpen ; BbVsLimp, SbVsIso, BbVsLimpReraise, 3 VsJam ; 2 × (BbVsOpen, SbVs3bet,
        // BbVs4bet, 3 VsJam) ; BbVsJam.
        assert_eq!(t.decision_count(Street::Preflop), 1 + 6 + 12 + 1);
        let flops = t
            .nodes
            .iter()
            .filter(|n| matches!(n, PfNode::Flop { .. }))
            .count();
        assert_eq!(flops, t.entries.len());
        // limp/check, limp/3,5/call, limp/3,5/10,5/call, puis 2 × (ouverture, 3-bet, 4-bet payés).
        assert_eq!(flops, 9);
        assert!(t.decision_count(Street::River) > t.decision_count(Street::Flop));
    }

    #[test]
    fn memory_estimate_monotone() {
        let v1 = TreeConfig::v1();
        let buckets = [1024, 256, 256];
        let mut last = 0;
        for s in [5.0, 20.0, 150.0] {
            let t = PreflopTree::build(s, &v1);
            let m = t.memory_bytes(buckets);
            println!(
                "v1, S = {s} bb : {} entrées de flop, décisions {} / {} / {} / {}, {:.1} Mo",
                t.entries.len(),
                t.decision_count(Street::Preflop),
                t.decision_count(Street::Flop),
                t.decision_count(Street::Turn),
                t.decision_count(Street::River),
                m as f64 / 1e6
            );
            assert!(m > last);
            last = m;
        }
        // Tapis/passe : 2 nœuds à 2 actions, 169 classes, regrets f32 et sommes f64.
        let t = PreflopTree::build(10.0, &TreeConfig::jam_fold());
        assert_eq!(t.memory_bytes(buckets), 2 * 169 * 2 * (4 + 8));
    }
}
