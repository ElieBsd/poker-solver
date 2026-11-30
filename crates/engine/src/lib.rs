//! Moteur de poker : cartes, classes de mains, équités préflop, solveur tapis/passe (feature
//! `solver`), moteur de règles d'une main (plus tard : notation).

pub mod cards;
pub mod classes;
#[cfg(feature = "solver")]
pub mod equity;
#[cfg(feature = "solver")]
pub mod pushfold;
pub mod rules;
