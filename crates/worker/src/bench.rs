//! Bancs R1 à R3 (spec 1.2 § 12) : solves de `postflop-solver` chronométrés, rapport JSON avec la
//! description de la machine et paragraphe markdown à coller dans `docs/mesures-calcul.md`. R4
//! (arbre préflop) est dans `r4`.
//!
//! Jetons : 1 bb = 100 jetons (les tailles en % du pot et ×2,5 tombent sur des jetons entiers ou
//! presque). Exploitabilité en % du pot de départ du spot. Pic de RAM : `getrusage` (`ru_maxrss`),
//! pic **du processus depuis son lancement** : les solves sont lancés par mémoire estimée
//! croissante, le pic lu après un solve est donc le sien (plus la base du processus, relevée avant
//! le premier).

use crate::{fr, write_atomic};
use postflop_solver::{
    ActionTree, BetSizeOptions, BoardState, CardConfig, NOT_DEALT, PostFlopGame, Range, TreeConfig,
    card_from_str, compute_exploitability, finalize, flop_from_str, solve_step,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Jetons par bb.
pub const CHIPS_PER_BB: i32 = 100;
/// Commit de `postflop-solver` copié dans `crates/postflop-solver`.
pub const POSTFLOP_SOLVER_COMMIT: &str = "9d1509fe5077d019825f833eed04b16d342dfda1";
const MIB: f64 = 1024.0 * 1024.0;

/// Ranges de R1, environ 1 000 combos chacune sur `Qh8d3c` (`ranges_are_about_1000_combos`) :
/// toutes les mains sauf 17 offsuit faibles (204 combos), deux listes différentes.
pub const R1_RANGE_OOP: &str = "22+,A2s+,K2s+,Q2s+,J2s+,T2s+,92s+,82s+,72s+,62s+,52s+,42s+,32s,\
     A2o+,K2o+,Q2o+,J3o+,T4o+,94o+,84o+,74o+,65o,54o";
pub const R1_RANGE_IP: &str = "22+,A2s+,K2s+,Q2s+,J2s+,T2s+,92s+,82s+,72s+,62s+,52s+,42s+,32s,\
     A2o+,K2o+,Q2o+,J3o+,T3o+,95o+,85o+,74o+,64o+,54o";

/// Ranges supposées des spots de R2 et R3 (le rapport § 4.3 suppose aussi ses ranges) : larges
/// (pots limpés), ouverture et défense, 3-bet et payeuse du 3-bet, ranges resserrées (turn et
/// river).
const WIDE: &str = R1_RANGE_OOP;
const OPEN: &str = "22+,A2s+,K2s+,Q2s+,J2s+,T2s+,92s+,82s+,72s+,62s+,52s+,42s+,32s,\
     A2o+,K2o+,Q4o+,J6o+,T6o+,96o+,86o+,76o,65o";
const DEFEND: &str = "22+,A2s+,K2s+,Q2s+,J4s+,T5s+,96s+,85s+,74s+,63s+,53s+,43s,\
     A2o+,K5o+,Q8o+,J8o+,T8o+,98o";
const THREEBET: &str = "88+,A9s+,KTs+,QJs,A5s-A4s,ATo+,KQo";
const CALL3BET: &str = "22+,A2s+,K9s+,QTs+,JTs,T9s,98s,87s,76s,A9o+,KTo+,QJo";
const NARROW_OOP: &str = "77+,A8s+,KTs+,QTs+,J9s+,T9s,98s,87s,A9o+,KJo+,QJo";
const NARROW_IP: &str = "55+,A2s+,K9s+,Q9s+,J9s+,T8s+,97s+,86s+,76s,65s,A8o+,KTo+,QTo+,JTo";

/// Tailles d'un spot : mises et relances au flop, à la turn et à la river (mêmes pour les deux
/// joueurs), syntaxe de `postflop-solver` (« 50% », « 2.5x », « a »).
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Sizes {
    pub bet: [&'static str; 3],
    pub raise: [&'static str; 3],
}

/// Une taille par street (rapport § 4.3, T1).
pub const T1: Sizes = Sizes {
    bet: ["33%", "75%", "75%"],
    raise: ["3x", "3x", "3x"],
};
/// Deux tailles (T2).
pub const T2: Sizes = Sizes {
    bet: ["33%, 75%", "50%, 100%", "50%, 100%, a"],
    raise: ["3x, a", "3x, a", "3x, a"],
};
/// Trois tailles, tapis compris (T3).
pub const T3: Sizes = Sizes {
    bet: ["33%, 66%, a", "50%, a", "50%, a"],
    raise: ["a", "a", "a"],
};
/// R1 : 50 % et ×2,5 à chaque street.
pub const R1_SIZES: Sizes = Sizes {
    bet: ["50%", "50%", "50%"],
    raise: ["2.5x", "2.5x", "2.5x"],
};

/// Un spot postflop heads-up. Montants en bb ; `oop` = BB (parle d'abord), `ip` = SB.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Spot {
    pub name: &'static str,
    pub label: &'static str,
    pub board: &'static str,
    pub pot_bb: f64,
    pub stack_bb: f64,
    pub oop: &'static str,
    pub ip: &'static str,
    pub sizes: Sizes,
}

impl Spot {
    pub fn spr(&self) -> f64 {
        self.stack_bb / self.pot_bb
    }
}

/// R1 : flop `Qh8d3c`, pot 10, tapis 20 (SPR 2).
pub const R1_SPOT: Spot = Spot {
    name: "r1",
    label: "Flop de référence R1",
    board: "Qh8d3c",
    pot_bb: 10.0,
    stack_bb: 20.0,
    oop: R1_RANGE_OOP,
    ip: R1_RANGE_IP,
    sizes: R1_SIZES,
};

/// R2 : les solves du rapport § 4.3 (pots limpés 12 et 20 bb, open payé 10, 20 et 50 bb, 3-bet
/// 50 et 150 bb, pots limpés 50 et 150 bb, open payé 150 bb), SPR du rapport.
pub const R2_SPOTS: [Spot; 10] = [
    Spot {
        name: "limp-12-rainbow",
        label: "Pot limpé 12 bb, flop rainbow, T2",
        board: "Kd8s4c",
        pot_bb: 2.0,
        stack_bb: 11.0,
        oop: WIDE,
        ip: WIDE,
        sizes: T2,
    },
    Spot {
        name: "limp-12-twotone",
        label: "Pot limpé 12 bb, flop bicolore, T2",
        board: "Kd8d4c",
        pot_bb: 2.0,
        stack_bb: 11.0,
        oop: WIDE,
        ip: WIDE,
        sizes: T2,
    },
    Spot {
        name: "limp-20-rainbow",
        label: "Pot limpé 20 bb, flop rainbow, T1",
        board: "Kd8s4c",
        pot_bb: 2.0,
        stack_bb: 19.0,
        oop: WIDE,
        ip: WIDE,
        sizes: T1,
    },
    Spot {
        name: "open-10",
        label: "Open 2 bb payé à 10 bb, T3",
        board: "Qh8d3c",
        pot_bb: 4.0,
        stack_bb: 8.0,
        oop: DEFEND,
        ip: OPEN,
        sizes: T3,
    },
    Spot {
        name: "open-20",
        label: "Open 2 bb payé à 20 bb, T2",
        board: "Qh8d3c",
        pot_bb: 4.0,
        stack_bb: 18.0,
        oop: DEFEND,
        ip: OPEN,
        sizes: T2,
    },
    Spot {
        name: "open-50",
        label: "Open 2,5 bb payé à 50 bb, T1",
        board: "Qh8d3c",
        pot_bb: 5.0,
        stack_bb: 47.5,
        oop: DEFEND,
        ip: OPEN,
        sizes: T1,
    },
    Spot {
        name: "3bet-50",
        label: "Pot 3-bet à 50 bb (3-bet à 10 bb), T3",
        board: "Jc7h2d",
        pot_bb: 20.0,
        stack_bb: 40.0,
        oop: THREEBET,
        ip: CALL3BET,
        sizes: T3,
    },
    Spot {
        name: "limp-50",
        label: "Pot limpé 50 bb, T1",
        board: "Kd8s4c",
        pot_bb: 2.0,
        stack_bb: 49.0,
        oop: WIDE,
        ip: WIDE,
        sizes: T1,
    },
    Spot {
        name: "3bet-150",
        label: "Pot 3-bet à 150 bb (3-bet à 10 bb), T2",
        board: "Jc7h2d",
        pot_bb: 20.0,
        stack_bb: 140.0,
        oop: THREEBET,
        ip: CALL3BET,
        sizes: T2,
    },
    Spot {
        name: "limp-150",
        label: "Pot limpé 150 bb, T1",
        board: "Kd8s4c",
        pot_bb: 2.0,
        stack_bb: 149.0,
        oop: WIDE,
        ip: WIDE,
        sizes: T1,
    },
];

/// R3 : re-résolutions turn (2 tailles, SPR 5 et 10) et river.
pub const R3_SPOTS: [Spot; 3] = [
    Spot {
        name: "turn-spr5",
        label: "Turn, 2 tailles, SPR 5",
        board: "Qh8d3c2s",
        pot_bb: 8.0,
        stack_bb: 40.0,
        oop: NARROW_OOP,
        ip: NARROW_IP,
        sizes: Sizes {
            bet: ["", "50%, 100%", "50%, 100%"],
            raise: ["", "3x", "3x"],
        },
    },
    Spot {
        name: "turn-spr10",
        label: "Turn, 2 tailles, SPR 10",
        board: "Qh8d3c2s",
        pot_bb: 8.0,
        stack_bb: 80.0,
        oop: NARROW_OOP,
        ip: NARROW_IP,
        sizes: Sizes {
            bet: ["", "50%, 100%", "50%, 100%"],
            raise: ["", "3x", "3x"],
        },
    },
    Spot {
        name: "river",
        label: "River, 3 tailles, SPR 2",
        board: "Qh8d3c2s7h",
        pot_bb: 16.0,
        stack_bb: 32.0,
        oop: NARROW_OOP,
        ip: NARROW_IP,
        sizes: Sizes {
            bet: ["", "", "50%, 100%, a"],
            raise: ["", "", "3x, a"],
        },
    },
];

/// Machine qui mesure (jointe à chaque rapport).
#[derive(Clone, Debug, Serialize)]
pub struct Machine {
    pub label: String,
    pub os: String,
    pub arch: String,
    pub cpu: String,
    pub logical_cpus: usize,
    pub ram_mb: Option<u64>,
    pub date_utc: String,
    pub worker_version: String,
    pub postflop_solver: String,
}

fn command_output(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !s.is_empty()).then_some(s)
}

/// Description de la machine : `/proc` sous Linux, `sysctl` ailleurs (macOS) ; `label` donné par
/// `--machine`, sinon le nom d'hôte.
pub fn machine(label: Option<&str>) -> Machine {
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split(':').nth(1))
                .map(|x| x.trim().to_string())
        })
        .or_else(|| command_output("sysctl", &["-n", "machdep.cpu.brand_string"]))
        .unwrap_or_else(|| "inconnu".into());
    let ram_mb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            let l = s.lines().find(|l| l.starts_with("MemTotal:"))?;
            let kb: u64 = l.split_whitespace().nth(1)?.parse().ok()?;
            Some(kb / 1024)
        })
        .or_else(|| {
            command_output("sysctl", &["-n", "hw.memsize"])
                .and_then(|s| s.parse::<u64>().ok())
                .map(|b| b / (1024 * 1024))
        });
    Machine {
        label: label
            .map(str::to_string)
            .or_else(|| command_output("hostname", &[]))
            .unwrap_or_else(|| "inconnue".into()),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        cpu,
        logical_cpus: std::thread::available_parallelism().map_or(1, |n| n.get()),
        ram_mb,
        date_utc: utc_now(),
        worker_version: env!("CARGO_PKG_VERSION").into(),
        postflop_solver: POSTFLOP_SOLVER_COMMIT[..7].into(),
    }
}

