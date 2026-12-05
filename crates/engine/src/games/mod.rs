//! Jeux jouets du noyau CFR (spec § 13.3, § 13.4) : Kuhn à 2 et 3 joueurs, Leduc, river
//! analytique.

pub mod kuhn;
pub mod leduc;
pub mod river_toy;

pub use kuhn::Kuhn;
pub use leduc::Leduc;
pub use river_toy::RiverToy;

use crate::cfr::{Game, InfosetLayout, NodeType};
use std::collections::HashMap;

/// Indices denses des ensembles d'information d'un petit jeu : clé (propre au jeu) → indice, dans
/// l'ordre de découverte d'un parcours en profondeur de tout l'arbre.
#[derive(Debug, Default)]
pub(crate) struct InfosetIndex {
    map: HashMap<u64, usize>,
    layout: InfosetLayout,
}

impl InfosetIndex {
    /// Parcourt tout l'arbre de `g` sans appeler `infoset` ni `layout`.
    pub(crate) fn build<G: Game>(g: &G, key: impl Fn(&G::State) -> u64) -> Self {
        let mut map = HashMap::new();
        let mut n_actions = Vec::new();
        let mut stack = vec![g.root()];
        while let Some(s) = stack.pop() {
            match g.node_type(&s) {
                NodeType::Terminal => {}
                NodeType::Chance => stack.extend(g.chance_outcomes(&s).into_iter().map(|(c, _)| c)),
                NodeType::Player(_) => {
                    let k = g.num_actions(&s);
                    let i = *map.entry(key(&s)).or_insert(n_actions.len());
                    if i == n_actions.len() {
                        n_actions.push(u8::try_from(k).expect("au plus 255 actions"));
                    }
                    assert_eq!(
                        n_actions[i] as usize, k,
                        "ensemble d'information incohérent"
                    );
                    stack.extend((0..k).rev().map(|a| g.next(&s, a)));
                }
            }
        }
        InfosetIndex {
            map,
            layout: InfosetLayout::from_counts(&n_actions),
        }
    }

    pub(crate) fn get(&self, key: u64) -> usize {
        self.map[&key]
    }

    pub(crate) fn layout(&self) -> &InfosetLayout {
        &self.layout
    }
}
