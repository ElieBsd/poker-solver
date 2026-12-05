//! Contrôles longs de l'ouvrier (spec 1.2 § 13.7) : `worker selftest` et job `selftest`.
//!
//! Mains de 7 cartes et indexeurs flop, turn et river exhaustifs (`engine::selftest`), puis
//! l'étage 4 (b) : river analytique résolue par `postflop-solver` (spec § 13.4) ; tous sur le
//! nombre de fils demandé.

use crate::fr;
use engine::selftest::Check;
use postflop_solver::{
    ActionTree, BetSizeOptions, BoardState, CardConfig, PostFlopGame, TreeConfig, card_from_str,
    flop_from_str, holes_to_strings, solve,
};

/// Spec § 13.4, mot pour mot : `b`, part des mains sans valeur jouées en bluff, call de la SB.
pub const RIVER_TOY_EXPECTED: [(f64, f64, f64); 4] = [
    (0.33, 0.248120, 0.751880),
    (0.5, 0.333333, 0.666667),
    (1.0, 0.500000, 0.500000),
    (2.0, 0.666667, 0.333333),
];
/// Tolérance des fréquences (spec § 13.4).
pub const RIVER_TOY_FREQ_TOL: f64 = 0.01;
/// Exploitabilité maximale, en fraction du pot (0,01 %, spec § 13.4).
pub const RIVER_TOY_MAX_EXPLOITABILITY: f64 = 0.0001;
/// Pot de la river en jetons (pot 1 de la spec).
const RIVER_POT: i32 = 100;
const RIVER_MAX_ITERATIONS: u32 = 100_000;

/// Résultat de la river analytique pour une mise `b`.
#[derive(Clone, Debug, PartialEq)]
pub struct RiverToy {
    pub b: f64,
    /// Part de 6♦5♦ (sans valeur) qui mise.
    pub bluff: f64,
    /// Part de A♣A♦ (imbattable) qui mise.
    pub value_bet: f64,
    /// Call de K♣J♣ face à la mise.
    pub call: f64,
    /// Exploitabilité en fraction du pot.
    pub exploitability: f64,
}

/// Étage 4 (b) pour une mise `b` (fraction du pot) : board K♥Q♦7♣4♠2♥, BB hors position
/// {A♣A♦, 6♦5♦} à poids égaux, SB en position {K♣J♣}, pot 100 jetons, tapis = mise ; la BB
/// checke ou mise `b` (tapis), la SB ne mise pas après un check.
pub fn river_toy(b: f64) -> Result<RiverToy, String> {
    let bet = (b * f64::from(RIVER_POT)).round() as i32;
    let card_config = CardConfig {
        range: [
            "AcAd,6d5d".parse().map_err(|e| format!("range BB : {e}"))?,
            "KcJc".parse().map_err(|e| format!("range SB : {e}"))?,
        ],
        flop: flop_from_str("KhQd7c")?,
        turn: card_from_str("4s")?,
        river: card_from_str("2h")?,
    };
    let oop = BetSizeOptions::try_from((format!("{}%", b * 100.0).as_str(), ""))?;
    let tree_config = TreeConfig {
        initial_state: BoardState::River,
        starting_pot: RIVER_POT,
        effective_stack: bet,
        river_bet_sizes: [oop, BetSizeOptions::default()],
        ..TreeConfig::default()
    };
    let mut game = PostFlopGame::with_config(card_config, ActionTree::new(tree_config)?)?;
    game.allocate_memory(false);
    let target = (RIVER_TOY_MAX_EXPLOITABILITY * f64::from(RIVER_POT)) as f32 * 0.5;
    let exploitability = solve(&mut game, RIVER_MAX_ITERATIONS, target, false);

    let hands = holes_to_strings(game.private_cards(0))?;
    // `holes_to_strings` écrit la plus haute carte d'abord (A♦ avant A♣) : ordre indifférent.
    let at = |s: &str| {
        let swapped = format!("{}{}", &s[2..], &s[..2]);
        hands
            .iter()
            .position(|h| *h == s || *h == swapped)
            .ok_or(format!("main {s} absente de {hands:?}"))
    };
    let (weak, nuts) = (at("6d5d")?, at("AcAd")?);
    let actions = game.available_actions();
    if actions.len() != 2 {
        return Err(format!("actions de la BB inattendues : {actions:?}"));
    }
    let n = hands.len();
    let s = game.strategy();
    let (bluff, value_bet) = (f64::from(s[n + weak]), f64::from(s[n + nuts]));
    game.play(1);
    let actions = game.available_actions();
    if actions.len() != 2 {
        return Err(format!("actions de la SB inattendues : {actions:?}"));
    }
    let call = f64::from(game.strategy()[1]);
    Ok(RiverToy {
        b,
        bluff,
        value_bet,
        call,
        exploitability: f64::from(exploitability) / f64::from(RIVER_POT),
    })
}

