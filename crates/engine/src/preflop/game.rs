//! Jeu préflop abstrait heads-up (spec § 5.3, § 5.4, § 7.1) : l'arbre de la tâche 6 vu comme un
//! `cfr::Game` à deux sièges (0 = SB, 1 = BB).
//!
//! La racine est un nœud de hasard qui tire une donne complète (2 + 2 + 5 cartes) ; classes,
//! buckets des trois streets et issue de l'abattage y sont calculés une fois. Ensembles
//! d'information : au préflop, (nœud, classe du joueur qui parle) ; après le flop, (nœud, bucket
//! du joueur sur la street courante) seulement (rappel imparfait, spec § 5.4). Gains de la SB :
//! passe = gain du nœud ; tapis payé au préflop = `S × (2 E − 1)` (table d'équités des classes) ;
//! abattage postflop = `pot_each` × issue des 7 cartes tirées.

use super::SOLVER_VERSION;
use super::tree::{PfNode, PostNode, PreflopTree, Seat, TreeConfig};
use crate::abstraction::Bucketer;
use crate::cards::Card;
use crate::cfr::{Game, InfosetLayout, NodeType, Rng, Strategy};
use crate::classes::class_index;
use crate::equity::equity;
use crate::eval::{card_mask, eval_mask};
use crate::rules::Street;
use std::sync::Arc;

/// Donne complète ; indices de siège 0 = SB, 1 = BB.
#[derive(Clone, Debug, PartialEq)]
pub struct Deal {
    pub hole: [[Card; 2]; 2],
    pub board: [Card; 5],
    /// Classe préflop (`classes::class_index`).
    pub class: [usize; 2],
    /// Bucket de chaque siège au flop, à la turn et à la river.
    pub buckets: [[u16; 3]; 2],
    /// Abattage à 7 cartes : 1 la SB gagne, −1 la BB gagne, 0 partage.
    pub sb_wins: i8,
}

impl Deal {
    /// Donne avec classes, buckets et abattage.
    pub fn new(hole: [[Card; 2]; 2], board: [Card; 5], abstraction: &dyn Bucketer) -> Deal {
        let bucket = |seat: usize| {
            [Street::Flop, Street::Turn, Street::River]
                .map(|st| abstraction.bucket(st, hole[seat], &board[..board_len(st)]))
        };
        let b = card_mask(&board);
        let (sb, bb) = (
            eval_mask(b | card_mask(&hole[0])),
            eval_mask(b | card_mask(&hole[1])),
        );
        Deal {
            buckets: [bucket(0), bucket(1)],
            sb_wins: sb.cmp(&bb) as i8,
            ..Deal::preflop_only(hole, board)
        }
    }

    /// Donne d'un arbre sans flop : classes seulement (buckets et abattage à zéro, jamais lus).
    fn preflop_only(hole: [[Card; 2]; 2], board: [Card; 5]) -> Deal {
        Deal {
            hole,
            board,
            class: hole.map(|h| class_index(h[0], h[1])),
            buckets: [[0; 3]; 2],
            sb_wins: 0,
        }
    }
}

/// Cartes du board visibles à une street postflop.
fn board_len(street: Street) -> usize {
    match street {
        Street::Flop => 3,
        Street::Turn => 4,
        Street::River => 5,
        Street::Preflop => 0,
    }
}

/// Indice d'une street postflop dans `Deal::buckets`.
fn street_index(street: Street) -> usize {
    match street {
        Street::Flop => 0,
        Street::Turn => 1,
        Street::River => 2,
        Street::Preflop => unreachable!("street préflop dans un arbre postflop"),
    }
}

/// Position dans le jeu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// Racine : donne à tirer.
    Deal,
    /// Nœud de l'arbre préflop (jamais un nœud `Flop` : on entre directement dans son arbre).
    Pre(u32),
    /// Nœud d'un arbre postflop (jamais `NextStreet` : on va directement à la street suivante).
    Post { entry: u32, node: u32 },
}

/// État : donne (absente à la racine) et position.
#[derive(Clone, Debug)]
pub struct PfState {
    pub deal: Option<Arc<Deal>>,
    pub at: At,
}

impl PfState {
    fn deal(&self) -> &Deal {
        self.deal.as_deref().expect("donne tirée hors de la racine")
    }
}

