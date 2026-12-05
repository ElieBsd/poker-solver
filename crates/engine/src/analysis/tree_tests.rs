//! Analyse sur l'arbre préflop (spec § 9) : bibliothèque factice aux EV connues, mains de
//! référence de la spec § 14.4.

use super::*;
use crate::notation::{Level, SessionCtx, parse_line};
use crate::preflop::{PreflopSolution, Stability, TreeConfig};
use crate::pushfold::PushFoldSolution;
use proptest::prelude::*;
use std::sync::OnceLock;

const LEVEL: Level = Level { sb: 200, bb: 400 };

fn ctx(stacks: &[u32], default_button: usize, level: Level) -> SessionCtx {
    let names = ["Héros", "Léa", "Marc"];
    SessionCtx {
        players: names[..stacks.len()]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        hero: 0,
        stacks: stacks.to_vec(),
        levels: vec![level],
        level_index: 0,
        default_button,
    }
}

fn hu(stacks: [u32; 2], default_button: usize) -> SessionCtx {
    ctx(&stacks, default_button, LEVEL)
}

fn three(stacks: [u32; 3]) -> SessionCtx {
    ctx(&stacks, 0, LEVEL)
}

/// Solution `uniform` aux EV connues : `(profondeur + 1) × (rang de l'action + 1) / 100
/// + (somme des octets du chemin mod 101) / 100 + classe / 10 000` (deux chemins voisins,
/// `raise:2` et `raise:3`, diffèrent) ; stabilité `0,02 + profondeur / 1 000`.
fn known(depth: f64) -> Arc<PreflopSolution> {
    let mut s = PreflopSolution::uniform(depth, &TreeConfig::v1(), "trivial");
    for n in &mut s.nodes {
        let k = n.actions.len();
        let path = n.path.bytes().map(u64::from).sum::<u64>() % 101;
        for (i, ev) in n.ev.iter_mut().enumerate() {
            let (c, j) = (i / k, i % k);
            *ev = ((depth + 1.0) * (j + 1) as f64 / 100.0
                + path as f64 / 100.0
                + c as f64 / 10_000.0) as f32;
        }
    }
    s.header.stability = Stability {
        ev_bb: 0.02 + depth / 1000.0,
        freq_pts: 1.0,
    };
    Arc::new(s)
}

fn library(depths: &[f64]) -> Library {
    Library::new(depths.iter().map(|&d| known(d)).collect())
}

/// Bibliothèque des mains de référence.
fn lib() -> &'static Library {
    static LIB: OnceLock<Library> = OnceLock::new();
    LIB.get_or_init(|| library(&[5.0, 9.0, 13.0, 14.0, 20.0, 30.0, 40.0]))
}

fn run(ctx: &SessionCtx, line: &str, lib: &dyn PreflopSource) -> Vec<DecisionAnalysis> {
    let r = parse_line(ctx, line);
    let rec = r
        .record
        .unwrap_or_else(|| panic!("{line} : {:?}", r.diagnostics));
    analyse_hand(&rec, &mut DirectSolver, lib)
}

fn class_of(label: &str) -> usize {
    (0..169).find(|&c| class_label(c) == label).unwrap()
}

/// EV de `action` pour la classe `class` au nœud `path` lu à `depth`.
fn lib_ev(lib: &Library, depth: f64, path: &str, action: &str, class: &str) -> f64 {
    let n = lib.node(depth, path).unwrap();
    let c = class_of(class);
    let j = n.actions.iter().position(|a| a == action).unwrap();
    n.ev[c * n.actions.len() + j]
}

fn ev(d: &DecisionAnalysis, a: &str) -> f64 {
    d.actions.iter().find(|x| x.action == a).unwrap().ev_bb
}

fn ids(d: &DecisionAnalysis) -> Vec<&str> {
    d.actions.iter().map(|a| a.action.as_str()).collect()
}

fn has_detail(d: &DecisionAnalysis, text: &str) -> bool {
    d.details.iter().any(|l| l == text)
}

