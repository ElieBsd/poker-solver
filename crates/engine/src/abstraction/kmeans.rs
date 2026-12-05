//! k-means pondéré sur les fonctions de répartition (k-means++ à graine fixée, Lloyd) et
//! quantiles de même masse.
//!
//! Déterminisme : les points sont découpés en `BLOCKS` blocs fixes (indépendants du nombre de
//! fils) ; chaque bloc produit ses sommes partielles, combinées dans l'ordre des blocs. Le résultat
//! ne dépend donc que des données, de `k`, des itérations et de la graine.

use super::par_map;

/// Nombre de blocs de points (sommes partielles combinées dans l'ordre).
const BLOCKS: usize = 64;

/// Générateur SplitMix64 (graine fixée).
pub(crate) struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniforme dans [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Points du k-means : une fonction de répartition de `dim` valeurs par point, et un poids.
pub(crate) trait Rows: Sync {
    fn len(&self) -> usize;
    fn dim(&self) -> usize;
    fn weight(&self, i: usize) -> f64;
    /// Écrit la fonction de répartition du point `i` dans `out[..dim]`.
    fn cdf(&self, i: usize, out: &mut [f32]);
}

/// Fonctions de répartition `f32` en mémoire, poids 1.
struct DenseRows {
    cdf: Vec<f32>,
    dim: usize,
}

impl Rows for DenseRows {
    fn len(&self) -> usize {
        self.cdf.len() / self.dim
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn weight(&self, _: usize) -> f64 {
        1.0
    }
    fn cdf(&self, i: usize, out: &mut [f32]) {
        out[..self.dim].copy_from_slice(&self.cdf[i * self.dim..(i + 1) * self.dim]);
    }
}

/// Comptes cumulés entiers (`cdf[i × dim + j]` = nombre de fins de board dans les cases 0 à `j`),
/// divisés par `total` à la lecture ; poids `u8` (masse brute de l'indice canonique). C'est la
/// forme compacte de la construction : 50 octets par indice turn au lieu de 200.
pub(crate) struct CountRows<'a, T> {
    pub cdf: &'a [T],
    pub dim: usize,
    pub total: f32,
    pub weights: &'a [u8],
}

impl<T: Copy + Into<f32> + Sync> Rows for CountRows<'_, T> {
    fn len(&self) -> usize {
        self.weights.len()
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn weight(&self, i: usize) -> f64 {
        self.weights[i] as f64
    }
    fn cdf(&self, i: usize, out: &mut [f32]) {
        let inv = 1.0 / self.total;
        let row = &self.cdf[i * self.dim..(i + 1) * self.dim];
        for (o, &c) in out.iter_mut().zip(row) {
            *o = c.into() * inv;
        }
    }
}

/// Carré de la distance L2 ; longueurs multiples de 8 (complétées par des zéros), huit
/// accumulateurs pour que le compilateur vectorise.
#[inline]
fn dist2(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    for (x, y) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        for l in 0..8 {
            let d = x[l] - y[l];
            acc[l] += d * d;
        }
    }
    acc.iter().sum()
}

/// Centroïde le plus proche (le plus petit indice en cas d'égalité) et sa distance.
#[inline]
fn nearest(x: &[f32], centroids: &[f32], pd: usize) -> (u16, f32) {
    let (mut best, mut best_d) = (0u16, f32::INFINITY);
    for (c, cen) in centroids.chunks_exact(pd).enumerate() {
        let d = dist2(x, cen);
        if d < best_d {
            best = c as u16;
            best_d = d;
        }
    }
    (best, best_d)
}

/// Sommes d'un bloc : `sums[c × dim + j]`, poids par groupe, étiquettes changées.
struct Partial {
    sums: Vec<f64>,
    wsum: Vec<f64>,
    changed: u64,
}