impl Machine {
    /// « session cloud (Linux x86_64, 4 fils, 15 Go, Intel …), 2026-12-05 ».
    pub fn line(&self) -> String {
        let ram = self
            .ram_mb
            .map(|m| format!(", {} Go", fr(m as f64 / 1024.0, 0)))
            .unwrap_or_default();
        format!(
            "{} ({} {}, {} fils logiques{ram}, {}), {}",
            self.label,
            self.os,
            self.arch,
            self.logical_cpus,
            self.cpu,
            &self.date_utc[..10]
        )
    }
}

/// Date et heure UTC (`2026-12-05T14:03:00Z`).
pub fn utc_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc_iso(secs)
}

/// `secs` depuis l'époque Unix en ISO 8601 UTC (algorithme des jours civils de H. Hinnant).
pub fn utc_iso(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// Pic de mémoire résidente du processus depuis son lancement (octets), par `getrusage`.
pub fn peak_rss_bytes() -> Option<u64> {
    let mut ru = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY : `getrusage` remplit la structure passée ; on ne la lit qu'en cas de succès.
    let ok = unsafe { libc::getrusage(libc::RUSAGE_SELF, ru.as_mut_ptr()) } == 0;
    if !ok {
        return None;
    }
    // SAFETY : initialisée par l'appel réussi ci-dessus (et mise à zéro avant).
    let max = unsafe { ru.assume_init() }.ru_maxrss;
    let max = u64::try_from(max).ok()?;
    // `ru_maxrss` : kio sous Linux, octets sous macOS.
    Some(if cfg!(target_os = "macos") {
        max
    } else {
        max * 1024
    })
}

/// Mémoire résidente actuelle du processus (octets) : `/proc/self/statm` sous Linux.
#[cfg(target_os = "linux")]
pub fn current_rss_bytes() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    // SAFETY : `sysconf` sans effet de bord, lu seulement.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    Some(pages * u64::try_from(page).ok()?)
}

