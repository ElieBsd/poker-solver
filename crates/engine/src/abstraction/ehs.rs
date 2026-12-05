//! EHS river, histogrammes d'EHS et boards canoniques.
//!
//! L'EHS d'une main river vaut `(victoires + égalités / 2) / 990` : il ne prend que 1 981 valeurs,
//! gardées exactement sous forme de « niveau » `2 × victoires + égalités` (0 à 1 980, un `u16`).

use crate::cards::Card;
use crate::eval::{HandRank, card_mask, eval_mask};
use crate::iso::{Indexer, river_indexer};

/// Mains adverses sur un board river : C(45, 2).
const RIVER_OPPONENTS: u32 = 990;
/// Niveau maximal (`2 × 990`) ; il y a `LEVELS` niveaux.
pub(crate) const MAX_LEVEL: u16 = 2 * RIVER_OPPONENTS as u16;
pub(crate) const LEVELS: usize = MAX_LEVEL as usize + 1;

/// EHS d'un niveau (division `f32` correctement arrondie : même valeur partout).
#[inline]
pub(crate) fn level_to_ehs(level: u16) -> f32 {
    level as f32 / MAX_LEVEL as f32
}

/// EHS de (main, board river) contre une main adverse uniforme : énumère les 990 mains adverses
/// (référence, lente). Égalités pour moitié.
pub fn river_ehs(hole: [Card; 2], board: &[Card; 5]) -> f32 {
    let bm = card_mask(board);
    let used = bm | card_mask(&hole);
    let mine = eval_mask(used);
    let (mut wins, mut ties, mut n) = (0u32, 0u32, 0u32);
    for a in 0..52u8 {
        if used >> a & 1 == 1 {
            continue;
        }
        for b in a + 1..52 {
            if used >> b & 1 == 1 {
                continue;
            }
            let theirs = eval_mask(bm | 1 << a | 1 << b);
            n += 1;
            if mine > theirs {
                wins += 1;
            } else if mine == theirs {
                ties += 1;
            }
        }
    }
    debug_assert_eq!(n, RIVER_OPPONENTS);
    level_to_ehs((2 * wins + ties) as u16)
}

/// EHS des 1 081 mains possibles sur un board river, cartes privées croissantes, dans l'ordre
/// lexicographique des cartes.
pub fn river_ehs_board(board: &[Card; 5]) -> Vec<([Card; 2], f32)> {
    river_levels_board(board)
        .into_iter()
        .map(|(h, l)| (h, level_to_ehs(l)))
        .collect()
}

/// Niveaux des 1 081 mains d'un board river (même ordre que `river_ehs_board`). Les mains sont
/// triées par rang ; on les parcourt par groupes de rang égal en tenant le nombre de mains déjà
/// vues (plus faibles) et, par carte, le nombre de ces mains qui la contiennent : les mains plus
/// faibles sans carte commune avec `{a, b}` sont `total − n[a] − n[b]` (aucune main plus faible
/// ne contient à la fois `a` et `b`, sinon ce serait `{a, b}` elle-même).
pub(crate) fn river_levels_board(board: &[Card; 5]) -> Vec<([Card; 2], u16)> {
    let bm = card_mask(board);
    let mut hands: Vec<(HandRank, u8, u8)> = Vec::with_capacity(1081);
    for a in 0..52u8 {
        if bm >> a & 1 == 1 {
            continue;
        }
        for b in a + 1..52 {
            if bm >> b & 1 == 0 {
                hands.push((eval_mask(bm | 1 << a | 1 << b), a, b));
            }
        }
    }
    let n = hands.len();
    let mut order: Vec<u16> = (0..n as u16).collect();
    order.sort_unstable_by_key(|&i| hands[i as usize].0);
    let mut wins = vec![0u32; n];
    let mut levels = vec![0u16; n];
    let (mut below, mut below_card) = (0u32, [0u32; 52]);
    let mut g = 0;
    while g < n {
        let rank = hands[order[g] as usize].0;
        let mut e = g;
        while e < n && hands[order[e] as usize].0 == rank {
            e += 1;
        }
        let group = &order[g..e];
        for &i in group {
            let (_, a, b) = hands[i as usize];
            wins[i as usize] = below - below_card[a as usize] - below_card[b as usize];
        }
        below += group.len() as u32;
        for &i in group {
            let (_, a, b) = hands[i as usize];
            below_card[a as usize] += 1;
            below_card[b as usize] += 1;
        }
        // Mains sans carte commune de rang ≤ : idem, plus la main elle-même retirée deux fois.
        for &i in group {
            let (_, a, b) = hands[i as usize];
            let upto = below + 1 - below_card[a as usize] - below_card[b as usize];
            let w = wins[i as usize];
            levels[i as usize] = (2 * w + (upto - w)) as u16;
        }
        g = e;
    }
    hands
        .iter()
        .zip(levels)
        .map(|(&(_, a, b), l)| ([Card(a), Card(b)], l))
        .collect()
}