/// Jeu préflop abstrait d'une profondeur.
pub struct PreflopGame {
    pub tree: PreflopTree,
    pub abstraction: Arc<dyn Bucketer>,
    layout: InfosetLayout,
    /// Premier ensemble d'information de chaque nœud préflop (`u64::MAX` hors décision).
    pre_base: Vec<u64>,
    /// Idem pour chaque nœud de chaque arbre postflop.
    post_base: Vec<Vec<u64>>,
    fingerprint: String,
}

impl PreflopGame {
    /// Arbre de `cfg` à `depth_bb`, abstraction `abstraction`. Ensembles d'information numérotés
    /// par nombre d'actions croissant (préflop puis postflop à nombre égal) : la disposition n'a
    /// qu'un bloc par nombre d'actions.
    pub fn new(depth_bb: f64, cfg: &TreeConfig, abstraction: Arc<dyn Bucketer>) -> PreflopGame {
        let tree = PreflopTree::build(depth_bb, cfg);
        // (nombre d'actions, ensembles, nœud) ; nœud = (entrée + 1, indice), entrée 0 = préflop.
        let mut slots: Vec<(u8, u64, usize, usize)> = Vec::new();
        for (i, n) in tree.nodes.iter().enumerate() {
            if let PfNode::Decision { actions, .. } = n {
                slots.push((actions.len() as u8, 169, 0, i));
            }
        }
        for (e, entry) in tree.entries.iter().enumerate() {
            for (i, n) in entry.nodes.iter().enumerate() {
                if let PostNode::Decision {
                    street, actions, ..
                } = n
                {
                    let k = u64::from(abstraction.n_buckets(*street));
                    slots.push((actions.len() as u8, k, e + 1, i));
                }
            }
        }
        slots.sort_by_key(|s| s.0);
        let mut layout = InfosetLayout::default();
        let mut pre_base = vec![u64::MAX; tree.nodes.len()];
        let mut post_base: Vec<Vec<u64>> = tree
            .entries
            .iter()
            .map(|e| vec![u64::MAX; e.nodes.len()])
            .collect();
        let mut next = 0;
        for (k, count, e, i) in slots {
            if e == 0 {
                pre_base[i] = next;
            } else {
                post_base[e - 1][i] = next;
            }
            layout.push(count, k);
            next += count;
        }
        let fingerprint = format!(
            "{SOLVER_VERSION}-{}-{}@{depth_bb}",
            abstraction.id(),
            cfg.hash()
        );
        PreflopGame {
            tree,
            abstraction,
            layout,
            pre_base,
            post_base,
            fingerprint,
        }
    }

    /// Profondeur `S` (bb).
    pub fn depth_bb(&self) -> f64 {
        self.tree.depth_bb
    }

    /// Donne de `hole` et `board` : buckets et abattage seulement si l'arbre a un flop.
    pub fn deal(&self, hole: [[Card; 2]; 2], board: [Card; 5]) -> Deal {
        if self.tree.entries.is_empty() {
            Deal::preflop_only(hole, board)
        } else {
            Deal::new(hole, board, self.abstraction.as_ref())
        }
    }

    /// État à la première décision (SB, `SbOpen`) avec la donne `deal`.
    pub fn dealt(&self, deal: Arc<Deal>) -> PfState {
        PfState {
            deal: Some(deal),
            at: At::Pre(0),
        }
    }

    /// Ensemble d'information du nœud préflop de décision `node` pour la classe `class`.
    pub fn pre_infoset(&self, node: usize, class: usize) -> usize {
        let base = self.pre_base[node];
        debug_assert!(base != u64::MAX, "nœud préflop {node} : pas une décision");
        (base + class as u64) as usize
    }

    /// Ensemble d'information du nœud postflop `node` de l'entrée `entry` pour un bucket.
    pub fn post_infoset(&self, entry: usize, node: usize, bucket: u16) -> usize {
        let base = self.post_base[entry][node];
        debug_assert!(
            base != u64::MAX,
            "nœud postflop {entry}/{node} : pas une décision"
        );
        (base + u64::from(bucket)) as usize
    }