/// Étage 4 (b) pour les quatre mises de la spec, dans un réservoir de `threads` fils.
pub fn river_toy_check(threads: usize) -> Check {
    let start = std::time::Instant::now();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.max(1))
        .build();
    let results: Vec<Result<RiverToy, String>> = match pool {
        Ok(pool) => pool.install(|| {
            RIVER_TOY_EXPECTED
                .iter()
                .map(|&(b, _, _)| river_toy(b))
                .collect()
        }),
        Err(e) => vec![Err(format!("fils : {e}"))],
    };
    let mut ok = true;
    let mut parts = Vec::new();
    for (r, &(b, bluff, call)) in results.iter().zip(&RIVER_TOY_EXPECTED) {
        match r {
            Ok(t) => {
                let good = (t.bluff - bluff).abs() <= RIVER_TOY_FREQ_TOL
                    && (t.call - call).abs() <= RIVER_TOY_FREQ_TOL
                    && t.exploitability <= RIVER_TOY_MAX_EXPLOITABILITY
                    && (1.0 - t.value_bet) <= RIVER_TOY_FREQ_TOL;
                ok &= good;
                parts.push(format!(
                    "b = {} : bluff {} (attendu {}), mise de A♣A♦ {} (attendu 1), call {} \
                     (attendu {}), exploitabilité {} % du pot{}",
                    fr(b, 2),
                    fr(t.bluff, 4),
                    fr(bluff, 6),
                    fr(t.value_bet, 4),
                    fr(t.call, 4),
                    fr(call, 6),
                    fr(100.0 * t.exploitability, 5),
                    if good { "" } else { " ÉCHEC" }
                ));
            }
            Err(e) => {
                ok = false;
                parts.push(format!("b = {} : erreur {e}", fr(b, 2)));
            }
        }
    }
    if results.len() != RIVER_TOY_EXPECTED.len() {
        ok = false;
    }
    Check {
        name: "Étage 4 (b) : river analytique (postflop-solver)".into(),
        ok,
        detail: format!(
            "{} ; tolérance ± {} et exploitabilité ≤ 0,01 % du pot ; {:.2} s",
            parts.join(" ; "),
            fr(RIVER_TOY_FREQ_TOL, 2),
            start.elapsed().as_secs_f64()
        ),
    }
}

/// Contrôles longs (spec § 13.7), affichés au fil de l'eau, sur `threads` fils : mains de 7
/// cartes, indexeurs flop, turn et river exhaustifs (`engine::selftest`), étage 4 (b).
pub fn run(threads: usize) -> Vec<Check> {
    let checks: [Box<dyn Fn() -> Check>; 5] = [
        Box::new(move || engine::selftest::seven_card_categories(threads)),
        Box::new(move || engine::selftest::indexer_exhaustive(3, threads)),
        Box::new(move || engine::selftest::indexer_exhaustive(4, threads)),
        Box::new(move || engine::selftest::indexer_exhaustive(5, threads)),
        Box::new(move || river_toy_check(threads)),
    ];
    checks
        .iter()
        .map(|f| {
            let c = f();
            println!(
                "  {} : {} ({}).",
                c.name,
                if c.ok { "conforme" } else { "ÉCHEC" },
                c.detail
            );
            c
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Étage 4 (b), spec § 13.4 : fréquences à ± 0,01 et exploitabilité ≤ 0,01 % du pot pour
    /// les quatre mises.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn river_toy_postflop_solver() {
        for &(b, bluff, call) in &RIVER_TOY_EXPECTED {
            let t = river_toy(b).unwrap();
            eprintln!("{t:?}");
            assert!((t.bluff - bluff).abs() <= RIVER_TOY_FREQ_TOL, "{t:?}");
            assert!((t.call - call).abs() <= RIVER_TOY_FREQ_TOL, "{t:?}");
            assert!(t.exploitability <= RIVER_TOY_MAX_EXPLOITABILITY, "{t:?}");
            assert!((1.0 - t.value_bet) <= RIVER_TOY_FREQ_TOL, "{t:?}");
        }
        let c = river_toy_check(2);
        assert!(c.ok, "{}", c.detail);
    }
}