fn best_ev(d: &DecisionAnalysis) -> f64 {
    d.actions
        .iter()
        .map(|a| a.ev_bb)
        .fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn ref_main_b_9bb() {
    let d = &run(&hu([3600, 8000], 0), "s k9s a", lib())[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::ApproxTree)
    );
    assert!(d.actions.len() <= 5);
    assert_eq!(ids(d), ["fold", "limp", "raise:2", "jam"]);
    assert_eq!(d.played, "jam");
    assert_eq!(d.tree_path.as_deref(), Some(""));
    assert!((d.stack_bb.unwrap() - 9.0).abs() < 1e-9);
    assert!((ev(d, "jam") - lib_ev(lib(), 9.0, "", "jam", "K9s")).abs() < 1e-12);
    assert!((d.stability_bb.unwrap() - 0.029).abs() < 1e-12);
    assert!(d.details.is_empty(), "{:?}", d.details);
    assert_eq!((d.note.as_deref(), d.reason.as_deref()), (None, None));
    assert_eq!(d.exploitability_bb, None);
    // EV croissantes avec le rang de l'action : le tapis est le meilleur coup.
    assert_eq!(d.best, ["jam"]);
    assert!(d.ev_loss_bb.unwrap().abs() < 1e-12);
}

#[test]
fn ref_open_20bb() {
    let d = &run(&hu([8000, 8000], 0), "s k9s 800", lib())[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::ApproxTree)
    );
    assert_eq!(d.played, "raise:2");
    assert_eq!(ids(d), ["fold", "limp", "raise:2", "raise:3", "jam"]);
    for a in &d.actions {
        assert!((a.ev_bb - lib_ev(lib(), 20.0, "", &a.action, "K9s")).abs() < 1e-12);
        assert!((a.gto_freq - 0.2).abs() < 1e-6);
    }
    let loss = best_ev(d) - ev(d, "raise:2");
    assert!(loss > 0.1);
    assert!((d.ev_loss_bb.unwrap() - loss).abs() < 1e-12);
    assert_eq!(d.note, None);
}

#[test]
fn ref_bb_vs_limp_30bb() {
    let ds = run(&hu([12000, 12000], 1), "g aqo c 1400", lib());
    let d = &ds[0];
    assert_eq!(d.node, Some(NodeKind::BbVsLimp));
    assert_eq!(d.quality, Quality::ApproxTree);
    assert_eq!(d.played, "raise:3.5");
    assert_eq!(d.tree_path.as_deref(), Some("limp"));
    assert_eq!(ids(d), ["check", "raise:3.5", "jam"]);
    assert!((ev(d, "check") - lib_ev(lib(), 30.0, "limp", "check", "AQo")).abs() < 1e-12);
}

#[test]
fn ref_translation_40bb() {
    let d = &run(&hu([16000, 16000], 1), "g ajo 1000 c", lib())[0];
    assert_eq!(d.node, Some(NodeKind::BbVsOpen));
    assert_eq!(d.quality, Quality::ApproxTree);
    assert_eq!(d.played, "call");
    // x = 0,75 entre 2 bb (0,5) et 3 bb (1) : f = 3/7 vers 2 bb, nœud de 3 bb majoritaire.
    assert_eq!(d.tree_path.as_deref(), Some("raise:3"));
    assert_eq!(ids(d), ["fold", "call", "raise:10.5", "jam"]);
    assert!(has_detail(
        d,
        "Relance de 2,5 bb rapprochée des tailles 2 et 3 bb de l'arbre."
    ));
    let (two, three) = (
        lib().node(40.0, "raise:2").unwrap(),
        lib().node(40.0, "raise:3").unwrap(),
    );
    let c = class_of("AJo");
    for (j, a) in d.actions.iter().enumerate() {
        let want = 3.0 / 7.0 * two.ev[c * 4 + j] + 4.0 / 7.0 * three.ev[c * 4 + j];
        assert!((a.ev_bb - want).abs() < 1e-9, "{}", a.action);
    }
    let want = 3.0 / 7.0 * two.ev[c * 4 + 1] + 4.0 / 7.0 * three.ev[c * 4 + 1];
    assert!((ev(d, "call") - want).abs() < 1e-9);
    assert!((d.ev_loss_bb.unwrap() - (best_ev(d) - want)).abs() < 1e-9);
}

