//! Préflop heads-up complet (spec § 5, § 7) : arbre d'actions préflop, arbres postflop abstraits,
//! grille des profondeurs de la bibliothèque, jeu abstrait pour le MCCFR, évaluation d'une
//! solution (fréquences et EV par nœud et par classe), stabilité et boucle de calcul.

pub mod evaluate;
pub mod game;
pub mod library;
pub mod solution;
pub mod solve;
pub mod tree;

pub use evaluate::{Evaluation, NodeEval, Stability, evaluate, stability};
pub use game::{At, Deal, PfState, PreflopGame};
pub use library::{LibNode, Library, pseudo_harmonic};
pub use solution::{PreflopSolution, SolutionError, SolutionHeader, sha256_hex, solver_key};
pub use solve::{
    RAM_MARGIN_MB, SolveError, SolveProgress, SolveSpec, SolveStats, min_ram_mb, solve_preflop,
};
pub use tree::{
    PfAction, PfNode, PostAction, PostNode, PostflopConfig, PostflopTree, PreflopTree, Seat,
    SizeRule, TreeConfig, raise_id,
};

/// Version du solveur : entre dans la `solver_key` ; à changer dès que l'arbre ou le calcul change.
pub const SOLVER_VERSION: &str = "pf1";

/// Profondeurs de la bibliothèque (bb, spec § 5.1) : 5 à 25 par pas de 1, 27,5 à 50 par pas de
/// 2,5, 55 à 100 par pas de 5, 110 à 150 par pas de 10.
pub const DEPTHS: [f64; 46] = [
    5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0,
    21.0, 22.0, 23.0, 24.0, 25.0, 27.5, 30.0, 32.5, 35.0, 37.5, 40.0, 42.5, 45.0, 47.5, 50.0, 55.0,
    60.0, 65.0, 70.0, 75.0, 80.0, 85.0, 90.0, 95.0, 100.0, 110.0, 120.0, 130.0, 140.0, 150.0,
];
