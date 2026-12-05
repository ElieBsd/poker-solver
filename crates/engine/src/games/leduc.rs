//! Poker de Leduc : 6 cartes (J, J, Q, Q, K, K), ante 1, une carte privée chacun, un tour
//! d'enchères (mise 2), une carte commune, un second tour (mise 4) ; au plus 2 mises ou relances
//! par tour (la mise compte), le siège 0 parle en premier à chaque tour. Sans mise à payer :
//! parole (0) ou mise (1) ; face à une mise : se coucher (0), payer (1) ou relancer (2, s'il
//! reste une relance). Abattage : une paire avec la carte commune gagne, sinon la plus haute
//! carte ; à égalité, partage.

use super::InfosetIndex;
use crate::cfr::{Game, InfosetLayout, NodeType};
use std::sync::OnceLock;

/// Le jeu de Leduc (règles fixes).
#[derive(Clone, Copy, Debug, Default)]
pub struct Leduc;

/// Une carte n'est connue que par son rang (`id / 2`).
const NO_CARD: u8 = u8::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    DealPrivate,
    Bet,
    DealPublic,
    /// Le siège qui s'est couché.
    Folded(u8),
    Showdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Fold,
    /// Parole ou paiement.
    Call,
    /// Mise ou relance.
    Raise,
}

/// État d'une donne : cartes (identifiants 0 à 5), tour, actions de chaque tour (2 bits par
/// action, codes 1 à 3) et mises totales (ante comprise).
#[derive(Clone, Debug)]
pub struct LeducState {
    private: [u8; 2],
    public: u8,
    phase: Phase,
    round: u8,
    hist: [u16; 2],
    acted: [u8; 2],
    raises: u8,
    contrib: [u32; 2],
}

const OPEN: [Act; 2] = [Act::Call, Act::Raise];
const FACING: [Act; 3] = [Act::Fold, Act::Call, Act::Raise];
const FACING_CAPPED: [Act; 2] = [Act::Fold, Act::Call];

fn index() -> &'static InfosetIndex {
    static INDEX: OnceLock<InfosetIndex> = OnceLock::new();
    INDEX.get_or_init(|| InfosetIndex::build(&Leduc, key))
}

/// Clé d'ensemble d'information : siège, rang de sa carte, rang de la carte commune (0 si pas
/// encore tirée), actions des deux tours.
fn key(s: &LeducState) -> u64 {
    let p = to_act(s);
    let public = if s.public == NO_CARD {
        0
    } else {
        1 + s.public / 2
    };
    p as u64
        | u64::from(s.private[p] / 2) << 2
        | u64::from(public) << 4
        | u64::from(s.hist[0]) << 8
        | u64::from(s.hist[1]) << 24
}

fn to_act(s: &LeducState) -> usize {
    s.acted[s.round as usize] as usize % 2
}

fn actions(s: &LeducState) -> &'static [Act] {
    if s.contrib[0] == s.contrib[1] {
        &OPEN
    } else if s.raises < 2 {
        &FACING
    } else {
        &FACING_CAPPED
    }
}

/// Force à l'abattage : paire avec la carte commune, sinon rang de la carte.
fn strength(card: u8, public: u8) -> u8 {
    if card / 2 == public / 2 {
        10 + card / 2
    } else {
        card / 2
    }
}

impl Game for Leduc {
    type State = LeducState;

    fn num_players(&self) -> usize {
        2
    }

    fn root(&self) -> LeducState {
        LeducState {
            private: [NO_CARD; 2],
            public: NO_CARD,
            phase: Phase::DealPrivate,
            round: 0,
            hist: [0; 2],
            acted: [0; 2],
            raises: 0,
            contrib: [1, 1],
        }
    }

    fn node_type(&self, s: &LeducState) -> NodeType {
        match s.phase {
            Phase::DealPrivate | Phase::DealPublic => NodeType::Chance,
            Phase::Bet => NodeType::Player(to_act(s)),
            Phase::Folded(_) | Phase::Showdown => NodeType::Terminal,
        }
    }

    fn payoff(&self, s: &LeducState, seat: usize) -> f64 {
        let other = 1 - seat;
        match s.phase {
            Phase::Folded(f) if f as usize == seat => -(s.contrib[seat] as f64),
            Phase::Folded(_) => s.contrib[other] as f64,
            Phase::Showdown => {
                let (mine, theirs) = (
                    strength(s.private[seat], s.public),
                    strength(s.private[other], s.public),
                );
                match mine.cmp(&theirs) {
                    std::cmp::Ordering::Greater => s.contrib[other] as f64,
                    std::cmp::Ordering::Less => -(s.contrib[seat] as f64),
                    std::cmp::Ordering::Equal => 0.0,
                }
            }
            _ => panic!("gain demandé hors d'un nœud terminal"),
        }
    }

