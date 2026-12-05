//! Différentiel du moteur de règles contre pokerkit 0.7.8 (spec § 13.5, étage 5).
//!
//! `data/pokerkit/hands.phhs` : mains tirées par `cargo run -p xtask -- gen-phh` (format PHH de
//! pokerkit) ; `results.json` : pots et tapis finaux calculés par pokerkit
//! (`scripts/pokerkit-diff/replay.py`). Chaque main est rejouée ici par `rules`, ses pots sont
//! distribués par `eval` (partage égal) et le tout est comparé à pokerkit. Joueurs dans l'ordre de
//! pokerkit (`p1` = premier après le bouton, le bouton est dernier) ; `seats` donne le siège de
//! chacun. `POKERKIT_DIFF_DIR` remplace le dossier (passe de 10⁵ mains, voir le README du script).
#![cfg(feature = "solver")]

use engine::cards::Card;
use engine::eval::eval;
use engine::rules::{Action, HandSetup, HandState, Phase};
use serde::Deserialize;
use std::path::PathBuf;

const SB: u32 = 6;
const BB: u32 = 12;

#[derive(Debug, Default)]
struct Phh {
    stacks: Vec<u32>,
    /// Siège (à partir de 1) de chaque joueur PHH.
    seats: Vec<usize>,
    actions: Vec<String>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct PotOut {
    amount: u32,
    eligible: Vec<usize>,
}

#[derive(Debug, Deserialize)]
struct Expected {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    pots: Vec<PotOut>,
    #[serde(default)]
    stacks: Vec<u32>,
}

fn list(value: &str) -> Vec<&str> {
    let inner = value
        .trim()
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or_else(|| panic!("liste attendue : {value}"));
    inner
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Lit le sous-ensemble du format PHH écrit par `gen-phh` : sections `[n]`, champs `clé = valeur`.
fn parse_phhs(text: &str) -> Vec<Phh> {
    let mut hands: Vec<Phh> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('[') && line.ends_with(']') && !line.contains('=') {
            hands.push(Phh::default());
            continue;
        }
        let (key, value) = line
            .split_once(" = ")
            .unwrap_or_else(|| panic!("ligne PHH illisible : {line}"));
        let hand = hands.last_mut().expect("section [n] attendue");
        match key {
            "starting_stacks" => {
                hand.stacks = list(value).iter().map(|v| v.parse().unwrap()).collect()
            }
            "seats" => hand.seats = list(value).iter().map(|v| v.parse().unwrap()).collect(),
            "actions" => {
                hand.actions = list(value)
                    .iter()
                    .map(|v| v.trim_matches('\'').to_string())
                    .collect()
            }
            _ => {}
        }
    }
    hands
}

fn cards(s: &str) -> Vec<Card> {
    (0..s.len())
        .step_by(2)
        .map(|i| Card::parse(&s[i..i + 2]).unwrap_or_else(|| panic!("carte illisible : {s}")))
        .collect()
}

fn player(word: &str) -> usize {
    word.strip_prefix('p')
        .and_then(|k| k.parse::<usize>().ok())
        .unwrap_or_else(|| panic!("joueur illisible : {word}"))
        - 1
}

/// Rejoue une main par `rules` ; rend (pots, tapis finaux), indexés comme les joueurs PHH.
fn replay(hand: &Phh) -> Result<(Vec<PotOut>, Vec<u32>), String> {
    let n = hand.stacks.len();
    let seat_of: Vec<usize> = hand.seats.iter().map(|s| s - 1).collect();
    let player_of = |seat: usize| seat_of.iter().position(|&s| s == seat).unwrap();
    let mut stacks = vec![0; n];
    for (k, &s) in seat_of.iter().enumerate() {
        stacks[s] = hand.stacks[k];
    }
    let setup = HandSetup {
        stacks,
        button: seat_of[n - 1],
        sb: SB,
        bb: BB,
    };
    let mut st = HandState::new(setup).map_err(|e| e.to_string())?;
    let mut holes = vec![Vec::new(); n];
    let mut board = Vec::new();
    for action in &hand.actions {
        let words: Vec<&str> = action.split_whitespace().collect();
        match words.as_slice() {
            ["d", "dh", p, c] => holes[player(p)] = cards(c),
            ["d", "db", c] => {
                st.deal().map_err(|e| format!("{action} : {e}"))?;
                board.extend(cards(c));
            }
            [p, verb, rest @ ..] => {
                let seat = seat_of[player(p)];
                if st.phase() != (Phase::Betting { seat }) {
                    return Err(format!("{action} : phase {:?}", st.phase()));
                }
                let legal = st.legal().unwrap();
                let wanted = match (*verb, rest) {
                    ("f", []) => Action::Fold,
                    ("cc", []) if legal.check => Action::Check,
                    ("cc", []) => Action::Call,
                    ("cbr", [to]) => Action::RaiseTo(to.parse().unwrap()),
                    _ => return Err(format!("action inconnue : {action}")),
                };
                let applied = st.apply(wanted).map_err(|e| format!("{action} : {e}"))?;
                if !applied.warnings.is_empty() {
                    return Err(format!("{action} : {:?}", applied.warnings));
                }
                if let Action::RaiseTo(to) = wanted
                    && applied.to != to
                {
                    return Err(format!("{action} : relance appliquée à {}", applied.to));
                }
            }
            _ => return Err(format!("action illisible : {action}")),
        }
    }
    let pots = st.pots();
    let mut fin = st.stacks().to_vec();
    match st.phase() {
        Phase::Finished => fin[st.live_seats()[0]] += st.pot(),
        Phase::Showdown => {
            for pot in &pots {
                let strength = |s: usize| {
                    let mut seven = holes[player_of(s)].clone();
                    seven.extend(&board);
                    eval(&seven)
                };
                let best = pot.eligible.iter().map(|&s| strength(s)).max().unwrap();
                let winners: Vec<usize> = pot
                    .eligible
                    .iter()
                    .copied()
                    .filter(|&s| strength(s) == best)
                    .collect();
                let share = pot.amount / winners.len() as u32;
                assert_eq!(share * winners.len() as u32, pot.amount, "pot indivisible");
                for w in winners {
                    fin[w] += share;
                }
            }
        }
        other => return Err(format!("main inachevée : {other:?}")),
    }
    let pots = pots
        .into_iter()
        .map(|p| {
            let mut eligible: Vec<usize> = p.eligible.iter().map(|&s| player_of(s)).collect();
            eligible.sort_unstable();
            PotOut {
                amount: p.amount,
                eligible,
            }
        })
        .collect();
    let fin = seat_of.iter().map(|&s| fin[s]).collect();
    Ok((pots, fin))
}

fn data_dir() -> PathBuf {
    match std::env::var_os("POKERKIT_DIFF_DIR") {
        Some(dir) => dir.into(),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/pokerkit"),
    }
}

#[test]
fn matches_pokerkit() {
    let dir = data_dir();
    let read = |name: &str| {
        let path = dir.join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} : {e}", path.display()))
    };
    let hands = parse_phhs(&read("hands.phhs"));
    let expected: Vec<Expected> = serde_json::from_str(&read("results.json")).unwrap();
    assert_eq!(hands.len(), expected.len(), "nombre de mains");
    if std::env::var_os("POKERKIT_DIFF_DIR").is_none() {
        assert_eq!(hands.len(), 1000, "10³ mains figées");
    }
    let mut divergences = Vec::new();
    for (i, (hand, want)) in hands.iter().zip(&expected).enumerate() {
        let got = replay(hand);
        let same = match (&got, &want.error) {
            (Ok((pots, stacks)), None) => *pots == want.pots && *stacks == want.stacks,
            _ => false,
        };
        if !same {
            divergences.push(format!(
                "main [{}] : rules {got:?}, pokerkit {want:?}",
                i + 1
            ));
        }
    }
    let with_side_pots = expected.iter().filter(|e| e.pots.len() > 1).count();
    println!(
        "{} mains, {} divergences, {} avec pots annexes",
        hands.len(),
        divergences.len(),
        with_side_pots
    );
    for d in divergences.iter().take(20) {
        println!("{d}");
    }
    assert!(divergences.is_empty(), "{} divergences", divergences.len());
}
