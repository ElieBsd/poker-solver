//! `worker run` : boucle sur la file du serveur (spec 1.2 § 10.2–10.4).
//!
//! Revendication → calcul dans un fil, heartbeat toutes les `heartbeat` (progression) depuis le
//! fil principal → solution écrite dans `solutions/<sha256>.pfsol`, téléversée, job terminé,
//! point de contrôle effacé. `cancel` au heartbeat (job annulé ou repris par un autre) : calcul
//! arrêté, point de contrôle **gardé**. Interruption (Ctrl+C) : point de contrôle, `release`,
//! sortie. Erreur du calcul : `fail`.
//!
//! Point de contrôle d'un job : `checkpoints/<clé du job>/` (clé rendue sûre par `dir_name`), avec
//! `spec.json` = spécification effective (fils de l'ouvrier compris) ; une spec différente efface
//! le dossier, le moteur ne reprend que pour le même jeu, les mêmes fils et la même graine.

use crate::client::{ClaimedJob, Client, HttpError, WorkerHello};
use crate::solve::{
    ProgressLog, duration, progress_json, remove_checkpoint, solution_from, summary,
};
use crate::{DataDir, dir_name, write_atomic};
use engine::abstraction::Bucketer;
use engine::preflop::{SolveSpec, TreeConfig, sha256_hex, solve_preflop, solver_key};
use engine::selftest::Check;
use serde_json::{Value, json};
use std::any::Any;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Attente entre deux regards sur le calcul (fin, interruption, heartbeat dû).
const POLL: Duration = Duration::from_millis(50);
/// Durée minimale d'un tour de revendication sans job : un serveur qui répond 204 tout de suite
/// (`CLAIM_WAIT_S` nul) n'est pas sollicité en boucle.
const MIN_CLAIM_CYCLE: Duration = Duration::from_secs(2);
/// Fichier de la spécification effective dans le dossier de point de contrôle.
const SPEC_FILE: &str = "spec.json";

/// Contrôles longs d'un job `selftest` : rend le rapport (`result` du job).
pub type SelftestFn = fn() -> Value;

pub struct RunOptions {
    pub server: String,
    pub token: String,
    pub name: String,
    pub threads: usize,
    pub ram_mb: u32,
    pub data: DataDir,
    pub abstraction: Arc<dyn Bucketer>,
    /// Intervalle des heartbeats (30 s ; moins dans les tests).
    pub heartbeat: Duration,
    /// Attente avant de réessayer une requête qui a échoué faute de serveur (revendication ;
    /// première attente des autres requêtes, doublée ensuite jusqu'à `max_retry`).
    pub retry: Duration,
    /// Plafond de l'attente entre deux essais (5 min ; moins dans les tests).
    pub max_retry: Duration,
    pub selftest: SelftestFn,
}

/// Suite de la boucle après un job.
#[derive(Debug, PartialEq, Eq)]
enum Flow {
    Next,
    Exit,
}

/// Ce qui a arrêté un calcul avant sa fin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Halt {
    None,
    Interrupted,
    Cancelled,
}

enum Outcome<T> {
    Done(T),
    Panicked(String),
    /// Interrompu sans attendre la fin du fil (contrôles longs, sans drapeau d'arrêt).
    Abandoned,
}

/// Rapport des contrôles longs (`engine::selftest`) ; la tâche 13 y ajoute l'étage 4 (b).
pub fn selftest_report() -> Value {
    let checks: [fn() -> Check; 4] = [
        engine::selftest::seven_card_categories,
        || engine::selftest::indexer_exhaustive(3),
        || engine::selftest::indexer_exhaustive(4),
        || engine::selftest::indexer_exhaustive(5),
    ];
    let started = Instant::now();
    let done: Vec<Check> = checks
        .iter()
        .map(|f| {
            let c = f();
            println!(
                "  {} : {} ({}).",
                c.name,
                if c.ok { "conforme" } else { "ÉCHEC" },
                c.detail
            );
            c
        })
        .collect();
    report(&done, started.elapsed().as_secs_f64())
}

