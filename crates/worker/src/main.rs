//! Binaire `worker` (spec 1.2 § 10.4) : voir `worker --help`.

use clap::{Parser, Subcommand};
use serde_json::Value;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use worker::abstraction_check::CheckOptions;
use worker::abstraction_cmd::{self, Built};
use worker::bench::{R1Options, R2Options, R3Options, default_out, machine, write_report};
use worker::r4::R4Options;
use worker::run::{RunOptions, report, run, selftest_report};
use worker::solve::{Offline, OfflineOptions, offline};
use worker::{AbstractionChoice, DataDir, load_abstraction};

#[derive(Parser)]
#[command(
    name = "worker",
    version,
    about = "Ouvrier de calcul du solveur préflop : file de jobs, calcul hors ligne, tables \
             d'abstraction."
)]
struct Cli {
    /// Dossier de données (abstraction/, checkpoints/, solutions/) ; ~/poker-solver-data par
    /// défaut.
    #[arg(long, global = true, value_name = "DOSSIER")]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Calcule les jobs de la file du serveur jusqu'à Ctrl+C.
    Run {
        /// Adresse du serveur (https://… dans le tailnet).
        #[arg(long)]
        server: String,
        /// Jeton de l'ouvrier (WORKER_TOKENS du serveur) ; de préférence par la variable
        /// WORKER_TOKEN (absent de l'historique du shell et de la liste des processus).
        #[arg(long, env = "WORKER_TOKEN", hide_env_values = true)]
        token: String,
        /// Nom de l'ouvrier, celui associé au jeton.
        #[arg(long)]
        name: String,
        /// Fils de calcul.
        #[arg(long)]
        threads: usize,
        /// RAM que l'ouvrier peut utiliser (Mo).
        #[arg(long)]
        ram_mb: u32,
        /// Abstraction : tables du dossier de données, ou triviale (développement seulement).
        #[arg(long, value_enum, default_value = "tables")]
        abstraction: AbstractionChoice,
        /// Intervalle des heartbeats (s).
        #[arg(long, default_value_t = 30.0, hide = true)]
        heartbeat_s: f64,
        /// Attente avant de réessayer une requête sans réponse (s).
        #[arg(long, default_value_t = 5.0, hide = true)]
        retry_s: f64,
        /// Plafond de l'attente entre deux essais (s).
        #[arg(long, default_value_t = 300.0, hide = true)]
        max_retry_s: f64,
    },
    /// Calcule une profondeur hors ligne, sans serveur.
    Solve {
        /// Spécification du calcul (SolveSpec en JSON, comme celle d'un job).
        spec: PathBuf,
        /// Fichier de la solution.
        #[arg(short, long)]
        out: PathBuf,
        /// Fils de calcul (remplace ceux de la spécification).
        #[arg(long)]
        threads: Option<usize>,
        #[arg(long, value_enum, default_value = "tables")]
        abstraction: AbstractionChoice,
        /// Nom écrit dans l'en-tête de la solution.
        #[arg(long, default_value = "hors-ligne")]
        name: String,
    },
    /// Tables d'abstraction : construction ou vérification.
    Abstraction {
        #[command(subcommand)]
        action: AbstractionAction,
    },
    /// Contrôles longs : mains de 7 cartes, indexeurs, étage 4 (b) (quelques minutes).
    Selftest {
        /// Fils des contrôles (tous les cœurs par défaut).
        #[arg(long)]
        threads: Option<usize>,
        #[command(flatten)]
        report: ReportArgs,
    },
    /// Mesures R1 à R4 (spec § 12) : rapport JSON et paragraphe markdown.
    Bench {
        #[command(subcommand)]
        which: BenchCmd,
    },
    /// Re-téléverse toutes les solutions de la copie locale (idempotent).
    PushMirror {
        /// Adresse du serveur.
        #[arg(long)]
        server: String,
        /// Jeton de l'ouvrier ; de préférence par la variable WORKER_TOKEN.
        #[arg(long, env = "WORKER_TOKEN", hide_env_values = true)]
        token: String,
        /// Dossier des solutions à téléverser (`solutions/` du dossier de données par défaut).
        #[arg(long, value_name = "DOSSIER")]
        dir: Option<PathBuf>,
    },
}

/// Sortie d'un banc ou d'un contrôle.
#[derive(clap::Args)]
struct ReportArgs {
    /// Fichier JSON du rapport (<données>/mesures/<banc>-<date>.json par défaut).
    #[arg(long, value_name = "FICHIER")]
    out: Option<PathBuf>,
    /// Nom de la machine dans le rapport (nom d'hôte par défaut), ex. « Mac M2 ».
    #[arg(long)]
    machine: Option<String>,
}