/// Affecte chaque point à son centroïde le plus proche (`labels`, `dist`) et renvoie les sommes
/// partielles par bloc, dans l'ordre des blocs.
fn assign_pass<R: Rows>(
    rows: &R,
    centroids: &[f32],
    k: usize,
    labels: &mut [u16],
    dist: &mut [f32],
    threads: usize,
) -> Vec<Partial> {
    let (dim, pd) = (rows.dim(), rows.dim().next_multiple_of(8));
    let block = block_len(rows.len());
    let items: Vec<_> = labels
        .chunks_mut(block)
        .zip(dist.chunks_mut(block))
        .enumerate()
        .collect();
    par_map(items, threads, |(b, (labels, dist))| {
        let mut p = Partial {
            sums: vec![0.0; k * dim],
            wsum: vec![0.0; k],
            changed: 0,
        };
        let mut x = vec![0f32; pd];
        for (j, (l, d)) in labels.iter_mut().zip(dist.iter_mut()).enumerate() {
            let i = b * block + j;
            rows.cdf(i, &mut x);
            let (c, dc) = nearest(&x, centroids, pd);
            p.changed += u64::from(*l != c);
            *l = c;
            *d = dc;
            let w = rows.weight(i);
            p.wsum[c as usize] += w;
            for (s, &v) in p.sums[c as usize * dim..(c as usize + 1) * dim]
                .iter_mut()
                .zip(&x)
            {
                *s += w * v as f64;
            }
        }
        p
    })
}

fn block_len(n: usize) -> usize {
    n.div_ceil(BLOCKS).max(1)
}

/// Indice tiré au hasard proportionnellement à `mass(i)`, `u` uniforme dans [0, somme).
fn pick(n: usize, mass: impl Fn(usize) -> f64, u: f64) -> usize {
    let (mut acc, mut last) = (0.0, None);
    for i in 0..n {
        let m = mass(i);
        if m > 0.0 {
            acc += m;
            last = Some(i);
            if acc > u {
                return i;
            }
        }
    }
    last.unwrap_or(0)
}

/// Étape du k-means signalée à `progress` : initialisation (centres choisis sur `k`) puis
/// itérations de Lloyd (faites sur le maximum).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Init,
    Iterations,
}

/// k-means++ pondéré : premier centre tiré selon les poids, chaque suivant selon poids × distance²
/// au centre le plus proche. Laisse dans `dist` la distance de chaque point à ses centres.
fn init_plus_plus<R: Rows>(
    rows: &R,
    k: usize,
    rng: &mut SplitMix64,
    dist: &mut [f32],
    threads: usize,
    progress: &mut dyn FnMut(Phase, u64, u64),
) -> Vec<f32> {
    let (n, dim, pd) = (rows.len(), rows.dim(), rows.dim().next_multiple_of(8));
    let block = block_len(n);
    let mut centroids = vec![0f32; k * pd];
    let total_w: f64 = (0..n).map(|i| rows.weight(i)).sum();
    let first = pick(n, |i| rows.weight(i), rng.next_f64() * total_w);
    rows.cdf(first, &mut centroids[..dim]);
    dist.fill(f32::INFINITY);
    progress(Phase::Init, 1, k as u64);
    for c in 1..k {
        let prev = &centroids[(c - 1) * pd..c * pd];
        let items: Vec<_> = dist.chunks_mut(block).enumerate().collect();
        let sums = par_map(items, threads, |(b, d)| {
            let mut x = vec![0f32; pd];
            let mut s = 0.0f64;
            for (j, dj) in d.iter_mut().enumerate() {
                let i = b * block + j;
                rows.cdf(i, &mut x);
                *dj = dj.min(dist2(&x, prev));
                s += *dj as f64 * rows.weight(i);
            }
            s
        });
        let total: f64 = sums.iter().sum();
        let chosen = if total > 0.0 {
            // Bloc puis point, dans l'ordre des sommes partielles.
            let mut u = rng.next_f64() * total;
            let mut b = sums.iter().rposition(|&s| s > 0.0).unwrap_or(0);
            for (j, &s) in sums.iter().enumerate() {
                if u < s {
                    b = j;
                    break;
                }
                u -= s;
            }
            let lo = b * block;
            let hi = (lo + block).min(n);
            lo + pick(hi - lo, |j| dist[lo + j] as f64 * rows.weight(lo + j), u)
        } else {
            // Tous les points sont déjà des centres : tirage selon les poids.
            pick(n, |i| rows.weight(i), rng.next_f64() * total_w)
        };
        rows.cdf(chosen, &mut centroids[c * pd..c * pd + dim]);
        progress(Phase::Init, c as u64 + 1, k as u64);
    }
    centroids
}

