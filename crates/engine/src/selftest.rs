//! Contrôles longs (minutes), lancés par les tests `#[ignore = "long"]` et par le job `selftest`.

use crate::eval::{category, eval_mask};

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

/// Énumère les C(52, 7) = 133 784 560 mains de 7 cartes et compare les comptes par catégorie à la
/// spec. Le travail est découpé par première carte entre les fils disponibles.
pub fn seven_card_categories() -> Check {
    let start = std::time::Instant::now();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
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
