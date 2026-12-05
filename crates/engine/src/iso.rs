//! Indexeur d'isomorphisme (spec § 6.1) : bijection entre les couples (main, board non ordonné) à
//! permutation des couleurs près et `0..size`.

use crate::cards::Card;
use std::sync::OnceLock;

// Algorithme de Waugh (2013) à deux tours, (main, board). Pour chaque couleur, `h` cartes privées
// et `b` cartes du board : son « code » vaut `h × 6 + b` et sa « signature » numérote le couple
// (rangs privés H, rangs du board B) parmi les `N(code) = C(13, h) × C(13 − h, b)` possibles :
// `colex(H) × C(13 − h, b) + colex(B tassé)`, où « tassé » retire de B les rangs de H (ils ne
// peuvent pas y être). Une classe d'isomorphisme est un multiensemble de quatre (code, signature) :
// on trie les couleurs par (code, signature) décroissants. Les « configurations » (codes triés)
// sont numérotées dans l'ordre et reçoivent chacune une plage d'indices ; dans une configuration,
// chaque groupe de couleurs de même code contribue un rang de multiensemble (système
// combinatoire), combinés en base mixte, le premier groupe en poids fort.

/// Nombre de codes de couleur : `h` de 0 à 2, `b` de 0 à 5.
const CODES: usize = 18;

const fn binom(n: u32, k: u32) -> u64 {
    if k > n {
        return 0;
    }
    let mut acc = 1u64;
    let mut j = 0;
    while j < k {
        acc = acc * (n - j) as u64 / (j + 1) as u64;
        j += 1;
    }
    acc
}

/// `C(n, k)` pour les petits `k` des multiensembles (au plus 3 couleurs de même code non vide).
#[inline]
fn small_binom(n: u64, k: usize) -> u64 {
    match k {
        1 => n,
        2 => n * n.saturating_sub(1) / 2,
        3 => n * n.saturating_sub(1) * n.saturating_sub(2) / 6,
        _ => binom(n as u32, k as u32),
    }
}

/// Rang colexicographique d'un ensemble de rangs parmi ceux de même cardinal :
/// `Σ C(r_i, i)` pour les rangs croissants `r_1 < r_2 < …`.
static COLEX: [u16; 1 << 13] = {
    let mut t = [0u16; 1 << 13];
    let mut m = 0;
    while m < 1 << 13 {
        let (mut idx, mut i, mut r) = (0u64, 0u32, 0u32);
        while r < 13 {
            if m >> r & 1 == 1 {
                i += 1;
                idx += binom(r, i);
            }
            r += 1;
        }
        t[m] = idx as u16;
        m += 1;
    }
    t
};

/// `C(13 − h, b)` par code : nombre d'ensembles B possibles une fois H fixé.
const BOARD_SETS: [u32; CODES] = {
    let mut t = [0u32; CODES];
    let mut c = 0;
    while c < CODES {
        t[c] = binom(13 - (c / 6) as u32, (c % 6) as u32) as u32;
        c += 1;
    }
    t
};

/// `N(code) = C(13, h) × C(13 − h, b)` : nombre de signatures d'une couleur.
const SIGNATURES: [u32; CODES] = {
    let mut t = [0u32; CODES];
    let mut c = 0;
    while c < CODES {
        t[c] = binom(13, (c / 6) as u32) as u32 * BOARD_SETS[c];
        c += 1;
    }
    t
};

/// Retire de `b` les positions de `h` (disjoints) : chaque rang de `b` descend du nombre de rangs
/// de `h` situés en dessous.
#[inline]
fn compress(mut b: u16, mut h: u16) -> u16 {
    while h != 0 {
        let low = (1u16 << (15 - h.leading_zeros())) - 1;
        b = (b & low) | ((b >> 1) & !low);
        h &= low;
    }
    b
}

/// Inverse de `compress` : réinsère les positions de `h`.
fn expand(mut b: u16, mut h: u16) -> u16 {
    while h != 0 {
        let low = (1u16 << h.trailing_zeros()) - 1;
        b = (b & low) | ((b & !low) << 1);
        h &= h - 1;
    }
    b
}

/// Nombre de multiensembles de taille `m` tirés parmi `n` valeurs : `C(n + m − 1, m)`.
#[inline]
fn multisets(n: u32, m: usize) -> u64 {
    small_binom(n as u64 + m as u64 - 1, m)
}

/// Clé de la table des configurations : codes triés en base 18.
#[inline]
fn config_key(codes: [u32; 4]) -> usize {
    ((codes[0] as usize * CODES + codes[1] as usize) * CODES + codes[2] as usize) * CODES
        + codes[3] as usize
}

