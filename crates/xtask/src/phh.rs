//! `gen-phh` : mains de NLHE à 2 et 3 joueurs tirées par `engine::rules::HandState` et écrites au
//! format PHH de pokerkit, pour le différentiel de la spec § 13.5 (`scripts/pokerkit-diff/`).
//!
//! Blindes 6/12, tapis inégaux et montants multiples de 6 jetons (les pots se partagent alors
//! sans jeton impair, à 2 comme à 3). Joueurs dans l'ordre de pokerkit : `p1` est le premier
//! après le bouton, le bouton est le dernier (à 2 joueurs, `p1` est la BB) ; `seats` donne le
//! siège de chacun, le bouton est tiré au hasard. Exclusion (spec § 13.5) : un joueur qui a déjà
//! parlé ne relance pas face à un tapis incomplet qui ne rouvre pas les enchères selon pokerkit
//! (simplification de `rules`, `decisions.md` du 2026-11-30).

use engine::cards::Card;
use engine::cfr::Rng;
use engine::rules::{Action, HandSetup, HandState, Legal, Phase};
use std::fmt::Write as _;

const SB: u32 = 6;
const BB: u32 = 12;
const UNIT: u32 = 6;

/// Suivi, à la manière de pokerkit, du droit de relancer après des tapis incomplets.
struct Reopen {
    /// Plus grande relance de la street (0 en début de street).
    full: u32,
    /// A parlé depuis la dernière relance complète.
    acted: Vec<bool>,
    /// Tapis incomplets consécutifs depuis la dernière relance qui n'était pas un tapis.
    short: Vec<u32>,
}

impl Reopen {
    fn new(n: usize) -> Reopen {
        Reopen {
            full: 0,
            acted: vec![false; n],
            short: Vec::new(),
        }
    }

    fn may_raise(&self, seat: usize) -> bool {
        let pending: u32 = self.short.iter().sum();
        !(self.acted[seat] && !self.short.is_empty() && pending < self.full)
    }

    fn record(&mut self, seat: usize, raise: Option<(u32, bool)>) {
        self.acted[seat] = true;
        let Some((size, all_in)) = raise else {
            return;
        };
        if size >= self.full {
            self.acted.iter_mut().for_each(|a| *a = false);
            self.acted[seat] = true;
        }
        self.full = self.full.max(size);
        if all_in {
            self.short.push(size);
        } else {
            self.short.clear();
        }
        if self.short.iter().sum::<u32>() >= self.full {
            self.short.clear();
        }
    }
}

/// Statistiques de génération (affichées sur la sortie d'erreur).
#[derive(Default)]
pub struct Stats {
    pub hands: usize,
    pub showdowns: usize,
    pub side_pots: usize,
    pub excluded_raises: usize,
}

fn stack(rng: &mut Rng) -> u32 {
    // Moitié tapis courts (jusqu'à 30 bb), moitié jusqu'à 150 bb : beaucoup de tapis et de pots annexes.
    let units = if rng.below(2) == 0 { 60 } else { 300 };
    UNIT * (1 + rng.below(units) as u32)
}

fn choose(rng: &mut Rng, legal: &Legal, may_raise: bool) -> Action {
    let mut options: Vec<(f64, Action)> = Vec::new();
    if legal.fold {
        options.push((1.0, Action::Fold));
    }
    if legal.check {
        options.push((3.0, Action::Check));
    }
    if legal.call.is_some() {
        options.push((3.0, Action::Call));
    }
    if let (Some(min), Some(max), true) = (legal.min_raise_to, legal.max_raise_to, may_raise) {
        if min < max {
            let top = (max - UNIT).min(3 * min);
            let steps = (top - min) / UNIT + 1;
            let to = min + UNIT * rng.below(u64::from(steps)) as u32;
            options.push((2.0, Action::RaiseTo(to)));
        }
        options.push((1.0, Action::RaiseTo(max)));
    }
    let weights: Vec<f64> = options.iter().map(|o| o.0).collect();
    options[rng.pick(&weights)].1
}

fn card_list(cards: &[Card]) -> String {
    cards.iter().map(|c| c.to_string()).collect()
}