/// `{ok, checks: [{name, ok, detail}], duration_s}`.
pub fn report(checks: &[Check], duration_s: f64) -> Value {
    json!({
        "ok": checks.iter().all(|c| c.ok),
        "checks": checks
            .iter()
            .map(|c| json!({ "name": c.name, "ok": c.ok, "detail": c.detail }))
            .collect::<Vec<_>>(),
        "duration_s": duration_s,
    })
}

fn panic_message(p: Box<dyn Any + Send>) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panique".into())
}

/// Statut qui ne changera pas en réessayant (4xx).
fn is_final(e: &HttpError) -> bool {
    e.status().is_some_and(|s| (400..500).contains(&s))
}

/// Dort `d`, ou moins si `interrupt` est levé.
fn sleep_unless(interrupt: &AtomicBool, d: Duration) {
    let end = Instant::now() + d;
    while !interrupt.load(Ordering::Relaxed) && Instant::now() < end {
        std::thread::sleep(POLL.min(end.saturating_duration_since(Instant::now())));
    }
}

struct Worker<'a> {
    opts: &'a RunOptions,
    client: Client,
    interrupt: &'a AtomicBool,
}

/// Boucle de l'ouvrier jusqu'à `interrupt` (Ctrl+C). Erreur : refus du serveur (jeton, nom).
pub fn run(opts: &RunOptions, interrupt: &AtomicBool) -> Result<(), String> {
    let w = Worker {
        opts,
        client: Client::new(&opts.server, &opts.token),
        interrupt,
    };
    w.run()
}

