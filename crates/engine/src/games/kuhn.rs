//! Poker de Kuhn à 2 joueurs (cartes J, Q, K) ou 3 joueurs (J, Q, K, A ; règles de Szafron,
//! Gibson et Sturtevant, AAMAS 2013) : ante 1, une carte chacun, un tour d'enchères. Les sièges
//! parlent dans l'ordre 0, 1, …, chacun passe (action 0) ou mise 1 (action 1) ; dès qu'une mise
//! est faite, chaque autre siège à son tour se couche (action 0) ou paie (action 1). Abattage :
//! la plus haute carte parmi ceux qui restent remporte le pot.

use super::InfosetIndex;
use crate::cfr::{Game, InfosetLayout, NodeType};

/// Kuhn à `players` sièges (2 ou 3), `players + 1` cartes.
#[derive(Debug)]
pub struct Kuhn {
    players: usize,
    index: InfosetIndex,
}

/// Cartes distribuées et suite des actions (bit `i` de `bets` : la `i`-ème action est une mise ou
/// un paiement). Le siège qui parle est `len % players`.
#[derive(Clone, Debug)]
pub struct KuhnState {
    cards: [u8; 3],
    dealt: bool,
    len: u8,
    bets: u8,
}

impl Kuhn {
    pub fn new(players: usize) -> Self {
        assert!(players == 2 || players == 3, "Kuhn à 2 ou 3 joueurs");
        let mut g = Kuhn {
            players,
            index: InfosetIndex::default(),
        };
        g.index = InfosetIndex::build(&g, |s| g.key(s));
        g
    }

    /// Clé d'ensemble d'information : carte du siège qui parle et actions publiques.
    fn key(&self, s: &KuhnState) -> u64 {
        let p = s.len as usize % self.players;
        u64::from(s.cards[p]) | u64::from(s.len) << 4 | u64::from(s.bets) << 8
    }

    /// Position de la première mise, s'il y en a une.
    fn first_bet(s: &KuhnState) -> Option<u8> {
        (s.bets != 0).then(|| s.bets.trailing_zeros() as u8)
    }

    /// Mise totale (ante comprise) de `seat`.
    fn contribution(&self, s: &KuhnState, seat: usize) -> f64 {
        let bets = (0..s.len)
            .filter(|&i| i as usize % self.players == seat && s.bets >> i & 1 == 1)
            .count();
        1.0 + bets as f64
    }
}

impl Game for Kuhn {
    type State = KuhnState;

    fn num_players(&self) -> usize {
        self.players
    }

    fn root(&self) -> KuhnState {
        KuhnState {
            cards: [0; 3],
            dealt: false,
            len: 0,
            bets: 0,
        }
    }

    fn node_type(&self, s: &KuhnState) -> NodeType {
        if !s.dealt {
            return NodeType::Chance;
        }
        let n = self.players as u8;
        let over = match Kuhn::first_bet(s) {
            None => s.len == n,
            Some(b) => s.len - b - 1 == n - 1,
        };
        if over {
            NodeType::Terminal
        } else {
            NodeType::Player(s.len as usize % self.players)
        }
    }

    fn payoff(&self, s: &KuhnState, seat: usize) -> f64 {
        let n = self.players;
        // Restent en lice : tous si personne n'a misé, sinon ceux qui ont misé ou payé.
        let in_pot = |q: usize| Kuhn::first_bet(s).is_none() || self.contribution(s, q) > 1.0;
        let winner = (0..n)
            .filter(|&q| in_pot(q))
            .max_by_key(|&q| s.cards[q])
            .expect("au moins un siège en lice");
        let pot: f64 = (0..n).map(|q| self.contribution(s, q)).sum();
        let won = if seat == winner { pot } else { 0.0 };
        won - self.contribution(s, seat)
    }

    fn chance_outcomes(&self, _s: &KuhnState) -> Vec<(KuhnState, f64)> {
        let n = self.players;
        let deck = n as u8 + 1;
        let mut deals = Vec::new();
        for a in 0..deck {
            for b in (0..deck).filter(|&b| b != a) {
                if n == 2 {
                    deals.push([a, b, 0]);
                } else {
                    deals.extend((0..deck).filter(|&c| c != a && c != b).map(|c| [a, b, c]));
                }
            }
        }
        let p = 1.0 / deals.len() as f64;
        deals
            .into_iter()
            .map(|cards| {
                let s = KuhnState {
                    cards,
                    dealt: true,
                    len: 0,
                    bets: 0,
                };
                (s, p)
            })
            .collect()
    }

