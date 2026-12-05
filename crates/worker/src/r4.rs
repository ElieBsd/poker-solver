//! R4 (spec 1.2 § 12) : prototype de l'arbre préflop `v1` à quelques profondeurs. Pour chacune :
//! mémoire des tables, pic de RAM, itérations par seconde à chaque nombre de fils, temps jusqu'à
//! la stabilité (points de mesure `first_check × 2^k`, comme `solve_preflop`), écart entre deux
//! graines (seconde résolution au même nombre d'itérations, mêmes tirages d'évaluation). Puis le
//! contrôle de l'abstraction (§ 6.4, `abstraction_check`) sur la solution de `check_depth`,
//! l'arbre de comparaison GTO Wizard à 10 bb (§ 13.6) et l'extrapolation aux 46 profondeurs.

use crate::abstraction_check::{self, CheckOptions};
use crate::bench::{Machine, PARTIAL_NOTE, int_fr, mib, peak_rss_bytes};
use crate::fr;
use crate::solve::duration;
use engine::abstraction::Bucketer;
use engine::cfr::{AtomicTables, Game, Mccfr, MccfrOptions, Strategy};
use engine::preflop::{
    DEPTHS, Evaluation, PreflopGame, Stability, TreeConfig, evaluate, min_ram_mb, stability,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

/// Arbre GTO Wizard à 10 bb (spec § 13.6) : SB joue 88 % ± 5 points, tapis 22 % ± 5 points.
pub const GTOW_PLAY: f64 = 88.0;
pub const GTOW_JAM: f64 = 22.0;
pub const GTOW_TOL: f64 = 5.0;

/// Options de R4.
#[derive(Clone, Debug, Serialize)]
pub struct R4Options {
    pub depths: Vec<f64>,
    pub threads: Vec<usize>,
    /// Durée de chaque mesure du débit (s).
    pub rate_seconds: f64,
    pub first_check: u64,
    /// Plafond de chaque résolution (s).
    pub max_seconds: f64,
    pub stop: Stability,
    pub eval_samples: u64,
    pub seeds: [u64; 2],
    /// Profondeur du contrôle de l'abstraction (20 bb par la spec).
    pub check_depth: f64,
    pub check: CheckOptions,
    /// Plafond de la résolution de l'arbre GTO Wizard (s).
    pub gtow_max_seconds: f64,
}

impl Default for R4Options {
    fn default() -> Self {
        R4Options {
            depths: vec![5.0, 10.0, 20.0],
            threads: vec![1, 2, 4],
            rate_seconds: 10.0,
            first_check: 1_000_000,
            max_seconds: 1_800.0,
            stop: Stability {
                ev_bb: 0.02,
                freq_pts: 1.0,
            },
            eval_samples: 10_000_000,
            seeds: [1, 2],
            check_depth: 20.0,
            check: CheckOptions::default(),
            gtow_max_seconds: 1_800.0,
        }
    }
}

/// Point de mesure d'une résolution.
#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub iterations: u64,
    pub seconds: f64,
    pub ev_bb: Option<f64>,
    pub freq_pts: Option<f64>,
}

/// Résolution jusqu'à la stabilité (ou au plafond de temps).
pub struct Solved<'g> {
    pub mccfr: Mccfr<'g, PreflopGame>,
    pub eval: Evaluation,
    pub points: Vec<Point>,
    pub seconds: f64,
    pub stable: bool,
    pub stability: Option<Stability>,
}

fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// MCCFR jusqu'à `n` itérations au total, par tranches, sans dépasser `deadline` (s depuis
/// `start`).
fn run_until(m: &mut Mccfr<'_, PreflopGame>, n: u64, start: &Instant, deadline: f64, rate: f64) {
    let stop = AtomicBool::new(false);
    let slice = ((rate * 0.5) as u64).max(1_000);
    while m.iteration() < n && start.elapsed().as_secs_f64() < deadline {
        m.run(slice.min(n - m.iteration()), &stop);
    }
}