/// Mémoire résidente actuelle du processus (octets) : `proc_pidinfo(PROC_PIDTASKINFO)` sous
/// macOS.
#[cfg(target_os = "macos")]
pub fn current_rss_bytes() -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::proc_taskinfo>::zeroed();
    let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
    // SAFETY : `proc_pidinfo` écrit au plus `size` octets dans la structure passée ; on ne la lit
    // que s'il en a écrit exactement `size`.
    let written = unsafe {
        libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDTASKINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if written != size {
        return None;
    }
    // SAFETY : remplie par l'appel réussi ci-dessus (et mise à zéro avant).
    Some(unsafe { info.assume_init() }.pti_resident_size)
}

/// Mémoire résidente actuelle : inconnue hors de Linux et macOS.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn current_rss_bytes() -> Option<u64> {
    None
}

/// Entier au format français (U+202F entre les milliers).
pub fn int_fr(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202F}');
        }
        out.push(c);
    }
    out
}

/// Mio au format français (une décimale sous 10 Mio).
pub fn mib(bytes: u64) -> String {
    let m = bytes as f64 / MIB;
    if m < 10.0 {
        format!("{}\u{202F}Mio", fr(m, 1))
    } else {
        format!("{}\u{202F}Mio", int_fr(m.round() as u64))
    }
}

/// Exécute `f` dans un réservoir rayon de `threads` fils (ceux de `postflop-solver`).
pub fn with_threads<T: Send>(threads: usize, f: impl FnOnce() -> T + Send) -> Result<T, String> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.max(1))
        .build()
        .map_err(|e| format!("réservoir de {threads} fils : {e}"))?;
    Ok(pool.install(f))
}

fn chips(bb: f64) -> i32 {
    (bb * f64::from(CHIPS_PER_BB)).round() as i32
}

/// Range de `postflop-solver` lue depuis une liste.
pub fn range(s: &str) -> Result<Range, String> {
    s.parse().map_err(|e| format!("range « {s} » : {e}"))
}

/// Combos de `range` compatibles avec `board` (poids non nul).
pub fn combos_on_board(range_str: &str, board: &str) -> Result<usize, String> {
    let r = range(range_str)?;
    let mut mask = 0u64;
    for i in (0..board.len()).step_by(2) {
        mask |= 1 << card_from_str(&board[i..i + 2])?;
    }
    let (hands, weights) = r.get_hands_weights(mask);
    Ok(hands
        .iter()
        .zip(&weights)
        .filter(|&(_, &w)| w > 0.0)
        .count())
}