/// Une main au format PHH (sans l'en-tête de section).
fn hand(rng: &mut Rng, stats: &mut Stats) -> String {
    let n = 2 + rng.below(2) as usize;
    let button = rng.below(n as u64) as usize;
    let stacks: Vec<u32> = (0..n).map(|_| stack(rng)).collect();
    let mut deck: Vec<Card> = (0..52).map(Card).collect();
    for i in (1..deck.len()).rev() {
        deck.swap(i, rng.below(i as u64 + 1) as usize);
    }
    let mut deck = deck.into_iter();
    // Joueur PHH k ↔ siège (bouton + 1 + k) mod n.
    let seat_of = |k: usize| (button + 1 + k) % n;
    let player_of = |seat: usize| (seat + n - button - 1) % n;

    let mut actions = Vec::new();
    for k in 0..n {
        let hole: Vec<Card> = deck.by_ref().take(2).collect();
        actions.push(format!("d dh p{} {}", k + 1, card_list(&hole)));
    }
    let mut st = HandState::new(HandSetup {
        stacks: stacks.clone(),
        button,
        sb: SB,
        bb: BB,
    })
    .expect("main valide");
    let mut reopen = Reopen::new(n);
    loop {
        match st.phase() {
            Phase::Betting { seat } => {
                let legal = st.legal().expect("phase Betting");
                let may_raise = reopen.may_raise(seat);
                if !may_raise && legal.max_raise_to.is_some() {
                    stats.excluded_raises += 1;
                }
                let action = choose(rng, &legal, may_raise);
                let before = st.current_bet();
                let applied = st.apply(action).expect("action légale");
                assert!(applied.warnings.is_empty(), "{:?}", applied.warnings);
                let p = player_of(seat) + 1;
                let raise = match applied.action {
                    Action::Fold => {
                        actions.push(format!("p{p} f"));
                        None
                    }
                    Action::Check | Action::Call => {
                        actions.push(format!("p{p} cc"));
                        None
                    }
                    Action::RaiseTo(_) | Action::AllIn => {
                        actions.push(format!("p{p} cbr {}", applied.to));
                        Some((applied.to - before, st.stacks()[seat] == 0))
                    }
                };
                reopen.record(seat, raise);
            }
            Phase::Board { cards, .. } => {
                let dealt: Vec<Card> = deck.by_ref().take(cards as usize).collect();
                actions.push(format!("d db {}", card_list(&dealt)));
                st.deal().expect("phase Board");
                reopen = Reopen::new(n);
            }
            Phase::Showdown | Phase::Finished => break,
        }
    }
    stats.hands += 1;
    if st.phase() == Phase::Showdown {
        stats.showdowns += 1;
        if st.pots().len() > 1 {
            stats.side_pots += 1;
        }
    }

    let join = |v: Vec<String>| v.join(", ");
    let ordered = |f: &dyn Fn(usize) -> String| join((0..n).map(|k| f(seat_of(k))).collect());
    let mut out = String::new();
    let _ = writeln!(out, "variant = 'NT'");
    let _ = writeln!(out, "ante_trimming_status = true");
    let _ = writeln!(out, "antes = [{}]", join(vec!["0".to_string(); n]));
    let blinds = if n == 2 {
        format!("{SB}, {BB}")
    } else {
        format!("{SB}, {BB}, 0")
    };
    let _ = writeln!(out, "blinds_or_straddles = [{blinds}]");
    let _ = writeln!(out, "min_bet = {BB}");
    let _ = writeln!(
        out,
        "starting_stacks = [{}]",
        ordered(&|s| stacks[s].to_string())
    );
    let _ = writeln!(out, "seats = [{}]", ordered(&|s| (s + 1).to_string()));
    let _ = writeln!(out, "seat_count = {n}");
    let quoted: Vec<String> = actions.iter().map(|a| format!("'{a}'")).collect();
    let _ = writeln!(out, "actions = [{}]", join(quoted));
    out
}

/// `count` mains tirées de `seed`, en un fichier `.phhs` (sections `[1]`, `[2]`, …).
pub fn generate(count: usize, seed: u64) -> (String, Stats) {
    let mut rng = Rng::seeded(seed);
    let mut stats = Stats::default();
    let mut out = String::new();
    for i in 0..count {
        if i > 0 {
            out.push('\n');
        }
        let _ = writeln!(out, "[{}]", i + 1);
        out.push_str(&hand(&mut rng, &mut stats));
    }
    (out, stats)
}

/// `gen-phh --n <n> --seed <s> -o <fichier>`.
pub fn run(args: &[String]) -> Result<(), String> {
    let (mut count, mut seed, mut output) = (None, None, None);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it
            .next()
            .ok_or_else(|| format!("valeur manquante après {flag}"))?;
        match flag.as_str() {
            "--n" => count = Some(value.parse::<usize>().map_err(|e| format!("--n : {e}"))?),
            "--seed" => seed = Some(value.parse::<u64>().map_err(|e| format!("--seed : {e}"))?),
            "-o" => output = Some(value.clone()),
            _ => return Err(format!("option inconnue : {flag}")),
        }
    }
    let usage = "usage : xtask gen-phh --n <n> --seed <s> -o <fichier>";
    let (count, seed, output) = (
        count.ok_or(usage)?,
        seed.ok_or(usage)?,
        output.ok_or(usage)?,
    );
    let (text, stats) = generate(count, seed);
    std::fs::write(&output, text).map_err(|e| format!("{output} : {e}"))?;
    eprintln!(
        "{} mains, {} abattages, {} avec pots annexes, {} relances exclues (§ 13.5)",
        stats.hands, stats.showdowns, stats.side_pots, stats.excluded_raises
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_well_formed() {
        let (a, stats) = generate(50, 7);
        assert_eq!(a, generate(50, 7).0);
        assert_ne!(a, generate(50, 8).0);
        assert_eq!(stats.hands, 50);
        assert_eq!(a.matches("actions = [").count(), 50);
        assert!(a.starts_with("[1]\nvariant = 'NT'\n"));
    }
}
