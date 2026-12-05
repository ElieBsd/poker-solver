//! Générateur xoshiro256** (Blackman et Vigna, 2018), écrit à la main : son état (quatre mots)
//! se sérialise dans les points de contrôle, ce qui rend une reprise identique bit à bit.

use serde::{Deserialize, Serialize};

/// État de xoshiro256** ; jamais entièrement nul.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng {
    pub state: [u64; 4],
}

impl Rng {
    /// État tiré de `seed` par SplitMix64, comme le recommandent les auteurs.
    pub fn seeded(seed: u64) -> Self {
        let mut x = seed;
        let mut splitmix = || {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Rng {
            state: [splitmix(), splitmix(), splitmix(), splitmix()],
        }
    }

    /// Mot suivant (64 bits).
    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.state;
        let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    /// Réel uniforme dans [0, 1) (53 bits de précision).
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Entier uniforme dans `0..n`, sans biais (méthode de Lemire). `n > 0`.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "intervalle vide");
        let mut m = u128::from(self.next_u64()) * u128::from(n);
        if (m as u64) < n {
            let threshold = n.wrapping_neg() % n;
            while (m as u64) < threshold {
                m = u128::from(self.next_u64()) * u128::from(n);
            }
        }
        (m >> 64) as u64
    }

    /// Indice tiré selon des poids positifs ou nuls (somme quelconque, non nulle).
    pub fn pick(&mut self, weights: &[f64]) -> usize {
        debug_assert!(
            weights.iter().all(|w| w.is_finite() && *w >= 0.0),
            "poids négatif ou non fini : {weights:?}"
        );
        let total: f64 = weights.iter().sum();
        assert!(total > 0.0, "poids tous nuls");
        let mut u = self.next_f64() * total;
        let mut last = 0;
        for (i, &w) in weights.iter().enumerate() {
            if w > 0.0 {
                if u < w {
                    return i;
                }
                u -= w;
                last = i;
            }
        }
        // Arrondi : le dernier poids non nul.
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_reference_outputs() {
        // Sorties de l'implémentation de référence (xoshiro256starstar.c) depuis l'état 1, 2, 3, 4.
        let mut r = Rng {
            state: [1, 2, 3, 4],
        };
        let out: Vec<u64> = (0..4).map(|_| r.next_u64()).collect();
        assert_eq!(out, [11520, 0, 1509978240, 1215971899390074240]);
    }

    #[test]
    fn rng_is_reproducible() {
        let mut a = Rng::seeded(7);
        let mut b = Rng::seeded(7);
        let seq_a: Vec<u64> = (0..1000).map(|_| a.next_u64()).collect();
        let seq_b: Vec<u64> = (0..1000).map(|_| b.next_u64()).collect();
        assert_eq!(seq_a, seq_b);
        assert_ne!(Rng::seeded(8).next_u64(), Rng::seeded(7).next_u64());
        // État sérialisé en cours de route, relu : même suite ensuite.
        let json = serde_json::to_string(&a).unwrap();
        let mut c: Rng = serde_json::from_str(&json).unwrap();
        assert_eq!(c, a);
        let rest_a: Vec<u64> = (0..1000).map(|_| a.next_u64()).collect();
        let rest_c: Vec<u64> = (0..1000).map(|_| c.next_u64()).collect();
        assert_eq!(rest_a, rest_c);
    }

    #[test]
    fn draws_stay_in_range() {
        let mut r = Rng::seeded(1);
        let mut seen = [0u32; 3];
        for _ in 0..30_000 {
            let f = r.next_f64();
            assert!((0.0..1.0).contains(&f));
            let k = r.below(3);
            seen[k as usize] += 1;
        }
        // Environ 10 000 chacun (écart type ≈ 82).
        assert!(
            seen.iter().all(|&n| (9_500..10_500).contains(&n)),
            "{seen:?}"
        );
        let mut counts = [0u32; 3];
        for _ in 0..30_000 {
            counts[r.pick(&[1.0, 0.0, 2.0])] += 1;
        }
        assert_eq!(counts[1], 0);
        assert!((9_500..10_500).contains(&counts[0]), "{counts:?}");
    }
}