/// Groupes de couleurs de même code dans des codes triés : (début, taille), codes nuls exclus.
fn groups(codes: [u32; 4]) -> impl Iterator<Item = (usize, usize)> {
    let mut i = 0;
    std::iter::from_fn(move || {
        if i >= 4 || codes[i] == 0 {
            return None;
        }
        let start = i;
        while i < 4 && codes[i] == codes[start] {
            i += 1;
        }
        Some((start, i - start))
    })
}

struct Config {
    offset: u32,
    codes: [u32; 4],
}

/// Indexeur d'un tour : deux cartes privées et un board non ordonné de `board_len` cartes.
pub struct Indexer {
    board_len: usize,
    size: u32,
    configs: Vec<Config>,
    /// Numéro de configuration par `config_key`, `u16::MAX` si aucune.
    config_of: Vec<u16>,
    /// Ensembles de rangs de chaque cardinal (0 à 5), dans l'ordre colexicographique.
    uncolex: [Vec<u16>; 6],
}

impl Indexer {
    /// `board_len` : 0 (préflop), 3, 4 ou 5 (toute valeur de 0 à 5 fonctionne).
    pub fn new(board_len: usize) -> Indexer {
        assert!(board_len <= 5, "board de {board_len} cartes");
        let mut configs = Vec::new();
        let mut config_of = vec![u16::MAX; CODES.pow(4)];
        let mut offset = 0u64;
        for c0 in 0..CODES as u32 {
            for c1 in 0..=c0 {
                for c2 in 0..=c1 {
                    for c3 in 0..=c2 {
                        let codes = [c0, c1, c2, c3];
                        let h: u32 = codes.iter().map(|c| c / 6).sum();
                        let b: u32 = codes.iter().map(|c| c % 6).sum();
                        if h != 2 || b as usize != board_len {
                            continue;
                        }
                        config_of[config_key(codes)] = configs.len() as u16;
                        configs.push(Config {
                            offset: offset as u32,
                            codes,
                        });
                        offset += groups(codes)
                            .map(|(s, m)| multisets(SIGNATURES[codes[s] as usize], m))
                            .product::<u64>();
                    }
                }
            }
        }
        let size = u32::try_from(offset).expect("taille de l'indexeur hors de u32");
        let mut uncolex: [Vec<u16>; 6] = Default::default();
        for (k, list) in uncolex.iter_mut().enumerate() {
            *list = vec![0; binom(13, k as u32) as usize];
        }
        for m in 0u16..1 << 13 {
            if let Some(list) = uncolex.get_mut(m.count_ones() as usize) {
                list[COLEX[m as usize] as usize] = m;
            }
        }
        Indexer {
            board_len,
            size,
            configs,
            config_of,
            uncolex,
        }
    }

    /// Nombre de classes d'isomorphisme.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Indice de la classe de (main, board) ; l'ordre des cartes est indifférent.
    ///
    /// Contrat d'entrée : `board.len()` égale le `board_len` de l'indexeur et les `2 + board_len`
    /// cartes sont distinctes. Ce n'est vérifié qu'en debug (`debug_assert`) : en release, une
    /// entrée hors contrat donne un indice faux ou une panique (configuration absente de la table).
    pub fn index(&self, hole: [Card; 2], board: &[Card]) -> u32 {
        debug_assert_eq!(board.len(), self.board_len);
        let mut hm = [0u16; 4];
        let mut bm = [0u16; 4];
        for c in hole {
            hm[(c.0 & 3) as usize] |= 1 << (c.0 >> 2);
        }
        for c in board {
            bm[(c.0 & 3) as usize] |= 1 << (c.0 >> 2);
        }
        debug_assert_eq!(
            (0..4)
                .map(|s| hm[s].count_ones() + bm[s].count_ones())
                .sum::<u32>(),
            2 + self.board_len as u32,
            "cartes en double"
        );
        debug_assert!((0..4).all(|s| hm[s] & bm[s] == 0), "cartes en double");
        // Clé de tri d'une couleur : code << 16 | signature (signature < 36 036).
        let mut keys = [0u32; 4];
        for s in 0..4 {
            let (h, b) = (hm[s], bm[s]);
            let code = (h.count_ones() * 6 + b.count_ones()) as usize;
            let sig =
                COLEX[h as usize] as u32 * BOARD_SETS[code] + COLEX[compress(b, h) as usize] as u32;
            keys[s] = (code as u32) << 16 | sig;
        }
        sort4_desc(&mut keys);
        let codes = keys.map(|k| k >> 16);
        let config = &self.configs[self.config_of[config_key(codes)] as usize];
        let mut within = 0u64;
        for (start, m) in groups(codes) {
            // Rang du multiensemble : signatures croissantes x_t, Σ C(x_t + t, t + 1).
            let mut rank = 0u64;
            for t in 0..m {
                let x = (keys[start + m - 1 - t] & 0xffff) as u64;
                rank += small_binom(x + t as u64, t + 1);
            }
            within = within * multisets(SIGNATURES[codes[start] as usize], m) + rank;
        }
        config.offset + within as u32
    }