/// Configuration de cartes d'un board de 3, 4 ou 5 cartes.
pub fn card_config(board: &str, ranges: [Range; 2]) -> Result<(CardConfig, BoardState), String> {
    let card = |i: usize| card_from_str(&board[i..i + 2]);
    let (turn, river, state) = match board.len() {
        6 => (NOT_DEALT, NOT_DEALT, BoardState::Flop),
        8 => (card(6)?, NOT_DEALT, BoardState::Turn),
        10 => (card(6)?, card(8)?, BoardState::River),
        _ => return Err(format!("board « {board} » : 3, 4 ou 5 cartes")),
    };
    Ok((
        CardConfig {
            range: ranges,
            flop: flop_from_str(&board[..6])?,
            turn,
            river,
        },
        state,
    ))
}

/// Jeu de `postflop-solver` d'un spot, mémoire non allouée. Tapis seulement là où les tailles le
/// listent (« a », comme les sigles T1 à T3 du rapport § 4.3 : pas de tapis ajouté d'office),
/// forcé sous un SPR de 0,15 après le call, tailles proches fusionnées à 10 %.
pub fn build_game(spot: &Spot) -> Result<PostFlopGame, String> {
    let (cards, state) = card_config(spot.board, [range(spot.oop)?, range(spot.ip)?])?;
    let sizes = |i: usize| -> Result<[BetSizeOptions; 2], String> {
        let o = BetSizeOptions::try_from((spot.sizes.bet[i], spot.sizes.raise[i]))?;
        Ok([o.clone(), o])
    };
    let config = TreeConfig {
        initial_state: state,
        starting_pot: chips(spot.pot_bb),
        effective_stack: chips(spot.stack_bb),
        rake_rate: 0.0,
        rake_cap: 0.0,
        flop_bet_sizes: sizes(0)?,
        turn_bet_sizes: sizes(1)?,
        river_bet_sizes: sizes(2)?,
        turn_donk_sizes: None,
        river_donk_sizes: None,
        add_allin_threshold: 0.0,
        force_allin_threshold: 0.15,
        merging_threshold: 0.1,
    };
    PostFlopGame::with_config(cards, ActionTree::new(config)?)
}

/// Seuil atteint pendant un solve.
#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct Reached {
    /// Exploitabilité visée (% du pot).
    pub target_pct: f64,
    pub iterations: Option<u32>,
    pub seconds: Option<f64>,
}

/// Déroulé d'un solve.
#[derive(Clone, Debug, Serialize)]
pub struct Trace {
    pub reached: Vec<Reached>,
    pub iterations: u32,
    pub seconds: f64,
    pub exploitability_pct: f64,
}

/// DCFR (`solve_step`) jusqu'à la plus petite cible (% du pot), `max_iterations` ou
/// `max_seconds` ; exploitabilité mesurée toutes les 10 itérations comme `postflop_solver::solve`
/// (temps de mesure compris) ; `finalize` à la fin.
pub fn solve_traced(
    game: &mut PostFlopGame,
    targets_pct: &[f64],
    max_iterations: u32,
    max_seconds: f64,
) -> Trace {
    let pot = f64::from(game.tree_config().starting_pot);
    let pct = |e: f32| 100.0 * f64::from(e) / pot;
    let mut reached: Vec<Reached> = targets_pct
        .iter()
        .map(|&t| Reached {
            target_pct: t,
            iterations: None,
            seconds: None,
        })
        .collect();
    let lowest = targets_pct.iter().copied().fold(f64::INFINITY, f64::min);
    let start = Instant::now();
    let measure = |game: &PostFlopGame, t: u32, reached: &mut [Reached]| {
        let expl = pct(compute_exploitability(game));
        let s = start.elapsed().as_secs_f64();
        for r in reached.iter_mut().filter(|r| r.iterations.is_none()) {
            if expl <= r.target_pct {
                r.iterations = Some(t);
                r.seconds = Some(s);
            }
        }
        expl
    };
    let mut expl = measure(game, 0, &mut reached);
    let mut t = 0;
    while t < max_iterations && expl > lowest && start.elapsed().as_secs_f64() < max_seconds {
        solve_step(game, t);
        t += 1;
        if t.is_multiple_of(10) || t == max_iterations {
            expl = measure(game, t, &mut reached);
        }
    }
    let seconds = start.elapsed().as_secs_f64();
    if !t.is_multiple_of(10) && t != max_iterations {
        // Arrêt au plafond de temps entre deux mesures.
        expl = measure(game, t, &mut reached);
    }
    finalize(game);
    Trace {
        reached,
        iterations: t,
        seconds,
        exploitability_pct: expl,
    }
}

/// Fin du paragraphe markdown d'un rapport partiel (banc interrompu ou encore en cours).
pub const PARTIAL_NOTE: &str = "\n**Rapport partiel** : banc interrompu ou encore en cours.\n";

/// Rapport d'un banc : `{bench, complete, machine, options, runs, markdown, …}` écrit en JSON.
/// Les bancs le rendent aussi au fil de l'eau (`complete` faux) par leur argument `partial`,
/// après chaque mesure : un arrêt en cours de route ne perd que la mesure en cours.
pub fn write_report(report: &Value, out: &Path) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(report).map_err(|e| e.to_string())?;
    write_atomic(out, &bytes).map_err(|e| format!("Écriture de {} : {e}.", out.display()))
}