/// k-means pondéré : renvoie une étiquette par point et les centroïdes (`k × dim`, fonctions de
/// répartition). Aucun groupe vide si `rows.len() ≥ k` : un groupe vidé en cours de route est
/// réensemencé par le point le plus éloigné de son centroïde, et, à la fin, un groupe encore vide
/// reçoit le point le plus éloigné d'un groupe qui en a au moins deux. Les centroïdes rendus sont
/// les moyennes pondérées des étiquettes finales.
pub(crate) fn kmeans_rows<R: Rows>(
    rows: &R,
    k: usize,
    iters: usize,
    seed: u64,
    threads: usize,
    progress: &mut dyn FnMut(Phase, u64, u64),
) -> (Vec<u16>, Vec<f32>) {
    let (n, dim, pd) = (rows.len(), rows.dim(), rows.dim().next_multiple_of(8));
    assert!(
        (1..=1 << 16).contains(&k) && n >= k,
        "k-means : {n} points, k = {k}"
    );
    let mut rng = SplitMix64::new(seed);
    let mut dist = vec![0f32; n];
    let mut labels = vec![u16::MAX; n];
    let mut centroids = init_plus_plus(rows, k, &mut rng, &mut dist, threads, progress);
    for it in 0..iters {
        let parts = assign_pass(rows, &centroids, k, &mut labels, &mut dist, threads);
        progress(Phase::Iterations, it as u64 + 1, iters as u64);
        let (sums, wsum, changed) = combine(&parts, k, dim);
        if changed == 0 {
            break;
        }
        for c in 0..k {
            let cen = &mut centroids[c * pd..c * pd + dim];
            if wsum[c] > 0.0 {
                for (v, s) in cen.iter_mut().zip(&sums[c * dim..(c + 1) * dim]) {
                    *v = (s / wsum[c]) as f32;
                }
            } else {
                // Groupe vide : le point le plus éloigné de son centroïde (une seule fois).
                let far = farthest(&dist, |_| true);
                rows.cdf(far, cen);
                dist[far] = -1.0;
            }
        }
    }
    // Réparation finale des groupes vides.
    let mut count = vec![0usize; k];
    for &l in &labels {
        count[l as usize] += 1;
    }
    for c in 0..k {
        if count[c] == 0 {
            let far = farthest(&dist, |i| count[labels[i] as usize] >= 2);
            count[labels[far] as usize] -= 1;
            labels[far] = c as u16;
            count[c] = 1;
            dist[far] = -1.0;
        }
    }
    // Centroïdes = moyennes pondérées des étiquettes finales.
    let block = block_len(n);
    let items: Vec<_> = labels.chunks(block).enumerate().collect();
    let parts = par_map(items, threads, |(b, labels)| {
        let mut p = Partial {
            sums: vec![0.0; k * dim],
            wsum: vec![0.0; k],
            changed: 0,
        };
        let mut x = vec![0f32; pd];
        for (j, &c) in labels.iter().enumerate() {
            let i = b * block + j;
            rows.cdf(i, &mut x);
            let w = rows.weight(i);
            p.wsum[c as usize] += w;
            for (s, &v) in p.sums[c as usize * dim..(c as usize + 1) * dim]
                .iter_mut()
                .zip(&x)
            {
                *s += w * v as f64;
            }
        }
        p
    });
    let (sums, wsum, _) = combine(&parts, k, dim);
    let mut out = vec![0f32; k * dim];
    for c in 0..k {
        for j in 0..dim {
            out[c * dim + j] = if wsum[c] > 0.0 {
                (sums[c * dim + j] / wsum[c]) as f32
            } else {
                0.0
            };
        }
    }
    (labels, out)
}

/// Somme des parties dans l'ordre des blocs.
fn combine(parts: &[Partial], k: usize, dim: usize) -> (Vec<f64>, Vec<f64>, u64) {
    let mut sums = vec![0.0; k * dim];
    let mut wsum = vec![0.0; k];
    let mut changed = 0;
    for p in parts {
        sums.iter_mut().zip(&p.sums).for_each(|(a, b)| *a += b);
        wsum.iter_mut().zip(&p.wsum).for_each(|(a, b)| *a += b);
        changed += p.changed;
    }
    (sums, wsum, changed)
}

