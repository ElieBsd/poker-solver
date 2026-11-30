//! Moteur de poker : cartes, classes de mains, (plus tard) solveur et évaluateur.

pub mod cards;
pub mod classes;
#[cfg(feature = "solver")]
pub mod equity;