/// Case d'histogramme d'un EHS (1 dans la dernière case).
#[inline]
fn bin_of(ehs: f32, bins: usize) -> usize {
    ((ehs * bins as f32) as usize).min(bins - 1)
}

/// Comptes par case de l'EHS river de `hole` sur toutes les fins du board (3 ou 4 cartes) :
/// 1 081 couples turn/river au flop, 46 rivers à la turn. `river_ehs` lit l'EHS d'un indice river.
pub(crate) fn ehs_counts<F: Fn(u32) -> f32 + ?Sized>(
    hole: [Card; 2],
    board: &[Card],
    river_ehs: &F,
    counts: &mut [u32],
) {
    assert!(
        board.len() == 3 || board.len() == 4,
        "board de {} cartes",
        board.len()
    );
    let bins = counts.len();
    counts.fill(0);
    let ix = river_indexer();
    let used = card_mask(board) | card_mask(&hole);
    let mut full = [Card(0); 5];
    full[..board.len()].copy_from_slice(board);
    for t in 0..52u8 {
        if used >> t & 1 == 1 {
            continue;
        }
        full[board.len()] = Card(t);
        if board.len() == 4 {
            counts[bin_of(river_ehs(ix.index(hole, &full)), bins)] += 1;
            continue;
        }
        for r in t + 1..52 {
            if used >> r & 1 == 0 {
                full[4] = Card(r);
                counts[bin_of(river_ehs(ix.index(hole, &full)), bins)] += 1;
            }
        }
    }
}

/// Histogramme normalisé (somme 1) de l'EHS river de `hole` sur toutes les fins du board (3 ou 4
/// cartes), `bins` cases de même largeur sur [0, 1]. `river_ehs` donne l'EHS d'un indice river
/// (`iso::river_indexer`).
///
/// # Panics
///
/// Si `bins == 0`.
pub fn ehs_histogram(
    hole: [Card; 2],
    board: &[Card],
    river_ehs: &dyn Fn(u32) -> f32,
    bins: usize,
) -> Vec<f32> {
    let mut counts = vec![0u32; bins];
    ehs_counts(hole, board, river_ehs, &mut counts);
    let total: u32 = counts.iter().sum();
    counts.iter().map(|&c| c as f32 / total as f32).collect()
}

/// Board canonique : représentant de son orbite sous les permutations de couleurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CanonBoard {
    /// Masque des cartes (bit `card.0`).
    pub mask: u64,
    /// Nombre de boards de l'orbite (24 divisé par le nombre de permutations qui le fixent).
    pub orbit: u8,
}

impl CanonBoard {
    pub fn cards(&self) -> Vec<Card> {
        (0..52u8)
            .filter(|&c| self.mask >> c & 1 == 1)
            .map(Card)
            .collect()
    }
}

/// Masques de rangs (13 bits) des quatre couleurs.
fn suit_masks(mask: u64) -> [u16; 4] {
    let mut m = [0u16; 4];
    let mut rest = mask;
    while rest != 0 {
        let c = rest.trailing_zeros();
        m[(c & 3) as usize] |= 1 << (c >> 2);
        rest &= rest - 1;
    }
    m
}