    fn chance_outcomes(&self, s: &LeducState) -> Vec<(LeducState, f64)> {
        let mut out = Vec::new();
        match s.phase {
            Phase::DealPrivate => {
                for a in 0..6 {
                    for b in (0..6).filter(|&b| b != a) {
                        let mut t = s.clone();
                        t.private = [a, b];
                        t.phase = Phase::Bet;
                        out.push((t, 1.0 / 30.0));
                    }
                }
            }
            Phase::DealPublic => {
                for c in (0..6).filter(|c| !s.private.contains(c)) {
                    let mut t = s.clone();
                    t.public = c;
                    t.phase = Phase::Bet;
                    out.push((t, 0.25));
                }
            }
            _ => panic!("issues de hasard demandées hors d'un nœud de hasard"),
        }
        out
    }

    fn num_actions(&self, s: &LeducState) -> usize {
        actions(s).len()
    }

    fn next(&self, s: &LeducState, action: usize) -> LeducState {
        let act = actions(s)[action];
        let p = to_act(s);
        let r = s.round as usize;
        let mut t = s.clone();
        t.hist[r] = t.hist[r] << 2 | (act as u16 + 1);
        t.acted[r] += 1;
        match act {
            Act::Fold => t.phase = Phase::Folded(p as u8),
            Act::Raise => {
                t.contrib[p] = t.contrib[1 - p] + if r == 0 { 2 } else { 4 };
                t.raises += 1;
            }
            Act::Call => {
                t.contrib[p] = t.contrib[1 - p];
                // Seule la parole du premier à parler ne clôt pas le tour.
                if s.acted[r] > 0 {
                    if r == 0 {
                        t.phase = Phase::DealPublic;
                        t.round = 1;
                        t.raises = 0;
                    } else {
                        t.phase = Phase::Showdown;
                    }
                }
            }
        }
        t
    }

    fn infoset(&self, s: &LeducState) -> usize {
        index().get(key(s))
    }

    fn layout(&self) -> &InfosetLayout {
        index().layout()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfr::{Variant, expected_values, exploitability, solve_full};

    fn play(private: [u8; 2], public: u8, actions: &[usize]) -> LeducState {
        let g = Leduc;
        let mut s = g.root();
        s.private = private;
        s.phase = Phase::Bet;
        for &a in actions {
            if s.phase == Phase::DealPublic {
                s.public = public;
                s.phase = Phase::Bet;
            }
            assert!(matches!(g.node_type(&s), NodeType::Player(_)), "{s:?}");
            s = g.next(&s, a);
        }
        s
    }

    #[test]
    fn rules_and_layout() {
        let g = Leduc;
        // Clés par rang : 6 histoires × 3 rangs au premier tour, 5 fins de premier tour × 9
        // (rang privé, rang commun) × 6 histoires au second (936 si l'on distinguait les deux
        // cartes de même rang, comme OpenSpiel).
        assert_eq!(g.layout().num_infosets(), 288);
        assert_eq!(g.chance_outcomes(&g.root()).len(), 30);
        // Cartes : 0, 1 = J ; 2, 3 = Q ; 4, 5 = K.
        // Mise 2, relance, paiement (5 chacun), puis parole, mise 4, relance, paiement (13
        // chacun) ; Q du siège 0 fait une paire avec la carte commune.
        let s = play([2, 4], 3, &[1, 2, 1, 0, 1, 2, 1]);
        assert_eq!(g.node_type(&s), NodeType::Terminal);
        assert_eq!((g.payoff(&s, 0), g.payoff(&s, 1)), (13.0, -13.0));
        // Deux relances au plus par tour : face à la seconde, se coucher ou payer.
        let s = play([2, 4], 3, &[1, 2]);
        assert_eq!(g.num_actions(&s), 2);
        // Abandon face à la mise du premier tour.
        let s = play([0, 4], 3, &[1, 0]);
        assert_eq!((g.payoff(&s, 0), g.payoff(&s, 1)), (1.0, -1.0));
        // Parole partout, même rang : partage.
        let s = play([0, 1], 4, &[0, 0, 0, 0]);
        assert_eq!((g.payoff(&s, 0), g.payoff(&s, 1)), (0.0, 0.0));
        // Sans paire, la plus haute carte gagne.
        let s = play([0, 4], 2, &[0, 0, 0, 0]);
        assert_eq!((g.payoff(&s, 0), g.payoff(&s, 1)), (-1.0, 1.0));
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn leduc_dcfr() {
        let g = Leduc;
        let s = solve_full(&g, Variant::DCFR_DEFAULT, 2_000);
        let u = expected_values(&g, &s);
        assert!((u[0] + 0.085606424078).abs() <= 1e-3, "u₁ = {}", u[0]);
        let e = exploitability(&g, &s);
        assert!(e < 1e-3, "exploitabilité {e}");
    }
}
