//! Outils de développement : `cargo run -p xtask -- gen-equity <exact.txt> <sortie.bin>`,
//! `cargo run -p xtask -- gen-phh --n <n> --seed <s> -o <fichier>` (différentiel pokerkit).

mod phh;

use engine::classes::{N_CLASSES, class_from_label};
use std::process::ExitCode;

const N_BLOCKS: usize = 14_365;

/// Lit `X vs. Y:` puis trois lignes `Alice`, `Bob`, `Tie` (`n/d = x`).
fn fraction(line: &str, name: &str) -> Result<(u64, u64), String> {
    let rest = line
        .trim()
        .strip_prefix(name)
        .ok_or_else(|| format!("ligne « {name} » attendue, trouvé « {line} »"))?;
    let frac = rest.split('=').next().unwrap_or("").trim();
    let (n, d) = frac
        .split_once('/')
        .ok_or_else(|| format!("fraction illisible : {line}"))?;
    let parse = |s: &str| {
        s.trim()
            .parse::<u64>()
            .map_err(|e| format!("{e} dans « {line} »"))
    };
    Ok((parse(n)?, parse(d)?))
}

fn gen_equity(text: &str) -> Result<Vec<f32>, String> {
    let mut table = vec![f64::NAN; N_CLASSES * N_CLASSES];
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let mut blocks = 0;
    while let Some(head) = lines.next() {
        let title = head
            .trim()
            .strip_suffix(':')
            .ok_or_else(|| format!("en-tête illisible : {head}"))?;
        let (x, y) = title
            .split_once(" vs. ")
            .ok_or_else(|| format!("en-tête illisible : {head}"))?;
        let ix = class_from_label(x).ok_or_else(|| format!("classe inconnue : {x}"))?;
        let iy = class_from_label(y).ok_or_else(|| format!("classe inconnue : {y}"))?;
        let mut next = |name| fraction(lines.next().ok_or("bloc tronqué")?, name);
        let (win, total) = next("Alice:")?;
        let (_bob, total_b) = next("Bob:")?;
        let (tie, total_t) = next("Tie:")?;
        if total != total_b || total != total_t || total == 0 {
            return Err(format!("dénominateurs incohérents pour {title}"));
        }
        let e = (win as f64 + tie as f64 / 2.0) / total as f64;
        table[ix * N_CLASSES + iy] = e;
        table[iy * N_CLASSES + ix] = 1.0 - e;
        blocks += 1;
    }
    if blocks != N_BLOCKS {
        return Err(format!("{blocks} blocs lus, {N_BLOCKS} attendus"));
    }
    if let Some(p) = table.iter().position(|v| v.is_nan()) {
        return Err(format!("case vide ({}, {})", p / N_CLASSES, p % N_CLASSES));
    }
    Ok(table.into_iter().map(|v| v as f32).collect())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, input, output] if cmd == "gen-equity" => {
            let text = std::fs::read_to_string(input).map_err(|e| format!("{input} : {e}"))?;
            let table = gen_equity(&text)?;
            let bytes: Vec<u8> = table.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(output, bytes).map_err(|e| format!("{output} : {e}"))
        }
        [cmd, rest @ ..] if cmd == "gen-phh" => phh::run(rest),
        _ => Err("usage : xtask gen-equity <exact.txt> <sortie.bin> | gen-phh --n <n> --seed <s> -o <fichier>".into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::FAILURE
        }
    }
}