    /// Gain de la SB, joué de l'entrée de flop `entry` jusqu'au bout sous la stratégie `avg`
    /// (actions tirées), avec la donne `deal`.
    pub fn play_postflop(&self, entry: usize, deal: &Deal, avg: &Strategy, rng: &mut Rng) -> f64 {
        let tree = &self.tree.entries[entry];
        let mut i = 0;
        loop {
            match &tree.nodes[i] {
                PostNode::Decision {
                    street,
                    actor,
                    children,
                    ..
                } => {
                    let b = deal.buckets[actor.index()][street_index(*street)];
                    let probs = avg.infoset(&self.layout, self.post_infoset(entry, i, b));
                    i = children[rng.pick(probs)] as usize;
                }
                PostNode::NextStreet { child } => i = *child as usize,
                PostNode::Fold { sb_gain } => return *sb_gain,
                PostNode::Showdown { pot_each } => return pot_each * f64::from(deal.sb_wins),
            }
        }
    }

    /// Position atteinte en arrivant sur le nœud préflop `i` (un nœud `Flop` mène à son arbre).
    fn enter_pre(&self, i: usize) -> At {
        match self.tree.nodes[i] {
            PfNode::Flop { entry, .. } => At::Post {
                entry: entry as u32,
                node: 0,
            },
            _ => At::Pre(i as u32),
        }
    }

    /// Position atteinte en arrivant sur le nœud postflop `node` (street suivante traversée).
    fn enter_post(&self, entry: u32, node: u32) -> At {
        match self.tree.entries[entry as usize].nodes[node as usize] {
            PostNode::NextStreet { child } => At::Post { entry, node: child },
            _ => At::Post { entry, node },
        }
    }

    /// Gain de la SB à un nœud terminal.
    fn sb_gain(&self, s: &PfState) -> f64 {
        match s.at {
            At::Pre(i) => match self.tree.nodes[i as usize] {
                PfNode::Fold { sb_gain, .. } => sb_gain,
                PfNode::AllIn { pot_each } => {
                    let [i, j] = s.deal().class;
                    pot_each * (2.0 * f64::from(equity(i, j)) - 1.0)
                }
                ref other => unreachable!("gain demandé à un nœud non terminal {other:?}"),
            },
            At::Post { entry, node } => {
                match self.tree.entries[entry as usize].nodes[node as usize] {
                    PostNode::Fold { sb_gain } => sb_gain,
                    PostNode::Showdown { pot_each } => pot_each * f64::from(s.deal().sb_wins),
                    ref other => unreachable!("gain demandé à un nœud non terminal {other:?}"),
                }
            }
            At::Deal => unreachable!("gain demandé à la racine"),
        }
    }
}

/// Neuf cartes distinctes tirées uniformément.
fn draw_cards(rng: &mut Rng) -> [Card; 9] {
    let mut used = 0u64;
    let mut cards = [Card(0); 9];
    for c in &mut cards {
        loop {
            let x = rng.below(52) as u8;
            if used & 1 << x == 0 {
                used |= 1 << x;
                *c = Card(x);
                break;
            }
        }
    }
    cards
}

impl Game for PreflopGame {
    type State = PfState;

    fn num_players(&self) -> usize {
        2
    }

    fn root(&self) -> PfState {
        PfState {
            deal: None,
            at: At::Deal,
        }
    }

    fn node_type(&self, s: &PfState) -> NodeType {
        match s.at {
            At::Deal => NodeType::Chance,
            At::Pre(i) => match &self.tree.nodes[i as usize] {
                PfNode::Decision { actor, .. } => NodeType::Player(actor.index()),
                _ => NodeType::Terminal,
            },
            At::Post { entry, node } => {
                match &self.tree.entries[entry as usize].nodes[node as usize] {
                    PostNode::Decision { actor, .. } => NodeType::Player(actor.index()),
                    _ => NodeType::Terminal,
                }
            }
        }
    }

    fn payoff(&self, s: &PfState, seat: usize) -> f64 {
        let g = self.sb_gain(s);
        if seat == Seat::Sb.index() { g } else { -g }
    }

    /// Les donnes (environ 2,5·10¹³) ne s'énumèrent pas : ce jeu ne sert qu'au MCCFR, qui tire.
    fn chance_outcomes(&self, _s: &PfState) -> Vec<(PfState, f64)> {
        panic!("jeu préflop : donnes non énumérables (MCCFR seulement)")
    }

    fn sample_chance(&self, _s: &PfState, rng: &mut Rng) -> PfState {
        let c = draw_cards(rng);
        let deal = self.deal([[c[0], c[1]], [c[2], c[3]]], [c[4], c[5], c[6], c[7], c[8]]);
        self.dealt(Arc::new(deal))
    }

