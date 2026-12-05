//! Boucle de calcul d'une profondeur (spec § 7.3, § 7.4) : MCCFR externe à pondération
//! linéaire sur le jeu préflop abstrait, mesures de stabilité à `first_check × 2^k` itérations,
//! arrêt dès que la stabilité passe sous les seuils ou à un plafond (itérations, secondes), points
//! de contrôle réguliers et reprise.
//!
//! Point de contrôle : un fichier `preflop-{profondeur}-{empreinte d'arbre}.ck` dans le dossier
//! donné, au format du MCCFR (empreinte du jeu : version, abstraction, arbre, profondeur), avec en
//! données de l'appelant l'état de la boucle (`LoopState` en JSON : durée cumulée, prochain point
//! de mesure, dernière évaluation en bits `f32`). Il n'est repris que si le jeu, les fils, la
//! graine, `first_check` et `eval_samples` sont les mêmes ; sinon le calcul repart de zéro et
//! l'écrase. Avec un fil, un calcul interrompu puis repris donne bit à bit le même résultat qu'un
//! calcul d'un trait. Le fichier reste à la fin : à l'appelant de l'effacer.

use super::evaluate::{Evaluation, NodeEval, Stability, evaluate, stability};
use super::game::PreflopGame;
use super::tree::{PreflopTree, TreeConfig};
use crate::abstraction::{AbstractionConfig, Bucketer, TableAbstraction, TrivialAbstraction};
use crate::cfr::{Game, Mccfr, MccfrOptions};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Durée visée d'une tranche d'itérations entre deux contrôles de la boucle (temps, arrêt,
/// progression).
const SLICE_S: f64 = 0.5;
/// Mélangé à la graine du calcul pour celle des évaluations : la même à chaque point de mesure
/// (tirages communs, l'écart entre deux mesures reflète la stratégie plus que le bruit).
const EVAL_SEED_SALT: u64 = 0x5EED_E7A1_0000_0001;

/// Spécification d'un calcul (aussi celle d'un job, sérialisée).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolveSpec {
    /// Profondeur `S` (bb).
    pub depth_bb: f64,
    pub tree: TreeConfig,
    pub seed: u64,
    pub threads: usize,
    /// Premier point de mesure (itérations) ; les suivants doublent.
    pub first_check: u64,
    pub max_iterations: u64,
    pub max_seconds: f64,
    /// Seuils d'arrêt de la stabilité (spec § 7.4 : 0,02 bb et 1 point au départ).
    pub stop: Stability,
    /// Tirages des valeurs de continuation à chaque évaluation.
    pub eval_samples: u64,
    /// Intervalle entre deux points de contrôle (secondes).
    pub checkpoint_every_s: f64,
}

/// Progression, signalée après chaque tranche et à chaque point de mesure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolveProgress {
    pub iterations: u64,
    /// Itération de départ de ce passage : 0 pour un calcul neuf, celle du point de contrôle
    /// repris sinon (l'ouvrier annonce la reprise).
    pub start_iteration: u64,
    /// Dernière stabilité mesurée.
    pub stability: Option<Stability>,
    /// Secondes restantes estimées : stabilité supposée décroître en 1/√itérations jusqu'aux
    /// seuils, bornée par les plafonds ; inconnue avant la première stabilité.
    pub eta_s: Option<f64>,
}

/// Bilan d'un calcul.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolveStats {
    pub iterations: u64,
    /// Secondes de calcul, reprises comprises.
    pub duration_s: f64,
    /// Stabilité finale : entre les deux derniers points de mesure (itérations doublées),
    /// `Stability::UNKNOWN` avant le deuxième.
    pub stability: Stability,
    /// Arrêté par le drapeau d'arrêt (point de contrôle écrit) : l'évaluation rendue est celle de
    /// l'état courant, pas une solution finie.
    pub stopped: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SolveError {
    #[error("spécification de calcul invalide : {0}")]
    InvalidSpec(String),
    #[error("point de contrôle : {0}")]
    Io(#[from] io::Error),
}

/// État de la boucle, écrit avec chaque point de contrôle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LoopState {
    /// Paramètres qui changent le résultat sans changer le jeu ni les options du MCCFR.
    first_check: u64,
    eval_samples: u64,
    elapsed_s: f64,
    /// Prochain point de mesure (itérations).
    next_check: u64,
    /// Dernière évaluation (point de mesure) et sa stabilité.
    last: Option<SavedEval>,
    stability: Option<Stability>,
}