#[test]
fn ref_interpolated_13_4bb() {
    let d = &run(&hu([5360, 8000], 0), "s k9s c", lib())[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::ApproxTree)
    );
    assert_eq!(d.played, "limp");
    assert!((d.stack_bb.unwrap() - 13.4).abs() < 1e-9);
    for a in &d.actions {
        let want = 0.6 * lib_ev(lib(), 13.0, "", &a.action, "K9s")
            + 0.4 * lib_ev(lib(), 14.0, "", &a.action, "K9s");
        assert!((a.ev_bb - want).abs() < 1e-6, "{}", a.action);
    }
    assert!(has_detail(
        d,
        "Tapis effectif entre deux profondeurs calculées (13 et 14 bb) : EV interpolées."
    ));
    assert!((d.stability_bb.unwrap() - 0.034).abs() < 1e-12);
}

#[test]
fn ref_three_button_folds() {
    let ds = run(&three([3600, 8000, 8000]), "s k9s f a", lib());
    assert_eq!(ds.len(), 1);
    let d = &ds[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::ApproxTree)
    );
    assert!((d.stack_bb.unwrap() - 9.0).abs() < 1e-9);
    assert_eq!(d.played, "jam");
    assert!((ev(d, "jam") - lib_ev(lib(), 9.0, "", "jam", "K9s")).abs() < 1e-12);
}

/// Bouton au plus petit tapis qui passe : le tapis effectif est celui des deux blindes seulement.
#[test]
fn three_short_button_folds() {
    let c = three([8000, 8000, 2000]);
    let rec = parse_line(&c, "s k9s f a").record.unwrap();
    assert_eq!((rec.button, rec.start_stacks[rec.button]), (2, 2000));
    let ds = run(&c, "s k9s f a", lib());
    assert_eq!(ds.len(), 1);
    let d = &ds[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::ApproxTree)
    );
    assert!((d.stack_bb.unwrap() - 20.0).abs() < 1e-9);
    assert!((ev(d, "jam") - lib_ev(lib(), 20.0, "", "jam", "K9s")).abs() < 1e-12);
}

#[test]
fn ref_three_button_opens() {
    let ds = run(&three([8000, 8000, 8000]), "s k9s 800 f", lib());
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].quality, Quality::NoReference);
    assert_eq!(
        ds[0].reason.as_deref(),
        Some("Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2.")
    );
}

#[test]
fn hero_on_the_button_has_no_reference() {
    let ds = run(&three([8000, 8000, 8000]), "b k9s f", lib());
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].quality, Quality::NoReference);
    assert_eq!(
        ds[0].reason.as_deref(),
        Some("Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2.")
    );
}

#[test]
fn ref_3bb_bb_vs_limp() {
    let d = &run(&hu([1200, 8000], 1), "g k9s c x", lib())[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::BbVsLimp), Quality::ApproxTree)
    );
    assert_eq!(d.played, "check");
    assert!((d.stack_bb.unwrap() - 3.0).abs() < 1e-9);
    assert!(has_detail(d, "Tapis effectif sous 5 bb : arbre de 5 bb."));
    assert!((ev(d, "check") - lib_ev(lib(), 5.0, "limp", "check", "K9s")).abs() < 1e-12);
}

#[test]
fn below_five_pushfold_exact() {
    let d = &run(&hu([1600, 8000], 0), "s k9s a", lib())[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::Exact)
    );
    assert_eq!(ids(d), ["jam", "fold"]);
    assert_eq!((d.tree_path.as_deref(), d.stability_bb), (None, None));
    assert!(d.details.is_empty());
    assert!(d.exploitability_bb.unwrap() < 1e-6);
}

#[test]
fn above_150() {
    let lib = library(&[150.0]);
    let d = &run(&hu([64000, 64000], 0), "s k9s 800", &lib)[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::ApproxTree)
    );
    assert_eq!(d.played, "raise:2");
    assert!((d.stack_bb.unwrap() - 160.0).abs() < 1e-9);
    assert!(has_detail(
        d,
        "Tapis effectif au-delà de 150 bb : arbre de 150 bb."
    ));
    assert!((ev(d, "jam") - lib_ev(&lib, 150.0, "", "jam", "K9s")).abs() < 1e-12);
}

