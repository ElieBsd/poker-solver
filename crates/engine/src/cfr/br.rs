//! Valeurs d'une stratégie, meilleure réponse, exploitabilité et gains de déviation.

use super::game::{Game, MAX_SEATS, NodeType, Strategy};

/// Gain espéré de chaque siège quand tous jouent `s`.
pub fn expected_values<G: Game>(g: &G, s: &Strategy) -> Vec<f64> {
    let n = g.num_players();
    value(g, s, &g.root())[..n].to_vec()
}

fn value<G: Game>(g: &G, s: &Strategy, h: &G::State) -> [f64; MAX_SEATS] {
    let mut v = [0.0; MAX_SEATS];
    match g.node_type(h) {
        NodeType::Terminal => {
            for (q, x) in v.iter_mut().enumerate().take(g.num_players()) {
                *x = g.payoff(h, q);
            }
        }
        NodeType::Chance => {
            for (child, p) in g.chance_outcomes(h) {
                for (x, y) in v.iter_mut().zip(value(g, s, &child)) {
                    *x += p * y;
                }
            }
        }
        NodeType::Player(_) => {
            let probs = s.infoset(g.layout(), g.infoset(h));
            for (a, &pa) in probs.iter().enumerate() {
                if pa > 0.0 {
                    for (x, y) in v.iter_mut().zip(value(g, s, &g.next(h, a))) {
                        *x += pa * y;
                    }
                }
            }
        }
    }
    v
}

/// Gain du siège `seat` s'il joue sa meilleure réponse contre `s` (les autres sièges jouent `s`).
///
/// Rappel parfait supposé : on relève d'abord, pour chaque ensemble d'information du siège, ses
/// histoires et leur poids (hasard × stratégies des autres sièges) ; l'action d'un ensemble est
/// celle qui maximise la somme pondérée des valeurs de ses histoires, les ensembles plus profonds
/// jouant déjà leur meilleure réponse. Le choix de chaque ensemble est mémoïsé.
pub fn best_response_value<G: Game>(g: &G, s: &Strategy, seat: usize) -> f64 {
    assert!(seat < g.num_players(), "siège {seat} hors du jeu");
    let mut br = BestResponse {
        game: g,
        strategy: s,
        seat,
        histories: vec![Vec::new(); g.layout().num_infosets()],
        choice: vec![None; g.layout().num_infosets()],
    };
    let root = g.root();
    br.collect(&root, 1.0);
    br.value(&root)
}

struct BestResponse<'a, G: Game> {
    game: &'a G,
    strategy: &'a Strategy,
    seat: usize,
    /// Histoires de chaque ensemble du siège, avec leur poids (hasard × autres sièges).
    histories: Vec<Vec<(G::State, f64)>>,
    choice: Vec<Option<usize>>,
}

impl<G: Game> BestResponse<'_, G> {
    fn collect(&mut self, h: &G::State, weight: f64) {
        let g = self.game;
        match g.node_type(h) {
            NodeType::Terminal => {}
            NodeType::Chance => {
                for (child, p) in g.chance_outcomes(h) {
                    self.collect(&child, weight * p);
                }
            }
            NodeType::Player(p) if p == self.seat => {
                self.histories[g.infoset(h)].push((h.clone(), weight));
                for a in 0..g.num_actions(h) {
                    self.collect(&g.next(h, a), weight);
                }
            }
            NodeType::Player(_) => {
                let probs = self.strategy.infoset(g.layout(), g.infoset(h));
                for (a, &pa) in probs.iter().enumerate() {
                    if pa > 0.0 {
                        self.collect(&g.next(h, a), weight * pa);
                    }
                }
            }
        }
    }

    /// Valeur de `h` pour le siège, qui joue sa meilleure réponse.
    fn value(&mut self, h: &G::State) -> f64 {
        let g = self.game;
        match g.node_type(h) {
            NodeType::Terminal => g.payoff(h, self.seat),
            NodeType::Chance => g
                .chance_outcomes(h)
                .iter()
                .map(|(child, p)| p * self.value(child))
                .sum(),
            NodeType::Player(p) if p == self.seat => {
                let a = self.best_action(g.infoset(h), g.num_actions(h));
                self.value(&g.next(h, a))
            }
            NodeType::Player(_) => {
                let layout = g.layout();
                let i = g.infoset(h);
                let mut v = 0.0;
                for a in 0..g.num_actions(h) {
                    let pa = self.strategy.infoset(layout, i)[a];
                    if pa > 0.0 {
                        v += pa * self.value(&g.next(h, a));
                    }
                }
                v
            }
        }
    }

    /// Meilleure action de l'ensemble `i` (la première en cas d'égalité ; 0 si aucune histoire
    /// n'est atteinte par les autres sièges).
    fn best_action(&mut self, i: usize, n_actions: usize) -> usize {
        if let Some(a) = self.choice[i] {
            return a;
        }
        // Rappel parfait : l'ensemble `i` ne réapparaît pas sous ses propres histoires.
        let histories = std::mem::take(&mut self.histories[i]);
        let mut best = (f64::NEG_INFINITY, 0);
        for a in 0..n_actions {
            let total: f64 = histories
                .iter()
                .map(|(h, w)| w * self.value(&self.game.next(h, a)))
                .sum();
            if total > best.0 {
                best = (total, a);
            }
        }
        self.choice[i] = Some(best.1);
        best.1
    }
}