/// Fichier de rapport par défaut : `<données>/mesures/<banc>-<date UTC>.json`.
pub fn default_out(root: &Path, bench: &str) -> PathBuf {
    let stamp: String = utc_now()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'T')
        .collect();
    root.join("mesures").join(format!("{bench}-{stamp}.json"))
}

fn reached_cell(r: &Reached) -> String {
    match (r.seconds, r.iterations) {
        (Some(s), Some(i)) => format!("{} s ({} it.)", fr(s, 1), int_fr(u64::from(i))),
        _ => "non atteint".into(),
    }
}

/// Options de R1.
#[derive(Clone, Debug, Serialize)]
pub struct R1Options {
    pub threads: Vec<usize>,
    /// Précisions (16 = compression en entiers 16 bits, 32 = flottants).
    pub bits: Vec<u8>,
    pub max_iterations: u32,
    pub max_seconds: f64,
}

impl Default for R1Options {
    fn default() -> Self {
        R1Options {
            threads: vec![2, 4, 8],
            bits: vec![16, 32],
            max_iterations: 2_000,
            max_seconds: 1_800.0,
        }
    }
}

/// Cibles d'exploitabilité de R1 (% du pot).
pub const R1_TARGETS: [f64; 3] = [0.5, 0.3, 0.1];

/// R1 : flop de référence pour chaque précision et chaque nombre de fils (16 bits d'abord : pics de
/// RAM croissants). Rapport JSON avec paragraphe markdown ; `partial` après chaque solve.
pub fn r1(
    opts: &R1Options,
    machine: &Machine,
    partial: &mut dyn FnMut(&Value),
) -> Result<Value, String> {
    let spot = R1_SPOT;
    let combos = [
        combos_on_board(spot.oop, spot.board)?,
        combos_on_board(spot.ip, spot.board)?,
    ];
    let base_rss = peak_rss_bytes();
    let mut bits = opts.bits.clone();
    bits.sort_unstable();
    bits.dedup();
    let mut runs = Vec::new();
    for &b in &bits {
        if b != 16 && b != 32 {
            return Err(format!("précision {b} : 16 ou 32 bits"));
        }
        for &threads in &opts.threads {
            println!("R1 : {b} bits, {threads} fil(s)…");
            let run = with_threads(threads, || -> Result<Value, String> {
                let t0 = Instant::now();
                let mut game = build_game(&spot)?;
                let build_s = t0.elapsed().as_secs_f64();
                let (m32, m16) = game.memory_usage();
                let t1 = Instant::now();
                game.allocate_memory(b == 16);
                let alloc_s = t1.elapsed().as_secs_f64();
                let trace = solve_traced(
                    &mut game,
                    &R1_TARGETS,
                    opts.max_iterations,
                    opts.max_seconds,
                );
                Ok(json!({
                    "bits": b,
                    "threads": threads,
                    "memory_usage_bytes": if b == 16 { m16 } else { m32 },
                    "peak_rss_bytes": peak_rss_bytes(),
                    "build_s": build_s,
                    "alloc_s": alloc_s,
                    "trace": trace,
                }))
            })??;
            println!(
                "  {} estimés, {} itérations en {} s, exploitabilité {} % du pot.",
                mib(run["memory_usage_bytes"].as_u64().unwrap_or(0)),
                run["trace"]["iterations"],
                fr(run["trace"]["seconds"].as_f64().unwrap_or(0.0), 1),
                fr(
                    run["trace"]["exploitability_pct"].as_f64().unwrap_or(0.0),
                    3
                )
            );
            runs.push(run);
            partial(&r1_report(machine, opts, &combos, base_rss, &runs, false));
        }
    }
    Ok(r1_report(machine, opts, &combos, base_rss, &runs, true))
}

fn r1_report(
    machine: &Machine,
    opts: &R1Options,
    combos: &[usize; 2],
    base_rss: Option<u64>,
    runs: &[Value],
    complete: bool,
) -> Value {
    let mut markdown = r1_markdown(machine, combos, base_rss, runs, opts);
    if !complete {
        markdown += PARTIAL_NOTE;
    }
    json!({
        "bench": "r1",
        "complete": complete,
        "machine": machine,
        "options": opts,
        "spot": R1_SPOT,
        "chips_per_bb": CHIPS_PER_BB,
        "combos": combos,
        "base_rss_bytes": base_rss,
        "runs": runs,
        "markdown": markdown,
    })
}

fn r1_markdown(
    machine: &Machine,
    combos: &[usize; 2],
    base_rss: Option<u64>,
    runs: &[Value],
    opts: &R1Options,
) -> String {
    let mut md = format!(
        "### R1 : flop de référence\n\nMachine : {}. `postflop-solver` {}. Flop `Qh8d3c`, pot \
         10 bb, tapis 20 bb (SPR 2), mise 50 % et relance ×2,5 à chaque street (tapis seulement \
         quand une relance dépasse le tapis), ranges de {} (BB) et {} (SB) combos ; DCFR, exploitabilité mesurée toutes les \
         10 itérations (temps compris), au plus {} itérations. Pic de RAM : `getrusage` du \
         processus (base avant le premier solve : {}).\n\n\
         | Précision | Fils | `memory_usage()` | Pic RSS | 0,5 % | 0,3 % | 0,1 % |\n\
         |---|---|---|---|---|---|---|\n",
        machine.line(),
        &POSTFLOP_SOLVER_COMMIT[..7],
        int_fr(combos[0] as u64),
        int_fr(combos[1] as u64),
        int_fr(u64::from(opts.max_iterations)),
        base_rss.map_or("—".into(), mib),
    );
    for r in runs {
        let trace: Vec<Reached> =
            serde_json::from_value(r["trace"]["reached"].clone()).unwrap_or_default();
        let cells: Vec<String> = trace.iter().map(reached_cell).collect();
        md += &format!(
            "| {} bits | {} | {} | {} | {} |\n",
            r["bits"],
            r["threads"],
            mib(r["memory_usage_bytes"].as_u64().unwrap_or(0)),
            r["peak_rss_bytes"].as_u64().map_or("—".into(), mib),
            cells.join(" | ")
        );
    }
    md
}