/// Boards canoniques de `k` cartes : ceux dont les masques de rangs des couleurs sont croissants
/// (permuter les couleurs permute ces quatre masques ; l'ordre croissant est un représentant
/// unique par orbite). Ordre croissant des masques de cartes.
pub(crate) fn canonical_boards(k: usize) -> Vec<CanonBoard> {
    let mut out = Vec::new();
    if k == 0 {
        return vec![CanonBoard { mask: 0, orbit: 1 }];
    }
    let mut m: u64 = (1 << k) - 1;
    while m < 1 << 52 {
        let s = suit_masks(m);
        if s[0] <= s[1] && s[1] <= s[2] && s[2] <= s[3] {
            // Permutations qui fixent le board : produit des factorielles des masques répétés.
            let mut fixing = 1u8;
            let mut i = 0;
            while i < 4 {
                let mut j = i;
                while j < 4 && s[j] == s[i] {
                    j += 1;
                }
                fixing *= [1, 1, 2, 6, 24][j - i];
                i = j;
            }
            out.push(CanonBoard {
                mask: m,
                orbit: 24 / fixing,
            });
        }
        // Gosper : sous-ensemble suivant de même cardinal.
        let c = m.isolate_lowest_one();
        let r = m + c;
        m = (((r ^ m) >> 2) / c) | r;
    }
    out
}