    /// Représentant canonique de la classe `idx` : couleurs attribuées dans l'ordre de tri.
    pub fn unindex(&self, idx: u32) -> ([Card; 2], Vec<Card>) {
        assert!(idx < self.size, "indice {idx} hors de 0..{}", self.size);
        let config = &self.configs[self.configs.partition_point(|c| c.offset <= idx) - 1];
        let codes = config.codes;
        let mut within = (idx - config.offset) as u64;
        let mut sigs = [0u32; 4];
        let list: Vec<(usize, usize)> = groups(codes).collect();
        for &(start, m) in list.iter().rev() {
            let n = SIGNATURES[codes[start] as usize];
            let radix = multisets(n, m);
            let mut rank = within % radix;
            within /= radix;
            for t in (0..m).rev() {
                // Plus grand y tel que C(y, t + 1) ≤ rang, y dans [t, n − 1 + t].
                let (mut lo, mut hi) = (t as u64, n as u64 - 1 + t as u64);
                while lo < hi {
                    let mid = (lo + hi).div_ceil(2);
                    if small_binom(mid, t + 1) <= rank {
                        lo = mid;
                    } else {
                        hi = mid - 1;
                    }
                }
                rank -= small_binom(lo, t + 1);
                sigs[start + m - 1 - t] = (lo - t as u64) as u32;
            }
        }
        let mut hole = Vec::with_capacity(2);
        let mut board = Vec::with_capacity(self.board_len);
        for suit in 0..4 {
            let code = codes[suit] as usize;
            let (h, b) = (code / 6, code % 6);
            let hm = self.uncolex[h][(sigs[suit] / BOARD_SETS[code]) as usize];
            let bm = expand(
                self.uncolex[b][(sigs[suit] % BOARD_SETS[code]) as usize],
                hm,
            );
            for r in 0..13u8 {
                if hm >> r & 1 == 1 {
                    hole.push(Card::new(r, suit as u8));
                }
                if bm >> r & 1 == 1 {
                    board.push(Card::new(r, suit as u8));
                }
            }
        }
        ([hole[0], hole[1]], board)
    }
}

/// Tri décroissant de quatre clés (réseau de cinq comparaisons).
#[inline]
fn sort4_desc(k: &mut [u32; 4]) {
    for (a, b) in [(0, 1), (2, 3), (0, 2), (1, 3), (1, 2)] {
        if k[a] < k[b] {
            k.swap(a, b);
        }
    }
}

/// Indexeur du flop (3 cartes au board), construit une fois.
pub fn flop_indexer() -> &'static Indexer {
    static I: OnceLock<Indexer> = OnceLock::new();
    I.get_or_init(|| Indexer::new(3))
}

/// Indexeur de la turn (4 cartes au board), construit une fois.
pub fn turn_indexer() -> &'static Indexer {
    static I: OnceLock<Indexer> = OnceLock::new();
    I.get_or_init(|| Indexer::new(4))
}