/// Résout `game` (MCCFR linéaire, `threads` fils, `seed`) jusqu'à la stabilité `opts.stop` entre
/// deux points de mesure doublés, ou `max_seconds`.
pub fn solve_to_stability<'g>(
    game: &'g PreflopGame,
    threads: usize,
    seed: u64,
    rate: f64,
    max_seconds: f64,
    opts: &R4Options,
) -> Solved<'g> {
    let mut m = Mccfr::new(
        game,
        MccfrOptions {
            threads,
            seed,
            linear: true,
        },
    );
    let start = Instant::now();
    let eval_seed = opts.seeds[0] ^ 0x5EED;
    let mut next = opts.first_check;
    let mut prev: Option<Evaluation> = None;
    let mut points = Vec::new();
    let (mut stable, mut stab) = (false, None);
    loop {
        run_until(&mut m, next, &start, max_seconds, rate);
        let at_point = m.iteration() >= next;
        let avg = m.tables().average(game.layout());
        let e = evaluate(game, &avg, opts.eval_samples, eval_seed, threads);
        if at_point {
            let s = prev.as_ref().map(|p| stability(p, &e));
            points.push(Point {
                iterations: m.iteration(),
                seconds: start.elapsed().as_secs_f64(),
                ev_bb: s.and_then(|s| finite(s.ev_bb)),
                freq_pts: s.and_then(|s| finite(s.freq_pts)),
            });
            if s.is_some() {
                stab = s;
            }
            stable = s.is_some_and(|s| s.within(&opts.stop));
        }
        if stable || !at_point || start.elapsed().as_secs_f64() >= max_seconds {
            return Solved {
                mccfr: m,
                eval: e,
                points,
                seconds: start.elapsed().as_secs_f64(),
                stable,
                stability: stab,
            };
        }
        prev = Some(e);
        next = next.saturating_mul(2);
    }
}

/// Itérations par seconde à `threads` fils, mesurées pendant `seconds` après une mise en route.
pub fn rate(game: &PreflopGame, threads: usize, seconds: f64) -> f64 {
    let mut m = Mccfr::new(
        game,
        MccfrOptions {
            threads,
            seed: 7,
            linear: true,
        },
    );
    let stop = AtomicBool::new(false);
    m.run(2_000, &stop);
    let (t, start) = (Instant::now(), m.iteration());
    let mut chunk = 2_000u64;
    while t.elapsed().as_secs_f64() < seconds {
        let c = Instant::now();
        m.run(chunk, &stop);
        if c.elapsed().as_secs_f64() < 0.1 {
            chunk *= 2;
        }
    }
    (m.iteration() - start) as f64 / t.elapsed().as_secs_f64()
}

fn stab_json(s: Option<Stability>) -> Value {
    match s {
        Some(s) => json!({ "ev_bb": finite(s.ev_bb), "freq_pts": finite(s.freq_pts) }),
        None => Value::Null,
    }
}

