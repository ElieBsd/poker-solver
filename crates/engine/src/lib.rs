//! Moteur de poker : cartes, classes de mains, équités préflop, solveur tapis/passe, évaluateur
//! 7 cartes, indexeur d'isomorphisme, abstraction en buckets, noyau CFR, jeux jouets et arbre préflop
//! heads-up (feature `solver`), moteur de règles d'une main et notation de saisie (sans feature).

#[cfg(feature = "solver")]
pub mod abstraction;
#[cfg(feature = "solver")]
pub mod analysis;
pub mod cards;
#[cfg(feature = "solver")]
pub mod cfr;
pub mod classes;
#[cfg(feature = "solver")]
pub mod equity;
#[cfg(feature = "solver")]
pub mod eval;
#[cfg(feature = "solver")]
pub mod games;
#[cfg(feature = "solver")]
pub mod iso;
pub mod notation;
#[cfg(feature = "solver")]
pub mod preflop;
#[cfg(feature = "solver")]
pub mod pushfold;
pub mod rules;
#[cfg(feature = "solver")]
pub mod selftest;
