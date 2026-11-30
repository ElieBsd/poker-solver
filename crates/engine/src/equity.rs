//! Table d'équités all-in préflop 169×169 (exacte, issue de `exact.txt`).

use crate::classes::N_CLASSES;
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

#[cfg(test)]
mod tests {
    use super::*;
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