/// Une profondeur : débits, résolution A jusqu'à la stabilité, résolution B (autre graine) au
/// même nombre d'itérations, écart A/B ; contrôle de l'abstraction si `S = check_depth`, après
/// `before_check` (rapport partiel : les résolutions survivent à un contrôle qui échouerait) et
/// sur la seule stratégie moyenne de A (ses tables de regrets libérées avant).
fn depth_run(
    depth: f64,
    abstraction: &Arc<dyn Bucketer>,
    opts: &R4Options,
    before_check: &mut dyn FnMut(&Value),
) -> Result<Value, String> {
    let tree = TreeConfig::v1();
    let game = PreflopGame::new(depth, &tree, abstraction.clone());
    let tables = AtomicTables::memory_bytes(game.layout());
    println!("R4 : {depth} bb, tables {}…", mib(tables));
    let mut rates = Vec::new();
    for &t in &opts.threads {
        let r = rate(&game, t, opts.rate_seconds);
        println!("  {t} fil(s) : {} it/s.", int_fr(r as u64));
        rates.push(json!({ "threads": t, "iterations_per_s": r }));
    }
    let threads = opts.threads.iter().copied().max().unwrap_or(1);
    let best_rate = rates
        .last()
        .and_then(|r| r["iterations_per_s"].as_f64())
        .unwrap_or(1e5);
    let a = solve_to_stability(
        &game,
        threads,
        opts.seeds[0],
        best_rate,
        opts.max_seconds,
        opts,
    );
    let iterations = a.mccfr.iteration();
    println!(
        "  graine {} : {} itérations en {} s, {}.",
        opts.seeds[0],
        int_fr(iterations),
        fr(a.seconds, 1),
        if a.stable { "stable" } else { "plafond" }
    );
    let check_here = depth == opts.check_depth;
    // Stratégie moyenne de A gardée pour le contrôle ; tables de A libérées avant la graine B.
    let avg = check_here.then(|| a.mccfr.tables().average(game.layout()));
    let Solved {
        mccfr,
        eval: a_eval,
        points,
        seconds,
        stable,
        stability: a_stab,
    } = a;
    drop(mccfr);
    // Graine B au même nombre d'itérations, mêmes tirages d'évaluation.
    let start = Instant::now();
    let mut b = Mccfr::new(
        &game,
        MccfrOptions {
            threads,
            seed: opts.seeds[1],
            linear: true,
        },
    );
    run_until(&mut b, iterations, &start, f64::INFINITY, best_rate);
    let eb = evaluate(
        &game,
        &b.tables().average(game.layout()),
        opts.eval_samples,
        opts.seeds[0] ^ 0x5EED,
        threads,
    );
    drop(b);
    let seeds_gap = stability(&a_eval, &eb);
    let mut run = json!({
        "depth_bb": depth,
        "tables_bytes": tables,
        "min_ram_mb": min_ram_mb(depth, &tree, abstraction.id()),
        "rates": rates,
        "threads": threads,
        "points": points,
        "iterations": iterations,
        "seconds_to_stability": seconds,
        "stable": stable,
        "stability": stab_json(a_stab),
        "seeds_gap": stab_json(Some(seeds_gap)),
        "peak_rss_bytes": peak_rss_bytes(),
        "abstraction_check": null,
    });
    if let Some(avg) = avg {
        before_check(&run);
        run["abstraction_check"] = run_check(&game, &avg, &a_eval, opts);
    }
    Ok(run)
}

fn run_check(game: &PreflopGame, avg: &Strategy, eval: &Evaluation, opts: &R4Options) -> Value {
    abstraction_check::check(game, &TreeConfig::v1().postflop, avg, eval, &opts.check)
        .unwrap_or_else(|e| json!({ "error": e }))
}

/// Arbre GTO Wizard à 10 bb : parts de jeu et de tapis de la SB, verdict (« conforme » ou
/// « ÉCHEC »).
fn gtow(abstraction: &Arc<dyn Bucketer>, opts: &R4Options) -> Value {
    let game = PreflopGame::new(10.0, &TreeConfig::gtow_10bb(), abstraction.clone());
    let threads = opts.threads.iter().copied().max().unwrap_or(1);
    println!("R4 : arbre GTO Wizard à 10 bb…");
    let rate = rate(&game, threads, opts.rate_seconds.min(2.0));
    let s = solve_to_stability(
        &game,
        threads,
        opts.seeds[0],
        rate,
        opts.gtow_max_seconds,
        opts,
    );
    let root = &s.eval.nodes[0];
    let play = 100.0 * (1.0 - root.share("fold"));
    let jam = 100.0 * root.share("jam");
    let ok = (play - GTOW_PLAY).abs() <= GTOW_TOL && (jam - GTOW_JAM).abs() <= GTOW_TOL;
    let verdict = if ok { "conforme" } else { "ÉCHEC" };
    println!(
        "  SB joue {} % (attendu 88 ± 5), tapis {} % (attendu 22 ± 5) : {verdict}.",
        fr(play, 1),
        fr(jam, 1)
    );
    json!({
        "sb_play_pct": play,
        "sb_jam_pct": jam,
        "expected": { "play_pct": GTOW_PLAY, "jam_pct": GTOW_JAM, "tolerance_pts": GTOW_TOL },
        "ok": ok,
        "verdict": verdict,
        "iterations": s.mccfr.iteration(),
        "seconds": s.seconds,
        "stable": s.stable,
        "stability": stab_json(s.stability),
    })
}

