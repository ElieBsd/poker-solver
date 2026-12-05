//! River analytique (spec § 13.4) : pot 1 (chaque siège y a mis 0,5), le siège 0 (BB, hors de
//! position) a une main imbattable ou une main sans valeur, avec probabilités égales ; le siège 1
//! (SB) a une main qui bat la main sans valeur et perd contre l'imbattable. Le siège 0 parle
//! (action 0) ou mise `bet` (action 1, à tapis : pas de relance) ; après une parole, abattage ;
//! face à la mise, le siège 1 se couche (action 0) ou paie (action 1).
//! Équilibre : bluff avec une part `b / (1 + b)` des mains sans valeur, paiement `1 / (1 + b)`.

use crate::cfr::{Game, InfosetLayout, NodeType, Strategy};
use std::sync::OnceLock;

/// Taille de la mise, en fraction du pot.
#[derive(Clone, Copy, Debug)]
pub struct RiverToy {
    pub bet: f64,
}

/// Main du siège 0 (`None` avant le tirage) et actions : 0 rien, 1 parole, 2 mise, 3 mise puis
/// abandon, 4 mise payée.
#[derive(Clone, Debug)]
pub struct RiverToyState {
    nuts: Option<bool>,
    line: u8,
}

impl RiverToy {
    /// Ensembles d'information : siège 0 avec l'imbattable, siège 0 sans valeur, siège 1 face à
    /// la mise.
    pub const NUTS: usize = 0;
    pub const AIR: usize = 1;
    pub const FACING_BET: usize = 2;

    /// Part des mains sans valeur qui misent.
    pub fn bluff_frequency(&self, s: &Strategy) -> f64 {
        s.infoset(self.layout(), Self::AIR)[1]
    }

    /// Fréquence de paiement du siège 1 face à la mise.
    pub fn call_frequency(&self, s: &Strategy) -> f64 {
        s.infoset(self.layout(), Self::FACING_BET)[1]
    }
}

impl Game for RiverToy {
    type State = RiverToyState;

    fn num_players(&self) -> usize {
        2
    }

    fn root(&self) -> RiverToyState {
        RiverToyState {
            nuts: None,
            line: 0,
        }
    }

    fn node_type(&self, s: &RiverToyState) -> NodeType {
        match (s.nuts, s.line) {
            (None, _) => NodeType::Chance,
            (Some(_), 0) => NodeType::Player(0),
            (Some(_), 2) => NodeType::Player(1),
            _ => NodeType::Terminal,
        }
    }

    fn payoff(&self, s: &RiverToyState, seat: usize) -> f64 {
        let nuts = s.nuts.expect("main tirée");
        let gain0 = match s.line {
            1 if nuts => 0.5,
            1 => -0.5,
            3 => 0.5,
            4 if nuts => 0.5 + self.bet,
            4 => -(0.5 + self.bet),
            _ => panic!("gain demandé hors d'un nœud terminal"),
        };
        if seat == 0 { gain0 } else { -gain0 }
    }

    fn chance_outcomes(&self, _s: &RiverToyState) -> Vec<(RiverToyState, f64)> {
        [true, false]
            .into_iter()
            .map(|nuts| {
                let s = RiverToyState {
                    nuts: Some(nuts),
                    line: 0,
                };
                (s, 0.5)
            })
            .collect()
    }

    fn num_actions(&self, _s: &RiverToyState) -> usize {
        2
    }

    fn next(&self, s: &RiverToyState, action: usize) -> RiverToyState {
        let line = match (s.line, action) {
            (0, 0) => 1,
            (0, _) => 2,
            (_, 0) => 3,
            _ => 4,
        };
        RiverToyState { line, ..s.clone() }
    }

    fn infoset(&self, s: &RiverToyState) -> usize {
        match (s.line, s.nuts) {
            (0, Some(true)) => Self::NUTS,
            (0, Some(false)) => Self::AIR,
            (2, Some(_)) => Self::FACING_BET,
            _ => unreachable!("ensemble d'information demandé hors d'un nœud de joueur"),
        }
    }

    fn layout(&self) -> &InfosetLayout {
        static LAYOUT: OnceLock<InfosetLayout> = OnceLock::new();
        LAYOUT.get_or_init(|| InfosetLayout::from_counts(&[2; 3]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfr::{Rng, Variant, exploitability, solve_full};

    #[test]
    fn sampled_chance_follows_probabilities() {
        // Tirage par défaut du trait (énumération des issues) : moitié d'imbattables.
        let g = RiverToy { bet: 1.0 };
        let mut rng = Rng::seeded(3);
        let nuts = (0..20_000)
            .filter(|_| g.sample_chance(&g.root(), &mut rng).nuts == Some(true))
            .count();
        assert!((9_700..10_300).contains(&nuts), "{nuts}");
    }

    #[test]
    fn river_toy_dcfr() {
        // Spec § 13.4 : b, part de bluff des mains sans valeur, paiement de la SB.
        let table = [
            (0.33, 0.248120, 0.751880),
            (0.5, 0.333333, 0.666667),
            (1.0, 0.500000, 0.500000),
            (2.0, 0.666667, 0.333333),
        ];
        for (bet, bluff, call) in table {
            let g = RiverToy { bet };
            let s = solve_full(&g, Variant::DCFR_DEFAULT, 10_000);
            let (got_bluff, got_call) = (g.bluff_frequency(&s), g.call_frequency(&s));
            let e = exploitability(&g, &s);
            assert!(
                (got_bluff - bluff).abs() <= 0.01,
                "b = {bet} : bluff {got_bluff}"
            );
            assert!(
                (got_call - call).abs() <= 0.01,
                "b = {bet} : call {got_call}"
            );
            assert!(e <= 1e-4, "b = {bet} : exploitabilité {e}");
            // L'imbattable mise toujours.
            assert!(s.infoset(g.layout(), RiverToy::NUTS)[1] > 0.999);
        }
    }
}