/// Options de R2.
#[derive(Clone, Debug, Serialize)]
pub struct R2Options {
    /// Budget de RAM (Mio) : un solve dont `memory_usage()` (16 bits) le dépasse est sauté.
    pub max_ram_mb: u64,
    pub threads: usize,
    /// Durée du solve d'endurance (s, 0 : aucun), sur le plus gros spot qui tient.
    pub soak_s: f64,
    /// Fenêtre de mesure du débit pendant l'endurance (s).
    pub soak_window_s: f64,
    pub max_iterations: u32,
    pub max_seconds: f64,
}

/// R2 : les solves du rapport à 0,3 % du pot (16 bits), par mémoire estimée croissante ; ceux
/// au-dessus du budget sont listés « pour le PC ». Puis, si demandé, un solve d'endurance : débit
/// (itérations par seconde) par fenêtre, pour l'étranglement thermique. `partial` après chaque
/// solve.
pub fn r2(
    opts: &R2Options,
    machine: &Machine,
    partial: &mut dyn FnMut(&Value),
) -> Result<Value, String> {
    let mut planned = Vec::new();
    for spot in &R2_SPOTS {
        let game = build_game(spot)?;
        let (m32, m16) = game.memory_usage();
        planned.push((*spot, m16, m32));
    }
    planned.sort_by_key(|p| p.1);
    let budget = opts.max_ram_mb * 1024 * 1024;
    let mut runs = Vec::new();
    let mut skipped = Vec::new();
    let mut largest_fitting: Option<Spot> = None;
    for (spot, m16, m32) in &planned {
        if *m16 > budget {
            println!(
                "R2 : {} sauté ({} estimés, budget {}) : pour le PC.",
                spot.label,
                mib(*m16),
                mib(budget)
            );
            skipped.push(json!({ "spot": spot, "memory_16_bytes": m16, "memory_32_bytes": m32 }));
            continue;
        }
        println!("R2 : {} ({} estimés)…", spot.label, mib(*m16));
        largest_fitting = Some(*spot);
        let run = with_threads(opts.threads, || -> Result<Value, String> {
            let t0 = Instant::now();
            let mut game = build_game(spot)?;
            game.allocate_memory(true);
            let build_s = t0.elapsed().as_secs_f64();
            let trace = solve_traced(&mut game, &[0.3], opts.max_iterations, opts.max_seconds);
            Ok(json!({
                "spot": spot,
                "spr": spot.spr(),
                "memory_16_bytes": m16,
                "memory_32_bytes": m32,
                "peak_rss_bytes": peak_rss_bytes(),
                "build_s": build_s,
                "trace": trace,
            }))
        })??;
        println!(
            "  {} itérations en {} s.",
            run["trace"]["iterations"],
            fr(run["trace"]["seconds"].as_f64().unwrap_or(0.0), 1)
        );
        runs.push(run);
        partial(&r2_report(machine, opts, &runs, &skipped, None, false));
    }
    let soak = match (opts.soak_s > 0.0, largest_fitting) {
        (true, Some(spot)) => Some(soak(&spot, opts)?),
        _ => None,
    };
    Ok(r2_report(
        machine,
        opts,
        &runs,
        &skipped,
        soak.as_ref(),
        true,
    ))
}

fn r2_report(
    machine: &Machine,
    opts: &R2Options,
    runs: &[Value],
    skipped: &[Value],
    soak: Option<&Value>,
    complete: bool,
) -> Value {
    let mut markdown = r2_markdown(machine, opts, runs, skipped, soak);
    if !complete {
        markdown += PARTIAL_NOTE;
    }
    json!({
        "bench": "r2",
        "complete": complete,
        "machine": machine,
        "options": opts,
        "chips_per_bb": CHIPS_PER_BB,
        "runs": runs,
        "skipped_for_pc": skipped,
        "soak": soak,
        "markdown": markdown,
    })
}

/// Solve d'endurance : DCFR sans arrêt pendant `soak_s`, débit par fenêtre de `soak_window_s`.
fn soak(spot: &Spot, opts: &R2Options) -> Result<Value, String> {
    println!(
        "R2 : endurance sur {} pendant {} s…",
        spot.label,
        fr(opts.soak_s, 0)
    );
    with_threads(opts.threads, || -> Result<Value, String> {
        let mut game = build_game(spot)?;
        game.allocate_memory(true);
        let start = Instant::now();
        let mut windows = Vec::new();
        let (mut t, mut w_start, mut w_it) = (0u32, Instant::now(), 0u32);
        while start.elapsed().as_secs_f64() < opts.soak_s {
            solve_step(&game, t);
            t += 1;
            w_it += 1;
            let w = w_start.elapsed().as_secs_f64();
            if w >= opts.soak_window_s {
                windows.push(json!({
                    "start_s": start.elapsed().as_secs_f64() - w,
                    "iterations_per_s": f64::from(w_it) / w,
                }));
                (w_start, w_it) = (Instant::now(), 0);
            }
        }
        let rates: Vec<f64> = windows
            .iter()
            .filter_map(|w| w["iterations_per_s"].as_f64())
            .collect();
        let first = rates.first().copied().unwrap_or(f64::NAN);
        let last = rates.last().copied().unwrap_or(f64::NAN);
        Ok(json!({
            "spot": spot,
            "seconds": start.elapsed().as_secs_f64(),
            "iterations": t,
            "windows": windows,
            "first_rate": first,
            "last_rate": last,
            "min_rate": rates.iter().copied().fold(f64::INFINITY, f64::min),
            "max_rate": rates.iter().copied().fold(0.0, f64::max),
        }))
    })?
}