#[derive(Subcommand)]
enum BenchCmd {
    /// R1 : flop de référence par postflop-solver (temps pour 0,5 / 0,3 / 0,1 % du pot, RAM,
    /// 16 contre 32 bits, fils).
    R1 {
        /// Nombres de fils, séparés par des virgules.
        #[arg(long, value_delimiter = ',', default_value = "2,4,8")]
        threads: Vec<usize>,
        /// Précisions (16, 32).
        #[arg(long, value_delimiter = ',', default_value = "16,32")]
        bits: Vec<u8>,
        #[arg(long, default_value_t = 2_000)]
        max_iterations: u32,
        /// Plafond de chaque solve (s).
        #[arg(long, default_value_t = 1_800.0)]
        max_seconds: f64,
        #[command(flatten)]
        report: ReportArgs,
    },
    /// R2 : solves du rapport § 4.3 dans un budget de RAM, solve d'endurance.
    R2 {
        /// Budget de RAM (Mio) : les solves estimés au-dessus sont listés « pour le PC ».
        #[arg(long, default_value_t = 2_500)]
        max_ram_mb: u64,
        /// Durée du solve d'endurance (s), 0 pour aucun.
        #[arg(long, default_value_t = 0.0)]
        soak: f64,
        /// Fenêtre de mesure du débit pendant l'endurance (s).
        #[arg(long, default_value_t = 60.0)]
        soak_window: f64,
        /// Fils (tous les cœurs par défaut).
        #[arg(long)]
        threads: Option<usize>,
        #[arg(long, default_value_t = 2_000)]
        max_iterations: u32,
        /// Plafond de chaque solve (s).
        #[arg(long, default_value_t = 7_200.0)]
        max_seconds: f64,
        #[command(flatten)]
        report: ReportArgs,
    },
    /// R3 : re-résolutions turn et river, latence de bout en bout (VPS, conteneur plafonné).
    R3 {
        /// Fils (tous les cœurs par défaut).
        #[arg(long)]
        threads: Option<usize>,
        /// Plafond de RAM (Mio).
        #[arg(long, default_value_t = 900)]
        max_ram_mb: u64,
        #[arg(long, default_value_t = 2_000)]
        max_iterations: u32,
        #[command(flatten)]
        report: ReportArgs,
    },
    /// R4 : arbre préflop (RAM, débit, stabilité, graines), contrôle de l'abstraction, arbre
    /// GTO Wizard à 10 bb, extrapolation aux 46 profondeurs.
    R4 {
        /// Profondeurs (bb), séparées par des virgules.
        #[arg(long, value_delimiter = ',', default_value = "5,10,20")]
        depths: Vec<f64>,
        /// Nombres de fils des mesures de débit ; le plus grand sert aux résolutions.
        #[arg(long, value_delimiter = ',', default_value = "1,2,4")]
        threads: Vec<usize>,
        #[arg(long, value_enum, default_value = "tables")]
        abstraction: AbstractionChoice,
        /// Durée de chaque mesure de débit (s).
        #[arg(long, default_value_t = 10.0)]
        rate_seconds: f64,
        /// Premier point de mesure de la stabilité (itérations).
        #[arg(long, default_value_t = 1_000_000)]
        first_check: u64,
        /// Plafond de chaque résolution (s).
        #[arg(long, default_value_t = 1_800.0)]
        max_seconds: f64,
        /// Tirages de chaque évaluation.
        #[arg(long, default_value_t = 10_000_000)]
        eval_samples: u64,
        /// Profondeur du contrôle de l'abstraction (bb).
        #[arg(long, default_value_t = 20.0)]
        check_depth: f64,
        /// Parties simulées par classe et par flop pour le contrôle.
        #[arg(long, default_value_t = 4_000)]
        check_samples: u64,
        /// Budget de RAM de postflop-solver pour le contrôle (Mio).
        #[arg(long, default_value_t = 2_500)]
        check_ram_mb: u64,
        /// Plafond de l'arbre GTO Wizard (s).
        #[arg(long, default_value_t = 1_800.0)]
        gtow_max_seconds: f64,
        #[command(flatten)]
        report: ReportArgs,
    },
}

#[derive(Subcommand)]
enum AbstractionAction {
    /// Construit les tables (affiche d'abord la durée estimée).
    Build {
        /// Fils de calcul (tous les cœurs par défaut).
        #[arg(long)]
        threads: Option<usize>,
        /// Confirme une construction estimée à plus de 30 minutes.
        #[arg(long)]
        yes: bool,
    },
    /// Recalcule l'empreinte des tables et la compare à celle attendue.
    Verify,
}