/// Ajustement `t = a · S^b` (moindres carrés en log) ; un seul point : `b = 1`.
pub fn fit_power(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let pts: Vec<(f64, f64)> = points
        .iter()
        .filter(|p| p.0 > 0.0 && p.1 > 0.0)
        .map(|&(x, y)| (x.ln(), y.ln()))
        .collect();
    match pts.len() {
        0 => None,
        1 => Some(((pts[0].1 - pts[0].0).exp(), 1.0)),
        n => {
            let n = n as f64;
            let mx = pts.iter().map(|p| p.0).sum::<f64>() / n;
            let my = pts.iter().map(|p| p.1).sum::<f64>() / n;
            let sxx: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
            if sxx <= 0.0 {
                return Some(((my - mx).exp(), 1.0));
            }
            let sxy: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
            let b = sxy / sxx;
            Some(((my - b * mx).exp(), b))
        }
    }
}

/// Extrapolation aux 46 profondeurs : RAM exacte (`min_ram_mb` : tables du MCCFR, tables
/// d'abstraction, marge) et temps jusqu'à la stabilité ajusté en `a · S^b` sur les profondeurs
/// mesurées (celles qui ont atteint la stabilité si possible).
fn extrapolate(abstraction_id: &str, depths: &[Value]) -> Value {
    let measured = |only_stable: bool| -> Vec<(f64, f64)> {
        depths
            .iter()
            .filter(|d| !only_stable || d["stable"].as_bool() == Some(true))
            .filter_map(|d| Some((d["depth_bb"].as_f64()?, d["seconds_to_stability"].as_f64()?)))
            .collect()
    };
    let stable = measured(true);
    let (pts, from_stable) = if stable.is_empty() {
        (measured(false), false)
    } else {
        (stable, true)
    };
    let fit = fit_power(&pts);
    let tree = TreeConfig::v1();
    let per_depth: Vec<Value> = DEPTHS
        .iter()
        .map(|&s| {
            json!({
                "depth_bb": s,
                "min_ram_mb": min_ram_mb(s, &tree, abstraction_id),
                "seconds": fit.map(|(a, b)| a * s.powf(b)),
            })
        })
        .collect();
    let total: Option<f64> = fit.map(|(a, b)| DEPTHS.iter().map(|s| a * s.powf(b)).sum());
    json!({
        "fit": fit.map(|(a, b)| json!({ "a": a, "b": b })),
        "fit_points": pts,
        "fit_from_stable_only": from_stable,
        "total_seconds": total,
        "max_min_ram_mb": per_depth.iter().filter_map(|d| d["min_ram_mb"].as_u64()).max(),
        "depths": per_depth,
    })
}

/// Rapport R4 (complet ou partiel) : `complete` faux tant que des étapes manquent (contrôle,
/// arbre GTO Wizard nuls) ; extrapolation sur les profondeurs déjà mesurées.
#[allow(clippy::too_many_arguments)]
fn report(
    machine: &Machine,
    opts: &R4Options,
    abstraction_id: &str,
    base_rss: Option<u64>,
    runs: &[Value],
    check: &Value,
    gtow: &Value,
    complete: bool,
) -> Value {
    let extrapolation = extrapolate(abstraction_id, runs);
    let mut markdown = markdown(
        machine,
        opts,
        abstraction_id,
        runs,
        check,
        gtow,
        &extrapolation,
    );
    if !complete {
        markdown += PARTIAL_NOTE;
    }
    json!({
        "bench": "r4",
        "complete": complete,
        "machine": machine,
        "options": opts,
        "abstraction": abstraction_id,
        "tree": TreeConfig::v1(),
        "base_rss_bytes": base_rss,
        "depths": runs,
        "abstraction_check": check,
        "gtow_10bb": gtow,
        "extrapolation": extrapolation,
        "markdown": markdown,
    })
}