    fn num_actions(&self, s: &PfState) -> usize {
        match s.at {
            At::Pre(i) => match &self.tree.nodes[i as usize] {
                PfNode::Decision { actions, .. } => actions.len(),
                _ => 0,
            },
            At::Post { entry, node } => {
                match &self.tree.entries[entry as usize].nodes[node as usize] {
                    PostNode::Decision { actions, .. } => actions.len(),
                    _ => 0,
                }
            }
            At::Deal => 0,
        }
    }

    fn next(&self, s: &PfState, action: usize) -> PfState {
        let at = match s.at {
            At::Pre(i) => match &self.tree.nodes[i as usize] {
                PfNode::Decision { children, .. } => self.enter_pre(children[action]),
                other => panic!("action au nœud préflop terminal {other:?}"),
            },
            At::Post { entry, node } => {
                match &self.tree.entries[entry as usize].nodes[node as usize] {
                    PostNode::Decision { children, .. } => self.enter_post(entry, children[action]),
                    other => panic!("action au nœud postflop terminal {other:?}"),
                }
            }
            At::Deal => panic!("action à la racine (nœud de hasard)"),
        };
        PfState {
            deal: s.deal.clone(),
            at,
        }
    }

    fn infoset(&self, s: &PfState) -> usize {
        let d = s.deal();
        match s.at {
            At::Pre(i) => match &self.tree.nodes[i as usize] {
                PfNode::Decision { actor, .. } => {
                    self.pre_infoset(i as usize, d.class[actor.index()])
                }
                other => unreachable!("ensemble d'information d'un terminal {other:?}"),
            },
            At::Post { entry, node } => {
                match &self.tree.entries[entry as usize].nodes[node as usize] {
                    PostNode::Decision { street, actor, .. } => {
                        let b = d.buckets[actor.index()][street_index(*street)];
                        self.post_infoset(entry as usize, node as usize, b)
                    }
                    other => unreachable!("ensemble d'information d'un terminal {other:?}"),
                }
            }
            At::Deal => unreachable!("ensemble d'information de la racine"),
        }
    }

    fn layout(&self) -> &InfosetLayout {
        &self.layout
    }