fn r2_markdown(
    machine: &Machine,
    opts: &R2Options,
    runs: &[Value],
    skipped: &[Value],
    soak: Option<&Value>,
) -> String {
    let mut md = format!(
        "### R2 : solves du rapport § 4.3\n\nMachine : {}. 16 bits, {} fil(s), cible 0,3 % du \
         pot, budget {} ; ranges supposées (liste dans `crates/worker/src/bench.rs`).\n\n\
         | Spot | SPR | `memory_usage()` | Pic RSS | 0,3 % |\n|---|---|---|---|---|\n",
        machine.line(),
        opts.threads,
        mib(opts.max_ram_mb * 1024 * 1024),
    );
    for r in runs {
        let reached: Vec<Reached> =
            serde_json::from_value(r["trace"]["reached"].clone()).unwrap_or_default();
        md += &format!(
            "| {} | {} | {} | {} | {} |\n",
            r["spot"]["label"].as_str().unwrap_or(""),
            fr(r["spr"].as_f64().unwrap_or(0.0), 1),
            mib(r["memory_16_bytes"].as_u64().unwrap_or(0)),
            r["peak_rss_bytes"].as_u64().map_or("—".into(), mib),
            reached.first().map_or("—".into(), reached_cell)
        );
    }
    if !skipped.is_empty() {
        md += "\nPour le PC (au-dessus du budget) : ";
        let list: Vec<String> = skipped
            .iter()
            .map(|s| {
                format!(
                    "{} ({})",
                    s["spot"]["label"].as_str().unwrap_or(""),
                    mib(s["memory_16_bytes"].as_u64().unwrap_or(0))
                )
            })
            .collect();
        md += &list.join(" ; ");
        md += ".\n";
    }
    if let Some(s) = soak {
        md += &format!(
            "\nEndurance ({}, {} s, {} itérations) : débit {} it/s au début, {} à la fin \
             (min {}, max {}).\n",
            s["spot"]["label"].as_str().unwrap_or(""),
            fr(s["seconds"].as_f64().unwrap_or(0.0), 0),
            s["iterations"],
            fr(s["first_rate"].as_f64().unwrap_or(f64::NAN), 2),
            fr(s["last_rate"].as_f64().unwrap_or(f64::NAN), 2),
            fr(s["min_rate"].as_f64().unwrap_or(f64::NAN), 2),
            fr(s["max_rate"].as_f64().unwrap_or(f64::NAN), 2),
        );
    }
    md
}

/// Options de R3.
#[derive(Clone, Debug, Serialize)]
pub struct R3Options {
    pub threads: usize,
    /// Plafond du conteneur (Mio) : 32 bits s'ils tiennent, sinon 16 bits, sinon sauté.
    pub max_ram_mb: u64,
    pub max_iterations: u32,
}

/// R3 : re-résolutions turn et river, latence de bout en bout (construction + allocation +
/// résolution à 0,3 % du pot). `partial` après chaque spot.
pub fn r3(
    opts: &R3Options,
    machine: &Machine,
    partial: &mut dyn FnMut(&Value),
) -> Result<Value, String> {
    let budget = opts.max_ram_mb * 1024 * 1024;
    let mut runs = Vec::new();
    for spot in &R3_SPOTS {
        println!("R3 : {}…", spot.label);
        let run = with_threads(opts.threads, || -> Result<Value, String> {
            let t0 = Instant::now();
            let mut game = build_game(spot)?;
            let (m32, m16) = game.memory_usage();
            let bits = if m32 <= budget {
                32
            } else if m16 <= budget {
                16
            } else {
                return Ok(json!({ "spot": spot, "skipped": true,
                    "memory_16_bytes": m16, "memory_32_bytes": m32 }));
            };
            game.allocate_memory(bits == 16);
            let build_s = t0.elapsed().as_secs_f64();
            let trace = solve_traced(&mut game, &[0.3], opts.max_iterations, f64::INFINITY);
            let total_s = t0.elapsed().as_secs_f64();
            Ok(json!({
                "spot": spot,
                "skipped": false,
                "bits": bits,
                "memory_16_bytes": m16,
                "memory_32_bytes": m32,
                "peak_rss_bytes": peak_rss_bytes(),
                "build_s": build_s,
                "total_s": total_s,
                "trace": trace,
            }))
        })??;
        runs.push(run);
        partial(&r3_report(machine, opts, &runs, false));
    }
    Ok(r3_report(machine, opts, &runs, true))
}