/// Évaluation enregistrée au bit près (flottants en bits `u32`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SavedEval {
    iteration: u64,
    nodes: Vec<SavedNode>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SavedNode {
    meta: NodeEval,
    freq: Vec<u32>,
    ev: Vec<u32>,
    reach: [Vec<u32>; 2],
}

fn to_bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn from_bits(v: &[u32]) -> Vec<f32> {
    v.iter().map(|&x| f32::from_bits(x)).collect()
}

impl SavedEval {
    fn new(iteration: u64, e: &Evaluation) -> SavedEval {
        let nodes = e
            .nodes
            .iter()
            .map(|n| SavedNode {
                meta: NodeEval {
                    freq: Vec::new(),
                    ev: Vec::new(),
                    reach: [Vec::new(), Vec::new()],
                    ..n.clone()
                },
                freq: to_bits(&n.freq),
                ev: to_bits(&n.ev),
                reach: [to_bits(&n.reach[0]), to_bits(&n.reach[1])],
            })
            .collect();
        SavedEval { iteration, nodes }
    }

    fn evaluation(&self) -> Evaluation {
        let nodes = self
            .nodes
            .iter()
            .map(|n| NodeEval {
                freq: from_bits(&n.freq),
                ev: from_bits(&n.ev),
                reach: [from_bits(&n.reach[0]), from_bits(&n.reach[1])],
                ..n.meta.clone()
            })
            .collect();
        Evaluation { nodes }
    }
}

impl SolveSpec {
    fn validate(&self) -> Result<(), SolveError> {
        let bad = |why: &str| Err(SolveError::InvalidSpec(format!("{why} ({self:?})")));
        if !(self.depth_bb.is_finite() && self.depth_bb > 1.0) {
            return bad("profondeur hors domaine (S > 1 bb)");
        }
        if self.threads == 0 {
            return bad("au moins un fil");
        }
        if self.first_check == 0 {
            return bad("premier point de mesure nul");
        }
        if !(self.max_seconds >= 0.0 && self.checkpoint_every_s >= 0.0) {
            return bad("durées négatives ou non définies");
        }
        if self.stop.ev_bb.is_nan() || self.stop.freq_pts.is_nan() {
            return bad("seuils de stabilité non définis");
        }
        Ok(())
    }

    /// Nom du fichier de point de contrôle : profondeur et empreinte d'arbre.
    pub fn checkpoint_name(&self) -> String {
        format!("preflop-{}-{}.ck", self.depth_bb, self.tree.hash())
    }
}

/// Marge fixe de `min_ram_mb` (Mo) : évaluation, piles des fils, tas (décision de la tâche 8, à
/// mesurer au R4 sur le Mac).
pub const RAM_MARGIN_MB: u64 = 512;

/// RAM minimale d'un ouvrier pour calculer la profondeur `depth_bb` (Mo, arrondi au-dessus) :
/// tables du MCCFR (`PreflopTree::memory_bytes` avec les buckets de l'abstraction), tables
/// d'abstraction chargées et `RAM_MARGIN_MB`. Abstraction `trivial` : un bucket par street, pas de
/// tables ; toute autre : buckets et tables de `data/abstraction.json`.
pub fn min_ram_mb(depth_bb: f64, tree: &TreeConfig, abstraction_id: &str) -> u32 {
    let (buckets, tables) = if abstraction_id == TrivialAbstraction.id() {
        ([1, 1, 1], 0)
    } else {
        let c = AbstractionConfig::expected();
        ([c.flop, c.turn, c.river], TableAbstraction::MEMORY_BYTES)
    };
    let bytes = PreflopTree::build(depth_bb, tree).memory_bytes(buckets) + tables;
    u32::try_from(bytes.div_ceil(1 << 20) + RAM_MARGIN_MB).unwrap_or(u32::MAX)
}

