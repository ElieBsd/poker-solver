//! Contrôle de l'abstraction par `postflop-solver` (spec 1.2 § 6.4), mesure du R4 sans seuil
//! bloquant : sur 3 flops, pot limpé de la solution étudiée (entrée de flop `limp/check`), mêmes
//! tailles postflop que l'arbre (`PostflopConfig`), mêmes ranges d'entrée (poids d'atteinte des
//! classes au nœud `BbVsLimp` → check) ; EV de chaque classe à la racine du flop selon la
//! stratégie abstraite (parties simulées) contre `postflop-solver` résolu à 0,3 % du pot.
//!
//! EV en bb, par rapport au début de la main, pour le joueur de la classe. `postflop-solver` rend,
//! par combo, ce qu'il récupère du pot moins ce qu'il y met après le flop (moitié du pot de départ
//! comprise) : on retire la moitié du pot de départ (sa mise préflop). Côté abstraction : parties
//! jouées de l'entrée de flop jusqu'au bout sous la stratégie moyenne (`play_postflop`), board
//! fixé au flop étudié, turn et river uniformes, couple de combos tiré selon les poids d'atteinte
//! (même pondération que les poids normalisés de `postflop-solver`).

use crate::bench::{
    CHIPS_PER_BB, current_rss_bytes, mib, peak_rss_bytes, solve_traced, with_threads,
};
use crate::fr;
use engine::cards::Card;
use engine::cfr::{Rng, Strategy};
use engine::classes::{N_CLASSES, class_combos, class_index, class_label};
use engine::preflop::{
    Evaluation, PfNode, PostAction, PostNode, PostflopConfig, PostflopTree, PreflopGame,
};
use postflop_solver::{
    Action, ActionTree, BetSizeOptions, BoardState, CardConfig, NOT_DEALT, PostFlopGame, Range,
    TreeConfig, flop_from_str,
};
use rayon::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

/// Spec § 6.4 : rainbow sec, monocolore, connecté.
pub const CHECK_FLOPS: [&str; 3] = ["Ks7d2c", "9h6h3h", "Td9c8s"];

/// Options du contrôle.
#[derive(Clone, Debug, Serialize)]
pub struct CheckOptions {
    pub flops: Vec<String>,
    /// Parties simulées par classe et par flop.
    pub samples_per_class: u64,
    /// Exploitabilité visée par `postflop-solver` (% du pot, 0,3 par la spec).
    pub target_pct: f64,
    pub max_iterations: u32,
    pub max_seconds: f64,
    /// Budget de RAM du processus pendant le contrôle (Mio), ce qu'il occupe déjà compris
    /// (tables d'abstraction, solution étudiée) : un flop dont `postflop-solver` ne tient pas dans
    /// le reste, marge déduite (`check_bits`), est sauté.
    pub max_ram_mb: u64,
    pub threads: usize,
    pub seed: u64,
    /// Classes de poids d'atteinte plus petit ignorées (EV de `postflop-solver` peu définie).
    pub min_reach: f64,
}

impl Default for CheckOptions {
    fn default() -> Self {
        CheckOptions {
            flops: CHECK_FLOPS.iter().map(|s| s.to_string()).collect(),
            samples_per_class: 4_000,
            target_pct: 0.3,
            max_iterations: 1_000,
            max_seconds: 3_600.0,
            max_ram_mb: 2_500,
            threads: std::thread::available_parallelism().map_or(1, |n| n.get()),
            seed: 1,
            min_reach: 1e-3,
        }
    }
}

/// Carte du moteur (couleurs s, h, d, c) vers `postflop-solver` (c, d, h, s).
pub fn to_pfs(c: Card) -> u8 {
    4 * c.rank() + (3 - c.suit())
}

/// Carte de `postflop-solver` vers le moteur.
pub fn from_pfs(c: u8) -> Card {
    Card::new(c / 4, 3 - c % 4)
}

fn chips(bb: f64) -> i32 {
    (bb * f64::from(CHIPS_PER_BB)).round() as i32
}