impl Worker<'_> {
    /// Requête réessayée tant qu'elle échoue faute de serveur (transport, 5xx), attente doublée
    /// de `retry` à `max_retry`. Rend la dernière erreur sur un 4xx (définitif) ou, après un
    /// dernier essai, sur une interruption : une erreur non définitive veut dire « interrompu ».
    fn retrying<T>(
        &self,
        what: &str,
        f: impl Fn() -> Result<T, HttpError>,
    ) -> Result<T, HttpError> {
        let mut wait = self.opts.retry;
        loop {
            match f() {
                Err(e) if !is_final(&e) && !self.interrupt.load(Ordering::Relaxed) => {
                    eprintln!(
                        "{what} : {e} ; nouvel essai dans {}.",
                        duration(wait.as_secs_f64())
                    );
                    sleep_unless(self.interrupt, wait);
                    wait = (wait * 2).min(self.opts.max_retry.max(self.opts.retry));
                }
                r => return r,
            }
        }
    }

    fn run(&self) -> Result<(), String> {
        let o = self.opts;
        let key = solver_key(o.abstraction.id(), &TreeConfig::v1());
        let hello = WorkerHello {
            name: o.name.clone(),
            ram_mb: o.ram_mb,
            threads: u32::try_from(o.threads).unwrap_or(u32::MAX),
            arch: std::env::consts::ARCH.into(),
            solver_key: key.clone(),
            kinds: vec!["preflop".into(), "selftest".into()],
        };
        println!(
            "Ouvrier « {} » : {} fil(s), {} Mo, solver_key {key}, serveur {}, données dans {}.",
            o.name,
            o.threads,
            o.ram_mb,
            o.server,
            o.data.root.display()
        );
        let mut idle = false;
        loop {
            if self.interrupt.load(Ordering::Relaxed) {
                println!("Arrêt de l'ouvrier.");
                return Ok(());
            }
            let asked = Instant::now();
            let job = match self.client.claim(&hello) {
                Ok(Some(job)) => job,
                Ok(None) => {
                    if !idle {
                        println!("En attente d'un job…");
                        idle = true;
                    }
                    sleep_unless(
                        self.interrupt,
                        MIN_CLAIM_CYCLE.saturating_sub(asked.elapsed()),
                    );
                    continue;
                }
                Err(e) if is_final(&e) => return Err(format!("Revendication refusée : {e}.")),
                Err(e) => {
                    eprintln!(
                        "Revendication impossible : {e} ; nouvel essai dans {} s.",
                        o.retry.as_secs_f64()
                    );
                    sleep_unless(self.interrupt, o.retry);
                    continue;
                }
            };
            idle = false;
            if self.interrupt.load(Ordering::Relaxed) {
                self.release(&job);
                println!("Arrêt de l'ouvrier.");
                return Ok(());
            }
            let flow = match job.kind.as_str() {
                "preflop" => self.preflop(&job),
                "selftest" => self.selftest(&job),
                other => {
                    self.fail(
                        &job,
                        &format!("Type de job inconnu de l'ouvrier : {other}."),
                    );
                    Flow::Next
                }
            };
            if flow == Flow::Exit {
                println!("Arrêt de l'ouvrier.");
                return Ok(());
            }
        }
    }

    fn fail(&self, job: &ClaimedJob, error: &str) {
        eprintln!("Job {} en échec : {error}", job.id);
        if let Err(e) = self.retrying("Échec non signalé", || self.client.fail(job.id, error)) {
            eprintln!("Échec du job {} non signalé : {e}.", job.id);
        }
    }

    fn release(&self, job: &ClaimedJob) {
        match self.retrying("Remise en file", || self.client.release(job.id)) {
            Ok(()) => println!("Job {} rendu à la file.", job.id),
            Err(e) => eprintln!(
                "Job {} non rendu ({e}) : il reviendra en file à l'expiration du bail.",
                job.id
            ),
        }
    }

    /// Fait tourner `work` dans un fil ; heartbeats depuis ce fil-ci. `cancel` ou interruption :
    /// `stop` levé (le calcul écrit son point de contrôle et rend la main). `abandon` : sur
    /// interruption, rendre la main sans attendre le fil (travail sans drapeau d'arrêt).
    fn supervise<T: Send + 'static>(
        &self,
        job: &ClaimedJob,
        stop: &AtomicBool,
        progress: &Mutex<Value>,
        abandon: bool,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> (Outcome<T>, Halt) {
        let (tx, rx) = mpsc::channel::<()>();
        let handle = std::thread::spawn(move || {
            let r = work();
            let _ = tx.send(());
            r
        });
        let mut halt = Halt::None;
        let mut next = Instant::now() + self.opts.heartbeat;
        // Jusqu'à la fin du fil, ou sa mort sur une panique (émetteur lâché).
        while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(POLL) {
            if halt == Halt::None && self.interrupt.load(Ordering::Relaxed) {
                halt = Halt::Interrupted;
                stop.store(true, Ordering::Relaxed);
                if abandon {
                    return (Outcome::Abandoned, halt);
                }
                println!("Arrêt demandé : écriture du point de contrôle…");
            }
            if Instant::now() >= next {
                next = Instant::now() + self.opts.heartbeat;
                let p = progress.lock().expect("progression").clone();
                let go_on = match self.client.heartbeat(job.id, &p) {
                    Ok(go_on) => go_on,
                    // Job disparu : rien à poursuivre.
                    Err(HttpError::Status(404, _)) => false,
                    Err(e) => {
                        eprintln!("Heartbeat du job {} impossible : {e}.", job.id);
                        true
                    }
                };
                if !go_on && halt == Halt::None {
                    halt = Halt::Cancelled;
                    stop.store(true, Ordering::Relaxed);
                    println!(
                        "Job {} : arrêt demandé par le serveur (annulé ou repris par un autre \
                         ouvrier).",
                        job.id
                    );
                }
            }
        }
        let outcome = match handle.join() {
            Ok(r) => Outcome::Done(r),
            Err(p) => Outcome::Panicked(panic_message(p)),
        };
        (outcome, halt)
    }

    fn preflop(&self, job: &ClaimedJob) -> Flow {
        let o = self.opts;
        let mut spec: SolveSpec = match serde_json::from_value(job.spec.clone()) {
            Ok(s) => s,
            Err(e) => {
                self.fail(job, &format!("Spécification illisible : {e}."));
                return Flow::Next;
            }
        };
        spec.threads = o.threads;
        let ck = o.data.checkpoints().join(dir_name(&job.key));
        if let Err(e) = prepare_checkpoint(&ck, &spec) {
            self.fail(
                job,
                &format!("Dossier de point de contrôle {} : {e}.", ck.display()),
            );
            return Flow::Next;
        }
        println!(
            "Job {} ({}) : {} bb, {} fil(s).",
            job.id,
            job.key,
            crate::fr(spec.depth_bb, 1),
            spec.threads
        );
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(progress_json(None)));
        let work = {
            let (spec, ck, stop, progress) =
                (spec.clone(), ck.clone(), stop.clone(), progress.clone());
            let abstraction = o.abstraction.clone();
            let mut log = ProgressLog::new(format!("Job {} : ", job.id), o.heartbeat);
            move || {
                solve_preflop(&spec, abstraction, Some(&ck), &stop, &mut |p| {
                    *progress.lock().expect("progression") = progress_json(Some(p));
                    log.on(p);
                })
            }
        };
        let (outcome, halt) = self.supervise(job, &stop, &progress, false, work);
        let (eval, stats) = match outcome {
            Outcome::Done(Ok(x)) => x,
            Outcome::Done(Err(e)) => {
                self.fail(job, &format!("Calcul impossible : {e}."));
                return Flow::Next;
            }
            Outcome::Panicked(m) => {
                self.fail(
                    job,
                    &format!("Calcul interrompu par une erreur interne : {m}."),
                );
                return Flow::Next;
            }
            Outcome::Abandoned => unreachable!("calcul préflop jamais abandonné"),
        };
        if stats.stopped {
            return match halt {
                Halt::Interrupted => {
                    println!("Point de contrôle écrit dans {}.", ck.display());
                    self.release(job);
                    Flow::Exit
                }
                _ => {
                    println!(
                        "Job {} arrêté ; point de contrôle gardé dans {}.",
                        job.id,
                        ck.display()
                    );
                    Flow::Next
                }
            };
        }
        let solution = solution_from(&spec, o.abstraction.id(), eval, &stats, &o.name);
        let bytes = solution.encode();
        let sha = sha256_hex(&bytes);
        let local = o.data.solutions().join(format!("{sha}.pfsol"));
        if let Err(e) = write_atomic(&local, &bytes) {
            eprintln!("Copie locale {} impossible : {e}.", local.display());
        }
        // Serveur muet ou en erreur 5xx : téléversement et fin réessayés sans limite (un calcul
        // fini ne se refait pas) ; seuls un refus (4xx) ou Ctrl+C les arrêtent.
        match self.retrying("Téléversement", || self.client.upload(&sha, &bytes)) {
            Ok(_) => {}
            Err(e) if is_final(&e) => {
                eprintln!(
                    "Solution refusée par le serveur : {e} ; elle reste dans {}.",
                    local.display()
                );
                self.fail(job, &format!("Solution refusée par le serveur : {e}."));
                return self.after_job();
            }
            Err(e) => {
                println!(
                    "Arrêt pendant le téléversement ({e}) : solution gardée dans {}, à \
                     téléverser par worker push-mirror ; point de contrôle gardé dans {}.",
                    local.display(),
                    ck.display()
                );
                self.release(job);
                return Flow::Exit;
            }
        }
        match self.retrying("Fin du job", || {
            self.client.complete(job.id, Some(&sha), None)
        }) {
            Ok(()) => {
                remove_checkpoint(&ck);
                println!(
                    "Job {} terminé : {} ; solution {sha}.",
                    job.id,
                    summary(&stats)
                );
            }
            // Job réattribué ou déjà réglé : notre téléversement a réglé les jobs de la
            // profondeur, personne ne reprendra ce point de contrôle.
            Err(HttpError::Status(409, m)) => {
                remove_checkpoint(&ck);
                println!(
                    "Job {} : solution {sha} téléversée, mais le job n'est plus attribué à cet \
                     ouvrier ({m}) ; point de contrôle effacé.",
                    job.id
                );
            }
            Err(e) if is_final(&e) => eprintln!(
                "Job {} : solution téléversée, fin refusée ({e}) ; point de contrôle gardé \
                 dans {}.",
                job.id,
                ck.display()
            ),
            Err(e) => println!(
                "Arrêt : solution {sha} téléversée, fin du job {} non signalée ({e}) ; il \
                 reviendra en file à l'expiration du bail ; point de contrôle gardé dans {}.",
                job.id,
                ck.display()
            ),
        }
        self.after_job()
    }

    /// Après un job : sortir si une interruption est arrivée entre-temps.
    fn after_job(&self) -> Flow {
        if self.interrupt.load(Ordering::Relaxed) {
            Flow::Exit
        } else {
            Flow::Next
        }
    }

    fn selftest(&self, job: &ClaimedJob) -> Flow {
        println!(
            "Job {} ({}) : contrôles longs, plusieurs minutes.",
            job.id, job.key
        );
        let stop = AtomicBool::new(false);
        let progress = Mutex::new(json!({ "stage": "selftest" }));
        let f = self.opts.selftest;
        let (outcome, halt) = self.supervise(job, &stop, &progress, true, f);
        match outcome {
            Outcome::Abandoned => {
                self.release(job);
                Flow::Exit
            }
            Outcome::Panicked(m) => {
                self.fail(
                    job,
                    &format!("Contrôles interrompus par une erreur interne : {m}."),
                );
                self.after_job()
            }
            Outcome::Done(_) if halt == Halt::Cancelled => {
                println!("Job {} annulé : rapport non envoyé.", job.id);
                self.after_job()
            }
            Outcome::Done(result) => {
                let ok = result["ok"].as_bool().unwrap_or(false);
                match self.retrying("Fin du job", || {
                    self.client.complete(job.id, None, Some(&result))
                }) {
                    Ok(()) => println!(
                        "Job {} terminé : contrôles {}.",
                        job.id,
                        if ok { "conformes" } else { "en ÉCHEC" }
                    ),
                    Err(e) => eprintln!("Job {} : rapport non envoyé ({e}).", job.id),
                }
                self.after_job()
            }
        }
    }
}