/// Premier Ctrl+C : arrêt propre (`flag`) ; second : sortie immédiate.
fn on_ctrl_c(flag: Arc<AtomicBool>) {
    static PRESSES: AtomicU32 = AtomicU32::new(0);
    let set = ctrlc::set_handler(move || {
        if PRESSES.fetch_add(1, Ordering::SeqCst) == 0 {
            flag.store(true, Ordering::SeqCst);
            eprintln!(
                "Ctrl+C : arrêt propre en cours (Ctrl+C de nouveau pour quitter tout de suite)."
            );
        } else {
            std::process::exit(130);
        }
    });
    if let Err(e) = set {
        eprintln!("Ctrl+C non intercepté : {e}.");
    }
}

fn seconds(s: f64) -> Duration {
    Duration::from_secs_f64(if s.is_finite() { s.max(0.01) } else { 30.0 })
}

fn all_cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Écrit le rapport (fichier donné ou par défaut) et affiche son paragraphe markdown.
fn save_report(
    data: &DataDir,
    bench: &str,
    out: Option<PathBuf>,
    r: &serde_json::Value,
) -> Result<(), String> {
    let out = out.unwrap_or_else(|| default_out(&data.root, bench));
    write_report(r, &out)?;
    if let Some(md) = r["markdown"].as_str() {
        println!("\n{md}");
    }
    println!("Rapport : {}.", out.display());
    Ok(())
}

/// Code de sortie de `worker bench r4` quand l'arbre GTO Wizard est en « ÉCHEC » (spec § 13.6 :
/// un échec arrête la campagne).
const EXIT_GTOW_FAILED: u8 = 3;

/// Sortie d'un banc : rapport partiel réécrit après chaque mesure (`complete` faux) dans le
/// fichier du rapport final, qui le remplace à la fin.
fn bench_out(data: &DataDir, bench: &str, out: Option<PathBuf>) -> (PathBuf, impl FnMut(&Value)) {
    let out = out.unwrap_or_else(|| default_out(&data.root, bench));
    let path = out.clone();
    let mut announced = false;
    let partial = move |r: &Value| match write_report(r, &path) {
        Ok(()) if !announced => {
            println!("Rapport partiel tenu à jour dans {}.", path.display());
            announced = true;
        }
        Ok(()) => {}
        Err(e) => eprintln!("Rapport partiel non écrit : {e}"),
    };
    (out, partial)
}