/// Point le plus éloigné parmi ceux qu'accepte `keep` (le plus petit indice en cas d'égalité).
fn farthest(dist: &[f32], keep: impl Fn(usize) -> bool) -> usize {
    let mut best = (f32::NEG_INFINITY, 0);
    for (i, &d) in dist.iter().enumerate() {
        if d > best.0 && keep(i) {
            best = (d, i);
        }
    }
    best.1
}

/// k-means (distance L2 entre fonctions de répartition, proche de l'EMD en une dimension) des
/// histogrammes `points` (`dim` cases par point, poids égaux), k-means++ à graine fixée puis au
/// plus `iters` itérations de Lloyd. Renvoie une étiquette par point (`0..k`) et les centroïdes
/// sous forme de fonctions de répartition (`k × dim`). Même résultat quel que soit `threads`.
///
/// # Panics
///
/// Si `dim == 0`, si `points` n'est pas fait de lignes de `dim` cases, si `k` n'est pas dans
/// `1..=65536`, s'il y a moins de `k` points (`n < k`) ou si `iters == 0`.
pub fn kmeans_cdf(
    points: &[f32],
    dim: usize,
    k: usize,
    iters: usize,
    seed: u64,
    threads: usize,
) -> (Vec<u16>, Vec<f32>) {
    assert!(
        dim > 0 && points.len().is_multiple_of(dim),
        "points de {dim} cases"
    );
    let mut cdf = points.to_vec();
    for row in cdf.chunks_exact_mut(dim) {
        for j in 1..dim {
            row[j] += row[j - 1];
        }
    }
    kmeans_rows(
        &DenseRows { cdf, dim },
        k,
        iters,
        seed,
        threads,
        &mut |_, _, _| {},
    )
}

/// Durée (s) d'une passe d'affectation de `rows` à `k` centroïdes (pris parmi les points) : sert
/// à estimer le coût d'une itération de Lloyd ou de l'initialisation complète.
pub(crate) fn time_assign_pass<R: Rows>(rows: &R, k: usize, threads: usize) -> f64 {
    let (n, dim, pd) = (rows.len(), rows.dim(), rows.dim().next_multiple_of(8));
    let mut centroids = vec![0f32; k * pd];
    for c in 0..k {
        rows.cdf(c * 7919 % n, &mut centroids[c * pd..c * pd + dim]);
    }
    let mut labels = vec![u16::MAX; n];
    let mut dist = vec![0f32; n];
    let start = std::time::Instant::now();
    let parts = assign_pass(rows, &centroids, k, &mut labels, &mut dist, threads);
    std::hint::black_box(parts);
    start.elapsed().as_secs_f64()
}