fn r3_report(machine: &Machine, opts: &R3Options, runs: &[Value], complete: bool) -> Value {
    let budget = opts.max_ram_mb * 1024 * 1024;
    let mut md = format!(
        "### R3 : re-résolutions turn et river\n\nMachine : {}. {} fil(s), plafond {}, cible \
         0,3 % du pot.\n\n| Spot | Précision | Mémoire | Pic RSS | Construction | Résolution | \
         Total |\n|---|---|---|---|---|---|---|\n",
        machine.line(),
        opts.threads,
        mib(budget)
    );
    for r in runs {
        if r["skipped"].as_bool() == Some(true) {
            md += &format!(
                "| {} | sauté ({} en 16 bits) | | | | | |\n",
                r["spot"]["label"].as_str().unwrap_or(""),
                mib(r["memory_16_bytes"].as_u64().unwrap_or(0))
            );
            continue;
        }
        let mem = if r["bits"] == 16 {
            &r["memory_16_bytes"]
        } else {
            &r["memory_32_bytes"]
        };
        md += &format!(
            "| {} | {} bits | {} | {} | {} s | {} s ({} it.) | {} s |\n",
            r["spot"]["label"].as_str().unwrap_or(""),
            r["bits"],
            mib(mem.as_u64().unwrap_or(0)),
            r["peak_rss_bytes"].as_u64().map_or("—".into(), mib),
            fr(r["build_s"].as_f64().unwrap_or(0.0), 2),
            fr(r["trace"]["seconds"].as_f64().unwrap_or(0.0), 2),
            r["trace"]["iterations"],
            fr(r["total_s"].as_f64().unwrap_or(0.0), 2),
        );
    }
    if !complete {
        md += PARTIAL_NOTE;
    }
    json!({
        "bench": "r3",
        "complete": complete,
        "machine": machine,
        "options": opts,
        "chips_per_bb": CHIPS_PER_BB,
        "runs": runs,
        "markdown": md,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_about_1000_combos() {
        for r in [R1_RANGE_OOP, R1_RANGE_IP] {
            let n = combos_on_board(r, "Qh8d3c").unwrap();
            assert!((950..=1050).contains(&n), "{n} combos");
        }
        assert_ne!(R1_RANGE_OOP, R1_RANGE_IP);
    }

    #[test]
    fn spots_build() {
        // Toutes les ranges et tailles se lisent ; les boards ont 3 à 5 cartes.
        for spot in R2_SPOTS.iter().chain(&R3_SPOTS).chain([&R1_SPOT]) {
            for r in [spot.oop, spot.ip] {
                assert!(combos_on_board(r, spot.board).unwrap() > 0, "{}", spot.name);
            }
            card_config(
                spot.board,
                [range(spot.oop).unwrap(), range(spot.ip).unwrap()],
            )
            .unwrap();
        }
    }

    #[test]
    fn french_formats() {
        assert_eq!(int_fr(1234567), "1\u{202F}234\u{202F}567");
        assert_eq!(int_fr(999), "999");
        assert_eq!(mib(3 * 1024 * 1024), "3,0\u{202F}Mio");
        assert_eq!(mib(1234 * 1024 * 1024), "1\u{202F}234\u{202F}Mio");
        assert_eq!(utc_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_iso(1_796_342_400 + 3_723), "2026-12-04T01:02:03Z");
    }

    #[test]
    fn machine_is_described() {
        let m = machine(Some("essai"));
        assert_eq!(m.label, "essai");
        assert!(m.logical_cpus >= 1);
        assert_eq!(m.date_utc.len(), 20);
        assert!(m.line().starts_with("essai ("), "{}", m.line());
    }

    #[test]
    fn peak_rss_is_read() {
        let p = peak_rss_bytes().unwrap();
        assert!(p > 1 << 20, "{p}");
    }

    /// R1 réduit à 100 itérations, tous les cœurs, deux précisions : rapport bien formé.
    #[test]
    #[ignore = "long"]
    fn r1_smoke() {
        let opts = R1Options {
            threads: vec![std::thread::available_parallelism().map_or(1, |n| n.get())],
            bits: vec![32, 16],
            max_iterations: 100,
            max_seconds: 600.0,
        };
        let mut partials = Vec::new();
        let r = r1(&opts, &machine(Some("test")), &mut |p| {
            partials.push(p.clone())
        })
        .unwrap();
        assert_eq!(r["complete"], true);
        assert_eq!(partials.len(), 2, "un rapport partiel par solve");
        assert_eq!(partials[0]["complete"], false);
        assert_eq!(partials[0]["runs"].as_array().unwrap().len(), 1);
        assert!(
            partials[0]["markdown"]
                .as_str()
                .unwrap()
                .ends_with(PARTIAL_NOTE)
        );
        assert_eq!(r["bench"], "r1");
        let runs = r["runs"].as_array().unwrap();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0]["bits"], 16);
        assert_eq!(runs[1]["bits"], 32);
        for run in runs {
            assert!(run["trace"]["iterations"].as_u64().unwrap() <= 100);
            assert!(run["memory_usage_bytes"].as_u64().unwrap() > 0);
            assert!(run["peak_rss_bytes"].as_u64().unwrap() > 0);
            assert_eq!(run["trace"]["reached"].as_array().unwrap().len(), 3);
        }
        assert!(
            runs[0]["memory_usage_bytes"].as_u64() < runs[1]["memory_usage_bytes"].as_u64(),
            "16 bits plus petit"
        );
        let md = r["markdown"].as_str().unwrap();
        assert!(md.starts_with("### R1"), "{md}");
        assert_eq!(md.matches("| 16 bits |").count(), 1, "{md}");
        let back: Value = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
    }
}
