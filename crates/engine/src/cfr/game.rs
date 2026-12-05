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
    /// Empreinte du jeu, écrite dans les points de contrôle du MCCFR : une reprise exige la même.
    /// Deux jeux de même disposition mais de règles différentes (autre profondeur, autre
    /// abstraction…) doivent avoir des empreintes différentes. Vide par défaut.
    fn fingerprint(&self) -> String {
        String::new()
    }
}

/// Disposition des tables, par blocs : un bloc est une suite d'ensembles d'information
/// consécutifs qui ont tous le même nombre d'actions. L'ensemble `i` d'un bloc a ses actions
/// rangées à partir de `offset + (i − first_infoset) × n_actions` dans toute table indexée par
/// (ensemble, action). La mémoire est proportionnelle au nombre de blocs, pas d'ensembles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfosetLayout {
    blocks: Vec<Block>,
}

/// Bloc d'ensembles consécutifs de même nombre d'actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub first_infoset: u64,
    pub count: u64,
    pub n_actions: u8,
    /// Début du bloc dans une table indexée par (ensemble, action).
    pub offset: u64,
}

impl Block {
    fn end_infoset(&self) -> u64 {
        self.first_infoset + self.count
    }

    fn end_offset(&self) -> u64 {
        self.offset + self.count * u64::from(self.n_actions)
    }
}

impl InfosetLayout {
    /// Ajoute `count` ensembles de `n_actions` actions à la suite des précédents (fusionnés avec
    /// le dernier bloc s'il a le même nombre d'actions). Chaque ensemble a au moins une action.
    pub fn push(&mut self, count: u64, n_actions: u8) {
        assert!(n_actions > 0, "ensemble sans action");
        if count == 0 {
            return;
        }
        match self.blocks.last_mut() {
            Some(b) if b.n_actions == n_actions => b.count += count,
            last => {
                let (first_infoset, offset) =
                    last.map_or((0, 0), |b| (b.end_infoset(), b.end_offset()));
                self.blocks.push(Block {
                    first_infoset,
                    count,
                    n_actions,
                    offset,
                });
            }
        }
    }

    /// Disposition d'ensembles dont on donne le nombre d'actions, un par un (petits jeux).
    pub fn from_counts(n_actions: &[u8]) -> Self {
        let mut layout = InfosetLayout::default();
        for &k in n_actions {
            layout.push(1, k);
        }
        layout
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn num_infosets(&self) -> usize {
        self.blocks.last().map_or(0, |b| b.end_infoset() as usize)
    }

    /// Longueur d'une table indexée par (ensemble, action).
    pub fn table_len(&self) -> usize {
        self.blocks.last().map_or(0, |b| b.end_offset() as usize)
    }

    /// Plage des actions de l'ensemble `i` dans une table (recherche dichotomique du bloc).
    pub fn range(&self, i: usize) -> Range<usize> {
        let i = i as u64;
        let b = match self.blocks.as_slice() {
            [b] => b,
            blocks => {
                &blocks[blocks
                    .partition_point(|b| b.first_infoset <= i)
                    .wrapping_sub(1)]
            }
        };
        assert!(
            (b.first_infoset..b.end_infoset()).contains(&i),
            "ensemble {i} hors de la disposition"
        );
        let k = u64::from(b.n_actions);
        let start = (b.offset + (i - b.first_infoset) * k) as usize;
        start..start + k as usize
    }

    /// Plages de tous les ensembles, dans l'ordre des indices (sans recherche).
    pub fn ranges(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        self.blocks.iter().flat_map(|b| {
            let k = b.n_actions as usize;
            (0..b.count as usize).map(move |j| {
                let start = b.offset as usize + j * k;
                start..start + k
            })
        })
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
        for r in layout.ranges() {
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
    fn layout_blocks() {
        let l = InfosetLayout::from_counts(&[2, 3, 1]);
        assert_eq!(l.blocks().len(), 3);
        assert_eq!(l.num_infosets(), 3);
        assert_eq!(l.table_len(), 6);
        assert_eq!(l.range(0), 0..2);
        assert_eq!(l.range(1), 2..5);
        assert_eq!(l.range(2), 5..6);
        let s = Strategy::uniform(&l);
        assert_eq!(s.infoset(&l, 0), [0.5, 0.5]);
        assert_eq!(s.infoset(&l, 2), [1.0]);
        assert_eq!(InfosetLayout::default().table_len(), 0);
        assert_eq!(InfosetLayout::default().num_infosets(), 0);

        // Ensembles consécutifs de même nombre d'actions : un seul bloc.
        let l = InfosetLayout::from_counts(&[2, 2, 3, 3, 3, 2]);
        assert_eq!(
            l.blocks(),
            [
                Block {
                    first_infoset: 0,
                    count: 2,
                    n_actions: 2,
                    offset: 0
                },
                Block {
                    first_infoset: 2,
                    count: 3,
                    n_actions: 3,
                    offset: 4
                },
                Block {
                    first_infoset: 5,
                    count: 1,
                    n_actions: 2,
                    offset: 13
                },
            ]
        );
        let ranges: Vec<_> = l.ranges().collect();
        let by_index: Vec<_> = (0..l.num_infosets()).map(|i| l.range(i)).collect();
        assert_eq!(ranges, by_index);
        assert_eq!(by_index, [0..2, 2..4, 4..7, 7..10, 10..13, 13..15]);

        // Grands blocs : mémoire en O(blocs), indices au-delà de 2³².
        let mut l = InfosetLayout::default();
        l.push(3_000_000_000, 3);
        l.push(0, 7);
        l.push(2_000_000_000, 2);
        l.push(1, 2);
        assert_eq!(l.blocks().len(), 2);
        assert_eq!(l.num_infosets(), 5_000_000_001);
        assert_eq!(l.table_len(), 13_000_000_002);
        assert_eq!(l.range(2_999_999_999), 8_999_999_997..9_000_000_000);
        assert_eq!(l.range(3_000_000_000), 9_000_000_000..9_000_000_002);
        assert_eq!(l.range(5_000_000_000), 13_000_000_000..13_000_000_002);
    }

    #[test]
    #[should_panic(expected = "hors de la disposition")]
    fn layout_rejects_unknown_infoset() {
        InfosetLayout::from_counts(&[2, 3]).range(2);
    }
}