/// Dossier de point de contrôle prêt pour `spec` : celui d'une autre spécification est effacé.
fn prepare_checkpoint(dir: &Path, spec: &SolveSpec) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(spec).map_err(std::io::Error::other)?;
    let file = dir.join(SPEC_FILE);
    match std::fs::read(&file) {
        Ok(prev) if prev == json => return Ok(()),
        Ok(_) => {
            println!(
                "Point de contrôle d'une autre spécification dans {} : effacé.",
                dir.display()
            );
            std::fs::remove_dir_all(dir)?;
        }
        Err(_) => {}
    }
    std::fs::create_dir_all(dir)?;
    write_atomic(&file, &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_shape() {
        let checks = [
            Check {
                name: "a".into(),
                ok: true,
                detail: "x".into(),
            },
            Check {
                name: "b".into(),
                ok: false,
                detail: "y".into(),
            },
        ];
        let r = report(&checks, 1.5);
        assert_eq!(r["ok"], false);
        assert_eq!(r["checks"][1]["name"], "b");
        assert_eq!(r["duration_s"], 1.5);
        assert_eq!(report(&checks[..1], 0.0)["ok"], true);
    }

    #[test]
    fn checkpoint_of_another_spec_is_wiped() {
        let dir = std::env::temp_dir().join(format!("worker-ck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let spec: SolveSpec = serde_json::from_value(json!({
            "depth_bb": 6.0, "tree": TreeConfig::v1(), "seed": 1, "threads": 1,
            "first_check": 10, "max_iterations": 10, "max_seconds": 1.0,
            "stop": {"ev_bb": 1.0, "freq_pts": 1.0}, "eval_samples": 10,
            "checkpoint_every_s": 1.0
        }))
        .unwrap();
        prepare_checkpoint(&dir, &spec).unwrap();
        std::fs::write(dir.join("x.ck"), b"ck").unwrap();
        // Même spec : gardé.
        prepare_checkpoint(&dir, &spec).unwrap();
        assert!(dir.join("x.ck").exists());
        // Autre nombre de fils : effacé.
        let other = SolveSpec { threads: 2, ..spec };
        prepare_checkpoint(&dir, &other).unwrap();
        assert!(!dir.join("x.ck").exists());
        assert!(dir.join(SPEC_FILE).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
