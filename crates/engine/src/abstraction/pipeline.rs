//! Construction des tables (`build`) et estimation de sa durée (`estimate_build_seconds`).
//!
//! Étapes, chacune reprise si son fichier existe déjà dans le dossier de sortie (écrits
//! atomiquement) :
//! 1. EHS river de chaque indice canonique, par board canonique (`river_ehs.bin` : masse brute de
//!    chaque niveau d'EHS, puis le niveau de chaque indice en `u16`, ≈ 246 Mo ; supprimé à la fin) ;
//! 2. `river.bin` : quantiles de même masse des niveaux ;
//! 3. `turn.bin` : histogramme de l'EHS river sur les 46 rivers de chaque indice turn, k-means ;
//! 4. `flop.bin` : histogramme sur les 1 081 couples turn/river de chaque indice flop, k-means ;
//! 5. `manifest.json` (empreintes, identifiant).
//!
//! `build.json` garde la configuration : s'il diffère, les tables d'une autre configuration sont
//! effacées avant de reprendre (l'EHS river, qui n'en dépend pas, est gardée).

use super::ehs::{
    CanonBoard, LEVELS, board_groups, canonical_boards, ehs_counts, level_to_ehs,
    river_levels_board,
};
use super::kmeans::{
    CountRows, Phase, SplitMix64, kmeans_rows, quantile_buckets, time_assign_pass,
};
use super::tables::{
    FLOP_FILE, MANIFEST_FILE, RIVER_FILE, TURN_FILE, read_u16_le, write_atomic, write_manifest,
    write_u16_le,
};
use super::{AbstractionConfig, par_map};
use crate::cards::Card;
use crate::iso::{Indexer, flop_indexer, river_indexer, turn_indexer};
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::time::Instant;

const RIVER_EHS_FILE: &str = "river_ehs.bin";
const BUILD_FILE: &str = "build.json";

/// Couples (main, board) réels : C(52, 2) × C(50, k).
const RAW_FLOP: u64 = 1326 * 19_600;
const RAW_TURN: u64 = 1326 * 230_300;
const RAW_RIVER: u64 = 1326 * 2_118_760;

/// Boards traités entre deux rapports d'avancement : boards river, puis turn et flop par fil.
const RIVER_BATCH: usize = 512;
const BOARDS_PER_THREAD: usize = 16;

/// Avancement d'une étape de la construction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildProgress {
    pub stage: String,
    pub done: u64,
    pub total: u64,
}

fn report(progress: &dyn Fn(&BuildProgress), stage: &str, done: u64, total: u64) {
    progress(&BuildProgress {
        stage: stage.to_string(),
        done,
        total,
    });
}