/// Calcule une profondeur (voir l'en-tête du module). `progress` est appelée après chaque tranche
/// d'itérations (environ deux fois par seconde) et à chaque point de mesure ; `stop` levé :
/// point de contrôle (si `checkpoint_dir`), puis retour avec `stopped`.
pub fn solve_preflop(
    spec: &SolveSpec,
    abstraction: Arc<dyn Bucketer>,
    checkpoint_dir: Option<&Path>,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(&SolveProgress),
) -> Result<(Evaluation, SolveStats), SolveError> {
    solve_sliced(spec, abstraction, checkpoint_dir, stop, progress, SLICE_S)
}

/// `solve_preflop` avec des tranches d'environ `slice_s` secondes (0 : une itération par
/// tranche, pour les tests d'arrêt entre deux points de mesure).
fn solve_sliced(
    spec: &SolveSpec,
    abstraction: Arc<dyn Bucketer>,
    checkpoint_dir: Option<&Path>,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(&SolveProgress),
    slice_s: f64,
) -> Result<(Evaluation, SolveStats), SolveError> {
    spec.validate()?;
    let game = PreflopGame::new(spec.depth_bb, &spec.tree, abstraction);
    let opts = MccfrOptions {
        threads: spec.threads,
        seed: spec.seed,
        linear: true,
    };
    let path: Option<PathBuf> = checkpoint_dir.map(|d| d.join(spec.checkpoint_name()));
    let (mut m, mut st) = match resume(&game, opts, spec, path.as_deref())? {
        Some(x) => x,
        None => (
            Mccfr::new(&game, opts),
            LoopState {
                first_check: spec.first_check,
                eval_samples: spec.eval_samples,
                elapsed_s: 0.0,
                next_check: spec.first_check,
                last: None,
                stability: None,
            },
        ),
    };
    let mut last: Option<(u64, Evaluation)> =
        st.last.as_ref().map(|s| (s.iteration, s.evaluation()));
    let start_iteration = m.iteration();
    let eval_seed = spec.seed ^ EVAL_SEED_SALT;
    let eval = |m: &Mccfr<'_, PreflopGame>| {
        let avg = m.tables().average(game.layout());
        evaluate(&game, &avg, spec.eval_samples, eval_seed, spec.threads)
    };

    let started = Instant::now();
    let base_s = st.elapsed_s;
    let elapsed = || base_s + started.elapsed().as_secs_f64();
    let mut last_checkpoint = Instant::now();
    let mut rate: Option<f64> = None;
    let save =
        |m: &Mccfr<'_, PreflopGame>, st: &mut LoopState, last: &Option<(u64, Evaluation)>| {
            let Some(p) = &path else { return Ok(()) };
            st.elapsed_s = elapsed();
            st.last = last.as_ref().map(|(i, e)| SavedEval::new(*i, e));
            let extra = serde_json::to_vec(st).expect("état de boucle sérialisable");
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d)?;
            }
            m.save_checkpoint_with(p, &extra)
        };
    let finish = |e: Evaluation, it: u64, stab: Option<Stability>, stopped: bool| {
        let stats = SolveStats {
            iterations: it,
            duration_s: elapsed(),
            stability: stab.unwrap_or(Stability::UNKNOWN),
            stopped,
        };
        Ok((e, stats))
    };

    // Évaluation à l'itération courante : celle du dernier point de mesure s'il est là.
    let current = |m: &Mccfr<'_, PreflopGame>, last: &Option<(u64, Evaluation)>| match last {
        Some((i, e)) if *i == m.iteration() => e.clone(),
        _ => eval(m),
    };

    loop {
        let it = m.iteration();
        if stop.load(Ordering::Relaxed) {
            save(&m, &mut st, &last)?;
            return finish(current(&m, &last), it, st.stability, true);
        }
        if it >= st.next_check {
            // Point de mesure.
            let e = eval(&m);
            let stab = last.as_ref().map(|(_, prev)| stability(prev, &e));
            st.stability = stab;
            st.next_check = st.next_check.saturating_mul(2);
            progress(&SolveProgress {
                iterations: it,
                start_iteration,
                stability: stab,
                eta_s: eta(spec, &st, it, rate, elapsed()),
            });
            let done = stab.is_some_and(|s| s.within(&spec.stop)) || it >= spec.max_iterations;
            last = Some((it, e));
            if done {
                let (_, e) = last.expect("évaluation du point de mesure");
                return finish(e, it, stab, false);
            }
            continue;
        }
        if it >= spec.max_iterations || elapsed() >= spec.max_seconds {
            // Plafond : la stabilité reste celle des deux derniers points de mesure (itérations
            // doublées, spec § 7.4), inconnue s'il y en a eu moins de deux ; comparer à une
            // évaluation prise moins de deux fois plus loin (ou au même point) la sous-estimerait.
            return finish(current(&m, &last), it, st.stability, false);
        }
        // Tranche : jusqu'au prochain point de mesure ou plafond d'itérations, environ `slice_s`
        // secondes sans dépasser le plafond de temps ; point de contrôle après la tranche s'il
        // est dû.
        let budget = slice_s.min(spec.max_seconds - elapsed()).max(0.0);
        let target = st.next_check.min(spec.max_iterations);
        let slice = match rate {
            Some(r) => ((r * budget) as u64).max(1),
            None if slice_s > 0.0 => 1_000,
            None => 1,
        };
        let slice = slice.min(target - it);
        let t = Instant::now();
        m.run(slice, stop);
        let done = m.iteration() - it;
        let dt = t.elapsed().as_secs_f64();
        if done > 0 && dt > 0.0 {
            rate = Some(done as f64 / dt);
        }
        if path.is_some() && last_checkpoint.elapsed().as_secs_f64() >= spec.checkpoint_every_s {
            // Point de contrôle périodique : un échec (disque plein, droits) ne jette pas les
            // heures déjà calculées ; nouvel essai à l'intervalle suivant. Seul celui de l'arrêt
            // demandé doit réussir.
            if let Err(e) = save(&m, &mut st, &last) {
                eprintln!(
                    "Point de contrôle non écrit ({e}) : nouvel essai dans {} s.",
                    spec.checkpoint_every_s.round()
                );
            }
            last_checkpoint = Instant::now();
        }
        progress(&SolveProgress {
            iterations: m.iteration(),
            start_iteration,
            stability: st.stability,
            eta_s: eta(spec, &st, m.iteration(), rate, elapsed()),
        });
    }
}

