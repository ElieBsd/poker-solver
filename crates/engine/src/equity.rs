//! Table d'équités all-in préflop 169×169 (exacte, issue de `exact.txt`), et contrôles de cette
//! table par énumération des boards (évaluateur de `eval`).

use crate::cards::Card;
use crate::classes::{N_CLASSES, class_combos, removal_weights};
use crate::eval::{card_mask, eval_mask};
use std::sync::OnceLock;

static BYTES: &[u8] = include_bytes!("../data/equity169.bin");

fn table() -> &'static Vec<f32> {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| {
        assert_eq!(
            BYTES.len(),
            N_CLASSES * N_CLASSES * 4,
            "equity169.bin corrompu"
        );
        BYTES
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    })
}

/// Équité all-in préflop (égalités comptées pour moitié) de la classe `i` contre la classe `j`.
pub fn equity(i: usize, j: usize) -> f32 {
    table()[i * N_CLASSES + j]
}

/// Abattage de `a` contre `b` (cartes distinctes) sur les C(48, 5) = 1 712 304 boards :
/// (victoires de `a`, égalités, victoires de `b`).
pub fn matchup_counts(a: [Card; 2], b: [Card; 2]) -> (u32, u32, u32) {
    let ma = card_mask(&a);
    let mb = card_mask(&b);
    assert!(
        ma.count_ones() == 2 && mb.count_ones() == 2 && ma & mb == 0,
        "cartes en double"
    );
    let deck: Vec<u64> = (0..52)
        .map(|c| 1u64 << c)
        .filter(|&m| m & (ma | mb) == 0)
        .collect();
    let n = deck.len();
    let (mut wa, mut tie, mut wb) = (0, 0, 0);
    for i0 in 0..n {
        for i1 in i0 + 1..n {
            let m1 = deck[i0] | deck[i1];
            for i2 in i1 + 1..n {
                let m2 = m1 | deck[i2];
                for i3 in i2 + 1..n {
                    let m3 = m2 | deck[i3];
                    for &c4 in &deck[i3 + 1..] {
                        let board = m3 | c4;
                        let (ra, rb) = (eval_mask(board | ma), eval_mask(board | mb));
                        match ra.cmp(&rb) {
                            std::cmp::Ordering::Greater => wa += 1,
                            std::cmp::Ordering::Equal => tie += 1,
                            std::cmp::Ordering::Less => wb += 1,
                        }
                    }
                }
            }
        }
    }
    (wa, tie, wb)
}

/// Équité de la classe `i` contre la classe `j` par énumération : moyenne, à poids égaux, des
/// couples de combos sans carte commune (égalités pour moitié). Lent (une énumération complète
/// par couple, jusqu'à 144) : sert à contrôler la table.
pub fn class_matchup_equity(i: usize, j: usize) -> f64 {
    let pairs: Vec<([Card; 2], [Card; 2])> = class_combos(i)
        .into_iter()
        .flat_map(|(a, b)| {
            class_combos(j)
                .into_iter()
                .map(move |(c, d)| ([a, b], [c, d]))
        })
        .filter(|(x, y)| card_mask(x) & card_mask(y) == 0)
        .collect();
    assert!(!pairs.is_empty(), "aucun couple de combos compatible");
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let sum: f64 = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut sum = 0.0;
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(x, y)) = pairs.get(k) else { break };
                        let (w, t, l) = matchup_counts(x, y);
                        sum += (w as f64 + t as f64 / 2.0) / (w + t + l) as f64;
                    }
                    sum
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("fil d'énumération"))
            .sum()
    });
    sum / pairs.len() as f64
}

/// Équité de la classe `i` contre une main tirée uniformément parmi les combos sans carte commune
/// (table pondérée par `removal_weights`).
pub fn equity_vs_uniform(i: usize) -> f64 {
    let w = &removal_weights()[i];
    let (num, den) = (0..N_CLASSES).fold((0.0, 0.0), |(num, den), j| {
        let wj = w[j] as f64;
        (num + wj * equity(i, j) as f64, den + wj)
    });
    num / den
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Card;
    use crate::classes::class_from_label;

    #[test]
    fn known_equities() {
        let i = |l| class_from_label(l).unwrap();
        for (a, b, e) in [
            ("AA", "KK", 0.8194605),
            ("AKs", "22", 0.4989332),
            ("K9s", "AA", 0.1727304),
            ("72o", "AKs", 0.3089056),
        ] {
            assert!((equity(i(a), i(b)) - e).abs() < 1e-6, "{a} vs {b}");
        }
    }

    fn hole(s: &str) -> [Card; 2] {
        let v: Vec<Card> = s
            .as_bytes()
            .chunks(2)
            .map(|c| Card::parse(std::str::from_utf8(c).unwrap()).unwrap())
            .collect();
        [v[0], v[1]]
    }

    fn check_counts(a: &str, b: &str, expected: (u32, u32, u32)) {
        let got = matchup_counts(hole(a), hole(b));
        assert_eq!(got, expected, "{a} vs {b}");
        assert_eq!(got.0 + got.1 + got.2, 1_712_304);
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn aa_vs_kk_two_shared_suits() {
        check_counts("AsAh", "KsKh", (1_410_336, 9_308, 292_660));
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn aa_vs_kk_one_shared_suit() {
        check_counts("AsAh", "KsKd", (1_399_204, 7_923, 305_177));
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn aa_vs_kk_no_shared_suit() {
        check_counts("AsAh", "KdKc", (1_388_072, 6_538, 317_694));
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn enumeration_matches_exact_txt() {
        let i = |l| class_from_label(l).unwrap();
        for (a, b, e) in [("AKs", "22", 0.4989332), ("K9s", "AA", 0.1727304)] {
            let got = class_matchup_equity(i(a), i(b));
            assert!((got - e).abs() < 1e-6, "{a} vs {b} : {got}");
        }
    }

    #[test]
    fn equity_vs_uniform_values() {
        let i = |l| class_from_label(l).unwrap();
        for (c, e) in [
            ("AA", 0.852037),
            ("KK", 0.823957),
            ("AKs", 0.670446),
            ("72o", 0.345836),
        ] {
            let got = equity_vs_uniform(i(c));
            assert!((got - e).abs() < 1e-6, "{c} : {got}");
        }
    }

    #[test]
    fn table_is_antisymmetric() {
        for i in 0..N_CLASSES {
            assert!((equity(i, i) - 0.5).abs() < 1e-6);
            for j in 0..N_CLASSES {
                assert!((equity(i, j) + equity(j, i) - 1.0).abs() < 1e-6);
            }
        }
    }
}
