//! Calcul d'une profondeur : solution tirée de l'évaluation, journal de progression, et la
//! commande `worker solve <spec.json> -o <fichier>` (calcul hors ligne, sans serveur).

use crate::{AbstractionChoice, DataDir, fr, load_abstraction, write_atomic};
use engine::preflop::solution::FORMAT;
use engine::preflop::{
    Evaluation, PreflopSolution, SolutionHeader, SolveProgress, SolveSpec, SolveStats, sha256_hex,
    solve_preflop, solver_key,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Petite blinde des arbres de la bibliothèque (bb, spec § 5.1).
const SB_POST_BB: f64 = 0.5;

/// Solution d'une profondeur calculée : évaluation finale et bilan du calcul.
pub fn solution_from(
    spec: &SolveSpec,
    abstraction_id: &str,
    eval: Evaluation,
    stats: &SolveStats,
    worker: &str,
) -> PreflopSolution {
    PreflopSolution {
        header: SolutionHeader {
            format: FORMAT,
            solver_key: solver_key(abstraction_id, &spec.tree),
            depth_bb: spec.depth_bb,
            sb_post_bb: SB_POST_BB,
            tree: spec.tree.clone(),
            iterations: stats.iterations,
            duration_s: stats.duration_s,
            stability: stats.stability,
            worker: worker.to_string(),
            abstraction_id: abstraction_id.to_string(),
            seed: spec.seed,
        },
        nodes: eval.nodes,
    }
}

/// Progression envoyée au heartbeat (`progress_json` du job, lue par la page « État ») :
/// `{iterations, stability: {ev_bb, freq_pts} | null, eta_s | null}`.
pub fn progress_json(p: Option<&SolveProgress>) -> Value {
    let Some(p) = p else {
        return json!({ "iterations": 0, "stability": null, "eta_s": null });
    };
    let finite = |x: f64| x.is_finite().then_some(x);
    json!({
        "iterations": p.iterations,
        "stability": p.stability.map(|s| json!({
            "ev_bb": finite(s.ev_bb),
            "freq_pts": finite(s.freq_pts),
        })),
        "eta_s": p.eta_s.and_then(finite),
    })
}

/// Ligne de progression à l'écran.
pub fn progress_line(p: &SolveProgress) -> String {
    let stab = match p.stability {
        Some(s) => format!(
            "stabilité {} bb / {} points",
            fr(s.ev_bb, 3),
            fr(s.freq_pts, 2)
        ),
        None => "stabilité pas encore mesurée".into(),
    };
    let eta = match p.eta_s {
        Some(s) => format!(", reste ≈ {}", duration(s)),
        None => String::new(),
    };
    format!("{} itérations, {stab}{eta}", p.iterations)
}

/// Durée lisible : secondes, minutes ou heures.
pub fn duration(s: f64) -> String {
    if s < 120.0 {
        format!("{} s", fr(s, 1))
    } else if s < 7_200.0 {
        format!("{} min", fr(s / 60.0, 1))
    } else {
        format!("{} h", fr(s / 3_600.0, 1))
    }
}

/// Journal de la progression d'un calcul : annonce la reprise au premier appel, puis une ligne
/// toutes les `every`.
pub struct ProgressLog {
    prefix: String,
    every: Duration,
    last: Option<Instant>,
    started: bool,
}

impl ProgressLog {
    pub fn new(prefix: impl Into<String>, every: Duration) -> ProgressLog {
        ProgressLog {
            prefix: prefix.into(),
            every,
            last: None,
            started: false,
        }
    }

    pub fn on(&mut self, p: &SolveProgress) {
        if !self.started {
            self.started = true;
            if p.start_iteration > 0 {
                println!(
                    "{}Reprise au point de contrôle (itération {}).",
                    self.prefix, p.start_iteration
                );
            }
            self.last = Some(Instant::now());
        }
        if self.last.is_some_and(|t| t.elapsed() >= self.every) {
            self.last = Some(Instant::now());
            println!("{}{}", self.prefix, progress_line(p));
        }
    }
}

/// Bilan d'un calcul fini.
pub fn summary(stats: &SolveStats) -> String {
    let s = stats.stability;
    let stab = if s.ev_bb.is_finite() {
        format!(
            "stabilité {} bb / {} points",
            fr(s.ev_bb, 3),
            fr(s.freq_pts, 2)
        )
    } else {
        "stabilité non mesurée".into()
    };
    format!(
        "{} itérations en {}, {stab}",
        stats.iterations,
        duration(stats.duration_s)
    )
}

/// Options de `worker solve`.
pub struct OfflineOptions {
    pub spec: PathBuf,
    pub out: PathBuf,
    pub threads: Option<usize>,
    pub abstraction: AbstractionChoice,
    pub data: DataDir,
    /// Nom écrit dans l'en-tête de la solution.
    pub name: String,
    pub progress_every: Duration,
}

/// Issue d'un calcul hors ligne.
#[derive(Debug, PartialEq, Eq)]
pub enum Offline {
    /// Solution écrite (SHA-256 du fichier).
    Written(String),
    /// Arrêté par `stop` (Ctrl+C) : point de contrôle écrit, relancer la même commande.
    Interrupted,
}

/// Dossier de point de contrôle d'un calcul hors ligne : un par spécification effective et
/// abstraction, pour qu'une reprise ne se fasse qu'avec la même spec.
fn offline_checkpoint_dir(data: &DataDir, spec: &SolveSpec, abstraction_id: &str) -> PathBuf {
    let json = serde_json::to_string(spec).expect("spec sérialisable");
    let sha = sha256_hex(format!("{abstraction_id}\n{json}").as_bytes());
    data.checkpoints().join(format!("solve-{}", &sha[..16]))
}

/// `worker solve` : lit la spec, calcule (reprise si un point de contrôle de la même spec
/// existe), écrit la solution, efface le point de contrôle.
pub fn offline(opts: &OfflineOptions, stop: &AtomicBool) -> Result<Offline, String> {
    let text = std::fs::read_to_string(&opts.spec)
        .map_err(|e| format!("Lecture de {} impossible : {e}.", opts.spec.display()))?;
    let mut spec: SolveSpec = serde_json::from_str(&text)
        .map_err(|e| format!("Spécification illisible ({}) : {e}.", opts.spec.display()))?;
    if let Some(t) = opts.threads {
        spec.threads = t;
    }
    let abstraction = load_abstraction(opts.abstraction, &opts.data)?;
    let id = abstraction.id().to_string();
    let ck = offline_checkpoint_dir(&opts.data, &spec, &id);
    println!(
        "Calcul hors ligne : {} bb, abstraction {id}, {} fil(s) ; point de contrôle dans {}.",
        fr(spec.depth_bb, 1),
        spec.threads,
        ck.display()
    );
    let mut log = ProgressLog::new("", opts.progress_every);
    let (eval, stats) = solve_preflop(&spec, abstraction, Some(&ck), stop, &mut |p| log.on(p))
        .map_err(|e| format!("Calcul impossible : {e}."))?;
    if stats.stopped {
        println!(
            "Interrompu : point de contrôle écrit dans {} ; relancer la même commande pour reprendre.",
            ck.display()
        );
        return Ok(Offline::Interrupted);
    }
    let bytes = solution_from(&spec, &id, eval, &stats, &opts.name).encode();
    let sha = sha256_hex(&bytes);
    write_atomic(&opts.out, &bytes)
        .map_err(|e| format!("Écriture de {} impossible : {e}.", opts.out.display()))?;
    remove_checkpoint(&ck);
    println!(
        "Solution écrite dans {} ({} octets, SHA-256 {sha}) : {}.",
        opts.out.display(),
        bytes.len(),
        summary(&stats)
    );
    Ok(Offline::Written(sha))
}

/// Efface un dossier de point de contrôle (absent : rien à faire ; échec : signalé seulement).
pub fn remove_checkpoint(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            eprintln!("Point de contrôle {} non effacé : {e}.", dir.display())
        }
        _ => {}
    }
}