/// R4 complet (voir l'en-tête du module). `partial` reçoit le rapport partiel après chaque
/// profondeur, avant et après le contrôle de l'abstraction : un arrêt en cours de route (manque
/// de mémoire, fin de session) ne perd que l'étape en cours.
pub fn r4(
    opts: &R4Options,
    abstraction: Arc<dyn Bucketer>,
    machine: &Machine,
    partial: &mut dyn FnMut(&Value),
) -> Result<Value, String> {
    let mut depths = opts.depths.clone();
    depths.sort_by(f64::total_cmp);
    depths.dedup();
    let base_rss = peak_rss_bytes();
    let id = abstraction.id().to_string();
    let rep = |runs: &[Value], check: &Value, gtow: &Value, complete: bool| {
        report(machine, opts, &id, base_rss, runs, check, gtow, complete)
    };
    let null = Value::Null;
    let mut runs: Vec<Value> = Vec::new();
    for &d in &depths {
        let run = depth_run(d, &abstraction, opts, &mut |solved: &Value| {
            let mut so_far = runs.clone();
            so_far.push(solved.clone());
            partial(&rep(&so_far, &null, &null, false));
        })?;
        println!("{}", depth_row(&run).trim_end());
        runs.push(run);
        partial(&rep(&runs, &null, &null, false));
    }
    let check = match runs
        .iter()
        .find_map(|r| r["abstraction_check"].as_object().cloned())
    {
        Some(c) => Value::Object(c),
        None => {
            println!("R4 : solution à {} bb pour le contrôle…", opts.check_depth);
            let game = PreflopGame::new(opts.check_depth, &TreeConfig::v1(), abstraction.clone());
            let threads = opts.threads.iter().copied().max().unwrap_or(1);
            let r = rate(&game, threads, opts.rate_seconds.min(2.0));
            let s = solve_to_stability(&game, threads, opts.seeds[0], r, opts.max_seconds, opts);
            let avg = s.mccfr.tables().average(game.layout());
            let eval = s.eval;
            drop(s.mccfr);
            run_check(&game, &avg, &eval, opts)
        }
    };
    partial(&rep(&runs, &check, &null, false));
    let gtow = gtow(&abstraction, opts);
    Ok(rep(&runs, &check, &gtow, true))
}

/// Verdict de l'arbre GTO Wizard d'un rapport R4 : `Some(true)` conforme, `Some(false)` échec
/// (spec § 13.6 : arrête la campagne et se montre à l'utilisateur), `None` s'il manque.
pub fn gtow_ok(report: &Value) -> Option<bool> {
    report["gtow_10bb"]["ok"].as_bool()
}

fn opt_fr(v: &Value, decimals: usize) -> String {
    v.as_f64().map_or("—".into(), |x| fr(x, decimals))
}

/// Ligne du tableau markdown d'une profondeur (affichée aussi dès qu'elle est mesurée).
fn depth_row(r: &Value) -> String {
    let rates: Vec<String> = r["rates"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| int_fr(x["iterations_per_s"].as_f64().unwrap_or(0.0) as u64))
                .collect()
        })
        .unwrap_or_default();
    format!(
        "| {} bb | {} | {} | {} | {} | {}{} | {} / {} | {} / {} |\n",
        fr(r["depth_bb"].as_f64().unwrap_or(0.0), 1),
        mib(r["tables_bytes"].as_u64().unwrap_or(0)),
        r["peak_rss_bytes"].as_u64().map_or("—".into(), mib),
        rates.join(" / "),
        int_fr(r["iterations"].as_u64().unwrap_or(0)),
        duration(r["seconds_to_stability"].as_f64().unwrap_or(0.0)),
        if r["stable"].as_bool() == Some(true) {
            ""
        } else {
            " (plafond)"
        },
        opt_fr(&r["stability"]["ev_bb"], 3),
        opt_fr(&r["stability"]["freq_pts"], 2),
        opt_fr(&r["seeds_gap"]["ev_bb"], 3),
        opt_fr(&r["seeds_gap"]["freq_pts"], 2),
    )
}

