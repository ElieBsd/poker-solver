//! Évaluateur de mains de 5 à 7 cartes (écrit pour ce dépôt).
//!
//! Une main est un masque `u64` (bit `card.0` = `4 × rang + couleur`). L'évaluation répartit les
//! cartes en quatre masques de 13 bits (un par couleur, bit = rang), en déduit les rangs présents
//! au moins 2, 3 ou 4 fois par opérations bit à bit, et lit les quintes dans une table de 8 192
//! entrées calculée à la compilation.
//!
//! Rang renvoyé : `catégorie << 26 | primaire << 13 | kickers`, où `primaire` et `kickers` sont des
//! masques de 13 bits (rangs qui forment la combinaison, puis cartes d'appoint). Deux mains d'une
//! même catégorie ont autant de bits dans chaque masque : comparer les entiers compare les rangs
//! du plus haut au plus bas. Quintes : `primaire` vaut 0 et `kickers` le rang de la carte haute
//! (3 pour la roue A-2-3-4-5).

use crate::cards::Card;

/// Force d'une main : plus grand = meilleur ; égalité = partage.
pub type HandRank = u32;

/// Catégories, de la plus faible à la plus forte (`category(r) as usize` sert d'indice).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Category {
    HighCard,
    Pair,
    TwoPair,
    Trips,
    Straight,
    Flush,
    FullHouse,
    Quads,
    StraightFlush,
}

const CATEGORY_SHIFT: u32 = 26;

/// `STRAIGHTS[m]` = 1 + rang de la carte haute de la meilleure quinte du masque de rangs `m`
/// (0 sans quinte). La roue A-2-3-4-5 a pour carte haute le 5 (rang 3).
static STRAIGHTS: [u8; 8192] = build_straights();

const fn build_straights() -> [u8; 8192] {
    let mut t = [0u8; 8192];
    let mut m = 0usize;
    while m < 8192 {
        let mut hi = 12usize;
        while hi >= 4 {
            let w = 0x1f << (hi - 4);
            if m & w == w {
                t[m] = hi as u8 + 1;
                break;
            }
            hi -= 1;
        }
        if t[m] == 0 && m & 0x100f == 0x100f {
            t[m] = 4;
        }
        m += 1;
    }
    t
}

/// Garde les `n` bits les plus hauts de `m` (qui en a au moins `n`).
#[inline]
fn top(mut m: u32, n: u32) -> u32 {
    while m.count_ones() > n {
        m &= m - 1;
    }
    m
}

#[inline]
fn make(c: Category, primary: u32, kickers: u32) -> HandRank {
    (c as u32) << CATEGORY_SHIFT | primary << 13 | kickers
}

/// Masque des cartes : bit `card.0`.
pub fn card_mask(cards: &[Card]) -> u64 {
    cards.iter().fold(0, |m, c| m | 1 << c.0)
}

/// Rang de la meilleure main de 5 cartes contenue dans `mask` (5 à 7 bits posés).
pub fn eval_mask(mask: u64) -> HandRank {
    debug_assert!((5..=7).contains(&mask.count_ones()) && mask >> 52 == 0);
    let mut s = [0u32; 4];
    let mut m = mask;
    while m != 0 {
        let c = m.trailing_zeros();
        s[(c & 3) as usize] |= 1 << (c >> 2);
        m &= m - 1;
    }
    // Avec 7 cartes au plus, une couleur exclut carré et full : elle se traite d'abord.
    for sm in s {
        if sm.count_ones() >= 5 {
            let st = STRAIGHTS[sm as usize] as u32;
            return if st != 0 {
                make(Category::StraightFlush, 0, st - 1)
            } else {
                make(Category::Flush, 0, top(sm, 5))
            };
        }
    }
    let [s0, s1, s2, s3] = s;
    let any = s0 | s1 | s2 | s3;
    let quads = s0 & s1 & s2 & s3;
    if quads != 0 {
        return make(Category::Quads, quads, top(any & !quads, 1));
    }
    let three = (s0 & s1 & (s2 | s3)) | (s2 & s3 & (s0 | s1));
    let two = (s0 & s1) | (s2 & s3) | ((s0 | s1) & (s2 | s3));
    let pairs = two & !three;
    if three != 0 {
        let t = top(three, 1);
        let rest = (three & !t) | pairs;
        if rest != 0 {
            return make(Category::FullHouse, t, top(rest, 1));
        }
    }
    let st = STRAIGHTS[any as usize] as u32;
    if st != 0 {
        return make(Category::Straight, 0, st - 1);
    }
    if three != 0 {
        return make(Category::Trips, three, top(any & !three, 2));
    }
    match pairs.count_ones() {
        0 => make(Category::HighCard, 0, top(any, 5)),
        1 => make(Category::Pair, pairs, top(any & !pairs, 3)),
        _ => {
            let p = top(pairs, 2);
            make(Category::TwoPair, p, top(any & !p, 1))
        }
    }
}