    fn fingerprint(&self) -> String {
        self.fingerprint.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstraction::TrivialAbstraction;
    use crate::cfr::{AtomicTables, Mccfr, MccfrOptions};
    use crate::classes::class_from_label;
    use std::sync::atomic::AtomicBool;

    fn c(s: &str) -> Card {
        Card::parse(s).unwrap()
    }

    fn trivial() -> Arc<dyn Bucketer> {
        Arc::new(TrivialAbstraction)
    }

    /// État atteint depuis la première décision par une suite d'identifiants d'actions préflop
    /// puis postflop.
    fn walk(g: &PreflopGame, deal: Deal, ids: &[&str]) -> PfState {
        let mut s = g.dealt(Arc::new(deal));
        for id in ids {
            let a = match s.at {
                At::Pre(i) => match &g.tree.nodes[i as usize] {
                    PfNode::Decision { actions, .. } => actions.iter().position(|a| a.id() == *id),
                    _ => None,
                },
                At::Post { entry, node } => {
                    match &g.tree.entries[entry as usize].nodes[node as usize] {
                        PostNode::Decision { actions, .. } => {
                            actions.iter().position(|a| a.id() == *id)
                        }
                        _ => None,
                    }
                }
                At::Deal => None,
            };
            let a = a.unwrap_or_else(|| panic!("action {id} absente en {:?}", s.at));
            s = g.next(&s, a);
        }
        s
    }

    fn aa_vs_kk(g: &PreflopGame) -> Deal {
        g.deal(
            [[c("As"), c("Ah")], [c("Ks"), c("Kh")]],
            [c("2c"), c("7d"), c("9h"), c("Jc"), c("3s")],
        )
    }

    #[test]
    fn terminal_payoffs() {
        for (cfg, s) in [(TreeConfig::jam_fold(), 10.0), (TreeConfig::v1(), 10.0)] {
            let g = PreflopGame::new(s, &cfg, trivial());
            let deal = aa_vs_kk(&g);
            assert_eq!(deal.class, [0, class_from_label("KK").unwrap()]);
            // La SB passe en `SbOpen` : −0,5 exactement.
            let t = walk(&g, deal.clone(), &["fold"]);
            assert_eq!(g.node_type(&t), NodeType::Terminal);
            assert_eq!(g.payoff(&t, 0), -0.5);
            assert_eq!(g.payoff(&t, 1), 0.5);
            // La BB passe face à un tapis : −1 exactement.
            let t = walk(&g, deal.clone(), &["jam", "fold"]);
            assert_eq!(g.payoff(&t, 1), -1.0);
            assert_eq!(g.payoff(&t, 0), 1.0);
            // Tapis payé : S × (2 E − 1).
            let t = walk(&g, deal.clone(), &["jam", "call"]);
            let e = f64::from(equity(0, class_from_label("KK").unwrap()));
            assert_eq!(g.payoff(&t, 0), s * (2.0 * e - 1.0));
            assert!((g.payoff(&t, 0) - 10.0 * (2.0 * 0.8194605 - 1.0)).abs() < 1e-5);
            assert_eq!(g.payoff(&t, 1), -g.payoff(&t, 0));
        }
        // v1 : la BB passe face à l'ouverture à 2 : −1 ; abattage postflop au 7 cartes.
        let g = PreflopGame::new(10.0, &TreeConfig::v1(), trivial());
        let deal = aa_vs_kk(&g);
        assert_eq!(deal.sb_wins, 1);
        assert_eq!(
            g.payoff(&walk(&g, deal.clone(), &["raise:2", "fold"]), 1),
            -1.0
        );
        let t = walk(&g, deal.clone(), &["limp", "check", "check", "check"]);
        assert_eq!(g.node_type(&t), NodeType::Player(1), "turn, la BB parle");
        let t = walk(
            &g,
            deal.clone(),
            &[
                "limp", "check", "check", "check", "check", "check", "check", "check",
            ],
        );
        assert_eq!(g.node_type(&t), NodeType::Terminal);
        assert_eq!(g.payoff(&t, 0), 1.0);
        // Même donne, la BB gagne le board : K au river.
        let kk_wins = g.deal(
            [[c("As"), c("Ah")], [c("Ks"), c("Kh")]],
            [c("2c"), c("7d"), c("9h"), c("Kc"), c("3s")],
        );
        assert_eq!(kk_wins.sb_wins, -1);
        let t = walk(&g, kk_wins, &["raise:2", "call", "jam", "call"]);
        assert_eq!(g.payoff(&t, 0), -10.0);
        // Passe postflop : la SB perd ce qu'elle a engagé.
        let t = walk(&g, deal, &["raise:2", "call", "bet:2", "fold"]);
        assert_eq!(g.payoff(&t, 0), -2.0);
    }

    /// Bucketer de test : 4 buckets par street, d'après le rang de la carte haute et la street.
    struct FourBuckets;

    impl Bucketer for FourBuckets {
        fn id(&self) -> &str {
            "four"
        }

        fn n_buckets(&self, street: Street) -> u16 {
            if street == Street::Preflop { 169 } else { 4 }
        }

        fn bucket(&self, street: Street, hole: [Card; 2], board: &[Card]) -> u16 {
            if street == Street::Preflop {
                return class_index(hole[0], hole[1]) as u16;
            }
            ((hole[0].rank().max(hole[1].rank()) as usize + board.len()) % 4) as u16
        }
    }

    #[test]
    fn postflop_info_is_current_bucket_only() {
        let g = PreflopGame::new(10.0, &TreeConfig::v1(), Arc::new(FourBuckets));
        let base = aa_vs_kk(&g);
        // Deux donnes qui ne diffèrent que par la classe préflop et le bucket du flop.
        let mut other = base.clone();
        other.class[1] = class_from_label("72o").unwrap();
        other.buckets[1][0] = (base.buckets[1][0] + 1) % 4;
        let to_turn = ["limp", "check", "check", "check"];
        let (a, b) = (
            walk(&g, base.clone(), &to_turn),
            walk(&g, other.clone(), &to_turn),
        );
        assert_eq!(g.node_type(&a), NodeType::Player(1));
        assert_eq!(
            g.infoset(&a),
            g.infoset(&b),
            "turn : même ensemble d'information"
        );
        // Au flop et au préflop, la BB les distingue.
        let (a, b) = (
            walk(&g, base.clone(), &["limp", "check"]),
            walk(&g, other.clone(), &["limp", "check"]),
        );
        assert_ne!(g.infoset(&a), g.infoset(&b), "flop : buckets différents");
        let (a, b) = (
            walk(&g, base.clone(), &["limp"]),
            walk(&g, other, &["limp"]),
        );
        assert_ne!(
            g.infoset(&a),
            g.infoset(&b),
            "préflop : classes différentes"
        );
        // Un autre bucket de turn change l'ensemble d'information à la turn.
        let mut third = base.clone();
        third.buckets[1][1] = (base.buckets[1][1] + 1) % 4;
        assert_ne!(
            g.infoset(&walk(&g, base, &to_turn)),
            g.infoset(&walk(&g, third, &to_turn))
        );
    }

    #[test]
    fn layout_covers_every_infoset() {
        for s in [5.0, 20.0, 100.0] {
            let g = PreflopGame::new(s, &TreeConfig::v1(), Arc::new(FourBuckets));
            let l = g.layout();
            // Un bloc par nombre d'actions ; mémoire égale à l'estimation de la tâche 6.
            let mut ks: Vec<u8> = l.blocks().iter().map(|b| b.n_actions).collect();
            ks.dedup();
            assert_eq!(ks.len(), l.blocks().len());
            assert_eq!(
                AtomicTables::memory_bytes(l),
                g.tree.memory_bytes([4, 4, 4])
            );
            // Chaque (nœud, classe ou bucket) a son ensemble, distinct de tous les autres, avec
            // le bon nombre d'actions.
            let mut seen = vec![false; l.num_infosets()];
            for (i, n) in g.tree.nodes.iter().enumerate() {
                if let PfNode::Decision { actions, .. } = n {
                    for class in 0..169 {
                        let x = g.pre_infoset(i, class);
                        assert!(!seen[x]);
                        seen[x] = true;
                        assert_eq!(l.range(x).len(), actions.len());
                    }
                }
            }
            for (e, entry) in g.tree.entries.iter().enumerate() {
                for (i, n) in entry.nodes.iter().enumerate() {
                    if let PostNode::Decision { actions, .. } = n {
                        for b in 0..4 {
                            let x = g.post_infoset(e, i, b);
                            assert!(!seen[x]);
                            seen[x] = true;
                            assert_eq!(l.range(x).len(), actions.len());
                        }
                    }
                }
            }
            assert!(seen.iter().all(|&x| x));
        }
    }

    #[test]
    fn sampled_deals_are_valid() {
        let g = PreflopGame::new(10.0, &TreeConfig::v1(), trivial());
        let mut rng = Rng::seeded(3);
        let mut class_seen = [false; 169];
        for _ in 0..20_000 {
            let s = g.sample_chance(&g.root(), &mut rng);
            assert_eq!(s.at, At::Pre(0));
            let d = s.deal();
            let all: Vec<Card> = d.hole.iter().flatten().chain(&d.board).copied().collect();
            assert_eq!(card_mask(&all).count_ones(), 9, "cartes distinctes");
            assert_eq!(d.class[0], class_index(d.hole[0][0], d.hole[0][1]));
            class_seen[d.class[0]] = true;
            let sb = eval_mask(card_mask(&d.board) | card_mask(&d.hole[0]));
            let bb = eval_mask(card_mask(&d.board) | card_mask(&d.hole[1]));
            assert_eq!(d.sb_wins, sb.cmp(&bb) as i8);
        }
        assert!(class_seen.iter().all(|&x| x));
    }

    #[test]
    fn checkpoint_needs_the_same_game() {
        // jam_fold à 5 et 10 bb : même disposition, empreintes différentes.
        let (g5, g10) = (
            PreflopGame::new(5.0, &TreeConfig::jam_fold(), trivial()),
            PreflopGame::new(10.0, &TreeConfig::jam_fold(), trivial()),
        );
        assert_eq!(g5.layout(), g10.layout());
        assert_ne!(g5.fingerprint(), g10.fingerprint());
        let dir = std::env::temp_dir().join(format!("pf-game-ck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("g.ck");
        let opts = MccfrOptions {
            threads: 1,
            seed: 1,
            linear: true,
        };
        let mut m = Mccfr::new(&g5, opts);
        m.run(100, &AtomicBool::new(false));
        m.save_checkpoint(&path).unwrap();
        assert!(Mccfr::load_checkpoint(&g5, opts, &path).is_ok());
        let err = Mccfr::load_checkpoint(&g10, opts, &path)
            .err()
            .expect("refus attendu");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
