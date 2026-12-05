//! Noyau CFR générique par sièges (spec § 7.1, § 7.2) : trait de jeu, CFR en parcours complet
//! (vanilla, CFR+, DCFR), MCCFR à échantillonnage externe (fils, points de contrôle), meilleure
//! réponse et exploitabilité, générateur xoshiro256**.
//!
//! Le noyau ne connaît que des sièges numérotés de 0 à N − 1 (N = 2 ou 3) : le siège 0 est le
//! « joueur 1 » des valeurs de contrôle de la spec § 13.3.

pub mod br;
mod checkpoint;
pub mod full;
pub mod game;
pub mod mccfr;
pub mod rng;
pub mod tables;

pub use br::{best_response_value, deviation_gains, expected_values, exploitability};
pub use full::{Variant, solve_full};
pub use game::{Block, Game, InfosetLayout, MAX_SEATS, NodeType, Strategy};
pub use mccfr::{Mccfr, MccfrOptions};
pub use rng::Rng;
pub use tables::AtomicTables;