/// Entrée de flop après `limp` puis `check` et poids d'atteinte des classes (SB, BB) à cette
/// entrée.
pub fn limp_check_entry(
    game: &PreflopGame,
    eval: &Evaluation,
) -> Result<(usize, [Vec<f64>; 2]), String> {
    let tree = &game.tree;
    let at = tree
        .node_by_path("limp")
        .ok_or("pas de nœud BbVsLimp (limp absent de l'arbre)")?;
    let PfNode::Decision {
        actions, children, ..
    } = &tree.nodes[at]
    else {
        return Err("nœud limp : pas une décision".into());
    };
    let a = actions
        .iter()
        .position(|x| x.id() == "check")
        .ok_or("pas de check après le limp")?;
    let PfNode::Flop { entry, .. } = tree.nodes[children[a]] else {
        return Err("limp/check ne mène pas au flop".into());
    };
    let node = eval
        .node("limp")
        .ok_or("nœud limp absent de l'évaluation")?;
    let k = node.n_actions();
    let sb: Vec<f64> = node.reach[0].iter().map(|&x| f64::from(x)).collect();
    let bb: Vec<f64> = (0..N_CLASSES)
        .map(|c| f64::from(node.reach[1][c]) * f64::from(node.freq[c * k + a]))
        .collect();
    Ok((entry, [sb, bb]))
}

/// Arbre de `postflop-solver` identique à `post` : construit large (toutes les mises, relances et
/// tapis de la configuration à chaque nœud, sans seuil), puis élagué en suivant `post` nœud par
/// nœud. Une action de `post` sans équivalent est une erreur.
pub fn mirror_tree(
    post: &PostflopTree,
    bet_fracs: &[f64],
    raise_mult: f64,
) -> Result<ActionTree, String> {
    let bets: Vec<String> = bet_fracs
        .iter()
        .map(|f| format!("{}%", f * 100.0))
        .chain(["a".to_string()])
        .collect();
    let raises = format!("{raise_mult}x, a");
    let sizes = BetSizeOptions::try_from((bets.join(", ").as_str(), raises.as_str()))?;
    let config = TreeConfig {
        initial_state: BoardState::Flop,
        starting_pot: chips(2.0 * post.pot_each),
        effective_stack: chips(post.stack_left),
        flop_bet_sizes: [sizes.clone(), sizes.clone()],
        turn_bet_sizes: [sizes.clone(), sizes.clone()],
        river_bet_sizes: [sizes.clone(), sizes],
        ..TreeConfig::default()
    };
    let mut tree = ActionTree::new(config)?;
    prune(post, 0, &mut tree)?;
    tree.back_to_root();
    Ok(tree)
}

fn same(ours: &PostAction, theirs: &Action) -> bool {
    let near = |x: f64, c: i32| (chips(x) - c).abs() <= 1;
    match (ours, theirs) {
        (PostAction::Fold, Action::Fold)
        | (PostAction::Check, Action::Check)
        | (PostAction::Call, Action::Call)
        | (PostAction::Jam, Action::AllIn(_)) => true,
        (PostAction::Bet(x), Action::Bet(c)) | (PostAction::Raise(x), Action::Raise(c)) => {
            near(*x, *c)
        }
        _ => false,
    }
}

fn prune(post: &PostflopTree, i: u32, tree: &mut ActionTree) -> Result<(), String> {
    match &post.nodes[i as usize] {
        PostNode::Decision {
            actions, children, ..
        } => {
            let theirs = tree.available_actions().to_vec();
            let mut kept = Vec::new();
            for (a, &child) in actions.iter().zip(children) {
                let t = theirs.iter().find(|t| same(a, t)).ok_or_else(|| {
                    format!(
                        "action {a:?} absente de postflop-solver ({theirs:?}) après {:?}",
                        tree.history()
                    )
                })?;
                kept.push((*t, child));
            }
            for t in theirs.iter().filter(|t| !kept.iter().any(|k| k.0 == **t)) {
                tree.remove_action(*t)?;
            }
            for (t, child) in kept {
                tree.play(t)?;
                prune(post, child, tree)?;
                tree.undo()?;
            }
            Ok(())
        }
        PostNode::NextStreet { child } => prune(post, *child, tree),
        PostNode::Fold { .. } | PostNode::Showdown { .. } => {
            if tree.is_terminal_node() {
                Ok(())
            } else {
                Err(format!(
                    "fin de coup non terminale après {:?}",
                    tree.history()
                ))
            }
        }
    }
}