fn markdown(
    machine: &Machine,
    opts: &R4Options,
    abstraction: &str,
    runs: &[Value],
    check: &Value,
    gtow: &Value,
    ex: &Value,
) -> String {
    let rates_head: Vec<String> = opts.threads.iter().map(|t| format!("{t} fil(s)")).collect();
    let mut md = format!(
        "### R4 : arbre préflop `v1`\n\nMachine : {}. Abstraction `{abstraction}`. MCCFR \
         linéaire ; points de mesure à {} × 2^k itérations, évaluation à {} tirages ; arrêt à la \
         stabilité {} bb et {} point(s), ou à {} ; écart entre les graines {} et {} au même \
         nombre d'itérations.\n\n| S | Tables | Pic RSS | it/s ({}) | Itérations | Durée | \
         Stabilité (bb / points) | Écart entre graines (bb / points) |\n|---|---|---|---|---|---|\
         ---|---|\n",
        machine.line(),
        int_fr(opts.first_check),
        int_fr(opts.eval_samples),
        fr(opts.stop.ev_bb, 3),
        fr(opts.stop.freq_pts, 1),
        duration(opts.max_seconds),
        opts.seeds[0],
        opts.seeds[1],
        rates_head.join(" / "),
    );
    for r in runs {
        md += &depth_row(r);
    }
    md += &format!(
        "\nContrôle de l'abstraction (§ 6.4, {} bb, entrée limp/check, `postflop-solver` à {} % \
         du pot, {} parties par classe) : écart d'EV par classe, médiane / P90 / max en bb.\n\n\
         | Flop | SB | BB |\n|---|---|---|\n",
        fr(opts.check_depth, 1),
        fr(opts.check.target_pct, 1),
        int_fr(opts.check.samples_per_class),
    );
    if let Some(e) = check["error"].as_str() {
        md += &format!("| erreur : {e} | | |\n");
    }
    let q = |v: &Value| -> String {
        v.as_array()
            .map(|a| {
                a.iter()
                    .map(|x| opt_fr(x, 3))
                    .collect::<Vec<_>>()
                    .join(" / ")
            })
            .unwrap_or_else(|| "—".into())
    };
    for f in check["flops"].as_array().into_iter().flatten() {
        if f["skipped"].as_bool() == Some(true) {
            md += &format!(
                "| `{}` | sauté ({} en 16 bits) | |\n",
                f["flop"].as_str().unwrap_or(""),
                mib(f["memory_16_bytes"].as_u64().unwrap_or(0))
            );
            continue;
        }
        md += &format!(
            "| `{}` | {} | {} |\n",
            f["flop"].as_str().unwrap_or(""),
            q(&f["quantiles_bb"]["sb"]),
            q(&f["quantiles_bb"]["bb"]),
        );
    }
    md += &format!(
        "\nTous flops et sièges : {} bb ({} % du pot).\n",
        q(&check["overall_bb"]),
        q(&check["overall_pct_pot"]),
    );
    md += &format!(
        "\nArbre GTO Wizard à 10 bb (§ 13.6) : SB joue {} % (attendu 88 ± 5), tapis {} % \
         (attendu 22 ± 5), {} itérations : **{}**.\n",
        opt_fr(&gtow["sb_play_pct"], 1),
        opt_fr(&gtow["sb_jam_pct"], 1),
        int_fr(gtow["iterations"].as_u64().unwrap_or(0)),
        gtow["verdict"].as_str().unwrap_or("—"),
    );
    let total = ex["total_seconds"].as_f64();
    md += &format!(
        "\nExtrapolation aux 46 profondeurs : temps ≈ {} × S^{} s (ajusté sur {}), total {} ; \
         RAM d'un ouvrier (tables, abstraction, marge) jusqu'à {} Mo.\n\n| S | RAM | Temps |\n\
         |---|---|---|\n",
        opt_fr(&ex["fit"]["a"], 3),
        opt_fr(&ex["fit"]["b"], 2),
        if ex["fit_from_stable_only"].as_bool() == Some(true) {
            "les profondeurs stables"
        } else {
            "toutes les profondeurs mesurées, plafonds compris"
        },
        total.map_or("—".into(), duration),
        int_fr(ex["max_min_ram_mb"].as_u64().unwrap_or(0)),
    );
    for d in ex["depths"].as_array().into_iter().flatten() {
        let s = d["depth_bb"].as_f64().unwrap_or(0.0);
        if [5.0, 10.0, 20.0, 30.0, 50.0, 75.0, 100.0, 150.0].contains(&s) {
            md += &format!(
                "| {} bb | {} Mo | {} |\n",
                fr(s, 0),
                int_fr(d["min_ram_mb"].as_u64().unwrap_or(0)),
                d["seconds"].as_f64().map_or("—".into(), duration),
            );
        }
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::machine;
    use engine::abstraction::TrivialAbstraction;

    #[test]
    fn power_fit() {
        let pts: Vec<(f64, f64)> = [5.0, 10.0, 20.0]
            .iter()
            .map(|&s| (s, 3.0 * s * s))
            .collect();
        let (a, b) = fit_power(&pts).unwrap();
        assert!((a - 3.0).abs() < 1e-9 && (b - 2.0).abs() < 1e-9, "{a} {b}");
        let (a, b) = fit_power(&[(10.0, 20.0)]).unwrap();
        assert!((a - 2.0).abs() < 1e-12 && b == 1.0, "{a} {b}");
        assert_eq!(fit_power(&[]), None);
    }

    /// R4 réduit (abstraction triviale, 6 bb, budgets de quelques secondes) : rapport bien formé.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn r4_smoke() {
        let opts = R4Options {
            depths: vec![6.0],
            threads: vec![1, 2],
            rate_seconds: 0.3,
            first_check: 2_000,
            max_seconds: 3.0,
            eval_samples: 2_000,
            check_depth: 6.0,
            // Flop monocolore seulement : le plus petit arbre (≈ 0,7 Gio en 16 bits à 6 bb).
            check: CheckOptions {
                flops: vec!["9h6h3h".into()],
                samples_per_class: 20,
                max_iterations: 3,
                max_ram_mb: 2_000,
                threads: 2,
                ..CheckOptions::default()
            },
            gtow_max_seconds: 2.0,
            ..R4Options::default()
        };
        let mut partials: Vec<Value> = Vec::new();
        let r = r4(
            &opts,
            Arc::new(TrivialAbstraction),
            &machine(Some("test")),
            &mut |p| partials.push(p.clone()),
        )
        .unwrap();
        assert_eq!(r["bench"], "r4");
        assert_eq!(r["complete"], true);
        // Rapports partiels : profondeur résolue avant le contrôle, profondeur finie, contrôle
        // fait ; arbre GTO Wizard seulement dans le rapport final.
        assert_eq!(partials.len(), 3, "{partials:?}");
        for p in &partials {
            assert_eq!(p["complete"], false);
            assert_eq!(p["gtow_10bb"], Value::Null);
            assert_eq!(p["depths"].as_array().unwrap().len(), 1);
            assert!(p["markdown"].as_str().unwrap().ends_with(PARTIAL_NOTE));
        }
        assert_eq!(partials[0]["depths"][0]["abstraction_check"], Value::Null);
        assert_eq!(partials[0]["abstraction_check"], Value::Null);
        assert!(partials[1]["depths"][0]["abstraction_check"].is_object());
        assert!(partials[2]["abstraction_check"].is_object());
        assert_eq!(gtow_ok(&r), Some(r["gtow_10bb"]["verdict"] == "conforme"));
        assert_eq!(gtow_ok(&partials[2]), None);
        assert_eq!(r["abstraction"], "trivial");
        let d = &r["depths"][0];
        assert_eq!(d["depth_bb"], 6.0);
        assert_eq!(d["rates"].as_array().unwrap().len(), 2);
        assert!(d["iterations"].as_u64().unwrap() >= 2_000);
        assert!(d["seeds_gap"]["ev_bb"].as_f64().is_some());
        let check = &r["abstraction_check"];
        assert!(check.get("error").is_none(), "{check}");
        let flops = check["flops"].as_array().unwrap();
        assert_eq!(flops.len(), 1);
        for f in flops {
            assert_eq!(f["skipped"], false, "{f}");
            assert!(!f["classes"].as_array().unwrap().is_empty());
            assert_eq!(f["quantiles_bb"]["sb"].as_array().unwrap().len(), 3);
        }
        let v = r["gtow_10bb"]["verdict"].as_str().unwrap();
        assert!(v == "conforme" || v == "ÉCHEC", "{v}");
        assert_eq!(r["extrapolation"]["depths"].as_array().unwrap().len(), 46);
        assert!(r["extrapolation"]["total_seconds"].as_f64().unwrap() > 0.0);
        let md = r["markdown"].as_str().unwrap();
        assert!(md.starts_with("### R4"), "{md}");
        assert!(md.contains("Arbre GTO Wizard à 10 bb"), "{md}");
        let back: Value = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
    }
}