#[test]
fn missing_depth_fallback() {
    let d = &run(&hu([3600, 8000], 0), "s k9s a", &NoLibrary)[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::SbOpen), Quality::ApproxModel)
    );
    let d = &run(&hu([8000, 8000], 0), "s k9s 800", &NoLibrary)[0];
    assert_eq!(d.quality, Quality::NoReference);
    assert_eq!(
        d.reason.as_deref(),
        Some("Profondeur de 20 bb pas encore calculée : voir la page État.")
    );
    // Profondeur hors des bornes calculées : de même (ici 45 bb, bibliothèque jusqu'à 40).
    let d = &run(&hu([18000, 18000], 0), "s k9s 800", lib())[0];
    assert_eq!(
        d.reason.as_deref(),
        Some("Profondeur de 45 bb pas encore calculée : voir la page État.")
    );
}

#[test]
fn hero_off_tree() {
    let d = &run(&hu([8000, 8000], 0), "s k9s 1000", lib())[0];
    assert_eq!(d.played, "raise:2.5");
    let played = 3.0 / 7.0 * ev(d, "raise:2") + 4.0 / 7.0 * ev(d, "raise:3");
    assert!((d.ev_loss_bb.unwrap() - (best_ev(d) - played)).abs() < 1e-9);
    assert_eq!(
        d.note.as_deref(),
        Some("Ton coup est rapproché des tailles 2 et 3 bb de l'arbre : EV perdue approchée.")
    );
    assert!(d.details.is_empty());
}

#[test]
fn min_click_below_smallest() {
    // 1,5 bb : x = 0,25 entre le limp (A = 0) et 2 bb (0,5) : f = 0,4 vers le limp. Nœuds aux
    // actions différentes : celui de 2 bb (poids 0,6) seul.
    let d = &run(&hu([16000, 16000], 1), "g ajo 600 c", lib())[0];
    assert_eq!(d.node, Some(NodeKind::BbVsOpen));
    assert_eq!(d.tree_path.as_deref(), Some("raise:2"));
    assert!(has_detail(
        d,
        "Relance de 1,5 bb rapprochée des tailles 1 et 2 bb de l'arbre."
    ));
    assert!((ev(d, "call") - lib_ev(lib(), 40.0, "raise:2", "call", "AJo")).abs() < 1e-12);
}

#[test]
fn covering_raise_is_jam() {
    let d = &run(&hu([3600, 8000], 1), "g k2s 3600 c", lib())[0];
    assert_eq!(
        (d.node, d.quality),
        (Some(NodeKind::BbVsJam), Quality::ApproxTree)
    );
    assert_eq!(d.tree_path.as_deref(), Some("jam"));
    assert_eq!(d.played, "call");
    assert!(d.details.is_empty());
}

#[test]
fn small_blind_note() {
    let c = ctx(&[6000, 6000], 0, Level { sb: 100, bb: 300 });
    let d = &run(&c, "s k9s 600", lib())[0];
    assert_eq!(d.quality, Quality::ApproxTree);
    assert_eq!(d.played, "raise:2");
    assert!(has_detail(
        d,
        "Petite blinde de 0,33 bb : arbre calculé avec 0,5 bb."
    ));
}

#[test]
fn unplaceable_line() {
    // 20 bb : ouverture 2, 3-bet 7, 4-bet à 15 bb traduit vers le tapis (pas de 4-bet sous
    // 30 bb), puis tapis de la BB : face à un tapis, l'arbre n'a plus de relance.
    let ds = run(&hu([8000, 8000], 0), "s k9s 800 2800 6000 a c", lib());
    assert_eq!(ds.len(), 3);
    assert_eq!(ds[0].played, "raise:2");
    assert_eq!(ds[1].node, Some(NodeKind::SbVs3bet));
    assert_eq!(ds[1].quality, Quality::ApproxTree);
    assert_eq!(ds[1].played, "raise:15");
    assert_eq!(
        ds[1].note.as_deref(),
        Some("Ton coup est rapproché des tailles 7 et 20 bb de l'arbre : EV perdue approchée.")
    );
    assert_eq!(ds[2].quality, Quality::NoReference);
    assert_eq!(
        ds[2].reason.as_deref(),
        Some("Situation préflop hors de l'arbre.")
    );
    assert!(ds[2].actions.is_empty() && ds[2].tree_path.is_none());
}

