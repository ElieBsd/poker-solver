//! Moteur de poker : cartes, classes de mains, équités préflop, solveur tapis/passe
//! (plus tard : règles, notation).

pub mod cards;
pub mod classes;
#[cfg(feature = "solver")]
pub mod equity;
#[cfg(feature = "solver")]
pub mod pushfold;
