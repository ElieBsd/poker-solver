//! Binaire `worker` (spec 1.2 § 10.4) : voir `worker --help`.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use worker::abstraction_cmd::{self, Built};
use worker::run::{RunOptions, run, selftest_report};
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
    /// Re-téléverse toutes les solutions de la copie locale (idempotent).
    PushMirror {
        /// Adresse du serveur.
        #[arg(long)]
        server: String,
        /// Jeton de l'ouvrier ; de préférence par la variable WORKER_TOKEN.
        #[arg(long, env = "WORKER_TOKEN", hide_env_values = true)]
        token: String,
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
        Command::PushMirror { server, token } => {
            worker::mirror::push_mirror(&data, &server, &token).map(|r| {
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