fn invalid(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// Niveau d'EHS de chaque main des boards river canoniques `boards` : `sink(indice, niveau,
/// orbite du board)` pour chacune des 1 081 mains de chaque board (un indice peut revenir
/// plusieurs fois sur un même board, avec le même niveau ; la somme des orbites reçues par un
/// indice est sa masse brute).
pub(crate) fn river_levels_stage(
    boards: &[CanonBoard],
    threads: usize,
    progress: &mut dyn FnMut(u64, u64),
    sink: &mut dyn FnMut(u32, u16, u8),
) {
    let ix = river_indexer();
    let mut done = 0;
    for batch in boards.chunks(RIVER_BATCH) {
        let results = par_map(batch.iter().collect(), threads, |b: &CanonBoard| {
            let cards: [Card; 5] = b.cards().try_into().expect("board de 5 cartes");
            river_levels_board(&cards)
                .into_iter()
                .map(|(h, l)| (ix.index(h, &cards), l))
                .collect::<Vec<_>>()
        });
        for (b, r) in batch.iter().zip(results) {
            for (i, l) in r {
                sink(i, l, b.orbit);
            }
        }
        done += batch.len() as u64;
        progress(done, boards.len() as u64);
    }
}

/// Comptes d'EHS river de chaque indice canonique des boards `boards` (3 ou 4 cartes) :
/// `sink(indice, masse brute, comptes par case)`, une fois par indice.
pub(crate) fn histogram_stage(
    ix: &Indexer,
    boards: &[CanonBoard],
    bins: usize,
    river_ehs: &(dyn Fn(u32) -> f32 + Sync),
    threads: usize,
    progress: &mut dyn FnMut(u64, u64),
    sink: &mut dyn FnMut(u32, u8, &[u32]),
) {
    let mut done = 0;
    for batch in boards.chunks(BOARDS_PER_THREAD * threads.max(1)) {
        let results = par_map(batch.iter().collect(), threads, |b: &CanonBoard| {
            let cards = b.cards();
            let groups = board_groups(ix, &cards);
            let mut counts = vec![0u32; groups.len() * bins];
            let mut meta = Vec::with_capacity(groups.len());
            for ((i, m, h), c) in groups.into_iter().zip(counts.chunks_mut(bins)) {
                ehs_counts(h, &cards, river_ehs, c);
                let mass = m as u32 * b.orbit as u32;
                debug_assert!(mass <= 24);
                meta.push((i, mass as u8));
            }
            (meta, counts)
        });
        for (meta, counts) in results {
            for (&(i, w), c) in meta.iter().zip(counts.chunks(bins)) {
                sink(i, w, c);
            }
        }
        done += batch.len() as u64;
        progress(done, boards.len() as u64);
    }
}

/// EHS river de tous les indices : masse brute par niveau et niveau par indice.
fn compute_river_ehs(
    threads: usize,
    progress: &dyn Fn(&BuildProgress),
) -> io::Result<(Vec<u64>, Vec<u16>)> {
    let n = river_indexer().size() as usize;
    let mut ehs = vec![u16::MAX; n];
    let mut weights = vec![0u64; LEVELS];
    river_levels_stage(
        &canonical_boards(5),
        threads,
        &mut |d, t| report(progress, "EHS river", d, t),
        &mut |i, l, o| {
            ehs[i as usize] = l;
            weights[l as usize] += o as u64;
        },
    );
    let missing = ehs.iter().filter(|&&l| l == u16::MAX).count();
    let mass: u64 = weights.iter().sum();
    if missing > 0 || mass != RAW_RIVER {
        return Err(invalid(format!(
            "EHS river : {missing} indices non atteints, masse {mass} (attendu {RAW_RIVER})"
        )));
    }
    Ok((weights, ehs))
}

/// Lit `river_ehs.bin` s'il est complet, sinon le calcule et l'écrit.
fn river_ehs_table(
    out: &Path,
    threads: usize,
    progress: &dyn Fn(&BuildProgress),
) -> io::Result<(Vec<u64>, Vec<u16>)> {
    let path = out.join(RIVER_EHS_FILE);
    let n = river_indexer().size() as usize;
    let len = (8 * LEVELS + 2 * n) as u64;
    if fs::metadata(&path).is_ok_and(|m| m.len() == len) {
        report(progress, "EHS river (reprise)", 0, 1);
        let mut r = BufReader::with_capacity(1 << 20, File::open(&path)?);
        let mut head = vec![0u8; 8 * LEVELS];
        r.read_exact(&mut head)?;
        let weights = head
            .as_chunks::<8>()
            .0
            .iter()
            .map(|&b| u64::from_le_bytes(b))
            .collect();
        let ehs = read_u16_le(&mut r, n)?;
        report(progress, "EHS river (reprise)", 1, 1);
        return Ok((weights, ehs));
    }
    let (weights, ehs) = compute_river_ehs(threads, progress)?;
    write_atomic(&path, |w| {
        for &x in &weights {
            w.write_all(&x.to_le_bytes())?;
        }
        write_u16_le(w, &ehs)
    })?;
    Ok((weights, ehs))
}

/// Refuse une table dont un bucket est vide (spec § 6.3).
fn check_nonempty(street: &str, labels: impl Iterator<Item = u16>, k: u16) -> io::Result<()> {
    let mut count = vec![0u64; k as usize];
    for l in labels {
        count[l as usize] += 1;
    }
    let empty = count.iter().filter(|&&c| c == 0).count();
    if empty > 0 {
        return Err(invalid(format!("{street} : {empty} buckets vides sur {k}")));
    }
    Ok(())
}

/// Table river : quantiles de même masse des niveaux d'EHS.
fn river_table(weights: &[u64], ehs: &[u16], k: u16) -> io::Result<Vec<u8>> {
    let map = quantile_buckets(weights, k as usize);
    let table: Vec<u8> = ehs.iter().map(|&l| map[l as usize] as u8).collect();
    check_nonempty("river", table.iter().map(|&b| b as u16), k)?;
    Ok(table)
}

/// Cellule de fonction de répartition en comptes cumulés (u8 à la turn, u16 au flop).
trait Cell: Copy + Default + Into<f32> + Send + Sync {
    fn from_count(c: u32) -> Self;
}

impl Cell for u8 {
    fn from_count(c: u32) -> Self {
        c as u8
    }
}

impl Cell for u16 {
    fn from_count(c: u32) -> Self {
        c as u16
    }
}

/// Graine du k-means d'une street (turn 1, flop 2), dérivée de la graine de la configuration.
fn street_seed(seed: u64, street: u64) -> u64 {
    SplitMix64::new(seed ^ street).next_u64()
}

/// Table turn ou flop : histogrammes de tous les indices (comptes cumulés, forme compacte), puis
/// k-means pondéré par la masse brute. `board_len` 4 (turn) ou 3 (flop).
fn kmeans_table<T: Cell>(
    cfg: &AbstractionConfig,
    board_len: usize,
    ehs: &[u16],
    threads: usize,
    progress: &dyn Fn(&BuildProgress),
) -> io::Result<Vec<u16>> {
    let (ix, name, k, runouts, raw, street) = if board_len == 4 {
        (turn_indexer(), "turn", cfg.turn, 46.0, RAW_TURN, 1)
    } else {
        (flop_indexer(), "flop", cfg.flop, 1081.0, RAW_FLOP, 2)
    };
    let n = ix.size() as usize;
    let bins = cfg.bins;
    let mut cdf = vec![T::default(); n * bins];
    let mut weights = vec![0u8; n];
    let stage = format!("Histogrammes {name}");
    histogram_stage(
        ix,
        &canonical_boards(board_len),
        bins,
        &|i| level_to_ehs(ehs[i as usize]),
        threads,
        &mut |d, t| report(progress, &stage, d, t),
        &mut |i, w, counts| {
            weights[i as usize] = w;
            let mut acc = 0;
            for (cell, &c) in cdf[i as usize * bins..(i as usize + 1) * bins]
                .iter_mut()
                .zip(counts)
            {
                acc += c;
                *cell = T::from_count(acc);
            }
        },
    );
    let missing = weights.iter().filter(|&&w| w == 0).count();
    let mass: u64 = weights.iter().map(|&w| w as u64).sum();
    if missing > 0 || mass != raw {
        return Err(invalid(format!(
            "histogrammes {name} : {missing} indices non atteints, masse {mass} (attendu {raw})"
        )));
    }
    let rows = CountRows {
        cdf: &cdf,
        dim: bins,
        total: runouts,
        weights: &weights,
    };
    let (init, iters) = (
        format!("k-means {name} (initialisation)"),
        format!("k-means {name}"),
    );
    let (labels, _) = kmeans_rows(
        &rows,
        k as usize,
        cfg.kmeans_iters,
        street_seed(cfg.seed, street),
        threads,
        &mut |phase, d, t| {
            let stage = if phase == Phase::Init { &init } else { &iters };
            report(progress, stage, d, t)
        },
    );
    check_nonempty(name, labels.iter().copied(), k)?;
    Ok(labels)
}

/// Garde les tables de `out` si `build.json` décrit la même configuration ; sinon les efface
/// (l'EHS river, indépendante de la configuration, reste) et écrit la nouvelle.
fn prepare_out_dir(out: &Path, cfg: &AbstractionConfig) -> io::Result<()> {
    fs::create_dir_all(out)?;
    let json = serde_json::to_vec_pretty(cfg).map_err(io::Error::other)?;
    if fs::read(out.join(BUILD_FILE)).is_ok_and(|prev| prev == json) {
        return Ok(());
    }
    for f in [FLOP_FILE, TURN_FILE, RIVER_FILE, MANIFEST_FILE] {
        match fs::remove_file(out.join(f)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    write_atomic(&out.join(BUILD_FILE), |w| w.write_all(&json))
}

/// Construit les tables dans `out` (`river.bin`, `turn.bin`, `flop.bin`, `manifest.json`) ;
/// renvoie l'identifiant. Reprend après une interruption : une étape dont le fichier existe
/// n'est pas refaite. Déterministe pour une configuration donnée (le nombre de fils ne change
/// pas le résultat). Mémoire : environ 1,1 Go au plus fort (k-means turn : EHS river 246 Mo,
/// comptes cumulés 698 Mo, poids, distances et étiquettes 98 Mo).
pub fn build(
    cfg: &AbstractionConfig,
    out: &Path,
    threads: usize,
    progress: &dyn Fn(&BuildProgress),
) -> io::Result<String> {
    cfg.validate()?;
    let threads = threads.max(1);
    prepare_out_dir(out, cfg)?;
    let missing = |f: &str| !out.join(f).exists();
    if missing(RIVER_FILE) || missing(TURN_FILE) || missing(FLOP_FILE) {
        let (weights, ehs) = river_ehs_table(out, threads, progress)?;
        if missing(RIVER_FILE) {
            report(progress, "Buckets river", 0, 1);
            let table = river_table(&weights, &ehs, cfg.river)?;
            write_atomic(&out.join(RIVER_FILE), |w| w.write_all(&table))?;
            report(progress, "Buckets river", 1, 1);
        }
        drop(weights);
        if missing(TURN_FILE) {
            let labels = kmeans_table::<u8>(cfg, 4, &ehs, threads, progress)?;
            let table: Vec<u8> = labels.iter().map(|&l| l as u8).collect();
            write_atomic(&out.join(TURN_FILE), |w| w.write_all(&table))?;
        }
        if missing(FLOP_FILE) {
            let labels = kmeans_table::<u16>(cfg, 3, &ehs, threads, progress)?;
            write_atomic(&out.join(FLOP_FILE), |w| write_u16_le(w, &labels))?;
        }
    }
    report(progress, "Empreintes", 0, 1);
    let id = write_manifest(out, cfg)?;
    match fs::remove_file(out.join(RIVER_EHS_FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    report(progress, "Empreintes", 1, 1);
    Ok(id)
}

/// `count` éléments de `all` régulièrement espacés.
fn spread<T: Copy>(all: &[T], count: usize) -> Vec<T> {
    let count = count.clamp(1, all.len());
    (0..count).map(|j| all[j * all.len() / count]).collect()
}

fn seconds(f: impl FnOnce()) -> f64 {
    let start = Instant::now();
    f();
    start.elapsed().as_secs_f64()
}

/// Lignes aléatoires de comptes cumulés (pour chronométrer le k-means).
fn sample_rows<T: Cell>(n: usize, bins: usize, runouts: u32, seed: u64) -> (Vec<T>, Vec<u8>) {
    let mut rng = SplitMix64::new(seed);
    let mut cdf = Vec::with_capacity(n * bins);
    for _ in 0..n {
        let mut counts = vec![0u32; bins];
        for _ in 0..runouts {
            counts[(rng.next_u64() % bins as u64) as usize] += 1;
        }
        let mut acc = 0;
        for c in counts {
            acc += c;
            cdf.push(T::from_count(acc));
        }
    }
    (cdf, vec![1; n])
}

/// Durée estimée de chaque étape de `build` (secondes) : chaque étape est chronométrée sur un
/// échantillon régulier de boards (ou de points pour le k-means, une passe d'affectation, comptée
/// `kmeans_iters + 1` fois : les itérations et l'initialisation k-means++, de même coût), avec
/// `threads` fils, puis extrapolée. Estimation haute pour le k-means (arrêt anticipé possible).
pub(crate) fn estimate_stages(cfg: &AbstractionConfig, threads: usize) -> Vec<(String, f64)> {
    let threads = threads.max(1);
    let mut out = Vec::new();
    let river_n = river_indexer().size() as usize;
    // Fausse table d'EHS river de taille réelle (accès mémoire réalistes).
    let mut ehs: Vec<u16> = (0..river_n)
        .map(|i| (i as u64 * 2_654_435_761 % LEVELS as u64) as u16)
        .collect();
    let boards5 = canonical_boards(5);
    let sample = spread(&boards5, 512 * threads);
    let t = seconds(|| {
        river_levels_stage(&sample, threads, &mut |_, _| {}, &mut |i, l, _| {
            ehs[i as usize] = l;
        })
    });
    out.push((
        "EHS river".into(),
        t * boards5.len() as f64 / sample.len() as f64,
    ));
    let weights = vec![1u64; LEVELS];
    let part = &ehs[..river_n / 16];
    let t = seconds(|| {
        let table = river_table(&weights, part, cfg.river);
        std::hint::black_box(table.ok());
    });
    out.push(("Buckets river".into(), t * 16.0));
    for (board_len, name, k, runouts) in [(4, "turn", cfg.turn, 46), (3, "flop", cfg.flop, 1081)] {
        let ix = if board_len == 4 {
            turn_indexer()
        } else {
            flop_indexer()
        };
        let boards = canonical_boards(board_len);
        let per_thread = if board_len == 4 { 64 } else { 8 };
        let sample = spread(&boards, per_thread * threads);
        let lookup = |i: u32| level_to_ehs(ehs[i as usize]);
        let t = seconds(|| {
            histogram_stage(
                ix,
                &sample,
                cfg.bins,
                &lookup,
                threads,
                &mut |_, _| {},
                &mut |_, _, c| {
                    std::hint::black_box(c);
                },
            )
        });
        out.push((
            format!("Histogrammes {name}"),
            t * boards.len() as f64 / sample.len() as f64,
        ));
        let n_sample = (16_384 * threads).max(k as usize);
        let pass = if board_len == 4 {
            let (cdf, w) = sample_rows::<u8>(n_sample, cfg.bins, runouts, 1);
            let rows = CountRows {
                cdf: &cdf,
                dim: cfg.bins,
                total: runouts as f32,
                weights: &w,
            };
            time_assign_pass(&rows, k as usize, threads)
        } else {
            let (cdf, w) = sample_rows::<u16>(n_sample, cfg.bins, runouts, 1);
            let rows = CountRows {
                cdf: &cdf,
                dim: cfg.bins,
                total: runouts as f32,
                weights: &w,
            };
            time_assign_pass(&rows, k as usize, threads)
        };
        let n = ix.size() as f64;
        out.push((
            format!("k-means {name}"),
            pass * n / n_sample as f64 * (cfg.kmeans_iters + 1) as f64,
        ));
    }
    // Empreintes : ≈ 140 Mo de tables, chronométré sur 32 Mo.
    let buf = vec![0x5au8; 32 << 20];
    let t = seconds(|| {
        use sha2::{Digest, Sha256};
        std::hint::black_box(Sha256::digest(&buf));
    });
    let bytes = 2.0 * flop_indexer().size() as f64
        + turn_indexer().size() as f64
        + river_indexer().size() as f64;
    out.push(("Empreintes".into(), t * bytes / buf.len() as f64));
    out
}

/// Durée estimée de `build` avec `threads` fils, en secondes (somme de `estimate_stages`).
/// Alloue environ 250 Mo (fausse table d'EHS river) ; quelques secondes.
pub fn estimate_build_seconds(cfg: &AbstractionConfig, threads: usize) -> f64 {
    estimate_stages(cfg, threads).iter().map(|s| s.1).sum()
}

#[cfg(test)]
mod tests {
    use super::super::river_ehs;
    use super::super::tables::tests::temp_dir;
    use super::*;
    use std::collections::HashMap;

    /// Quelques boards river canoniques, dont des boards à symétrie (orbite < 24).
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn river_stage_matches_reference() {
        let all = canonical_boards(5);
        let mut sample = spread(&all, 6);
        sample.push(*all.iter().find(|b| b.orbit == 4).unwrap());
        let mut calls = 0;
        let mut seen = HashMap::new();
        river_levels_stage(&sample, 3, &mut |_, _| {}, &mut |i, l, o| {
            calls += 1;
            let e = seen.entry(i).or_insert((l, 0u32));
            assert_eq!(e.0, l, "indice {i}");
            e.1 += o as u32;
        });
        assert_eq!(calls, 1081 * sample.len());
        for (&i, &(l, _)) in &seen {
            let (hole, board) = river_indexer().unindex(i);
            assert_eq!(level_to_ehs(l), river_ehs(hole, &board.try_into().unwrap()));
        }
        // Masse brute : chaque board de l'orbite porte ses 1 081 mains.
        let mass: u32 = seen.values().map(|e| e.1).sum();
        assert_eq!(
            mass,
            1081 * sample.iter().map(|b| b.orbit as u32).sum::<u32>()
        );
    }

    /// Histogrammes turn de deux boards (dont un monocolore) contre une énumération directe sur
    /// le représentant de chaque indice, sans passer par l'indexeur river.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn turn_stage_matches_brute_force() {
        let all = canonical_boards(4);
        let boards: Vec<CanonBoard> = [4, 24]
            .map(|o| *all.iter().find(|b| b.orbit == o).unwrap())
            .to_vec();
        // EHS river par indice, pour toutes les rivers de ces boards (boards non canoniques).
        let mut by_index = HashMap::new();
        for b in &boards {
            let cards = b.cards();
            for r in (0..52u8).filter(|&r| b.mask >> r & 1 == 0) {
                let full: [Card; 5] = [cards[0], cards[1], cards[2], cards[3], Card(r)];
                for (h, l) in river_levels_board(&full) {
                    by_index.insert(river_indexer().index(h, &full), l);
                }
            }
        }
        let lookup = |i: u32| level_to_ehs(by_index[&i]);
        let bins = 50;
        let mut mass = 0u32;
        let mut indices = 0;
        histogram_stage(
            turn_indexer(),
            &boards,
            bins,
            &lookup,
            2,
            &mut |_, _| {},
            &mut |i, w, counts| {
                mass += w as u32;
                indices += 1;
                let (hole, board) = turn_indexer().unindex(i);
                let mut expected = vec![0u32; bins];
                for r in 0..52u8 {
                    let used = board.iter().chain(&hole).any(|c| c.0 == r);
                    if used {
                        continue;
                    }
                    let full: [Card; 5] = [board[0], board[1], board[2], board[3], Card(r)];
                    let mut hs = hole;
                    hs.sort_by_key(|c| c.0);
                    let l = river_levels_board(&full)
                        .into_iter()
                        .find(|(h, _)| *h == hs)
                        .unwrap()
                        .1;
                    let b = ((level_to_ehs(l) * bins as f32) as usize).min(bins - 1);
                    expected[b] += 1;
                }
                assert_eq!(counts, &expected[..], "indice {i}");
            },
        );
        assert_eq!(
            mass,
            1128 * boards.iter().map(|b| b.orbit as u32).sum::<u32>()
        );
        assert!(indices > 100);
    }

    #[test]
    fn river_table_refuses_empty_buckets() {
        let mut weights = vec![0u64; LEVELS];
        weights[10] = 5;
        weights[1500] = 7;
        let ehs = vec![10u16, 1500, 10];
        assert_eq!(river_table(&weights, &ehs, 2).unwrap(), [0, 1, 0]);
        assert!(river_table(&weights, &ehs, 3).is_err());
    }

    #[test]
    fn changed_config_discards_old_tables() {
        let dir = temp_dir("prepare");
        let cfg = AbstractionConfig::expected();
        prepare_out_dir(&dir, &cfg).unwrap();
        for f in [RIVER_FILE, TURN_FILE, RIVER_EHS_FILE] {
            fs::write(dir.join(f), b"x").unwrap();
        }
        // Même configuration : rien n'est effacé (reprise).
        prepare_out_dir(&dir, &cfg).unwrap();
        assert!(dir.join(RIVER_FILE).exists() && dir.join(TURN_FILE).exists());
        // Autre configuration : tables effacées, EHS river gardée.
        let other = AbstractionConfig { river: 128, ..cfg };
        prepare_out_dir(&dir, &other).unwrap();
        assert!(!dir.join(RIVER_FILE).exists() && !dir.join(TURN_FILE).exists());
        assert!(dir.join(RIVER_EHS_FILE).exists());
        let saved: AbstractionConfig =
            serde_json::from_slice(&fs::read(dir.join(BUILD_FILE)).unwrap()).unwrap();
        assert_eq!(saved, other);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Pic de mémoire résidente du processus (Linux), en Mo.
    fn peak_rss_mb() -> Option<u64> {
        let status = fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
        Some(line.split_whitespace().nth(1)?.parse::<u64>().ok()? / 1024)
    }

    /// `build` complet avec 4 buckets par street et 2 itérations : mêmes énumérations que la vraie
    /// construction (EHS river, histogrammes), k-means trivial. Vérifie la reprise (second appel :
    /// rien n'est recalculé), `load` et le contrôle « aucun bucket vide ».
    #[test]
    #[ignore = "long"]
    fn build_smoke_tiny_config() {
        let dir = temp_dir("build");
        let cfg = AbstractionConfig {
            flop: 4,
            turn: 4,
            river: 4,
            bins: 50,
            seed: 1,
            kmeans_iters: 2,
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let stages = std::sync::Mutex::new(Vec::<String>::new());
        let progress = |p: &BuildProgress| {
            let mut s = stages.lock().unwrap();
            if s.last() != Some(&p.stage) {
                s.push(p.stage.clone());
            }
        };
        let start = Instant::now();
        let id = build(&cfg, &dir, threads, &progress).unwrap();
        let first = start.elapsed().as_secs_f64();
        println!(
            "build_smoke_tiny_config : {first:.1} s, {threads} fils, pic {:?} Mo, étapes {:?}",
            peak_rss_mb(),
            stages.lock().unwrap()
        );
        assert!(!dir.join(RIVER_EHS_FILE).exists());
        let t = super::super::TableAbstraction::load(&dir).unwrap();
        assert_eq!(super::super::Bucketer::id(&t), id);
        for (street, k) in [
            (crate::rules::Street::Flop, t.flop.iter().copied().max()),
            (
                crate::rules::Street::Turn,
                t.turn.iter().map(|&b| b as u16).max(),
            ),
            (
                crate::rules::Street::River,
                t.river.iter().map(|&b| b as u16).max(),
            ),
        ] {
            assert_eq!(k, Some(3), "{street:?}");
        }
        // Les mains les plus fortes sont dans le dernier bucket river (quantiles croissants).
        let c = |s: &str| Card::parse(s).unwrap();
        let river = [c("Qh"), c("Jh"), c("Th"), c("2c"), c("3d")];
        let b = super::super::Bucketer::bucket(
            &t,
            crate::rules::Street::River,
            [c("Ah"), c("Kh")],
            &river,
        );
        assert_eq!(b, 3);
        // Reprise : tout existe, seul le manifeste est refait ; même identifiant.
        stages.lock().unwrap().clear();
        assert_eq!(build(&cfg, &dir, threads, &progress).unwrap(), id);
        assert_eq!(*stages.lock().unwrap(), ["Empreintes"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Estimation de la durée de `build` (machine courante, tous les fils), à noter dans
    /// `etat.md`. `build` lui-même ne tourne que sur le Mac.
    #[test]
    #[ignore = "timing"]
    fn abstraction_estimate() {
        let cfg = AbstractionConfig::expected();
        let all = std::thread::available_parallelism().map_or(1, |n| n.get());
        let mut counts = vec![2.min(all), all];
        counts.dedup();
        for threads in counts {
            let start = Instant::now();
            let stages = estimate_stages(&cfg, threads);
            for (name, s) in &stages {
                println!("{name} : {s:.1} s");
            }
            let total: f64 = stages.iter().map(|s| s.1).sum();
            println!(
                "abstraction_estimate : {total:.0} s ({:.1} min) avec {threads} fils, {cfg:?} ; \
                 mesure en {:.1} s",
                total / 60.0,
                start.elapsed().as_secs_f64()
            );
        }
    }
}