/// Mains d'un board canonique regroupées par indice canonique : `(indice, multiplicité, main)`,
/// indices croissants, `main` le premier représentant rencontré. La masse brute de l'indice (son
/// nombre de couples (main, board) réels) vaut `multiplicité × orbite du board` : chaque board de
/// l'orbite porte autant de mains de la classe, et une classe n'a qu'une orbite de boards.
pub(crate) fn board_groups(ix: &Indexer, board: &[Card]) -> Vec<(u32, u8, [Card; 2])> {
    let bm = card_mask(board);
    let mut v: Vec<(u32, [Card; 2])> = Vec::with_capacity(1176);
    for a in 0..52u8 {
        if bm >> a & 1 == 1 {
            continue;
        }
        for b in a + 1..52 {
            if bm >> b & 1 == 0 {
                let h = [Card(a), Card(b)];
                v.push((ix.index(h, board), h));
            }
        }
    }
    v.sort_by_key(|&(i, _)| i);
    let mut out: Vec<(u32, u8, [Card; 2])> = Vec::with_capacity(v.len());
    for (i, h) in v {
        match out.last_mut() {
            Some(last) if last.0 == i => last.1 += 1,
            _ => out.push((i, 1, h)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::{flop_indexer, turn_indexer};

    fn cards(s: &str) -> Vec<Card> {
        s.as_bytes()
            .chunks(2)
            .map(|p| Card::parse(std::str::from_utf8(p).unwrap()).unwrap())
            .collect()
    }

    fn board5(s: &str) -> [Card; 5] {
        cards(s).try_into().unwrap()
    }

    #[test]
    fn royal_flush_ehs_is_one() {
        let h = cards("AhKh");
        let b: [Card; 5] = cards("QhJhTh2c3d").try_into().unwrap();
        assert_eq!(river_ehs([h[0], h[1]], &b), 1.0);
    }

    #[test]
    fn known_river_ehs() {
        // Quinte flush royale au board : tout le monde partage.
        let b = board5("AsKsQsJsTs");
        assert_eq!(
            river_ehs([Card::parse("2c").unwrap(), Card::parse("3d").unwrap()], &b),
            0.5
        );
        assert!(river_levels_board(&b).iter().all(|&(_, l)| l == 990));
        // 7-2 dépareillé sur un board sec sans paire : bat seulement quelques mains.
        let b = board5("AsKdQh9c4s");
        let low = river_ehs([Card::parse("7d").unwrap(), Card::parse("2c").unwrap()], &b);
        assert!(low > 0.0 && low < 0.15, "{low}");
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn board_batch_matches_reference() {
        let mut x = 0x0123_4567_89ab_cdefu64;
        for _ in 0..5 {
            let mut m = 0u64;
            let mut board = [Card(0); 5];
            let mut n = 0;
            while n < 5 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let c = (x % 52) as u8;
                if m & 1 << c == 0 {
                    m |= 1 << c;
                    board[n] = Card(c);
                    n += 1;
                }
            }
            let batch = river_ehs_board(&board);
            assert_eq!(batch.len(), 1081);
            for (hole, ehs) in batch {
                let r = river_ehs(hole, &board);
                assert!(
                    (ehs - r).abs() <= 1e-6,
                    "{hole:?} {board:?} : {ehs} contre {r}"
                );
            }
        }
    }

    #[test]
    fn nut_hands_fill_last_bin() {
        let h = cards("AhKh");
        // EHS lue à travers l'indexeur : on la recalcule par la référence sur le représentant.
        let reference = |i: u32| {
            let (hole, board) = river_indexer().unindex(i);
            river_ehs(hole, &board.try_into().unwrap())
        };
        let turn = ehs_histogram([h[0], h[1]], &cards("QhJhTh2c"), &reference, 50);
        assert_eq!(turn.len(), 50);
        assert_eq!(turn[49], 1.0);
        assert_eq!(turn.iter().sum::<f32>(), 1.0);
    }

    #[test]
    fn counts_cover_all_runouts() {
        let h = cards("7c2d");
        let mut counts = vec![0u32; 7];
        ehs_counts([h[0], h[1]], &cards("AsKdQh9c"), &|_| 0.3, &mut counts);
        assert_eq!(counts, [0, 0, 46, 0, 0, 0, 0]);
        ehs_counts([h[0], h[1]], &cards("AsKdQh"), &|_| 1.0, &mut counts);
        assert_eq!(counts, [0, 0, 0, 0, 0, 0, 1081]);
    }

    #[test]
    fn canonical_board_counts() {
        // Boards à permutation des couleurs près (lemme de Burnside) ; les orbites couvrent tout.
        for (k, n, all) in [(3, 1_755, 22_100u64), (4, 16_432, 270_725)] {
            let boards = canonical_boards(k);
            assert_eq!(boards.len(), n, "k = {k}");
            assert_eq!(boards.iter().map(|b| b.orbit as u64).sum::<u64>(), all);
        }
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn canonical_river_boards() {
        let boards = canonical_boards(5);
        assert_eq!(boards.len(), 134_459);
        let total: u64 = boards.iter().map(|b| b.orbit as u64).sum();
        assert_eq!(total, 2_598_960);
    }

    /// Les groupes d'un board canonique, pondérés par l'orbite, couvrent chaque classe flop et
    /// donnent les C(52, 2) × C(50, 3) couples réels.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn flop_class_weights() {
        let ix = flop_indexer();
        let mut weight = vec![0u32; ix.size() as usize];
        for b in canonical_boards(3) {
            for (i, m, _) in board_groups(ix, &b.cards()) {
                assert_eq!(weight[i as usize], 0, "indice {i} sur deux boards");
                weight[i as usize] = m as u32 * b.orbit as u32;
            }
        }
        assert!(weight.iter().all(|&w| (1..=24).contains(&w)));
        assert_eq!(weight.iter().map(|&w| w as u64).sum::<u64>(), 1326 * 19_600);
    }

    #[test]
    fn groups_merge_symmetric_hands() {
        // Board monocolore à pique : échanger cœur, carreau et trèfle le fixe.
        let board = cards("2s7sQsKs");
        let groups = board_groups(turn_indexer(), &board);
        assert_eq!(groups.iter().map(|g| g.1 as u32).sum::<u32>(), 1128);
        let find = |h: &str| {
            let h = cards(h);
            let i = turn_indexer().index([h[0], h[1]], &board);
            groups.iter().find(|g| g.0 == i).unwrap().1
        };
        // Paire d'as dans deux couleurs autres que pique : 3 combos équivalents.
        assert_eq!(find("AhAd"), 3);
        // As de pique + as d'une autre couleur : 3 combos.
        assert_eq!(find("AsAh"), 3);
        // As-roi de cœur : assorti hors pique, 3 combos.
        assert_eq!(find("AhKh"), 3);
        // As de cœur, roi de carreau : 6 combos.
        assert_eq!(find("AhKd"), 6);
    }
}
