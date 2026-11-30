use std::sync::OnceLock;

use crate::cards::Card;

/// Nombre de classes de mains de départ (13 paires + 78 assorties + 78 dépareillées).
pub const N_CLASSES: usize = 169;

const RANKS: &[u8; 13] = b"23456789TJQKA";

/// Index d'une classe dans la grille 13×13 (spec § 6.1) : ligne × 13 + colonne.
/// Paire ou assortie : ligne = 12 − rang haut, colonne = 12 − rang bas ; dépareillée : échangées.
pub fn class_index(a: Card, b: Card) -> usize {
    let (hi, lo) = if a.rank() >= b.rank() { (a, b) } else { (b, a) };
    let r = 12 - hi.rank() as usize;
    let c = 12 - lo.rank() as usize;
    if hi.rank() != lo.rank() && hi.suit() != lo.suit() {
        c * 13 + r
    } else {
        r * 13 + c
    }
}

fn labels() -> &'static [String; N_CLASSES] {
    static L: OnceLock<[String; N_CLASSES]> = OnceLock::new();
    L.get_or_init(|| {
        std::array::from_fn(|i| {
            let (row, col) = (i / 13, i % 13);
            let ch = |k: usize| RANKS[12 - k] as char;
            if row == col {
                format!("{}{}", ch(row), ch(col))
            } else if row < col {
                format!("{}{}s", ch(row), ch(col))
            } else {
                format!("{}{}o", ch(col), ch(row))
            }
        })
    })
}

pub fn class_label(i: usize) -> &'static str {
    &labels()[i]
}

/// Lit « AKs », « ajo », « 22 »… (insensible à la casse).
pub fn class_from_label(s: &str) -> Option<usize> {
    let s = s.to_ascii_uppercase();
    labels().iter().position(|l| l.to_ascii_uppercase() == s)
}

/// Les combos (cartes explicites) de la classe.
pub fn class_combos(i: usize) -> Vec<(Card, Card)> {
    let (row, col) = (i / 13, i % 13);
    let (hi, lo) = (12 - row.min(col) as u8, 12 - row.max(col) as u8);
    let mut v = Vec::new();
    if row == col {
        for s1 in 0..4 {
            for s2 in s1 + 1..4 {
                v.push((Card::new(hi, s1), Card::new(hi, s2)));
            }
        }
    } else if row < col {
        for s in 0..4 {
            v.push((Card::new(hi, s), Card::new(lo, s)));
        }
    } else {
        for s1 in 0..4 {
            for s2 in 0..4 {
                if s1 != s2 {
                    v.push((Card::new(hi, s1), Card::new(lo, s2)));
                }
            }
        }
    }
    v
}

/// Nombre de combos de la classe : 6, 4 ou 12.
pub fn class_size(i: usize) -> u8 {
    let (row, col) = (i / 13, i % 13);
    match row.cmp(&col) {
        std::cmp::Ordering::Equal => 6,
        std::cmp::Ordering::Less => 4,
        std::cmp::Ordering::Greater => 12,
    }
}

/// `w[i][j]` = nombre de couples ordonnés (combo de i, combo de j) sans carte commune.
pub fn removal_weights() -> &'static [[u16; N_CLASSES]; N_CLASSES] {
    static W: OnceLock<[[u16; N_CLASSES]; N_CLASSES]> = OnceLock::new();
    W.get_or_init(|| {
        let combos: Vec<Vec<(Card, Card)>> = (0..N_CLASSES).map(class_combos).collect();
        let mut w = [[0u16; N_CLASSES]; N_CLASSES];
        for (i, ci) in combos.iter().enumerate() {
            for (j, cj) in combos.iter().enumerate() {
                let mut n = 0;
                for &(a, b) in ci {
                    for &(c, d) in cj {
                        if a != c && a != d && b != c && b != d {
                            n += 1;
                        }
                    }
                }
                w[i][j] = n;
            }
        }
        w
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indices_follow_the_grid() {
        for (label, idx) in [
            ("AA", 0),
            ("AKs", 1),
            ("AKo", 13),
            ("K9s", 18),
            ("72o", 163),
            ("22", 168),
        ] {
            assert_eq!(class_from_label(label), Some(idx));
            assert_eq!(class_label(idx), label);
        }
        assert_eq!(
            class_index(Card::parse("Ks").unwrap(), Card::parse("9s").unwrap()),
            18
        );
        assert_eq!(
            class_index(Card::parse("9d").unwrap(), Card::parse("Ks").unwrap()),
            13 * 5 + 1
        ); // K9o
        assert_eq!(class_from_label("ajo"), class_from_label("AJo"));
    }

    #[test]
    fn removal_weights_match_spec() {
        let w = removal_weights();
        let i = |l| class_from_label(l).unwrap();
        let total: u64 = w.iter().flatten().map(|&x| x as u64).sum();
        assert_eq!(total, 1_624_350);
        assert_eq!(w[i("AA")][i("AA")], 6);
        assert_eq!(w[i("AKs")][i("AKs")], 12);
        assert_eq!(w[i("AKo")][i("AKo")], 84);
        assert_eq!(w[i("AA")][i("KK")], 36);
        assert_eq!(w[i("AA")][i("AKs")], 12);
        assert_eq!(w[i("AKo")][i("72o")], 144);
    }

    #[test]
    fn class_sizes_sum_to_1326() {
        assert_eq!(
            (0..N_CLASSES).map(|i| class_size(i) as u32).sum::<u32>(),
            1326
        );
    }

    #[test]
    fn combos_match_size_and_class() {
        for i in 0..N_CLASSES {
            let combos = class_combos(i);
            assert_eq!(combos.len(), class_size(i) as usize, "{}", class_label(i));
            for (a, b) in combos {
                assert_eq!(class_index(a, b), i);
            }
        }
    }
}