/// Indexeur de la river (5 cartes au board), construit une fois.
pub fn river_indexer() -> &'static Indexer {
    static I: OnceLock<Indexer> = OnceLock::new();
    I.get_or_init(|| Indexer::new(5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selftest;
    use proptest::prelude::*;

    fn run(check: selftest::Check) {
        println!("{} : {}", check.name, check.detail);
        assert!(check.ok, "{}", check.detail);
    }

    #[test]
    fn sizes() {
        assert_eq!(Indexer::new(0).size(), 169);
        assert_eq!(flop_indexer().size(), 1_286_792);
        assert_eq!(turn_indexer().size(), 13_960_050);
        assert_eq!(river_indexer().size(), 123_156_254);
    }

    #[test]
    fn preflop_exhaustive() {
        let ix = Indexer::new(0);
        let mut seen = vec![0u32; 169];
        for a in 0..52u8 {
            for b in a + 1..52 {
                let i = ix.index([Card(a), Card(b)], &[]);
                assert!(i < 169, "{i}");
                seen[i as usize] += 1;
                // Ordre des cartes privées indifférent.
                assert_eq!(ix.index([Card(b), Card(a)], &[]), i);
            }
        }
        // 13 paires × 6, 78 assorties × 4, 78 dépareillées × 12.
        let mut sizes = seen.clone();
        sizes.sort_unstable();
        assert_eq!(sizes.iter().filter(|&&n| n == 4).count(), 78);
        assert_eq!(sizes.iter().filter(|&&n| n == 6).count(), 13);
        assert_eq!(sizes.iter().filter(|&&n| n == 12).count(), 78);
        for i in 0..169 {
            let (hole, board) = ix.unindex(i);
            assert!(board.is_empty());
            assert_ne!(hole[0], hole[1]);
            assert_eq!(ix.index(hole, &board), i);
        }
    }

    #[test]
    fn known_classes() {
        let c = |s: &str| Card::parse(s).unwrap();
        let ix = flop_indexer();
        // Même classe : couleurs permutées (s↔h, d↔c), board dans un autre ordre.
        assert_eq!(
            ix.index([c("As"), c("Kh")], &[c("2s"), c("7d"), c("Qc")]),
            ix.index([c("Ah"), c("Ks")], &[c("Qd"), c("2h"), c("7c")])
        );
        // Classes différentes : la couleur de l'as change de board.
        assert_ne!(
            ix.index([c("As"), c("Kh")], &[c("2s"), c("7d"), c("Qc")]),
            ix.index([c("As"), c("Kh")], &[c("2h"), c("7d"), c("Qc")])
        );
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn flop_exhaustive() {
        run(selftest::indexer_exhaustive(3, selftest::all_cores()));
    }

    #[test]
    #[ignore = "long"]
    fn turn_exhaustive() {
        run(selftest::indexer_exhaustive(4, selftest::all_cores()));
    }

    #[test]
    #[ignore = "long"]
    fn river_exhaustive() {
        run(selftest::indexer_exhaustive(5, selftest::all_cores()));
    }

    /// Coût d'un appel à `index` à la river, un fil (release).
    #[test]
    #[ignore = "timing"]
    fn index_timing() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let hands: Vec<[Card; 7]> = (0..1 << 20)
            .map(|_| {
                let mut m = 0u64;
                let mut h = [Card(0); 7];
                let mut n = 0;
                while n < 7 {
                    let c = (next() % 52) as u8;
                    if m & 1 << c == 0 {
                        m |= 1 << c;
                        h[n] = Card(c);
                        n += 1;
                    }
                }
                h
            })
            .collect();
        let ix = river_indexer();
        let rounds = 20;
        let start = std::time::Instant::now();
        let mut acc = 0u64;
        for _ in 0..rounds {
            for h in &hands {
                let h = std::hint::black_box(h);
                acc = acc.wrapping_add(ix.index([h[0], h[1]], &h[2..]) as u64);
            }
        }
        let secs = start.elapsed().as_secs_f64();
        let n = (rounds * hands.len()) as f64;
        println!(
            "index_timing : {n} appels en {secs:.3} s, {:.1} ns par appel (somme {acc})",
            secs / n * 1e9
        );
    }

    fn deal(ids: &[u8]) -> ([Card; 2], Vec<Card>) {
        (
            [Card(ids[0]), Card(ids[1])],
            ids[2..].iter().map(|&i| Card(i)).collect(),
        )
    }

    proptest! {
        #[test]
        fn round_trip_and_suit_invariance(
            (ids, board_len) in (3usize..=5).prop_flat_map(|k| (
                proptest::sample::subsequence((0u8..52).collect::<Vec<_>>(), 2 + k).prop_shuffle(),
                Just(k),
            )),
            perm in Just(vec![0u8, 1, 2, 3]).prop_shuffle(),
            board_order in Just(vec![0usize, 1, 2, 3, 4]).prop_shuffle(),
        ) {
            let ix = match board_len {
                3 => flop_indexer(),
                4 => turn_indexer(),
                _ => river_indexer(),
            };
            let (hole, board) = deal(&ids);
            let i = ix.index(hole, &board);
            prop_assert!(i < ix.size());
            let (h2, b2) = ix.unindex(i);
            prop_assert_eq!(b2.len(), board_len);
            prop_assert_eq!(ix.index(h2, &b2), i);
            // Permutation des couleurs, cartes privées échangées, board dans un autre ordre.
            let p = |c: &Card| Card::new(c.rank(), perm[c.suit() as usize]);
            let order: Vec<usize> = board_order.iter().copied().filter(|&o| o < board_len).collect();
            let board_p: Vec<Card> = order.iter().map(|&o| p(&board[o])).collect();
            prop_assert_eq!(ix.index([p(&hole[1]), p(&hole[0])], &board_p), i);
        }
    }
}