/// Range de `postflop-solver` : chaque combo d'une classe au poids d'atteinte de la classe.
pub fn reach_range(reach: &[f64]) -> Range {
    let mut r = Range::new();
    for (c, &w) in reach.iter().enumerate() {
        for (a, b) in class_combos(c) {
            r.set_weight_by_cards(to_pfs(a), to_pfs(b), w.clamp(0.0, 1.0) as f32);
        }
    }
    r
}

/// EV par classe (bb) de chaque siège (0 = SB, 1 = BB) selon `postflop-solver` ; `None` pour une
/// classe absente (poids nul ou bloquée par le flop).
fn solver_class_ev(game: &mut PostFlopGame) -> [Vec<Option<f64>>; 2] {
    game.back_to_root();
    game.cache_normalized_weights();
    let half_pot = f64::from(game.tree_config().starting_pot) / 2.0;
    let mut out = [vec![None; N_CLASSES], vec![None; N_CLASSES]];
    // Joueur 0 de postflop-solver = hors position = BB (siège 1).
    for (player, seat) in [(0usize, 1usize), (1, 0)] {
        let ev = game.expected_values(player);
        let w = game.normalized_weights(player);
        let mut sums = vec![(0.0f64, 0.0f64); N_CLASSES];
        for (k, &(a, b)) in game.private_cards(player).iter().enumerate() {
            let c = class_index(from_pfs(a), from_pfs(b));
            let wk = f64::from(w[k]);
            sums[c].0 += wk * (f64::from(ev[k]) - half_pot) / f64::from(CHIPS_PER_BB);
            sums[c].1 += wk;
        }
        for (c, (s, t)) in sums.into_iter().enumerate() {
            if t > 0.0 {
                out[seat][c] = Some(s / t);
            }
        }
    }
    out
}

/// EV d'une classe du siège `seat` sur `flop` selon la stratégie abstraite : `samples` parties.
#[allow(clippy::too_many_arguments)]
fn abstract_class_ev(
    game: &PreflopGame,
    avg: &Strategy,
    entry: usize,
    flop: &[Card; 3],
    seat: usize,
    class: usize,
    opp: &[((Card, Card), f64)],
    samples: u64,
    seed: u64,
) -> Option<f64> {
    let bit = |c: Card| 1u64 << c.0;
    let flop_mask = flop.iter().fold(0u64, |m, &c| m | bit(c));
    let mine: Vec<(Card, Card)> = class_combos(class)
        .into_iter()
        .filter(|&(a, b)| (bit(a) | bit(b)) & flop_mask == 0)
        .collect();
    let total: f64 = opp.iter().map(|o| o.1).sum();
    if mine.is_empty() || total <= 0.0 {
        return None;
    }
    let cumulative: Vec<f64> = opp
        .iter()
        .scan(0.0, |acc, o| {
            *acc += o.1;
            Some(*acc)
        })
        .collect();
    let mut rng = Rng::seeded(seed ^ (((seat * N_CLASSES + class) as u64 + 1) << 20));
    let mut sum = 0.0;
    for _ in 0..samples {
        // Couple tiré selon le produit des poids, parmi les couples compatibles.
        let (m, o) = (0..10_000).find_map(|_| {
            let m = mine[rng.below(mine.len() as u64) as usize];
            let x = rng.next_f64() * total;
            let i = cumulative.partition_point(|&c| c <= x).min(opp.len() - 1);
            let o = opp[i].0;
            let mm = bit(m.0) | bit(m.1);
            (mm & (bit(o.0) | bit(o.1)) == 0).then_some((m, o))
        })?;
        let mut used = flop_mask | bit(m.0) | bit(m.1) | bit(o.0) | bit(o.1);
        let mut board = [flop[0], flop[1], flop[2], Card(0), Card(0)];
        for slot in &mut board[3..] {
            loop {
                let c = Card(rng.below(52) as u8);
                if used & bit(c) == 0 {
                    used |= bit(c);
                    *slot = c;
                    break;
                }
            }
        }
        let hole = if seat == 0 {
            [[m.0, m.1], [o.0, o.1]]
        } else {
            [[o.0, o.1], [m.0, m.1]]
        };
        let deal = game.deal(hole, board);
        let sb_gain = game.play_postflop(entry, &deal, avg, &mut rng);
        sum += if seat == 0 { sb_gain } else { -sb_gain };
    }
    Some(sum / samples as f64)
}

fn q3(q: Option<[f64; 3]>) -> String {
    q.map_or("—".into(), |q| {
        q.iter().map(|x| fr(*x, 3)).collect::<Vec<_>>().join(" / ")
    })
}