#[test]
fn postflop_reason() {
    let ds = run(&hu([8000, 8000], 0), "s k9s c x 2h7d9c x 400", lib());
    assert_eq!(ds.len(), 2);
    assert_eq!(ds[0].quality, Quality::ApproxTree);
    assert_eq!(ds[0].played, "limp");
    assert_eq!(ds[1].quality, Quality::NoReference);
    assert_eq!(
        ds[1].reason.as_deref(),
        Some("Décision postflop : analyse prévue au jalon 1.3.")
    );
}

#[test]
fn structure_change_reads_the_nearest_depth() {
    // 17,4 bb entre 14 (sans ouverture à 3 bb) et 20 (avec) : arbre de 20 bb, sans interpolation.
    let d = &run(&hu([6960, 8000], 1), "g ajo 1200 c", lib())[0];
    assert_eq!(d.node, Some(NodeKind::BbVsOpen));
    assert_eq!(d.tree_path.as_deref(), Some("raise:3"));
    assert!(d.details.is_empty(), "{:?}", d.details);
    assert!((ev(d, "call") - lib_ev(lib(), 20.0, "raise:3", "call", "AJo")).abs() < 1e-12);
    // 16 bb : arbre de 14 bb, où l'ouverture à 3 bb n'existe pas.
    let d = &run(&hu([6400, 8000], 0), "s k9s 1200", lib())[0];
    assert_eq!(ids(d), ["fold", "limp", "raise:2", "jam"]);
    assert_eq!(d.played, "raise:3");
    assert_eq!(
        d.note.as_deref(),
        Some("Ton coup est rapproché des tailles 2 et 14 bb de l'arbre : EV perdue approchée.")
    );
}

#[test]
fn serde_round_trip_with_tree_fields() {
    let ds = run(&hu([16000, 16000], 1), "g ajo 1000 c", lib());
    let s = serde_json::to_string(&ds).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<DecisionAnalysis>>(&s).unwrap(),
        ds
    );
}

/// Source tapis/passe sans calcul : toujours la même solution (10 bb), pour le test sans panique.
struct Fixed;

impl PushFoldSource for Fixed {
    fn get(&mut self, _: PushFoldParams) -> Result<Arc<PushFoldSolution>, PushFoldError> {
        static SOL: OnceLock<Arc<PushFoldSolution>> = OnceLock::new();
        Ok(SOL
            .get_or_init(|| {
                Arc::new(
                    solve_pushfold(PushFoldParams {
                        stack_bb: 10.0,
                        sb_post_bb: 0.5,
                    })
                    .unwrap(),
                )
            })
            .clone())
    }
}

const TOKENS: [&str; 16] = [
    "f", "x", "c", "a", "300", "500", "600", "800", "1000", "1200", "1400", "2800", "3600", "6000",
    "7900", "15000",
];

proptest! {
    /// Lignes quelconques (le plus long préfixe enregistrable des jetons tirés) : l'analyse ne
    /// panique jamais et donne une entrée par décision du héros, sur la bibliothèque comme sans,
    /// au niveau 200/400 comme à 100/300.
    #[test]
    fn never_panics(
        stacks in proptest::collection::vec(300u32..70_000, 2..=3),
        pos in 0usize..3,
        tokens in proptest::collection::vec(0usize..TOKENS.len(), 0..10),
        level in prop_oneof![Just(LEVEL), Just(Level { sb: 100, bb: 300 })],
    ) {
        let c = ctx(&stacks, 0, level);
        let rec = (0..=tokens.len()).rev().find_map(|k| {
            let line = format!(
                "{} k9s {}",
                ["s", "g", "b"][pos],
                tokens[..k].iter().map(|&t| TOKENS[t]).collect::<Vec<_>>().join(" ")
            );
            parse_line(&c, &line).record
        });
        if let Some(rec) = rec {
            for l in [lib() as &dyn PreflopSource, &NoLibrary] {
                let ds = analyse_hand(&rec, &mut Fixed, l);
                let hero_actions = rec
                    .streets
                    .iter()
                    .flat_map(|s| &s.actions)
                    .filter(|a| a.seat == rec.hero)
                    .count();
                prop_assert_eq!(ds.len(), hero_actions);
                for (i, d) in ds.iter().enumerate() {
                    prop_assert_eq!(d.idx, i);
                    prop_assert_eq!(d.reason.is_some(), d.quality == Quality::NoReference);
                    prop_assert!(d.ev_loss_bb.is_none_or(|x| x.is_finite() && x >= 0.0));
                }
            }
        }
    }
}