/// Buckets de même masse sur des niveaux ordonnés : `weights[l]` = masse du niveau `l`. Renvoie
/// le bucket de chaque niveau (croissant). Un bucket se ferme quand la masse cumulée atteint sa
/// part (`(b + 1) / k` du total) ; chaque bucket reçoit au moins un niveau de masse non nulle s'il
/// y en a au moins `k` (passage forcé quand il reste autant de niveaux que de buckets).
pub(crate) fn quantile_buckets(weights: &[u64], k: usize) -> Vec<u16> {
    assert!((1..=1 << 16).contains(&k));
    let total: u128 = weights.iter().map(|&w| w as u128).sum();
    let mut left = weights.iter().filter(|&&w| w > 0).count();
    let (mut b, mut cum) = (0usize, 0u128);
    let mut map = vec![0u16; weights.len()];
    for (l, &w) in weights.iter().enumerate() {
        if w > 0 {
            // Le bucket courant a déjà un niveau dès que `cum > 0`.
            let reached = cum * k as u128 >= (b as u128 + 1) * total;
            if cum > 0 && b + 1 < k && (reached || left <= k - 1 - b) {
                b += 1;
            }
            cum += w as u128;
            left -= 1;
        }
        map[l] = b as u16;
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trois familles d'histogrammes à 10 cases, masse autour des cases 1, 5 et 8, bruit fixé.
    fn synthetic() -> (Vec<f32>, Vec<usize>) {
        let dim = 10;
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut noise = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 40) as f32 / (1u64 << 24) as f32 * 0.1
        };
        let mut points = Vec::new();
        let mut truth = Vec::new();
        for i in 0..120 {
            let g = i % 3;
            let center: i32 = [1, 5, 8][g];
            let mut h: Vec<f32> = (0..dim)
                .map(|b| {
                    let near = (b - center).abs() <= 1;
                    (if near { 1.0 } else { 0.0 }) + noise()
                })
                .collect();
            let s: f32 = h.iter().sum();
            h.iter_mut().for_each(|v| *v /= s);
            points.extend(h);
            truth.push(g);
        }
        (points, truth)
    }

    #[test]
    fn kmeans_separates_synthetic() {
        let (points, truth) = synthetic();
        let (labels, centroids) = kmeans_cdf(&points, 10, 3, 20, 7, 1);
        assert_eq!(labels.len(), truth.len());
        assert_eq!(centroids.len(), 3 * 10);
        // Une étiquette par groupe, trois étiquettes distinctes.
        let mut of_group = [None; 3];
        for (&l, &g) in labels.iter().zip(&truth) {
            assert!(l < 3);
            match of_group[g] {
                None => of_group[g] = Some(l),
                Some(prev) => assert_eq!(prev, l, "groupe {g} coupé en deux"),
            }
        }
        let mut seen: Vec<u16> = of_group.iter().map(|l| l.unwrap()).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 3);
        // Centroïdes : fonctions de répartition (croissantes, finissent à 1).
        for cen in centroids.chunks(10) {
            assert!(cen.windows(2).all(|w| w[0] <= w[1] + 1e-6));
            assert!((cen[9] - 1.0).abs() < 1e-5);
        }
        // Déterministe à graine fixée, quel que soit le nombre de fils.
        for threads in [1, 3] {
            let again = kmeans_cdf(&points, 10, 3, 20, 7, threads);
            assert_eq!(again.0, labels);
            assert_eq!(
                again.1.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                centroids.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn kmeans_leaves_no_empty_cluster() {
        // 30 points identiques et 2 autres : 4 groupes demandés, tous non vides.
        let mut points = vec![0.0f32; 32 * 4];
        for p in points.chunks_mut(4).take(30) {
            p[0] = 1.0;
        }
        points[30 * 4 + 2] = 1.0;
        points[31 * 4 + 3] = 1.0;
        let (labels, _) = kmeans_cdf(&points, 4, 4, 10, 3, 2);
        let mut count = [0; 4];
        labels.iter().for_each(|&l| count[l as usize] += 1);
        assert!(count.iter().all(|&c| c > 0), "{count:?}");
        // Les deux points isolés sont seuls dans leur groupe.
        assert_ne!(labels[30], labels[31]);
        assert_ne!(labels[30], labels[0]);
        assert_ne!(labels[31], labels[0]);
    }

    #[test]
    fn weights_pull_centroids() {
        // Deux points, un groupe : le centroïde est la moyenne pondérée.
        let cdf = [0u8, 4, 4, 4];
        let rows = CountRows {
            cdf: &cdf,
            dim: 2,
            total: 4.0,
            weights: &[3, 1],
        };
        let (labels, cen) = kmeans_rows(&rows, 1, 5, 0, 1, &mut |_, _, _| {});
        assert_eq!(labels, [0, 0]);
        assert_eq!(cen, [0.25, 1.0]);
    }

    #[test]
    fn quantiles_have_equal_mass_and_no_empty_bucket() {
        assert_eq!(quantile_buckets(&[1; 100], 4), {
            let mut v = vec![0u16; 25];
            v.extend([1; 25]);
            v.extend([2; 25]);
            v.extend([3; 25]);
            v
        });
        // Un niveau lourd ne vide pas les buckets voisins.
        assert_eq!(quantile_buckets(&[1, 100, 1, 1], 4), [0, 1, 2, 3]);
        let map = quantile_buckets(&[5, 0, 1, 1, 1, 1, 10, 1], 3);
        assert!(map.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!((map[0], map[7]), (0, 2));
        // Moins de niveaux que de buckets : les derniers restent vides (refusé par `build`).
        assert_eq!(quantile_buckets(&[2, 2], 3), [0, 1]);
    }
}
