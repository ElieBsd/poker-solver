//! Contrôles longs en debug (de quelques secondes à quelques minutes en release), lancés par les
//! tests `#[ignore = "long"]` et, plus tard, par le job `selftest` de l'ouvrier.

use crate::cards::Card;
use crate::eval::{card_mask, category, eval_mask};
use crate::iso::Indexer;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Résultat d'un contrôle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

/// Mains de 7 cartes par catégorie (spec § 13.1), de la carte haute à la quinte flush.
pub const SEVEN_CARD_EXPECTED: [u64; 9] = [
    23_294_460, 58_627_800, 31_433_400, 6_461_620, 6_180_020, 4_047_644, 3_473_184, 224_848, 41_584,
];

/// Tous les cœurs de la machine (fils par défaut des contrôles).
pub fn all_cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Énumère les C(52, 7) = 133 784 560 mains de 7 cartes et compare les comptes par catégorie à la
/// spec. Le travail est découpé par première carte entre `threads` fils.
pub fn seven_card_categories(threads: usize) -> Check {
    let start = std::time::Instant::now();
    let threads = threads.max(1);
    let next = std::sync::atomic::AtomicU32::new(0);
    let counts = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut counts = [0u64; 9];
                    loop {
                        let c0 = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if c0 > 52 - 7 {
                            break;
                        }
                        count_from(c0, &mut counts);
                    }
                    counts
                })
            })
            .collect();
        let mut total = [0u64; 9];
        for h in handles {
            for (t, c) in total.iter_mut().zip(h.join().expect("fil du contrôle")) {
                *t += c;
            }
        }
        total
    });
    let total: u64 = counts.iter().sum();
    let ok = counts == SEVEN_CARD_EXPECTED && total == 133_784_560;
    let list = |v: &[u64; 9]| v.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
    Check {
        name: "Mains de 7 cartes par catégorie".into(),
        ok,
        detail: format!(
            "obtenu [{}] (total {total}), attendu [{}] (total 133784560) ; {threads} fils, {:.2} s",
            list(&counts),
            list(&SEVEN_CARD_EXPECTED),
            start.elapsed().as_secs_f64()
        ),
    }
}

/// Mains de 7 cartes dont la plus petite carte est `c0`.
fn count_from(c0: u32, counts: &mut [u64; 9]) {
    let m0 = 1u64 << c0;
    for c1 in c0 + 1..47 {
        let m1 = m0 | 1 << c1;
        for c2 in c1 + 1..48 {
            let m2 = m1 | 1 << c2;
            for c3 in c2 + 1..49 {
                let m3 = m2 | 1 << c3;
                for c4 in c3 + 1..50 {
                    let m4 = m3 | 1 << c4;
                    for c5 in c4 + 1..51 {
                        let m5 = m4 | 1 << c5;
                        for c6 in c5 + 1..52 {
                            counts[category(eval_mask(m5 | 1 << c6)) as usize] += 1;
                        }
                    }
                }
            }
        }
    }
}

/// Indexeur d'isomorphisme avec `board_len` cartes au board (spec § 13.1) : énumère tous les
/// couples (main, board non ordonné), vérifie que chaque indice est dans `0..size` et que tous sont
/// atteints, puis que `index(unindex(i)) == i` pour tout `i`. Les mains sont réparties entre les
/// `threads` fils par un compteur atomique, chaque fil marquant les indices atteints dans son propre
/// bitset.
pub fn indexer_exhaustive(board_len: usize, threads: usize) -> Check {
    let start = std::time::Instant::now();
    let threads = threads.max(1);
    let ix = Indexer::new(board_len);
    let size = ix.size() as usize;
    let holes: Vec<[Card; 2]> = (0..52u8)
        .flat_map(|a| (a + 1..52).map(move |b| [Card(a), Card(b)]))
        .collect();
    let next = AtomicUsize::new(0);
    let (seen, enumerated, out_of_range) = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut seen = vec![0u64; size.div_ceil(64)];
                    let (mut enumerated, mut out_of_range) = (0u64, 0u64);
                    let mut board = Vec::with_capacity(board_len);
                    loop {
                        let h = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&hole) = holes.get(h) else { break };
                        let rest: Vec<Card> =
                            (0..52u8).map(Card).filter(|c| !hole.contains(c)).collect();
                        for_each_subset(&rest, board_len, &mut board, &mut |b| {
                            let i = ix.index(hole, b) as usize;
                            enumerated += 1;
                            if i < size {
                                seen[i / 64] |= 1 << (i % 64);
                            } else {
                                out_of_range += 1;
                            }
                        });
                    }
                    (seen, enumerated, out_of_range)
                })
            })
            .collect();
        let mut total = (vec![0u64; size.div_ceil(64)], 0u64, 0u64);
        for handle in handles {
            let (seen, e, o) = handle.join().expect("fil du contrôle");
            for (t, s) in total.0.iter_mut().zip(seen) {
                *t |= s;
            }
            total.1 += e;
            total.2 += o;
        }
        total
    });
    let reached: u64 = seen.iter().map(|w| w.count_ones() as u64).sum();
    let next = AtomicUsize::new(0);
    let chunk = 1 << 16;
    let round_trip_failures: u64 = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut failures = 0u64;
                    loop {
                        let lo = next.fetch_add(chunk, Ordering::Relaxed);
                        if lo >= size {
                            break;
                        }
                        for i in lo..(lo + chunk).min(size) {
                            let (hole, board) = ix.unindex(i as u32);
                            let mut all = board.clone();
                            all.extend(hole);
                            let ok = board.len() == board_len
                                && card_mask(&all).count_ones() as usize == board_len + 2
                                && ix.index(hole, &board) as usize == i;
                            failures += u64::from(!ok);
                        }
                    }
                    failures
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("fil du contrôle"))
            .sum()
    });
    let expected = 1326 * binom(50, board_len as u64);
    let ok = enumerated == expected
        && out_of_range == 0
        && reached == size as u64
        && round_trip_failures == 0;
    Check {
        name: format!("Indexeur d'isomorphisme, board de {board_len} cartes"),
        ok,
        detail: format!(
            "taille {size} ; {enumerated} couples (main, board) énumérés (attendu {expected}), \
             {reached} indices atteints, {out_of_range} hors bornes, {round_trip_failures} échecs \
             d'aller-retour ; {threads} fils, {:.2} s",
            start.elapsed().as_secs_f64()
        ),
    }
}

/// Appelle `f` sur chaque sous-ensemble de `k` cartes de `cards` (ordre croissant des positions).
fn for_each_subset(cards: &[Card], k: usize, buf: &mut Vec<Card>, f: &mut impl FnMut(&[Card])) {
    if buf.len() == k {
        f(buf);
        return;
    }
    let need = k - buf.len();
    for i in 0..=cards.len() - need {
        buf.push(cards[i]);
        for_each_subset(&cards[i + 1..], k, buf, f);
        buf.pop();
    }
}

fn binom(n: u64, k: u64) -> u64 {
    (0..k).fold(1, |acc, j| acc * (n - j) / (j + 1))
}