/// Reprend le point de contrôle de `path` s'il est compatible ; `None` s'il est absent ou
/// incompatible (le calcul repart de zéro).
fn resume<'g>(
    game: &'g PreflopGame,
    opts: MccfrOptions,
    spec: &SolveSpec,
    path: Option<&Path>,
) -> Result<Option<(Mccfr<'g, PreflopGame>, LoopState)>, SolveError> {
    let Some(path) = path else { return Ok(None) };
    match Mccfr::load_checkpoint_with(game, opts, path) {
        Ok((m, extra)) => {
            let st: Option<LoopState> = serde_json::from_slice(&extra).ok();
            Ok(st
                .filter(|st| {
                    st.first_check == spec.first_check && st.eval_samples == spec.eval_samples
                })
                .map(|st| (m, st)))
        }
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::InvalidData
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

/// Secondes restantes estimées (voir `SolveProgress::eta_s`).
fn eta(spec: &SolveSpec, st: &LoopState, it: u64, rate: Option<f64>, elapsed: f64) -> Option<f64> {
    let (s, rate) = (st.stability?, rate?);
    // Itérations de la dernière mesure : la moitié du prochain point de mesure.
    let measured = (st.next_check / 2).max(1) as f64;
    let ratio = (s.ev_bb / spec.stop.ev_bb).max(s.freq_pts / spec.stop.freq_pts);
    let mut target = st.next_check as f64;
    if ratio.is_finite() {
        let needed = measured * ratio * ratio;
        while target < needed && target < spec.max_iterations as f64 {
            target *= 2.0;
        }
    } else {
        target = spec.max_iterations as f64;
    }
    let target = target.min(spec.max_iterations as f64);
    let secs = ((target - it as f64) / rate).max(0.0);
    Some(secs.min((spec.max_seconds - elapsed).max(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstraction::TrivialAbstraction;
    use std::sync::atomic::Ordering;

    fn trivial() -> Arc<dyn Bucketer> {
        Arc::new(TrivialAbstraction)
    }

    fn spec(depth_bb: f64, tree: TreeConfig) -> SolveSpec {
        SolveSpec {
            depth_bb,
            tree,
            seed: 7,
            threads: 1,
            first_check: 1_000,
            max_iterations: 8_000,
            max_seconds: 1e9,
            stop: Stability {
                ev_bb: 0.0,
                freq_pts: 0.0,
            },
            eval_samples: 20_000,
            checkpoint_every_s: 0.0,
        }
    }

    #[test]
    fn min_ram_counts_tables_abstraction_and_margin() {
        use crate::abstraction::{AbstractionConfig, TableAbstraction};
        use crate::preflop::PreflopTree;
        let v1 = TreeConfig::v1();
        let mib = |b: u64| b.div_ceil(1 << 20);
        for depth in [5.0, 20.0, 150.0] {
            let tree = PreflopTree::build(depth, &v1);
            let trivial = min_ram_mb(depth, &v1, "trivial");
            assert_eq!(
                u64::from(trivial),
                mib(tree.memory_bytes([1, 1, 1])) + RAM_MARGIN_MB,
                "{depth}"
            );
            let c = AbstractionConfig::expected();
            let real = min_ram_mb(depth, &v1, "0123456789abcdef");
            assert_eq!(
                u64::from(real),
                mib(tree.memory_bytes([c.flop, c.turn, c.river]) + TableAbstraction::MEMORY_BYTES)
                    + RAM_MARGIN_MB,
                "{depth}"
            );
        }
        // Tables réelles : ≈ 133 Mo de buckets en plus à toute profondeur.
        assert!(min_ram_mb(5.0, &v1, "unbuilt") > min_ram_mb(5.0, &v1, "trivial") + 130);
        assert!(min_ram_mb(150.0, &v1, "unbuilt") > min_ram_mb(5.0, &v1, "unbuilt"));
    }

    /// Calcul avec arrêt demandé dès `stop_after` itérations ; tranches d'une itération si
    /// `fine`.
    fn run(
        spec: &SolveSpec,
        dir: Option<&Path>,
        stop_after: Option<u64>,
        fine: bool,
    ) -> (Evaluation, SolveStats, Vec<SolveProgress>) {
        let stop = AtomicBool::new(false);
        let mut seen = Vec::new();
        let slice_s = if fine { 0.0 } else { SLICE_S };
        let mut on_progress = |p: &SolveProgress| {
            seen.push(*p);
            if stop_after.is_some_and(|n| p.iterations >= n) {
                stop.store(true, Ordering::Relaxed);
            }
        };
        let (e, s) = solve_sliced(spec, trivial(), dir, &stop, &mut on_progress, slice_s).unwrap();
        (e, s, seen)
    }

    fn solve(
        spec: &SolveSpec,
        dir: Option<&Path>,
        stop_after: Option<u64>,
    ) -> (Evaluation, SolveStats, Vec<SolveProgress>) {
        run(spec, dir, stop_after, false)
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pf-solve-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn deterministic_and_resumable() {
        let sp = spec(8.0, TreeConfig::v1());
        let (a, sa, pa) = solve(&sp, None, None);
        assert_eq!(sa.iterations, 8_000);
        assert!(!sa.stopped);
        assert!(pa.iter().all(|p| p.start_iteration == 0), "calcul neuf");
        // Mesures à 1 000, 2 000, 4 000 et 8 000 itérations ; stabilité dès la deuxième.
        let checks: Vec<u64> = pa
            .iter()
            .filter(|p| p.stability.is_some())
            .map(|p| p.iterations)
            .collect();
        assert_eq!(checks.first(), Some(&2_000));
        assert!(checks.contains(&4_000) && checks.contains(&8_000));
        let (b, sb, _) = solve(&sp, None, None);
        assert_eq!(a, b, "même graine, même évaluation");
        assert_eq!(sa.stability, sb.stability);

        // Arrêts entre deux points de mesure (1 500 et 5 000) puis reprises : identique bit à
        // bit au calcul d'un trait. Point de contrôle écrit à l'arrêt seulement.
        let dir = temp_dir("resume");
        let sp = SolveSpec {
            checkpoint_every_s: 1e9,
            ..sp
        };
        let (_, s1, _) = run(&sp, Some(&dir), Some(1_500), true);
        assert!(s1.stopped);
        assert_eq!(s1.iterations, 1_500);
        let ck: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(ck.len(), 1, "un seul fichier de point de contrôle");
        let (_, s2, p2) = run(&sp, Some(&dir), Some(5_000), true);
        assert_eq!(p2[0].iterations, 1_501, "reprise, pas recommencé");
        assert!(
            p2.iter().all(|p| p.start_iteration == 1_500),
            "itération de reprise"
        );
        assert!(s2.stopped);
        assert_eq!(s2.iterations, 5_000);
        let (c, s3, p3) = solve(&sp, Some(&dir), None);
        assert!(p3[0].iterations > 5_000);
        assert!(!s3.stopped);
        assert_eq!(s3.iterations, 8_000);
        assert_eq!(c, a, "reprise identique bit à bit");
        assert_eq!(s3.stability, sa.stability);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn incompatible_checkpoint_starts_afresh() {
        let dir = temp_dir("incompatible");
        let sp = spec(6.0, TreeConfig::v1());
        let (_, s1, _) = solve(&sp, Some(&dir), Some(1_500));
        assert!(s1.stopped);
        // Autre nombre de tirages d'évaluation : point de contrôle ignoré, calcul complet.
        let other = SolveSpec {
            eval_samples: 10_000,
            max_iterations: 2_000,
            ..sp.clone()
        };
        let (e, s, p) = solve(&other, Some(&dir), None);
        assert!(p[0].iterations < s1.iterations.min(1_000) + 1);
        assert_eq!(p[0].start_iteration, 0, "point de contrôle ignoré");
        let (fresh, sf, _) = solve(&other, None, None);
        assert_eq!(e, fresh);
        assert_eq!(s.iterations, sf.iterations);
        // Autre graine : idem.
        let other = SolveSpec {
            seed: 8,
            max_iterations: 1_000,
            ..sp
        };
        let (e, _, _) = solve(&other, Some(&dir), None);
        assert_eq!(e, solve(&other, None, None).0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Un point de contrôle périodique qui ne s'écrit pas (disque plein, droits) ne fait pas
    /// échouer le calcul : nouvel essai à l'intervalle suivant, même résultat qu'un calcul sans
    /// point de contrôle.
    #[test]
    fn failed_periodic_checkpoint_does_not_fail_the_solve() {
        let dir = temp_dir("unwritable");
        let sp = spec(6.0, TreeConfig::v1());
        let path = dir.join(sp.checkpoint_name());
        let stop = AtomicBool::new(false);
        // Après le premier point de contrôle (écrit), son chemin devient un dossier non vide :
        // les écritures suivantes échouent (renommage sur un dossier).
        let mut blocked = false;
        let mut on_progress = |_: &SolveProgress| {
            if !blocked && path.is_file() {
                std::fs::remove_file(&path).unwrap();
                std::fs::create_dir_all(path.join("x")).unwrap();
                blocked = true;
            }
        };
        let (e, s) = solve_sliced(&sp, trivial(), Some(&dir), &stop, &mut on_progress, SLICE_S)
            .expect("calcul mené à son terme malgré les points de contrôle refusés");
        assert!(blocked, "point de contrôle bloqué pendant le calcul");
        assert_eq!(s.iterations, 8_000);
        assert_eq!(e, solve(&sp, None, None).0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stops_on_stability_or_caps() {
        // Seuils larges : arrêt à la première stabilité mesurée (deuxième point de mesure).
        let loose = SolveSpec {
            stop: Stability {
                ev_bb: 1e9,
                freq_pts: 1e9,
            },
            ..spec(10.0, TreeConfig::jam_fold())
        };
        let (_, s, _) = solve(&loose, None, None);
        assert_eq!(s.iterations, 2_000);
        assert!(!s.stopped);
        assert!(s.stability.ev_bb.is_finite());
        // Plafond d'itérations hors de la grille de mesure : stabilité des deux derniers points
        // de mesure (1 000 et 2 000), pas d'une comparaison entre 2 000 et 3 000.
        let capped = SolveSpec {
            max_iterations: 3_000,
            ..spec(10.0, TreeConfig::jam_fold())
        };
        let (_, s, p) = solve(&capped, None, None);
        assert_eq!(s.iterations, 3_000);
        let at_2000 = p
            .iter()
            .find(|p| p.iterations == 2_000 && p.stability.is_some())
            .and_then(|p| p.stability)
            .expect("mesure à 2 000");
        assert_eq!(s.stability, at_2000);
        assert!(s.stability.ev_bb > 0.0 && s.stability.ev_bb.is_finite());
        // Plafond de temps nul : une seule évaluation, sans stabilité.
        let timed = SolveSpec {
            max_seconds: 0.0,
            ..spec(10.0, TreeConfig::jam_fold())
        };
        let (e, s, _) = solve(&timed, None, None);
        assert_eq!(s.iterations, 0);
        assert_eq!(s.stability.ev_bb, f64::INFINITY);
        assert_eq!(e.nodes.len(), 2);
    }

    #[test]
    fn cap_right_after_a_single_measurement_is_unknown() {
        // Arrêt à 1 000 itérations exactement (premier point de mesure, pas encore mesuré), puis
        // reprise avec un plafond de temps nul : une seule mesure, donc stabilité inconnue (et
        // non {0, 0} par comparaison d'une évaluation avec elle-même).
        let dir = temp_dir("cap-after-check");
        let sp = SolveSpec {
            checkpoint_every_s: 1e9,
            ..spec(8.0, TreeConfig::v1())
        };
        let (_, s1, _) = run(&sp, Some(&dir), Some(1_000), true);
        assert!(s1.stopped);
        assert_eq!(s1.iterations, 1_000);
        let timed = SolveSpec {
            max_seconds: 0.0,
            ..sp.clone()
        };
        let (e, s, p) = solve(&timed, Some(&dir), None);
        assert_eq!(s.iterations, 1_000);
        assert!(!s.stopped);
        assert_eq!(s.stability, Stability::UNKNOWN);
        assert_eq!(p.len(), 1, "la mesure à 1 000 seulement");
        assert_eq!(p[0].stability, None);
        // L'évaluation rendue est celle du point de mesure, comme dans un calcul d'un trait.
        let one = SolveSpec {
            max_iterations: 1_000,
            ..sp
        };
        assert_eq!(e, solve(&one, None, None).0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn invalid_specs_are_refused() {
        let base = spec(10.0, TreeConfig::jam_fold());
        for bad in [
            SolveSpec {
                threads: 0,
                ..base.clone()
            },
            SolveSpec {
                first_check: 0,
                ..base.clone()
            },
            SolveSpec {
                depth_bb: 1.0,
                ..base.clone()
            },
            SolveSpec {
                depth_bb: f64::NAN,
                ..base.clone()
            },
            SolveSpec {
                max_seconds: f64::NAN,
                ..base.clone()
            },
        ] {
            let r = solve_preflop(&bad, trivial(), None, &AtomicBool::new(false), &mut |_| {});
            assert!(matches!(r, Err(SolveError::InvalidSpec(_))), "{bad:?}");
        }
    }

    /// Mesure « à blanc » (spec § 12, R4 sur la machine courante) : `v1` à 5, 10 et 20 bb,
    /// abstraction triviale, itérations par seconde à 1, 2 et 4 fils, mémoire des tables, durée
    /// d'une évaluation (10⁶ tirages, 4 fils).
    /// `cargo test -p engine --release r4_dry -- --ignored --nocapture`
    #[test]
    #[ignore = "mesure"]
    fn r4_dry() {
        use crate::cfr::{AtomicTables, Mccfr, MccfrOptions};
        use std::time::Instant;
        for s in [5.0, 10.0, 20.0] {
            let g = PreflopGame::new(s, &TreeConfig::v1(), trivial());
            let mb = AtomicTables::memory_bytes(g.layout()) as f64 / 1e6;
            let mut line = format!("v1, S = {s} bb, tables {mb:.2} Mo :");
            for threads in [1, 2, 4] {
                let opts = MccfrOptions {
                    threads,
                    seed: 1,
                    linear: true,
                };
                let mut m = Mccfr::new(&g, opts);
                let stop = AtomicBool::new(false);
                m.run(20_000, &stop);
                let (t, start) = (Instant::now(), m.iteration());
                while t.elapsed().as_secs_f64() < 3.0 {
                    m.run(50_000, &stop);
                }
                let rate = (m.iteration() - start) as f64 / t.elapsed().as_secs_f64();
                line += &format!(" {threads} fil(s) {:.0} it/s ;", rate);
                if threads == 4 {
                    let avg = m.tables().average(g.layout());
                    let t = Instant::now();
                    evaluate(&g, &avg, 1_000_000, 1, 4);
                    line += &format!(" évaluation 10⁶ tirages {:.2} s", t.elapsed().as_secs_f64());
                }
            }
            eprintln!("{line}");
        }
    }

    /// Précision des sommes de stratégie (report de la tâche 5) : fréquence de visite des
    /// ensembles les plus visités de l'arbre `v1` à 10 bb, puis cumul simulé, à cette fréquence,
    /// des incréments linéaires en `f32`, en `f32` escompté (Pluribus : toutes les 10⁶
    /// itérations, × T/(T + 1)) et en `f64`, jusqu'à 10¹⁰ itérations.
    /// `cargo test -p engine --release sums_precision -- --ignored --nocapture`
    #[test]
    #[ignore = "mesure"]
    fn sums_precision() {
        use crate::cfr::{Mccfr, MccfrOptions, Rng};
        use crate::preflop::PfNode;
        let g = PreflopGame::new(10.0, &TreeConfig::v1(), trivial());
        let n = 2_000_000u64;
        let mut m = Mccfr::new(
            &g,
            MccfrOptions {
                threads: 4,
                seed: 1,
                linear: true,
            },
        );
        m.run(n, &AtomicBool::new(false));
        // Somme des incréments d'un ensemble = Σ t sur ses visites ≈ p N² / 2.
        let total = |i: usize| -> f64 {
            m.tables().strategy_sum[g.layout().range(i)]
                .iter()
                .map(|x| f64::from_bits(x.load(Ordering::Relaxed)))
                .sum()
        };
        let rate = |i: usize| 2.0 * total(i) / (n as f64 * n as f64);
        let mut pre = (0.0, 0, 0);
        for (node, x) in g.tree.nodes.iter().enumerate() {
            if let PfNode::Decision { .. } = x {
                for c in 0..169 {
                    let p = rate(g.pre_infoset(node, c));
                    if p > pre.0 {
                        pre = (p, node, c);
                    }
                }
            }
        }
        let all = (0..g.layout().num_infosets()).map(rate).fold(0.0, f64::max);
        eprintln!(
            "v1 10 bb, {n} itérations : ensemble préflop le plus visité (nœud {}, classe {}) \
             p = {:.5} par itération (12/1 326 = {:.5}) ; tous ensembles (abstraction \
             triviale) p = {all:.4}",
            pre.1,
            crate::classes::class_label(pre.2),
            pre.0,
            12.0 / 1326.0
        );
        for (label, p) in [("préflop", pre.0), ("trivial postflop", all)] {
            for (sigma, noise) in [(0.3, 0.2), (0.05, 0.05)] {
                let mut rng = Rng::seeded(11);
                let (mut lin32, mut dis32, mut lin64) = ([0f32; 2], [0f32; 2], [0f64; 2]);
                let (d, mut period, mut t) = (1e6, 1u64, 0.0f64);
                // Au plus 3·10⁸ visites simulées (quelques secondes).
                let checks = [1e7, 1e8, 1e9, 2e9, 4e9, 1e10];
                let mut out = Vec::new();
                for &c in checks.iter().filter(|&&c| p * c <= 3e8) {
                    while t < c {
                        let gap = (rng.next_f64().max(1e-300).ln() / (1.0 - p).ln()).floor() + 1.0;
                        while (period as f64) * d < t + gap {
                            let k = (period as f64 / (period as f64 + 1.0)) as f32;
                            dis32 = dis32.map(|x| x * k);
                            period += 1;
                        }
                        t += gap;
                        let s0 = (sigma + noise * (2.0 * rng.next_f64() - 1.0)).clamp(0.0, 1.0);
                        for (a, s) in [s0, 1.0 - s0].into_iter().enumerate() {
                            lin32[a] += (t * s) as f32;
                            dis32[a] += s as f32;
                            lin64[a] += t * s;
                        }
                    }
                    let f = |x: f64, y: f64| x / (x + y);
                    let exact = f(lin64[0], lin64[1]);
                    out.push(format!(
                        "N = {c:e} : f32 {:+.3}, escompté {:+.3}",
                        100.0 * (f(f64::from(lin32[0]), f64::from(lin32[1])) - exact),
                        100.0 * (f(f64::from(dis32[0]), f64::from(dis32[1])) - exact)
                    ));
                }
                eprintln!(
                    "{label} (p = {p:.4}), σ = {sigma} ± {noise}, écart en points à f64 : {}",
                    out.join(" ; ")
                );
            }
        }
    }
}