/// Médiane, P90 et maximum (rangs arrondis au-dessus).
pub fn quantiles(mut v: Vec<f64>) -> Option<[f64; 3]> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let q = |p: f64| v[((p * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1];
    Some([q(0.5), q(0.9), v[v.len() - 1]])
}

/// Marge du budget du contrôle en plus de ce que le processus occupe et de l'estimation de
/// `postflop-solver` : allocateur, piles des fils, parties simulées.
pub const CHECK_MARGIN_BYTES: u64 = 512 << 20;

/// Pic réel de `postflop-solver` : ≈ 1 % au-dessus de `memory_usage()` (R1) ; 2 % comptés.
fn with_overhead(estimate: u64) -> u64 {
    estimate + estimate / 50
}

/// Précision du contrôle d'un flop dans un budget `budget` de RAM **du processus** (octets),
/// dont `used` déjà occupés (tables d'abstraction, solution étudiée, évaluation) : 32 bits si
/// `m32` tient avec la marge, sinon 16 bits si `m16` tient, sinon `None` (flop sauté).
pub fn check_bits(budget: u64, used: u64, m16: u64, m32: u64) -> Option<u8> {
    let free = budget.saturating_sub(used.saturating_add(CHECK_MARGIN_BYTES));
    if with_overhead(m32) <= free {
        Some(32)
    } else if with_overhead(m16) <= free {
        Some(16)
    } else {
        None
    }
}

/// Contrôle sur chaque flop des options ; `game` et `avg` : solution étudiée (pot limpé), de
/// tailles postflop `postflop`, `eval` son évaluation (poids d'atteinte).
pub fn check(
    game: &PreflopGame,
    postflop: &PostflopConfig,
    avg: &Strategy,
    eval: &Evaluation,
    opts: &CheckOptions,
) -> Result<Value, String> {
    let (entry, reach) = limp_check_entry(game, eval)?;
    let post = &game.tree.entries[entry];
    let mut flops = Vec::new();
    for flop in &opts.flops {
        println!("Contrôle de l'abstraction : flop {flop}…");
        flops.push(check_flop(game, postflop, avg, entry, &reach, flop, opts)?);
    }
    let mut all = Vec::new();
    for f in &flops {
        for p in ["sb", "bb"] {
            if let Some(gaps) = f["gaps_bb"][p].as_array() {
                all.extend(gaps.iter().filter_map(Value::as_f64));
            }
        }
    }
    let pot_bb = 2.0 * post.pot_each;
    let overall = quantiles(all);
    Ok(json!({
        "depth_bb": game.depth_bb(),
        "entry": "limp/check",
        "pot_bb": pot_bb,
        "stack_left_bb": post.stack_left,
        "options": opts,
        "flops": flops,
        "overall_bb": overall,
        "overall_pct_pot": overall.map(|q| q.map(|x| 100.0 * x / pot_bb)),
    }))
}

fn check_flop(
    game: &PreflopGame,
    postflop: &PostflopConfig,
    avg: &Strategy,
    entry: usize,
    reach: &[Vec<f64>; 2],
    flop: &str,
    opts: &CheckOptions,
) -> Result<Value, String> {
    let post = &game.tree.entries[entry];
    let pfs_flop = flop_from_str(flop)?;
    let cards = CardConfig {
        // Joueur 0 = hors position = BB.
        range: [reach_range(&reach[1]), reach_range(&reach[0])],
        flop: pfs_flop,
        turn: NOT_DEALT,
        river: NOT_DEALT,
    };
    let tree = mirror_tree(post, &postflop.bet_fracs, postflop.raise_mult)?;
    let mut pfs = PostFlopGame::with_config(cards, tree)?;
    let (m32, m16) = pfs.memory_usage();
    let budget = opts.max_ram_mb * 1024 * 1024;
    let used = current_rss_bytes().or_else(peak_rss_bytes).unwrap_or(0);
    let Some(bits) = check_bits(budget, used, m16, m32) else {
        println!(
            "  sauté : {} estimés en 16 bits, {} déjà occupés, budget {}.",
            mib(m16),
            mib(used),
            mib(budget)
        );
        return Ok(
            json!({ "flop": flop, "skipped": true, "memory_16_bytes": m16,
            "memory_32_bytes": m32, "process_rss_bytes": used }),
        );
    };
    let (trace, solver_ev) = with_threads(opts.threads, || {
        pfs.allocate_memory(bits == 16);
        let trace = solve_traced(
            &mut pfs,
            &[opts.target_pct],
            opts.max_iterations,
            opts.max_seconds,
        );
        (trace, solver_class_ev(&mut pfs))
    })?;
    drop(pfs);

    let flop_cards: [Card; 3] = pfs_flop.map(from_pfs);
    let flop_mask = flop_cards.iter().fold(0u64, |m, c| m | 1 << c.0);
    let combos_of = |seat: usize| -> Vec<((Card, Card), f64)> {
        (0..N_CLASSES)
            .flat_map(|c| class_combos(c).into_iter().map(move |x| (x, c)))
            .filter(|&((a, b), _)| ((1u64 << a.0) | (1 << b.0)) & flop_mask == 0)
            .map(|(x, c)| (x, reach[seat][c]))
            .filter(|x| x.1 > 0.0)
            .collect()
    };
    let opp = [combos_of(1), combos_of(0)];
    let jobs: Vec<(usize, usize)> = (0..2)
        .flat_map(|s| (0..N_CLASSES).map(move |c| (s, c)))
        .filter(|&(s, c)| reach[s][c] >= opts.min_reach && solver_ev[s][c].is_some())
        .collect();
    let abstract_ev: Vec<Option<f64>> = with_threads(opts.threads, || {
        jobs.par_iter()
            .map(|&(s, c)| {
                abstract_class_ev(
                    game,
                    avg,
                    entry,
                    &flop_cards,
                    s,
                    c,
                    &opp[s],
                    opts.samples_per_class,
                    opts.seed,
                )
            })
            .collect()
    })?;
    let mut classes = Vec::new();
    let mut gaps = [Vec::new(), Vec::new()];
    for (&(s, c), a) in jobs.iter().zip(&abstract_ev) {
        let (Some(a), Some(p)) = (*a, solver_ev[s][c]) else {
            continue;
        };
        gaps[s].push((a - p).abs());
        classes.push(json!({
            "seat": if s == 0 { "sb" } else { "bb" },
            "class": class_label(c),
            "reach": reach[s][c],
            "abstraction_ev_bb": a,
            "solver_ev_bb": p,
        }));
    }
    let q = [quantiles(gaps[0].clone()), quantiles(gaps[1].clone())];
    println!(
        "  postflop-solver ({} bits, {}) : {} itérations en {} s, {} % du pot ; écarts médiane, \
         P90, max : SB {}, BB {} (bb).",
        bits,
        mib(if bits == 16 { m16 } else { m32 }),
        trace.iterations,
        fr(trace.seconds, 1),
        fr(trace.exploitability_pct, 3),
        q3(q[0]),
        q3(q[1])
    );
    Ok(json!({
        "flop": flop,
        "skipped": false,
        "bits": bits,
        "memory_16_bytes": m16,
        "memory_32_bytes": m32,
        "trace": trace,
        "classes": classes,
        "gaps_bb": { "sb": gaps[0], "bb": gaps[1] },
        "quantiles_bb": { "sb": q[0], "bb": q[1] },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::abstraction::TrivialAbstraction;
    use engine::preflop::TreeConfig as PfTreeConfig;
    use postflop_solver::card_from_str;
    use std::sync::Arc;

    #[test]
    fn cards_convert() {
        for s in ["Ac", "As", "2h", "Td", "9s"] {
            let e = Card::parse(s).unwrap();
            assert_eq!(to_pfs(e), card_from_str(s).unwrap(), "{s}");
            assert_eq!(from_pfs(to_pfs(e)), e);
        }
    }

    /// Budget du contrôle (spec § 6.4) : ce que le processus occupe déjà, la marge et le pic
    /// réel de `postflop-solver` (2 % au-dessus de l'estimation) comptent.
    #[test]
    fn check_budget_counts_the_process() {
        const MIB: u64 = 1 << 20;
        // Cas de la revue : session cloud, `--check-ram-mb 14500`, flop estimé à 14 034 Mio en
        // 16 bits, 1 Gio déjà occupé : sauté (il était accepté quand seul `postflop-solver`
        // comptait).
        assert_eq!(
            check_bits(14_500 * MIB, 1_024 * MIB, 14_034 * MIB, 28_000 * MIB),
            None
        );
        // Processus vide : 16 bits tient, pas 32.
        assert_eq!(
            check_bits(15_000 * MIB, 0, 14_034 * MIB, 28_000 * MIB),
            Some(16)
        );
        // 32 bits dès qu'il tient avec la marge et le surcoût.
        let (m16, m32) = (700 * MIB, 1_400 * MIB);
        let need32 = m32 + m32 / 50 + CHECK_MARGIN_BYTES;
        assert_eq!(
            check_bits(need32 + 100 * MIB, 100 * MIB, m16, m32),
            Some(32)
        );
        assert_eq!(
            check_bits(need32 + 100 * MIB, 101 * MIB, m16, m32),
            Some(16)
        );
        // Budget plus petit que ce qui est déjà occupé : sauté sans débordement.
        assert_eq!(check_bits(MIB, 2_000 * MIB, 1, 2), None);
    }

    #[test]
    fn quantiles_by_rank() {
        assert_eq!(quantiles(vec![]), None);
        let v: Vec<f64> = (1..=10).map(f64::from).collect();
        assert_eq!(quantiles(v), Some([5.0, 9.0, 10.0]));
    }

    /// Mêmes conventions des deux côtés : sans itération, `postflop-solver` joue la stratégie
    /// uniforme, comme `Strategy::uniform` côté abstraction (indépendante des buckets) ; les EV
    /// par classe ne diffèrent que du bruit des parties simulées.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn uniform_strategies_agree() {
        use engine::cfr::Game;
        let game = PreflopGame::new(3.0, &PfTreeConfig::v1(), Arc::new(TrivialAbstraction));
        let avg = Strategy::uniform(game.layout());
        let eval = engine::preflop::evaluate(&game, &avg, 1_000, 1, 1);
        let opts = CheckOptions {
            flops: vec!["Ks7d2c".into()],
            samples_per_class: 4_000,
            max_iterations: 0,
            max_ram_mb: 2_000,
            ..CheckOptions::default()
        };
        let r = check(&game, &PfTreeConfig::v1().postflop, &avg, &eval, &opts).unwrap();
        let f = &r["flops"][0];
        assert_eq!(f["skipped"], false);
        let q = |p: &str| -> Vec<f64> {
            f["quantiles_bb"][p]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect()
        };
        for p in ["sb", "bb"] {
            let [median, _, max] = q(p)[..] else { panic!() };
            eprintln!("{p} : médiane {median:.4}, max {max:.4} bb");
            assert!(median < 0.03 && max < 0.12, "{p} : {:?}", q(p));
        }
        assert!(f["classes"].as_array().unwrap().len() > 300);
    }

    /// L'arbre élagué de `postflop-solver` a exactement les actions de l'arbre postflop `v1`.
    #[test]
    fn mirrored_tree_matches_v1() {
        for depth in [6.0, 20.0] {
            let game = PreflopGame::new(depth, &PfTreeConfig::v1(), Arc::new(TrivialAbstraction));
            let at = game.tree.node_by_path("limp").unwrap();
            let PfNode::Decision {
                actions, children, ..
            } = &game.tree.nodes[at]
            else {
                panic!()
            };
            let a = actions.iter().position(|x| x.id() == "check").unwrap();
            let PfNode::Flop { entry, .. } = game.tree.nodes[children[a]] else {
                panic!()
            };
            let post = &game.tree.entries[entry];
            let cfg = PfTreeConfig::v1().postflop;
            let mut tree = mirror_tree(post, &cfg.bet_fracs, cfg.raise_mult).unwrap();
            // Même nombre de décisions, mêmes actions à la racine.
            fn count(tree: &mut ActionTree) -> usize {
                if tree.is_terminal_node() {
                    return 0;
                }
                let acts = tree.available_actions().to_vec();
                let mut n = 1;
                for a in acts {
                    tree.play(a).unwrap();
                    n += count(tree);
                    tree.undo().unwrap();
                }
                n
            }
            let ours = post
                .nodes
                .iter()
                .filter(|n| matches!(n, PostNode::Decision { .. }))
                .count();
            assert_eq!(count(&mut tree), ours, "S = {depth}");
            assert_eq!(
                tree.available_actions(),
                [
                    Action::Check,
                    Action::Bet(100),
                    Action::Bet(200),
                    Action::AllIn(chips(post.stack_left))
                ]
            );
        }
    }
}