fn bench(which: BenchCmd, data: &DataDir) -> Result<ExitCode, String> {
    match which {
        BenchCmd::R1 {
            threads,
            bits,
            max_iterations,
            max_seconds,
            report,
        } => {
            let opts = R1Options {
                threads,
                bits,
                max_iterations,
                max_seconds,
            };
            let (out, mut partial) = bench_out(data, "r1", report.out);
            let r = worker::bench::r1(&opts, &machine(report.machine.as_deref()), &mut partial)?;
            save_report(data, "r1", Some(out), &r)?;
        }
        BenchCmd::R2 {
            max_ram_mb,
            soak,
            soak_window,
            threads,
            max_iterations,
            max_seconds,
            report,
        } => {
            let opts = R2Options {
                max_ram_mb,
                threads: threads.unwrap_or_else(all_cores).max(1),
                soak_s: soak,
                soak_window_s: soak_window.max(1.0),
                max_iterations,
                max_seconds,
            };
            let (out, mut partial) = bench_out(data, "r2", report.out);
            let r = worker::bench::r2(&opts, &machine(report.machine.as_deref()), &mut partial)?;
            save_report(data, "r2", Some(out), &r)?;
        }
        BenchCmd::R3 {
            threads,
            max_ram_mb,
            max_iterations,
            report,
        } => {
            let opts = R3Options {
                threads: threads.unwrap_or_else(all_cores).max(1),
                max_ram_mb,
                max_iterations,
            };
            let (out, mut partial) = bench_out(data, "r3", report.out);
            let r = worker::bench::r3(&opts, &machine(report.machine.as_deref()), &mut partial)?;
            save_report(data, "r3", Some(out), &r)?;
        }
        BenchCmd::R4 {
            depths,
            threads,
            abstraction,
            rate_seconds,
            first_check,
            max_seconds,
            eval_samples,
            check_depth,
            check_samples,
            check_ram_mb,
            gtow_max_seconds,
            report,
        } => {
            if threads.is_empty() || threads.contains(&0) || depths.iter().any(|d| *d <= 1.0) {
                return Err("Fils ≥ 1 et profondeurs > 1 bb.".into());
            }
            let abstraction = load_abstraction(abstraction, data)?;
            let max_threads = threads.iter().copied().max().unwrap_or(1);
            let opts = R4Options {
                depths,
                threads,
                rate_seconds,
                first_check: first_check.max(1),
                max_seconds,
                eval_samples,
                check_depth,
                check: CheckOptions {
                    samples_per_class: check_samples.max(1),
                    max_ram_mb: check_ram_mb,
                    threads: max_threads,
                    ..CheckOptions::default()
                },
                gtow_max_seconds,
                ..R4Options::default()
            };
            let (out, mut partial) = bench_out(data, "r4", report.out);
            let r = worker::r4::r4(
                &opts,
                abstraction,
                &machine(report.machine.as_deref()),
                &mut partial,
            )?;
            save_report(data, "r4", Some(out), &r)?;
            if worker::r4::gtow_ok(&r) != Some(true) {
                eprintln!(
                    "\nÉCHEC de l'arbre GTO Wizard à 10 bb (spec § 13.6) : la campagne s'arrête \
                     ici ; montrer ce résultat à l'utilisateur, sans changer les valeurs \
                     attendues (code de sortie {EXIT_GTOW_FAILED})."
                );
                return Ok(ExitCode::from(EXIT_GTOW_FAILED));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let data = DataDir::new(cli.data_dir.unwrap_or_else(DataDir::default_root));
    let interrupt = Arc::new(AtomicBool::new(false));
    let result: Result<ExitCode, String> = match cli.command {
        Command::Run {
            server,
            token,
            name,
            threads,
            ram_mb,
            abstraction,
            heartbeat_s,
            retry_s,
            max_retry_s,
        } => (|| {
            if threads == 0 {
                return Err("Au moins un fil (--threads).".into());
            }
            let abstraction = load_abstraction(abstraction, &data)?;
            on_ctrl_c(interrupt.clone());
            let opts = RunOptions {
                server,
                token,
                name,
                threads,
                ram_mb,
                data,
                abstraction,
                heartbeat: seconds(heartbeat_s),
                retry: seconds(retry_s),
                max_retry: seconds(max_retry_s),
                selftest: selftest_report,
            };
            run(&opts, &interrupt).map(|()| ExitCode::SUCCESS)
        })(),
        Command::Solve {
            spec,
            out,
            threads,
            abstraction,
            name,
        } => {
            on_ctrl_c(interrupt.clone());
            let opts = OfflineOptions {
                spec,
                out,
                threads,
                abstraction,
                data,
                name,
                progress_every: Duration::from_secs(30),
            };
            offline(&opts, &interrupt).map(|o| match o {
                Offline::Written(_) => ExitCode::SUCCESS,
                Offline::Interrupted => ExitCode::from(130),
            })
        }
        Command::Abstraction { action } => match action {
            AbstractionAction::Build { threads, yes } => {
                let threads = threads.unwrap_or_else(all_cores).max(1);
                abstraction_cmd::build(&data, threads, yes).map(|b| match b {
                    Built::Done(_) => ExitCode::SUCCESS,
                    Built::NeedsConfirmation => ExitCode::from(2),
                })
            }
            AbstractionAction::Verify => abstraction_cmd::verify(&data).map(|_| ExitCode::SUCCESS),
        },
        Command::Selftest {
            threads,
            report: args,
        } => {
            let threads = threads.unwrap_or_else(all_cores).max(1);
            println!("Contrôles longs (plusieurs minutes)…");
            let started = std::time::Instant::now();
            let checks = worker::selftest::run(threads);
            let mut r = report(&checks, started.elapsed().as_secs_f64());
            r["bench"] = "selftest".into();
            r["machine"] =
                serde_json::to_value(machine(args.machine.as_deref())).unwrap_or_default();
            let ok = r["ok"].as_bool() == Some(true);
            println!(
                "Contrôles longs : {}.",
                if ok { "tous conformes" } else { "ÉCHEC" }
            );
            save_report(&data, "selftest", args.out, &r).map(|()| {
                if ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            })
        }
        Command::Bench { which } => bench(which, &data),
        Command::PushMirror { server, token, dir } => {
            let dir = dir.unwrap_or_else(|| data.solutions());
            worker::mirror::push_mirror(&dir, &server, &token).map(|r| {
                if r.errors == 0 {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            })
        }
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