/// Rang de la meilleure main de 5 cartes parmi `cards` (5 à 7 cartes distinctes).
pub fn eval(cards: &[Card]) -> HandRank {
    eval_mask(card_mask(cards))
}

/// Catégorie d'un rang produit par `eval`.
pub fn category(r: HandRank) -> Category {
    const ALL: [Category; 9] = [
        Category::HighCard,
        Category::Pair,
        Category::TwoPair,
        Category::Trips,
        Category::Straight,
        Category::Flush,
        Category::FullHouse,
        Category::Quads,
        Category::StraightFlush,
    ];
    ALL[(r >> CATEGORY_SHIFT) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selftest;
    use proptest::prelude::*;

    fn cards(s: &str) -> Vec<Card> {
        s.split_whitespace()
            .map(|c| Card::parse(c).unwrap())
            .collect()
    }

    /// Comptes par catégorie (ordre de `Category`) de toutes les mains de `n` cartes.
    fn count_categories(n: usize) -> [u64; 9] {
        let mut counts = [0u64; 9];
        fn rec(start: u32, left: usize, mask: u64, counts: &mut [u64; 9]) {
            if left == 0 {
                counts[category(eval_mask(mask)) as usize] += 1;
                return;
            }
            for c in start..=(52 - left as u32) {
                rec(c + 1, left - 1, mask | 1 << c, counts);
            }
        }
        rec(0, n, 0, &mut counts);
        counts
    }

    #[test]
    fn five_card_categories() {
        let expected = [
            1_302_540, 1_098_240, 123_552, 54_912, 10_200, 5_108, 3_744, 624, 40,
        ];
        let counts = count_categories(5);
        assert_eq!(counts, expected);
        assert_eq!(counts.iter().sum::<u64>(), 2_598_960);
    }

    #[test]
    #[ignore = "long"]
    fn seven_card_categories() {
        let check = selftest::seven_card_categories(selftest::all_cores());
        println!("{} : {}", check.name, check.detail);
        assert!(check.ok, "{}", check.detail);
    }

    #[test]
    fn categories_of_known_hands() {
        for (h, cat) in [
            ("As Ks Qs Js Ts", Category::StraightFlush),
            ("5h 4h 3h 2h Ah", Category::StraightFlush),
            ("9c 9d 9h 9s 2c", Category::Quads),
            ("9c 9d 9h 2s 2c", Category::FullHouse),
            ("Ac 9c 7c 5c 2c", Category::Flush),
            ("5d 4h 3h 2h Ah", Category::Straight),
            ("9c 9d 9h 3s 2c", Category::Trips),
            ("9c 9d 3h 3s 2c", Category::TwoPair),
            ("9c 9d 4h 3s 2c", Category::Pair),
            ("Kc 9d 4h 3s 2c", Category::HighCard),
            // 7 cartes : la meilleure combinaison de 5.
            ("Ah Kh 2h 3h 4h 5c 9s", Category::Flush),
            ("Ah Kd Qc Js Ts Td Tc", Category::Straight),
            ("9c 9d 9h 3s 3c 3h 2c", Category::FullHouse),
            ("9c 9d 3h 3s 2c 2d Ac", Category::TwoPair),
            ("6s 7s 8s 9s Ts 9c 9d", Category::StraightFlush),
        ] {
            assert_eq!(category(eval(&cards(h))), cat, "{h}");
        }
    }

    #[test]
    fn six_card_hands() {
        // Couleur et une carte d'une autre couleur.
        assert_eq!(category(eval(&cards("Ah Kh 9h 5h 3h 2c"))), Category::Flush);
        // Deux brelans : full, brelan le plus haut d'abord (neuf par les trois).
        let two_trips = eval(&cards("9c 9d 9h 3s 3c 3h"));
        assert_eq!(category(two_trips), Category::FullHouse);
        assert_eq!(two_trips, eval(&cards("9s 9d 9h 3d 3c 2h")));
        assert!(two_trips > eval(&cards("3d 3c 3h 9c 9d 2h")));
    }

    #[test]
    fn ordering() {
        let r = |s: &str| eval(&cards(s));
        // Quinte flush royale > carré.
        assert!(r("As Ks Qs Js Ts") > r("Ac Ad Ah As Kc"));
        // Roue A-2-3-4-5 < 2-3-4-5-6.
        assert!(r("Ah 2c 3d 4s 5h") < r("2c 3d 4s 5h 6c"));
        assert!(r("Ah 2h 3h 4h 5h") < r("2h 3h 4h 5h 6h"));
        // Roue > brelan.
        assert!(r("Ah 2c 3d 4s 5h") > r("Ac Ad Ah Ks Qc"));
        // Kicker décisif.
        assert!(r("Ac Ad Kh 7s 2c") > r("Ah As Qh 7c 2d"));
        assert!(r("Ac Ad Kh 7s 3c") > r("Ah As Kd 7c 2d"));
        assert!(r("Kc Kd 5h 5s Ac") > r("Kh Ks 5d 5c Qc"));
        // Full : le brelan compte avant la paire.
        assert!(r("3c 3d 3h 2s 2c") > r("2d 2h 2s Ac Ad"));
        // Couleurs : comparaison carte par carte.
        assert!(r("Ah Kh 9h 5h 3h") > r("Ac Kc 9c 5c 2c"));
        // Égalité : mêmes cartes au board, chacun joue le board.
        let board = "As Ks Qd Jh Tc";
        assert_eq!(r(&format!("{board} 2c 3d")), r(&format!("{board} 4h 5h")));
        // Égalité avec couleurs différentes.
        assert_eq!(r("Ah Kd 9c 5s 3h"), r("Ac Kh 9d 5h 3s"));
    }

    #[test]
    fn card_mask_sets_one_bit_per_card() {
        assert_eq!(card_mask(&cards("2s As")), 1 | 1 << 48);
        assert_eq!(card_mask(&cards("Ac")), 1 << 51);
    }

    /// Débit d'`eval_mask` sur des mains de 7 cartes tirées au hasard, un fil (cible : 20 millions
    /// par seconde en release).
    #[test]
    #[ignore = "timing"]
    fn eval_timing() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let masks: Vec<u64> = (0..1 << 20)
            .map(|_| {
                let mut m = 0u64;
                while m.count_ones() < 7 {
                    m |= 1 << (next() % 52);
                }
                m
            })
            .collect();
        let rounds = 50;
        let start = std::time::Instant::now();
        let mut acc = 0u64;
        for _ in 0..rounds {
            for &m in &masks {
                acc = acc.wrapping_add(eval_mask(std::hint::black_box(m)) as u64);
            }
        }
        let secs = start.elapsed().as_secs_f64();
        let n = (rounds * masks.len()) as f64;
        let rate = n / secs;
        println!(
            "eval_timing : {n} évaluations en {secs:.3} s, {:.1} millions par seconde (somme {acc})",
            rate / 1e6
        );
        if !cfg!(debug_assertions) {
            assert!(rate >= 20e6, "{:.1} M/s < 20 M/s", rate / 1e6);
        }
    }

    proptest! {
        #[test]
        fn rank_is_suit_invariant(
            ids in proptest::sample::subsequence((0u8..52).collect::<Vec<_>>(), 7),
            perm in Just(vec![0u8, 1, 2, 3]).prop_shuffle(),
        ) {
            let hand: Vec<Card> = ids.iter().map(|&i| Card(i)).collect();
            let permuted: Vec<Card> = hand
                .iter()
                .map(|c| Card::new(c.rank(), perm[c.suit() as usize]))
                .collect();
            prop_assert_eq!(eval(&hand), eval(&permuted));
        }
    }
}
