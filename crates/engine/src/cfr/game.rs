//! Jeu générique à N sièges (2 ou 3) : le noyau ne voit que des nœuds, des sièges, des indices
//! d'ensembles d'information et des gains par siège.

use super::rng::Rng;
use std::ops::Range;

/// Nombre maximal de sièges.
pub const MAX_SEATS: usize = 3;

/// Nature d'un nœud.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeType {
    Terminal,
    Chance,
    /// Le siège qui parle.
    Player(usize),
}

/// Jeu à information imparfaite et rappel parfait. Les états sont des valeurs (`next` en rend un
/// nouveau) ; `infoset` rend un indice dense dans `0..layout().num_infosets()`, le même pour tous
/// les états qu'un siège ne distingue pas.
pub trait Game: Sync {
    type State: Clone + Send;

    /// 2 ou 3.
    fn num_players(&self) -> usize;
    fn root(&self) -> Self::State;
    fn node_type(&self, s: &Self::State) -> NodeType;
    /// Gain net du siège à un nœud terminal.
    fn payoff(&self, s: &Self::State, seat: usize) -> f64;
    /// Toutes les issues d'un nœud de hasard, avec leurs probabilités (somme 1).
    fn chance_outcomes(&self, s: &Self::State) -> Vec<(Self::State, f64)>;
    /// Une issue tirée selon les probabilités de `chance_outcomes` (par défaut : en les
    /// énumérant ; un jeu à grand nombre d'issues tire directement).
    fn sample_chance(&self, s: &Self::State, rng: &mut Rng) -> Self::State {
        let mut outcomes = self.chance_outcomes(s);
        let weights: Vec<f64> = outcomes.iter().map(|(_, p)| *p).collect();
        outcomes.swap_remove(rng.pick(&weights)).0
    }
    /// Nombre d'actions au nœud d'un siège (égal à celui de son ensemble d'information).
    fn num_actions(&self, s: &Self::State) -> usize;
    fn next(&self, s: &Self::State, action: usize) -> Self::State;
    fn infoset(&self, s: &Self::State) -> usize;
    fn layout(&self) -> &InfosetLayout;
}

/// Disposition des tables : l'ensemble `i` a `n_actions[i]` actions, rangées à partir de
/// `offsets[i]` dans toute table indexée par (ensemble, action).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfosetLayout {
    pub n_actions: Vec<u8>,
    pub offsets: Vec<u64>,
}

impl InfosetLayout {
    /// Calcule les décalages. Chaque ensemble a au moins une action.
    pub fn new(n_actions: Vec<u8>) -> Self {
        assert!(n_actions.iter().all(|&k| k > 0), "ensemble sans action");
        let mut offsets = Vec::with_capacity(n_actions.len());
        let mut at = 0u64;
        for &k in &n_actions {
            offsets.push(at);
            at += u64::from(k);
        }
        InfosetLayout { n_actions, offsets }
    }

    pub fn num_infosets(&self) -> usize {
        self.n_actions.len()
    }

    /// Longueur d'une table indexée par (ensemble, action).
    pub fn table_len(&self) -> usize {
        match (self.offsets.last(), self.n_actions.last()) {
            (Some(&o), Some(&k)) => (o + u64::from(k)) as usize,
            _ => 0,
        }
    }

    /// Plage des actions de l'ensemble `i` dans une table.
    pub fn range(&self, i: usize) -> Range<usize> {
        let start = self.offsets[i] as usize;
        start..start + self.n_actions[i] as usize
    }
}

/// Stratégie (probabilités d'action), indexée comme les tables de la disposition du jeu.
#[derive(Clone, Debug, PartialEq)]
pub struct Strategy {
    pub probs: Vec<f64>,
}

impl Strategy {
    /// Toutes les actions équiprobables.
    pub fn uniform(layout: &InfosetLayout) -> Self {
        let mut probs = vec![0.0; layout.table_len()];
        for i in 0..layout.num_infosets() {
            let r = layout.range(i);
            let p = 1.0 / r.len() as f64;
            probs[r].fill(p);
        }
        Strategy { probs }
    }

    /// Probabilités des actions de l'ensemble `i`.
    pub fn infoset<'a>(&'a self, layout: &InfosetLayout, i: usize) -> &'a [f64] {
        &self.probs[layout.range(i)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_offsets() {
        let l = InfosetLayout::new(vec![2, 3, 1]);
        assert_eq!(l.offsets, [0, 2, 5]);
        assert_eq!(l.num_infosets(), 3);
        assert_eq!(l.table_len(), 6);
        assert_eq!(l.range(1), 2..5);
        let s = Strategy::uniform(&l);
        assert_eq!(s.infoset(&l, 0), [0.5, 0.5]);
        assert_eq!(s.infoset(&l, 2), [1.0]);
        assert_eq!(InfosetLayout::new(Vec::new()).table_len(), 0);
    }
}