    fn num_actions(&self, _s: &KuhnState) -> usize {
        2
    }

    fn next(&self, s: &KuhnState, action: usize) -> KuhnState {
        debug_assert!(action < 2);
        let mut t = s.clone();
        t.bets |= (action as u8) << s.len;
        t.len += 1;
        t
    }

    fn infoset(&self, s: &KuhnState) -> usize {
        self.index.get(self.key(s))
    }

    fn layout(&self) -> &InfosetLayout {
        self.index.layout()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfr::{Variant, deviation_gains, expected_values, exploitability, solve_full};

    /// Donne fixée puis suite d'actions.
    fn play(g: &Kuhn, cards: [u8; 3], actions: &[usize]) -> KuhnState {
        let mut s = KuhnState {
            cards,
            dealt: true,
            len: 0,
            bets: 0,
        };
        for &a in actions {
            assert!(matches!(g.node_type(&s), NodeType::Player(_)));
            s = g.next(&s, a);
        }
        s
    }

    #[test]
    fn rules_and_layout() {
        let g2 = Kuhn::new(2);
        assert_eq!(g2.layout().num_infosets(), 12);
        assert_eq!(g2.chance_outcomes(&g2.root()).len(), 6);
        // Cartes 0 = J, 1 = Q, 2 = K. Parole, parole : K gagne l'ante.
        let s = play(&g2, [2, 0, 0], &[0, 0]);
        assert_eq!(g2.node_type(&s), NodeType::Terminal);
        assert_eq!((g2.payoff(&s, 0), g2.payoff(&s, 1)), (1.0, -1.0));
        // Parole, mise, paiement : Q contre K, 2 chacun.
        let s = play(&g2, [1, 2, 0], &[0, 1, 1]);
        assert_eq!((g2.payoff(&s, 0), g2.payoff(&s, 1)), (-2.0, 2.0));
        // Mise, abandon.
        let s = play(&g2, [0, 2, 0], &[1, 0]);
        assert_eq!((g2.payoff(&s, 0), g2.payoff(&s, 1)), (1.0, -1.0));

        let g3 = Kuhn::new(3);
        assert_eq!(g3.layout().num_infosets(), 48);
        assert_eq!(g3.chance_outcomes(&g3.root()).len(), 24);
        // Parole, mise du siège 1, le siège 2 paie, le siège 0 se couche : A (3) du siège 2 gagne.
        let s = play(&g3, [1, 2, 3], &[0, 1, 1, 0]);
        assert_eq!(g3.node_type(&s), NodeType::Terminal);
        let u: Vec<f64> = (0..3).map(|q| g3.payoff(&s, q)).collect();
        assert_eq!(u, [-1.0, -2.0, 3.0]);
        // Trois paroles : la plus haute carte prend les antes.
        let s = play(&g3, [3, 1, 0], &[0, 0, 0]);
        assert_eq!(
            (0..3).map(|q| g3.payoff(&s, q)).collect::<Vec<_>>(),
            [2.0, -1.0, -1.0]
        );
        // Mise du siège 0, deux abandons.
        let s = play(&g3, [0, 1, 3], &[1, 0, 0]);
        assert_eq!(
            (0..3).map(|q| g3.payoff(&s, q)).collect::<Vec<_>>(),
            [2.0, -1.0, -1.0]
        );
    }

    #[test]
    fn kuhn2_cfr_plus() {
        let g = Kuhn::new(2);
        let s = solve_full(&g, Variant::CfrPlus, 10_000);
        let u = expected_values(&g, &s);
        assert!((u[0] + 1.0 / 18.0).abs() <= 1e-3, "u₁ = {}", u[0]);
        let e = exploitability(&g, &s);
        assert!(e < 1e-3, "exploitabilité {e}");
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn kuhn3_cfr() {
        let g = Kuhn::new(3);
        let s = solve_full(&g, Variant::Vanilla, 100_000);
        let u = expected_values(&g, &s);
        let eps = 1e-3;
        assert!((u[1] + 1.0 / 48.0).abs() <= eps, "u₂ = {}", u[1]);
        assert!(
            (-1.0 / 32.0 - eps..=-1.0 / 48.0 + eps).contains(&u[0]),
            "u₁ = {}",
            u[0]
        );
        assert!(
            (1.0 / 24.0 - eps..=5.0 / 96.0 + eps).contains(&u[2]),
            "u₃ = {}",
            u[2]
        );
        let gains = deviation_gains(&g, &s);
        assert!(
            gains.iter().all(|&d| d < 1e-3),
            "gains de déviation {gains:?}"
        );
    }
}