/// Exploitabilité d'un jeu à 2 sièges : (BR₀ + BR₁) / 2, soit, pour un jeu à somme nulle, la
/// moyenne de ce que chaque siège gagnerait en déviant. À 3 sièges : `deviation_gains`.
pub fn exploitability<G: Game>(g: &G, s: &Strategy) -> f64 {
    assert_eq!(g.num_players(), 2, "exploitabilité définie à 2 sièges");
    (best_response_value(g, s, 0) + best_response_value(g, s, 1)) / 2.0
}

/// Gain de déviation de chaque siège : BR_i − u_i.
pub fn deviation_gains<G: Game>(g: &G, s: &Strategy) -> Vec<f64> {
    let u = expected_values(g, s);
    (0..g.num_players())
        .map(|q| best_response_value(g, s, q) - u[q])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::{Kuhn, Leduc, RiverToy};

    /// Stratégie de la river analytique : mise de l'imbattable, bluff, paiement.
    fn river(g: &RiverToy, nuts_bet: f64, bluff: f64, call: f64) -> Strategy {
        let mut s = Strategy::uniform(crate::cfr::Game::layout(g));
        s.probs[..6].copy_from_slice(&[
            1.0 - nuts_bet,
            nuts_bet,
            1.0 - bluff,
            bluff,
            1.0 - call,
            call,
        ]);
        s
    }

    #[test]
    fn analytic_best_responses() {
        let g = RiverToy { bet: 1.0 };
        // Le siège 0 ne mise jamais, le siège 1 se couche toujours : u = 0 pour les deux. Le
        // siège 0 gagne 0,5 en misant tout ; le siège 1 n'a aucune décision atteinte.
        let s = river(&g, 0.0, 0.0, 0.0);
        assert_eq!(expected_values(&g, &s), [0.0, 0.0]);
        assert!((best_response_value(&g, &s, 0) - 0.5).abs() < 1e-12);
        assert!(best_response_value(&g, &s, 1).abs() < 1e-12);
        assert!((exploitability(&g, &s) - 0.25).abs() < 1e-12);
        let d = deviation_gains(&g, &s);
        assert!((d[0] - 0.5).abs() < 1e-12 && d[1].abs() < 1e-12, "{d:?}");
        // Le siège 0 mise tout (bluff compris) : le siège 1 paie toujours et gagne
        // ½ (−1,5) + ½ (+1,5) = 0 au lieu de −0,5 en se couchant toujours.
        let s = river(&g, 1.0, 1.0, 0.0);
        assert!((best_response_value(&g, &s, 1) - 0.0).abs() < 1e-12);
        assert!((expected_values(&g, &s)[1] + 0.5).abs() < 1e-12);
        // Équilibre exact (b = 1 : bluff ½, paiement ½) : exploitabilité nulle, valeur du
        // siège 0 = ½ (½ · 0,5 + ½ · 1,5) + ½ (½ · (−0,5) + ½ (½ · 0,5 + ½ · (−1,5))) = 0,25.
        let s = river(&g, 1.0, 0.5, 0.5);
        assert!(exploitability(&g, &s).abs() < 1e-12);
        assert!((expected_values(&g, &s)[0] - 0.25).abs() < 1e-12);
    }

    #[test]
    fn uniform_exploitability_regressions() {
        // Meilleures réponses sur plusieurs niveaux d'enchères. Kuhn 2 : 11/24 (vérifié par force
        // brute) ; Leduc : 2,373611 = NashConv 4,747222 / 2 d'OpenSpiel.
        let g = Kuhn::new(2);
        let e = exploitability(&g, &Strategy::uniform(g.layout()));
        assert!((e - 11.0 / 24.0).abs() <= 1e-9, "Kuhn 2 : {e}");
        let g = Leduc;
        let e = exploitability(&g, &Strategy::uniform(g.layout()));
        assert!((e - 2.373611).abs() <= 1e-6, "Leduc : {e}");
    }
}
