# Jalon 1.2 « Préflop HU complet » — plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Analyser toutes les décisions préflop du héros en tête-à-tête de 5 à 150 bb d'après des arbres préflop complets (MCCFR, postflop en buckets) pré-calculés par un ouvrier hors du VPS, téléversés par une file de jobs et lus par le serveur ; poser l'ossature du calcul lourd (noyau CFR, abstraction, file de jobs, binaire `worker`, mesures R1 à R4).

**Architecture:** `engine` (feature `solver`) gagne un évaluateur 7 cartes, un indexeur d'isomorphisme, l'abstraction en buckets, un noyau CFR générique par sièges, l'arbre préflop abstrait et son solveur MCCFR, le format des solutions et la lecture de la bibliothèque (interpolation, traduction). Un binaire `worker` tire les jobs du serveur, calcule, garde une copie locale et téléverse. Le serveur stocke jobs, ouvriers et solutions, charge la bibliothèque en mémoire, analyse et ré-analyse les mains par lecture ; le front généralise l'écran de résultat et ajoute la page « État ».

**Tech Stack:** celle du jalon 1.1 (Rust 1.100, axum 0.8, sqlx 0.9, ts-rs 12, Svelte 5, SvelteKit 3, Vitest, Playwright), plus : `sha2`, `zstd` (engine) ; `ureq` 3, `clap` 4, `ctrlc` (worker) ; `postflop-solver` copié au commit `9d1509fe5077d019825f833eed04b16d342dfda1` ; pokerkit 0.7.8 (Python, hors production).

**Spec:** `docs/superpowers/specs/2026-12-05-jalon-1-2-preflop-hu-design.md` (« spec § n » ; elle prime sur ce plan). Contexte : `docs/research/rapport-recherche-solveur-poker.md`.

## Global Constraints

- Travail autonome (consigne du 2026-12-05, `etat.md`) : aucune validation attendue ; tout écart = choix le plus simple, consigné dans `docs/contexte/decisions.md` (date, raison).
- **Aucun calcul long ici** : construction de l'abstraction, R2, R4 réel et campagne des 46 profondeurs sont préparés (commandes, scripts, `docs/calculs-mac.md`) et lancés plus tard depuis le Mac. Les mesures de quelques minutes (R1 « à blanc », différentiel pokerkit 10⁵, tests longs) peuvent tourner dans la session cloud, machine précisée. Le VPS ne pré-calcule jamais ; aucun redéploiement.
- Valeurs de contrôle de la spec § 13 : jamais modifiées (valeur ni tolérance). Une valeur qui paraît fausse : arrêt et démonstration écrite dans `etat.md` (« bloqué »).
- Jetons `u32` ; montants en bb `f64`. Identifiants en anglais, textes visibles en français mot pour mot depuis la spec § 9.6, § 11. Nombres au format français (virgule, U+202F, U+2212).
- `engine` : tout le neuf derrière la feature `solver` ; `cargo build -p engine --no-default-features` doit compiler (wasm inchangé).
- Chaque commit : `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, tests verts ; types TS régénérés (`scripts/gen-types.sh`) si un type sérialisé change ; documentation (`etat.md`, `decisions.md`, `architecture.md`, `pieges.md`, CLAUDE.md) dans le même commit ; staging par chemin explicite ; messages `feat(engine|server|web|worker): …`, `chore(…)`, `test(…)`.
- Tests lourds : `#[cfg_attr(debug_assertions, ignore = "release")]` (exécutés par l'étape release de la CI) ; tests longs (minutes) : `#[ignore = "long"]`, appelant les fonctions de `engine::selftest` que le job `selftest` exécute aussi.
- Dossier de données de l'ouvrier : `~/poker-solver-data/` (`abstraction/`, `checkpoints/<clé du job>/`, `solutions/`). Rien de tout cela dans git.
- Push : `origin/main` à la fin de chaque tâche relue ; refusé → branche `claude/kind-keller-q5k1t0`, et le dire.

## Décisions de conception fixées par ce plan (consignées dans `decisions.md` à la tâche 1)

1. **Abstraction de développement `trivial`** (1 bucket par street après le flop) : sert aux tests, à la CI, aux bouts en bout et aux mesures « à blanc » ; jamais en production. `solver_key = "{SOLVER_VERSION}-{abstraction_id}-{tree_hash}"` avec `SOLVER_VERSION = "pf1"`, `abstraction_id` = 16 premiers hex du SHA-256 des tables (ou `trivial`), `tree_hash` = 8 premiers hex du SHA-256 du JSON de la `TreeConfig`. L'identifiant attendu des tables est dans `crates/engine/data/abstraction.json` (`{"id": "unbuilt", "flop": 1024, "turn": 256, "river": 256, …}`) jusqu'au premier `worker abstraction build` sur le Mac ; `SOLVER_ABSTRACTION=trivial` (serveur) et `--abstraction trivial` (ouvrier) le remplacent en développement.
2. **EV des actions d'une solution** : valeurs de continuation `CV[entrée][i][j]` (gain de la SB en entrant au flop par l'entrée `e`, classes `i`, `j`) estimées par parties simulées sous la stratégie moyenne (`eval_samples` tirages), puis évaluation exacte de l'arbre préflop (169 × 169, poids de retrait, équité exacte pour les tapis, gains de passe) : même structure que le tapis/passe du jalon 1.1, exacte quand l'arbre n'a pas de flop.
3. **MCCFR** : tables `f32` dans des `AtomicU32` (courses tolérées, sans `unsafe`), pondération linéaire (incréments × `t`), générateur xoshiro256** écrit à la main (état sérialisable pour les points de contrôle).
4. **`postflop-solver`** copié dans `crates/postflop-solver/`, exclu du workspace (`exclude`), sans la feature `bincode` (incompatible avec bincode 2.0 final), trois lignes de `src/action_tree.rs` corrigées (déréférencement explicite, lint `dangerous_implicit_autorefs` refusé par défaut depuis Rust 1.89) ; patch décrit dans `crates/postflop-solver/PATCHES.md`. Seul `worker` en dépend. Licence du dépôt : fichier `LICENSE` AGPL-3.0 (spec § 16, point 4).
5. **Téléversement hors job** : `PUT /api/worker/solutions/{sha256}` accepte un fichier sans job (manifeste tiré de l'en-tête de la solution) ; c'est ce que fait `worker push-mirror`, et c'est ainsi que les bouts en bout alimentent la bibliothèque.
6. **CI** : deux passes de tests (`cargo test --workspace` en debug, `cargo test --workspace --release`).

## Review Focus

1. **Relances tapées hors arbre** : min-click sous la plus petite taille (A = call), relance entre la plus grande taille et le tapis, « relance » qui couvre le tapis effectif avec des tapis inégaux (= tapis), relance de la SB après un limp-relance. Attendu : traduction déterministe, jamais de panique, « Situation préflop hors de l'arbre. » en dernier recours. → tâche 9.
2. **Bords de profondeur** : S = 5 et 150 exactement, S entre deux profondeurs calculées avec des trous dans la bibliothèque, S < 5 sur un nœud autre que `SbOpen`/`BbVsJam`, tapis effectif à 3 joueurs (deux blindes seulement). → tâches 8 et 9.
3. **Ouvrier en retard** : heartbeat ou `complete` d'un ouvrier dont le bail a expiré et dont le job a été repris par un autre ; téléversement interrompu (fichier partiel) puis rejoué. Attendu : `cancel` au heartbeat, `409` au `complete`, aucun fichier partiel visible, aucune ligne en double. → tâches 10 et 12.
4. **Changement de structure entre profondeurs** (ouverture à 3 bb dès 15 bb, 3-bet dès 20, 4-bet et sur-relance dès 30, règle des 40 %) : jamais d'interpolation à travers. → tâches 6 et 8.
5. **Ré-analyse concurrente** : une main modifiée pendant la ré-analyse de fond ; brouillons ignorés ; état des sessions intact. Attendu : la dernière écriture est l'analyse de la version courante de la main. → tâche 11.

---

### Task 1: Évaluateur 7 cartes, équités (étages 1 et 2), socle du jalon

**Files:**
- Create: `crates/engine/src/eval.rs`, `crates/engine/src/selftest.rs`, `LICENSE` (texte AGPL-3.0, copié du `LICENSE` de `postflop-solver`)
- Modify: `crates/engine/src/lib.rs`, `crates/engine/src/equity.rs`, `.github/workflows/ci.yml` (étape `cargo test --workspace --release`)
- Modify: `docs/contexte/decisions.md` (les six décisions ci-dessus), `docs/superpowers/specs/2026-12-05-jalon-1-2-preflop-hu-design.md` § 12 (machine : Mac par le prompt de fin, cloud pour les mesures de quelques minutes)

**Interfaces:**
- Produces (`engine::eval`, feature `solver`) :

```rust
pub type HandRank = u32;                       // plus grand = meilleur ; égalité = partage
pub enum Category { HighCard, Pair, TwoPair, Trips, Straight, Flush, FullHouse, Quads, StraightFlush }
pub fn card_mask(cards: &[Card]) -> u64;       // bit `card.0`
pub fn eval_mask(mask: u64) -> HandRank;       // 5 à 7 bits posés
pub fn eval(cards: &[Card]) -> HandRank;       // 5 à 7 cartes
pub fn category(r: HandRank) -> Category;
```
- Produces (`engine::equity`) : `pub fn matchup_counts(a: [Card; 2], b: [Card; 2]) -> (u32, u32, u32)` (victoires de a, égalités, victoires de b, sur les 1 712 304 boards) ; `pub fn class_matchup_equity(i: usize, j: usize) -> f64` (énumération, combos sans carte commune pondérés également) ; `pub fn equity_vs_uniform(i: usize) -> f64` (table + `removal_weights`).
- Produces (`engine::selftest`) : `pub struct Check { pub name: String, pub ok: bool, pub detail: String }` ; `pub fn seven_card_categories() -> Check` (long).

Écrire l'évaluateur à la main (pas de copie) : rangs par masques de 13 bits (couleurs, quintes par table de 8 192 entrées, comptes de rangs). Cible de vitesse : ≥ 20 millions d'`eval_mask` 7 cartes par seconde sur un fil, en release (test `#[ignore]` `eval_timing`, sortie consignée dans `etat.md`).

- [ ] **Step 1 : tests qui échouent** (`eval.rs`, valeurs de la spec § 13.1) :

```rust
#[test]
fn five_card_categories() {   // énumération des C(52,5)
    let expected = [1_302_540, 1_098_240, 123_552, 54_912, 10_200, 5_108, 3_744, 624, 40];
    assert_eq!(count_categories(5), expected);  // total 2 598 960
}
#[test] #[ignore = "long"]
fn seven_card_categories() { assert!(selftest::seven_card_categories().ok); }
// attendu : 23 294 460 ; 58 627 800 ; 31 433 400 ; 6 461 620 ; 6 180 020 ; 4 047 644 ; 3 473 184 ; 224 848 ; 41 584 ; total 133 784 560
```

Propriété proptest `rank_is_suit_invariant` : 7 cartes au hasard et une permutation des 4 couleurs donnent le même rang. Tests d'ordre : quinte flush royale > carré ; roue A-2-3-4-5 < 2-3-4-5-6 ; kicker décisif ; égalité de deux mains identiques au board.

Étage 2 (`equity.rs`, `#[cfg_attr(debug_assertions, ignore = "release")]` pour les énumérations) :

| Test | Attendu (tolérance) |
|---|---|
| `aa_vs_kk_two_shared_suits` | `matchup_counts(AsAh, KsKh) == (1_410_336, 9_308, 292_660)` |
| `aa_vs_kk_one_shared_suit` | `(AsAh, KsKd) == (1_399_204, 7_923, 305_177)` |
| `aa_vs_kk_no_shared_suit` | `(AsAh, KdKc) == (1_388_072, 6_538, 317_694)` |
| `enumeration_matches_exact_txt` | `class_matchup_equity(AKs, 22)` = 0,4989332 ; `(K9s, AA)` = 0,1727304 (1e-6) |
| `equity_vs_uniform_values` | AA 0,852037 ; KK 0,823957 ; AKs 0,670446 ; 72o 0,345836 (1e-6, soit 1e-4 point) |

- [ ] **Step 2 : vérifier l'échec.** `cargo test -p engine eval` : erreurs de compilation.
- [ ] **Step 3 : implémenter** `eval.rs`, les trois fonctions d'équité, `selftest::seven_card_categories` (énumération des C(52,7) par masques, fils `std::thread::scope`).
- [ ] **Step 4 : vérifier.** `cargo test -p engine --release eval equity` vert ; `cargo test -p engine --release -- --ignored seven_card eval_timing --nocapture` vert, mesure notée ; clippy, fmt, `cargo build -p engine --no-default-features`.
- [ ] **Step 5 : commit** `feat(engine): 7-card evaluator, equity checks, milestone 1.2 groundwork` (avec `LICENSE`, CI, décisions, spec § 12).

---

### Task 2: Indexeur d'isomorphisme (étage 1)

**Files:** Create `crates/engine/src/iso.rs` ; Modify `lib.rs`, `selftest.rs`.

**Interfaces:**
- Produces (`engine::iso`) :

```rust
pub struct Indexer { /* tours [2, board_len] */ }
impl Indexer {
    pub fn new(board_len: usize) -> Indexer;            // 0, 3, 4 ou 5
    pub fn size(&self) -> u32;                           // 169 / 1 286 792 / 13 960 050 / 123 156 254
    pub fn index(&self, hole: [Card; 2], board: &[Card]) -> u32;   // board non ordonné
    pub fn unindex(&self, idx: u32) -> ([Card; 2], Vec<Card>);     // représentant canonique
}
pub fn flop_indexer() -> &'static Indexer; pub fn turn_indexer() -> &'static Indexer; pub fn river_indexer() -> &'static Indexer; // OnceLock
```
- Produces (`selftest`) : `pub fn indexer_exhaustive(board_len: usize) -> Check` (énumère toutes les (main, board), vérifie que chaque indice est atteint et que `index(unindex(i)) == i`).

Algorithme de Waugh (2013) à deux tours (main, board) : configurations de couleurs triées, indices colexicographiques par couleur. Invariant : `index` ne dépend que de la classe d'isomorphisme ; `index(preflop)` = rang interne, pas `class_index` (pas de correspondance exigée).

- [ ] **Step 1 : tests qui échouent.** `sizes` (les quatre tailles de la spec § 13.1, égalité exacte) ; `preflop_exhaustive` (1 326 mains → 169 indices, aller-retour) ; `flop_exhaustive` (`#[cfg_attr(debug_assertions, ignore)]`, appelle `selftest::indexer_exhaustive(3)`) ; proptest `round_trip_and_suit_invariance` (main + board de 3, 4, 5 cartes : `index(unindex(index(x))) == index(x)` et invariance par permutation des couleurs et par ordre du board) ; `#[ignore = "long"]` `turn_exhaustive`, `river_exhaustive`.
- [ ] **Step 2 : échec constaté.** **Step 3 : implémenter.** **Step 4 :** `cargo test -p engine --release iso` vert ; tests longs lancés ici une fois (`--ignored turn_exhaustive river_exhaustive`), durées notées dans `etat.md`.
- [ ] **Step 5 : commit** `feat(engine): hand isomorphism indexer`.

---

### Task 3: Abstraction en buckets

**Files:** Create `crates/engine/src/abstraction.rs` (et sous-modules si > 600 lignes : `abstraction/{ehs,kmeans,tables}.rs`), `crates/engine/data/abstraction.json` ; Modify `lib.rs`, `crates/engine/Cargo.toml` (`sha2`).

**Interfaces:**
- Consumes : `eval_mask`, `Indexer`.
- Produces :

```rust
pub trait Bucketer: Send + Sync {
    fn id(&self) -> &str;                                   // "trivial" ou 16 hex
    fn n_buckets(&self, street: Street) -> u16;            // Flop, Turn, River ; Preflop = 169
    fn bucket(&self, street: Street, hole: [Card; 2], board: &[Card]) -> u16;
}
pub struct TrivialAbstraction;                              // 1 bucket postflop
pub struct TableAbstraction { /* flop: Vec<u16>, turn: Vec<u8>, river: Vec<u8> */ }
impl TableAbstraction { pub fn load(dir: &Path) -> io::Result<Self>; }   // vérifie le manifeste et le hash
pub struct AbstractionConfig { pub flop: u16, pub turn: u16, pub river: u16, pub bins: usize, pub seed: u64, pub kmeans_iters: usize }
impl AbstractionConfig { pub fn expected() -> AbstractionConfig; pub fn expected_id() -> &'static str; } // lit data/abstraction.json (include_str!)
pub fn river_ehs(hole: [Card; 2], board: &[Card; 5]) -> f32;          // référence : 990 mains adverses
pub fn river_ehs_board(board: &[Card; 5]) -> Vec<([Card; 2], f32)>;  // les 1 081 mains, tri + comptes par carte (rapide)
pub fn ehs_histogram(hole: [Card; 2], board: &[Card], river_ehs: &dyn Fn(u32) -> f32, bins: usize) -> Vec<f32>; // board de 3 ou 4 cartes
pub fn kmeans_cdf(points: &[f32], dim: usize, k: usize, iters: usize, seed: u64, threads: usize) -> (Vec<u16>, Vec<f32>); // L2 entre fonctions de répartition, k-means++ graine fixée
pub struct BuildProgress { pub stage: String, pub done: u64, pub total: u64 }
pub fn build(cfg: &AbstractionConfig, out: &Path, threads: usize, progress: &dyn Fn(&BuildProgress)) -> io::Result<String>; // renvoie l'id
pub fn estimate_build_seconds(cfg: &AbstractionConfig, threads: usize) -> f64; // mesure un échantillon, extrapole
```

Fichiers : `river.bin` (EHS river → quantiles de même masse, u8 par indice canonique), `turn.bin` (u8), `flop.bin` (u16 LE), `manifest.json` (config, SHA-256 de chaque fichier, `id`). `id` = 16 premiers hex de SHA-256(sha_flop ‖ sha_turn ‖ sha_river). Pipeline : EHS river par board canonique (`river_ehs_board`), table temporaire `river_ehs.bin` (f32 ou u16 quantifié) → quantiles ; turn : histogramme 50 cases de l'EHS river sur les 46 rivers, k-means ; flop : histogramme sur les 1 081 couples turn/river, k-means. Masse des quantiles et k-means pondérés par le nombre de (main, board) bruts de chaque indice canonique.

- [ ] **Step 1 : tests qui échouent.** `royal_flush_ehs_is_one` (`river_ehs(AhKh, QhJhTh2c3d) == 1.0` exactement, spec § 13.2) ; `board_batch_matches_reference` (5 boards aléatoires graine fixée : `river_ehs_board` = `river_ehs` à 1e-6 pour chaque main) ; `kmeans_separates_synthetic` (3 groupes de fonctions de répartition bien séparés → 3 étiquettes, déterministe à graine fixée) ; `trivial_is_single_bucket` ; `table_round_trip` (tables minuscules écrites puis relues par `load`, hash vérifié, fichier altéré → erreur) ; `expected_config` (`expected()` = 1 024 / 256 / 256, 50 cases ; `expected_id() == "unbuilt"`).
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p engine --release abstraction` vert. Lancer `estimate_build_seconds` ici (test `#[ignore]` `abstraction_estimate --nocapture`) et noter l'estimation (machine cloud) dans `etat.md` — **ne pas lancer `build`**.
- [ ] **Step 5 : commit** `feat(engine): bucket abstraction (EHS, k-means, tables)`.

---

### Task 4: Noyau CFR et jeux jouets (étages 3 et 4 (a))

**Files:** Create `crates/engine/src/cfr/{mod.rs,game.rs,full.rs,br.rs,rng.rs}`, `crates/engine/src/games/{mod.rs,kuhn.rs,leduc.rs,river_toy.rs}` ; Modify `lib.rs`.

**Interfaces:**

```rust
pub enum NodeType { Terminal, Chance, Player(usize) }
pub trait Game: Sync {
    type State: Clone + Send;
    fn num_players(&self) -> usize;                        // 2 ou 3
    fn root(&self) -> Self::State;
    fn node_type(&self, s: &Self::State) -> NodeType;
    fn payoff(&self, s: &Self::State, seat: usize) -> f64; // terminal
    fn chance_outcomes(&self, s: &Self::State) -> Vec<(Self::State, f64)>; // parcours complet
    fn sample_chance(&self, s: &Self::State, rng: &mut Rng) -> Self::State;
    fn num_actions(&self, s: &Self::State) -> usize;
    fn next(&self, s: &Self::State, action: usize) -> Self::State;
    fn infoset(&self, s: &Self::State) -> usize;           // indice dense
    fn layout(&self) -> &InfosetLayout;
}
pub struct InfosetLayout { pub n_actions: Vec<u8>, pub offsets: Vec<u64> } // offsets[i] = début des actions de l'ensemble i
pub struct Strategy { pub probs: Vec<f64> }                 // indexée comme les tables
pub enum Variant { Vanilla, CfrPlus, Dcfr { alpha: f64, beta: f64, gamma: f64 } }
pub fn solve_full<G: Game>(g: &G, v: Variant, iterations: u64) -> Strategy;   // stratégie moyenne, tables f64
pub fn expected_values<G: Game>(g: &G, s: &Strategy) -> Vec<f64>;
pub fn best_response_value<G: Game>(g: &G, s: &Strategy, seat: usize) -> f64;
pub fn exploitability<G: Game>(g: &G, s: &Strategy) -> f64;            // 2 sièges : (BR₀ + BR₁) / 2
pub fn deviation_gains<G: Game>(g: &G, s: &Strategy) -> Vec<f64>;      // BR_i − u_i par siège
pub struct Rng { pub state: [u64; 4] }                       // xoshiro256**, Serialize ; Rng::seeded(u64)
pub struct Kuhn { players: usize }  // Kuhn::new(2) : 3 cartes ; Kuhn::new(3) : 4 cartes ; ante 1, mise 1
pub struct Leduc;                    // 6 cartes, ante 1, mises 2 puis 4, 2 relances au plus par tour
pub struct RiverToy { pub bet: f64 } // spec § 13.4
```

DCFR par défaut : α = 1,5, β = 0, γ = 2. CFR+ : regrets planchers à 0, moyenne pondérée par `t`, mises à jour alternées. Meilleure réponse : énumération des histoires avec la portée des autres sièges, choix par ensemble d'information (rappel parfait), mémoïsé.

- [ ] **Step 1 : tests qui échouent** (valeurs de la spec § 13.3 et § 13.4, jamais modifiées) :

| Test | Algorithme | Assertions |
|---|---|---|
| `kuhn2_cfr_plus` | CFR+, 10 000 itérations | `|u₁ + 1/18| ≤ 1e-3` ; `exploitability < 1e-3` |
| `kuhn3_cfr` | Vanilla, 100 000 itérations | `|u₂ + 1/48| ≤ 1e-3` ; `u₁ ∈ [−1/32 − 1e-3, −1/48 + 1e-3]` ; `u₃ ∈ [1/24 − 1e-3, 5/96 + 1e-3]` ; chaque `deviation_gains < 1e-3` |
| `leduc_dcfr` | DCFR, 2 000 itérations (plus si nécessaire, jamais la tolérance) | `|u₁ + 0.085606424078| ≤ 1e-3` ; `exploitability < 1e-3` |
| `river_toy_dcfr` | DCFR, b ∈ {0,33 ; 0,5 ; 1 ; 2} | part de bluff des mains sans valeur et call de la SB = tableau § 13.4 à ± 0,01 ; exploitabilité ≤ 1e-4 (0,01 % du pot de 1) |
| `rng_is_reproducible` | — | deux `Rng::seeded(7)` donnent la même suite ; état sérialisé puis relu → même suite |

Les tests longs en debug portent `#[cfg_attr(debug_assertions, ignore = "release")]`.
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p engine --release cfr games` vert.
- [ ] **Step 5 : commit** `feat(engine): generic CFR core, Kuhn, Leduc, analytic river`.

---

### Task 5: MCCFR à échantillonnage externe, parallélisme, points de contrôle

**Files:** Create `crates/engine/src/cfr/{mccfr.rs,tables.rs,checkpoint.rs}`.

**Interfaces:**

```rust
pub struct AtomicTables { pub regrets: Vec<AtomicU32>, pub strategy_sum: Vec<AtomicU32> } // f32 en bits
impl AtomicTables { pub fn new(layout: &InfosetLayout) -> Self; pub fn average(&self, layout: &InfosetLayout) -> Strategy; pub fn memory_bytes(layout: &InfosetLayout) -> u64; }
pub struct MccfrOptions { pub threads: usize, pub seed: u64, pub linear: bool }
pub struct Mccfr<'g, G: Game> { /* jeu, tables, itération, Rng par fil */ }
impl<'g, G: Game> Mccfr<'g, G> {
    pub fn new(game: &'g G, opts: MccfrOptions) -> Self;
    pub fn run(&mut self, iterations: u64, stop: &AtomicBool);        // s'arrête au plus tard à la fin de l'itération en cours si `stop`
    pub fn iteration(&self) -> u64;
    pub fn tables(&self) -> &AtomicTables;
    pub fn save_checkpoint(&self, path: &Path) -> io::Result<()>;      // tmp + rename, contient itération, états Rng, tables
    pub fn load_checkpoint(game: &'g G, opts: MccfrOptions, path: &Path) -> io::Result<Self>;
}
```

Une itération = un traverseur par siège (cycle), échantillonnage externe : tous ses coups explorés, un coup tiré pour les autres sièges et pour le hasard ; somme de stratégie mise à jour aux nœuds des autres sièges. `linear` : incréments de regret et de somme × `t`. Fils : `std::thread::scope`, Rng du fil `i` = `seeded(seed + i)`, itérations réparties.

- [ ] **Step 1 : tests qui échouent.** `kuhn2_mccfr` (10⁶ itérations, 1 fil, graine fixée : `|u₁ + 1/18| ≤ 1e-3`, exploitabilité < 5e-3) ; `kuhn3_mccfr` (10⁶ : `|u₂ + 1/48| ≤ 2e-3`, chaque gain de déviation < 1e-2) ; `deterministic_single_thread` (deux exécutions même graine : tables identiques bit à bit) ; `checkpoint_resume_is_bit_identical` (Leduc, 1 fil : 20 000 itérations d'un coup contre 10 000 + point de contrôle + reprise par `load_checkpoint` + 10 000 → tables identiques bit à bit) ; `multithread_converges` (Kuhn 2, 4 fils, exploitabilité < 1e-2) ; `stop_flag` (drapeau levé → `run` rend la main, itération cohérente).
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p engine --release mccfr` vert.
- [ ] **Step 5 : commit** `feat(engine): external-sampling MCCFR, threads, checkpoints`.

---

### Task 6: Arbre préflop HU et postflop abstrait

**Files:** Create `crates/engine/src/preflop/{mod.rs,tree.rs}`.

**Interfaces:**

```rust
pub const SOLVER_VERSION: &str = "pf1";
pub const DEPTHS: [f64; 46];   // 5..=25 pas 1 ; 27,5..=50 pas 2,5 ; 55..=100 pas 5 ; 110..=150 pas 10
pub struct SizeRule { pub value: f64, pub min_depth: f64 }      // total en bb (ouvertures, iso) ou multiplicateur (3-bet, 4-bet, sur-iso)
pub struct PostflopConfig { pub bet_fracs: Vec<f64>, pub raise_mult: f64, pub jam_above_frac_of_stack: f64, pub max_raises: u8 }
pub struct TreeConfig {
    pub allow_limp: bool, pub sb_opens: Vec<SizeRule>, pub bb_iso: Vec<SizeRule>, pub sb_reiso_mult: Vec<SizeRule>,
    pub bb_3bet_mult: Vec<SizeRule>, pub sb_4bet_mult: Vec<SizeRule>, pub max_raise_frac: f64, pub postflop: PostflopConfig,
}
impl TreeConfig {
    pub fn v1() -> TreeConfig;        // spec § 5.2 et § 5.4 : opens 2 (0) et 3 (15) ; iso 3,5 ; sur-iso ×3 (30) ; 3-bet ×3,5 (20) ; 4-bet ×2,3 (30) ; 40 % ; 50 %/100 %, ×3, 2/3, 3
    pub fn jam_fold() -> TreeConfig;  // SB : passer, tapis ; BB : passer, payer
    pub fn gtow_10bb() -> TreeConfig; // spec § 13.6 : SB {passer, limp, tapis} ; BB {check, 2,5, 4, tapis} ; SB {passer, payer, tapis}
    pub fn hash(&self) -> String;     // 8 hex
}
pub enum PfAction { Fold, Check, Call, Limp, Raise(f64), Jam }   // id() : "fold" "check" "call" "limp" "raise:2" "raise:16.1" "jam"
pub fn raise_id(total_bb: f64) -> String;                       // deux décimales au plus, point décimal
pub enum Seat { Sb, Bb }
pub enum PfNode {
    Decision { kind: NodeKind, actor: Seat, path: String, actions: Vec<PfAction>, children: Vec<usize> },
    Fold { winner: Seat, sb_gain: f64 }, AllIn { pot_each: f64 }, Flop { entry: usize, pot_each: f64 },
}
pub enum PostNode { Decision { street: Street, actor: Seat, n_actions: u8, children: Vec<u32> }, Fold { sb_gain: f64 }, Showdown { pot_each: f64 }, NextStreet { child: u32 } }
pub struct PreflopTree { pub depth_bb: f64, pub nodes: Vec<PfNode>, pub entries: Vec<PostflopTree> }
pub struct PostflopTree { pub nodes: Vec<PostNode>, pub pot_each: f64, pub stack_left: f64 }
impl PreflopTree {
    pub fn build(depth_bb: f64, cfg: &TreeConfig) -> PreflopTree;
    pub fn node_by_path(&self, path: &str) -> Option<usize>;
    pub fn decision_count(&self, street: Street) -> u64;
    pub fn memory_bytes(&self, buckets: [u16; 3]) -> u64;   // tables MCCFR (regrets + sommes, f32) ; base de min_ram_mb
}
```

`NodeKind` (existant dans `analysis.rs`) gagne `BbVsLimp`, `SbVsIso`, `BbVsLimpReraise`, `BbVsOpen`, `SbVs3bet`, `BbVs4bet`, `VsJam` (types TS régénérés). Règles : relance dimensionnée dont le total dépasse `0,4 × S` retirée ; total ≥ `S` = tapis (sans doublon) ; gains en bb par rapport au début de la main ; postflop : BB parle d'abord ; mise ou relance qui engagerait plus des 2/3 du tapis restant = tapis ; une relance ×3 par street puis tapis ; trois mises ou relances au plus ; tapis payé au postflop = abattage après les cartes restantes.

- [ ] **Step 1 : tests qui échouent.**

| Test | Assertions |
|---|---|
| `depths_grid` | 46 valeurs, `DEPTHS[0] == 5.0`, `DEPTHS[20] == 25.0`, `DEPTHS[21] == 27.5`, `DEPTHS[45] == 150.0` |
| `sb_open_actions` | S = 10 : `fold limp raise:2 jam` ; S = 15 : `fold limp raise:2 raise:3 jam` ; S = 5 : `fold limp raise:2 jam` (2 = 0,4 × 5 : gardée, seule une taille qui *dépasse* 40 % est retirée) ; `BbVsLimp` à 5 bb : `check jam` (3,5 > 2) |
| `thresholds_and_forty_percent` | S = 20 : `BbVsOpen` après `raise:2` = `fold call raise:7 jam` ; S = 19 : `fold call jam` ; S = 30 : `SbVs3bet` après `raise:2/raise:7` = `fold call jam` (16,1 > 12) ; S = 50 : `fold call raise:16.1 jam` ; S = 30 : `SbVsIso` après `limp/raise:3.5` = `fold call raise:10.5 jam` |
| `terminal_gains` | passe de la SB en `SbOpen` : −0,5 exactement ; passe de la BB face à `raise:2` : SB +1 exactement ; `AllIn` : `pot_each == S` |
| `paths_and_kinds` | `node_by_path("")` = `SbOpen` ; `"limp"` = `BbVsLimp` ; `"jam"` = `BbVsJam` ; `"limp/jam"` = `VsJam` ; `"raise:2/raise:7/raise:16.1"` à 50 bb = `BbVs4bet` |
| `postflop_rules` | pot limpé à 10 bb (pot 2, tapis restants 9) : actions de la BB au flop = `check`, mise 1, mise 2, tapis ; à 5 bb (tapis restants 4) : la mise de 100 % (2 ≤ 2/3 × 4) reste, une relance ×3 sur une mise de 1 (total 3 > 2/3 × 4) devient le tapis ; jamais plus de 3 mises ou relances par street |
| `jam_fold_tree` | `TreeConfig::jam_fold()` à 10 bb : 2 nœuds de décision, aucune entrée de flop |
| `gtow_tree` | `TreeConfig::gtow_10bb()` à 10 bb : `SbOpen` = `fold limp jam` ; `BbVsLimp` = `check raise:2.5 raise:4 jam` ; `SbVsIso` = `fold call jam` |
| `memory_estimate_monotone` | `memory_bytes` croît avec S (5, 20, 150) avec 1 024/256/256 ; valeurs imprimées (`--nocapture`) et notées dans `etat.md` |

- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p engine preflop::tree` vert.
- [ ] **Step 5 : commit** `feat(engine): HU preflop tree and abstract postflop tree`.

---

### Task 7: Jeu préflop abstrait, solveur, évaluation et stabilité

**Files:** Create `crates/engine/src/preflop/{game.rs,solve.rs,evaluate.rs}`.

**Interfaces:**
- Consumes : `Game`, `Mccfr`, `PreflopTree`, `Bucketer`, `equity`, `eval_mask`, `removal_weights`.

```rust
pub struct PreflopGame { pub tree: PreflopTree, pub abstraction: Arc<dyn Bucketer> } // impl Game ; état = { donne: Arc<Deal>, nœud }
pub struct Deal { pub hole: [[Card; 2]; 2], pub board: [Card; 5], pub class: [usize; 2], pub buckets: [[u16; 3]; 2], pub sb_wins: i8 } // sièges 0 = SB, 1 = BB
pub struct Evaluation { pub nodes: Vec<NodeEval> }
pub struct NodeEval { pub path: String, pub kind: NodeKind, pub actor: Seat, pub actions: Vec<String>, pub freq: Vec<f32>, pub ev: Vec<f32>, pub reach: [Vec<f32>; 2] } // freq, ev : [classe × action] ; reach : [169]
pub fn evaluate(game: &PreflopGame, avg: &Strategy, samples: u64, seed: u64, threads: usize) -> Evaluation; // décision 2 du plan
pub struct Stability { pub ev_bb: f64, pub freq_pts: f64 }
pub fn stability(a: &Evaluation, b: &Evaluation) -> Stability;  // max sur SbOpen, BbVsLimp, BbVsOpen, 169 classes, toutes actions
pub struct SolveSpec { pub depth_bb: f64, pub tree: TreeConfig, pub seed: u64, pub threads: usize, pub first_check: u64, pub max_iterations: u64, pub max_seconds: f64, pub stop: Stability, pub eval_samples: u64, pub checkpoint_every_s: f64 }
pub struct SolveProgress { pub iterations: u64, pub stability: Option<Stability>, pub eta_s: Option<f64> }
pub fn solve_preflop(spec: &SolveSpec, abstraction: Arc<dyn Bucketer>, checkpoint_dir: Option<&Path>, stop: &AtomicBool,
                     progress: &mut dyn FnMut(&SolveProgress)) -> Result<(Evaluation, SolveStats), SolveError>; // reprend un point de contrôle compatible
pub struct SolveStats { pub iterations: u64, pub duration_s: f64, pub stability: Stability, pub stopped: bool }
```

Points de mesure à `first_check × 2^k` itérations ; arrêt quand `stability ≤ stop` (cible de départ 0,02 bb et 1 point, spec § 7.4), ou plafonds. Le tapis payé au préflop vaut `S × (2E − 1)` (table de classes), l'abattage postflop l'évaluation exacte des 7 cartes tirées ; le joueur ne connaît au postflop que son bucket de la street courante. EV d'une action pour une classe : poids `W[c][j] × reach_adv(j)`, poids uniformes `W` si la portée adverse est nulle.

- [ ] **Step 1 : tests qui échouent.**

| Test | Assertions (spec § 13.3 et § 13.6, jamais modifiées) |
|---|---|
| `jam_fold_tree_matches_exact_s5` (`#[cfg_attr(debug_assertions, ignore = "release")]`) | `jam_fold`, S = 5, MCCFR 10⁷ itérations, 1 fil, graine fixée : valeur SB +0,05620 ± 0,001 bb ; part de tapis 71,48 % ± 1 point ; part de call 62,07 % ± 1 point (parts pondérées par les combos sur 1 326, comme le jalon 1.1) |
| `jam_fold_tree_matches_exact_s10` (idem) | −0,04537 ; 58,28 % ; 37,38 % |
| `terminal_payoffs` | sur `jam_fold` et `v1` : passe SB en `SbOpen` −0,5 ; passe BB face à une relance −1 ; tapis payé `S(2E − 1)` pour AA contre KK |
| `strategies_are_distributions` | `v1` à 10 bb, abstraction triviale, 10⁵ itérations : à chaque nœud et chaque classe, fréquences ≥ 0 et somme à 1e-6 |
| `deterministic_and_resumable` | `v1` à 8 bb, triviale, 1 fil : même graine → `Evaluation` identique ; arrêt au point de contrôle puis reprise → identique bit à bit à un calcul d'un trait |
| `postflop_info_is_current_bucket_only` | deux donnes ne différant que par la classe préflop et le bucket du flop ont le même ensemble d'information à la turn |
| `stability_metric` | deux `Evaluation` construites à la main : écart d'EV 0,03 sur `BbVsLimp` → `ev_bb == 0.03` ; écart sur `SbVs3bet` ignoré |

- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p engine --release preflop` vert. Mesure « à blanc » : `v1` à 5, 10, 20 bb, abstraction triviale, 1/2/4 fils, itérations par seconde (test `#[ignore]` `r4_dry --nocapture`), notée dans `etat.md` (machine cloud).
- [ ] **Step 5 : commit** `feat(engine): abstract preflop game, MCCFR solve, evaluation and stability`.

---

### Task 8: Format des solutions et bibliothèque (lecture, interpolation, traduction)

**Files:** Create `crates/engine/src/preflop/{solution.rs,library.rs}` ; Modify `crates/engine/Cargo.toml` (`zstd`, `serde_json` en dépendance).

**Interfaces:**

```rust
pub struct SolutionHeader { pub format: u32, pub solver_key: String, pub depth_bb: f64, pub sb_post_bb: f64, pub tree: TreeConfig, pub iterations: u64,
                            pub duration_s: f64, pub stability: Stability, pub worker: String, pub abstraction_id: String, pub seed: u64 }
pub struct PreflopSolution { pub header: SolutionHeader, pub nodes: Vec<NodeEval> }
impl PreflopSolution {
    pub fn encode(&self) -> Vec<u8>;            // zstd( "PFSOL1\n" + u32 LE longueur + JSON (en-tête + méta des nœuds) + tableaux f32 LE )
    pub fn decode(bytes: &[u8]) -> Result<Self, SolutionError>;
    pub fn uniform(depth_bb: f64, tree: &TreeConfig, solver_key: &str) -> Self;  // fréquences uniformes, EV = 0 : tests et développement
}
pub fn solver_key(abstraction_id: &str, tree: &TreeConfig) -> String;          // "pf1-{id}-{tree_hash}"
pub fn sha256_hex(bytes: &[u8]) -> String;
pub struct Library { /* BTreeMap<profondeur × 100, Arc<PreflopSolution>> */ }
impl Library {
    pub fn new(solutions: Vec<Arc<PreflopSolution>>) -> Library;   // la plus récente par profondeur
    pub fn depths(&self) -> Vec<f64>;
    pub fn node(&self, stack_bb: f64, path: &str) -> Option<LibNode>;
}
pub struct LibNode { pub kind: NodeKind, pub actor: Seat, pub actions: Vec<String>, pub freq: Vec<f64>, pub ev: Vec<f64>, pub reach: [Vec<f64>; 2],
                     pub depths: (f64, Option<f64>), pub interpolated: bool, pub stability_bb: f64 }
pub fn pseudo_harmonic(x: f64, a: f64, b: f64) -> f64;   // poids vers A, spec § 9.3
```

`Library::node` : `S` égal à une profondeur → lecture directe ; `d1 < S < d2` consécutives calculées, nœud présent dans les deux avec les mêmes actions → interpolation linéaire en `S` de `ev`, `freq`, `reach` ; sinon profondeur la plus proche (égalité → la plus petite), `interpolated = false` ; `S` hors de `[min, max]` calculés → `None`.

- [ ] **Step 1 : tests qui échouent.** `encode_decode_round_trip` (bit à bit ; taille < 1 Mo pour `uniform(150, v1)` ; octets altérés → erreur) ; `pseudo_harmonic_values` (x = 0,2, A = 0, B = 0,25 → 1/6 à 1e-12 ; x = A → 1 ; x = B → 0) ; `interpolates_between_depths` (bibliothèque factice 13 et 14 bb, EV d'une case 1,0 et 2,0 → 1,4 à 13,4 bb, `depths == (13, Some(14))`) ; `no_interpolation_across_structure` (19 et 20 bb, `BbVsOpen` sans puis avec 3-bet : à 19,6 → nœud de 20 bb, `interpolated == false`) ; `holes_and_bounds` (bibliothèque {5, 10} : 7 bb interpolé entre 5 et 10 ; 4 et 11 bb → `None`) ; `solver_key_format` (`solver_key("trivial", &v1)` commence par `pf1-trivial-` suivi de 8 hex).
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p engine preflop::` vert.
- [ ] **Step 5 : commit** `feat(engine): preflop solution format and library lookup`.

---

### Task 9: Analyse d'une main sur l'arbre préflop

**Files:** Modify `crates/engine/src/analysis.rs` (découper en `analysis/{mod.rs,translate.rs}` si > 900 lignes), `web/src/lib/types/*` (régénérés).

**Interfaces:**

```rust
pub trait PreflopSource { fn node(&self, stack_bb: f64, path: &str) -> Option<LibNode>; fn depths(&self) -> Vec<f64>; }
impl PreflopSource for Library { … }
pub struct NoLibrary;                                              // aucune profondeur
pub enum Quality { Exact, ApproxModel, ApproxTree, NoReference }  // ApproxTree ajouté
pub struct DecisionAnalysis { /* champs existants */ pub details: Vec<String>, pub stability_bb: Option<f64>, pub tree_path: Option<String> }
pub fn analyse_hand(record: &HandRecord, pushfold: &mut dyn PushFoldSource, library: &dyn PreflopSource) -> Vec<DecisionAnalysis>;
```

Règles (spec § 9) : situations couvertes (HU ; 3 joueurs quand le bouton passe d'abord, S = min des tapis des deux blindes) ; profondeur (`S < 5` : tapis/passe `Exact` pour `SbOpen`/`BbVsJam`, arbre de 5 bb sinon ; `S > 150` : arbre de 150 ; non calculée : repli `ApproxModel` si `SbOpen`/`BbVsJam` et `S ≤ 12`, sinon « Profondeur de {S} bb pas encore calculée : voir la page État. ») ; traduction (fraction de pot `(montant − mise courante) / (pot + montant à payer)` ; limp distinct ; tapis = tapis ; call = A = 0 pour un min-click ; dernière action adverse mélangée si mêmes actions, sinon nœud de poids ≥ 0,5 (égalité : A) ; actions antérieures arrondies ; coup du héros hors arbre : `f·EV(A) + (1 − f)·EV(B)` et note) ; `played` = identifiant d'action (`raise:2.5` pour une relance hors arbre au montant réel) ; textes de la spec § 9.6 mot pour mot (raisons, notes, `details` = lignes d'infobulle après la phrase de base) ; `tree_path` = chemin du nœud de poids ≥ 0,5 ; `stability_bb` de la (des) solution(s) lue(s), la plus grande.

- [ ] **Step 1 : tests qui échouent** (bibliothèque factice construite en test : `uniform` modifiées à la main pour des EV connues ; lignes exactes des mains de référence de la spec § 14.4 ; contextes : `hu(stacks, bouton)` au niveau 200/400, `three(stacks)` 3 joueurs au niveau 200/400, héros siège 0) :

| Test | Contexte et ligne | Assertions |
|---|---|---|
| `ref_main_b_9bb` | `hu([3600, 8000], 0)`, `s k9s a` ; bibliothèque {5, 9, 13, 14, 20, 30, 40} | `SbOpen`, `ApproxTree`, au plus 5 actions, `played == "jam"` |
| `ref_open_20bb` | `hu([8000, 8000], 0)`, `s k9s 800` | `SbOpen`, `played == "raise:2"`, une EV par action, `ev_loss_bb` = max − EV(`raise:2`) |
| `ref_bb_vs_limp_30bb` | `hu([12000, 12000], 1)`, `g aqo c 1400` | décision du héros : `BbVsLimp`, `played == "raise:3.5"`, `tree_path == Some("limp")` |
| `ref_translation_40bb` | `hu([16000, 16000], 1)`, `g ajo 1000 c` | `BbVsOpen` mélangé de `raise:2` et `raise:3` (f = 3/7 vers 2 bb : x = 0,75, A = 0,5, B = 1) ; `details` contient « Relance de 2,5 bb rapprochée des tailles 2 et 3 bb de l'arbre. » ; EV = 3/7·EV₂ + 4/7·EV₃ |
| `ref_interpolated_13_4bb` | `hu([5360, 8000], 0)`, `s k9s c` | EV = 0,6 × EV(13) + 0,4 × EV(14) ; `details` contient « Tapis effectif entre deux profondeurs calculées (13 et 14 bb) : EV interpolées. » |
| `ref_three_button_folds` | `three([3600, 8000, 8000])`, `s k9s f a` | une décision `SbOpen`, S = 9, `ApproxTree` |
| `ref_three_button_opens` | `three([8000, 8000, 8000])`, `s k9s 800 f` | `NoReference`, raison « Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2. » |
| `ref_3bb_bb_vs_limp` | `hu([1200, 8000], 1)`, `g k9s c x` | `BbVsLimp`, arbre de 5 bb, `details` contient « Tapis effectif sous 5 bb : arbre de 5 bb. » |
| `below_five_pushfold_exact` | `hu([1600, 8000], 0)`, `s k9s a` | `SbOpen`, `Exact` (tapis/passe), bibliothèque ignorée |
| `above_150` | `hu([64000, 64000], 0)`, `s k9s 800` | arbre de 150, « Tapis effectif au-delà de 150 bb : arbre de 150 bb. » |
| `missing_depth_fallback` | `NoLibrary` : `hu([3600, 8000], 0)`, `s k9s a` → `ApproxModel` (jalon 1.1) ; `hu([8000, 8000], 0)`, `s k9s 800` → `NoReference` « Profondeur de 20 bb pas encore calculée : voir la page État. » |
| `hero_off_tree` | `hu([8000, 8000], 0)`, `s k9s 1000` | `played == "raise:2.5"`, EV jouée = 3/7·EV(`raise:2`) + 4/7·EV(`raise:3`), `note` = « Ton coup est rapproché des tailles 2 et 3 bb de l'arbre : EV perdue approchée. » |
| `min_click_below_smallest` | `hu([16000, 16000], 1)`, `g ajo 600 c` | traduit entre `call` (A = 0) et `raise:2` |
| `covering_raise_is_jam` | `hu([3600, 8000], 1)`, `g k2s 3600 c` | `BbVsJam` |
| `small_blind_note` | 2 joueurs, niveau 100/300, `s k9s 600` | `details` contient « Petite blinde de 0,33 bb : arbre calculé avec 0,5 bb. » |
| `unplaceable_line` | ligne dont la traduction échoue (ex. 4ᵉ relance quand l'arbre n'en a plus) | `NoReference`, « Situation préflop hors de l'arbre. » |
| `postflop_reason` | `hu([8000, 8000], 0)`, `s k9s c x 2h7d9c x 400` | 2ᵉ décision : « Décision postflop : analyse prévue au jalon 1.3. » |

Les tests existants du jalon 1.1 restent verts (adapter seulement leur appel à `analyse_hand(…, &NoLibrary)` et les raisons remplacées par la spec § 9.6).
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p engine --release analysis` vert ; `scripts/gen-types.sh` ; `cargo test --workspace` vert (le serveur passe `&NoLibrary` jusqu'à la tâche 11).
- [ ] **Step 5 : commit** `feat(engine): preflop tree analysis with translation and interpolation`.

---

### Task 10: Serveur — file de jobs, ouvriers, solutions

**Files:** Create `crates/server/migrations/0003_jobs.sql`, `crates/server/src/routes/{jobs.rs,worker.rs,status.rs}`, `crates/server/src/jobs.rs` ; Modify `config.rs`, `app.rs`, `models.rs`, `lib.rs`, `Cargo.toml` (`sha2`) ; Test `crates/server/tests/jobs.rs`.

**Interfaces:**
- Migration : tables `jobs`, `workers`, `solutions` de la spec § 10.1 (colonnes exactes), `CREATE UNIQUE INDEX hands_session_seq_unique ON hands(session_id, seq)` ; colonne `result_json` sur `jobs` (rapport du `selftest`) ; colonnes `details_json`, `stability_bb`, `tree_path` sur `decisions`.
- Config : `WORKER_TOKENS` (`nom:jeton,…`), `SOLUTIONS_DIR` (défaut `/data/solutions`), `SOLVER_ABSTRACTION` (défaut : `AbstractionConfig::expected_id()`), `LEASE_S` (120), `CLAIM_WAIT_S` (30).
- `AppState` gagne `solver_key: Arc<str>` et `jobs_notify: Arc<tokio::sync::Notify>`.
- Modèles (ts-rs) : `WorkerHello { name, ram_mb, threads, arch, solver_key, kinds: Vec<String> }`, `ClaimedJob { id, key, kind, spec: serde_json::Value }`, `Heartbeat { progress: serde_json::Value }`, `HeartbeatReply { action: "continue" | "cancel" }`, `CompleteBody { sha256: Option<String>, result: Option<serde_json::Value> }`, `FailBody { error: String }`, `NewJobs { kind: String, depths: Option<Vec<f64>> }`, `StatusView { solver_key, workers: Vec<WorkerView>, jobs: Vec<JobView>, depths: Vec<DepthView>, last_selftest: Option<JobView> }`, `DepthView { depth_bb, state: "computed" | "running" | "missing" }`.

Règles (spec § 10.2) : revendication = job `queued` compatible (`kind` déclaré, `min_ram_mb ≤ ram_mb`, `solver_key` identique) de plus petite `priority`, puis le plus ancien ; attente ≤ `CLAIM_WAIT_S` réveillée par `jobs_notify` ; réponse 204 sans job. Bail `LEASE_S`, prolongé par heartbeat ; baux expirés remis en file à chaque revendication, heartbeat et lecture d'état ; `attempts ≥ 5` → `failed`. Heartbeat d'un ouvrier qui ne détient plus le job → `cancel`. `PUT /api/worker/solutions/{sha256}` : corps vérifié (SHA-256, `PreflopSolution::decode`, `solver_key` courante), écrit `tmp` puis renommage dans `SOLUTIONS_DIR/{sha256}.pfsol`, ligne `solutions` (`INSERT … ON CONFLICT(sha256) DO NOTHING`), limite de corps 16 Mo ; `complete` exige l'ouvrier détenteur (sinon 409). `POST /api/jobs` crée par profondeur (46 par défaut) la clé `preflop:{solver_key}:{profondeur}` manquante, remet en file un job `failed`/`cancelled` de même clé, ignore une profondeur déjà calculée ; `min_ram_mb` = `memory_bytes` (tâche 6) + 200 Mo ; spec du job = `SolveSpec` sérialisée (défauts : `first_check` 10⁶, `max_iterations` 10¹⁰, `max_seconds` 43 200, stabilité 0,02 bb / 1 point, `eval_samples` 10⁷, point de contrôle 600 s). `{kind: "selftest"}` : un seul `selftest` en file ou en cours à la fois. Routes ouvrier : `Authorization: Bearer`, sans en-tête Tailscale, 401 sinon.

- [ ] **Step 1 : tests qui échouent** (`tests/jobs.rs`, `LEASE_S=1`, `CLAIM_WAIT_S=1`, `SOLVER_ABSTRACTION=trivial`) : `worker_routes_need_token` (401 sans jeton, avec un mauvais ; pas besoin de l'en-tête Tailscale) ; `create_jobs_is_idempotent` (`POST /api/jobs {kind: "preflop", depths: [5, 10]}` deux fois → 2 jobs) ; `claim_priority_then_age` ; `claim_waits_then_204` ; `wrong_solver_key_gets_nothing` ; `ram_filter` ; `expired_lease_requeues` (revendiquer, attendre 1,2 s, revendiquer par un autre ouvrier → même job, `attempts == 2`) ; `fifth_attempt_fails` ; `late_worker_is_cancelled` (après reprise par B : heartbeat de A → `cancel`, `complete` de A → 409) ; `cancel_from_status_page` ; `upload_is_verified_and_idempotent` (mauvais SHA → 422 ; deux PUT identiques → une ligne, un fichier, aucun `.tmp` restant) ; `upload_without_job` (push-mirror) ; `status_view` (profondeurs `computed` / `running` / `missing`, 46 entrées) ; `unique_seq_index` (insertion d'un `seq` en double refusée).
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p server --release` vert ; types régénérés.
- [ ] **Step 5 : commit** `feat(server): job queue, worker API, solution uploads`.

---

### Task 11: Serveur — bibliothèque en mémoire, analyse, nœud préflop, ré-analyse

**Files:** Create `crates/server/src/library.rs`, `crates/server/src/reanalyze.rs`, `crates/server/src/routes/preflop.rs` ; Modify `routes/hands.rs`, `routes/worker.rs`, `app.rs`, `main.rs` ; Test `crates/server/tests/{library,reanalyze}.rs`.

**Interfaces:**
- `pub struct LibraryState { current: RwLock<Arc<Library>> }` ; `load_all(conn, dir, solver_key)` au démarrage (dernière solution par profondeur pour la clé courante) ; rechargement à chaque solution reçue.
- `GET /api/preflop/node?stack_bb=&sb_post=&path=` → `PreflopNodeView { kind, actor, actions, freq: Vec<Vec<f64>>, ev: Vec<Vec<f64>>, reach_sb: Vec<f64>, reach_bb: Vec<f64>, depths: Vec<f64>, interpolated: bool, stability_bb: f64 }` (169 × actions ; 404 JSON « Nœud absent de la bibliothèque. » sinon).
- Ré-analyse : tâche tokio qui reçoit des demandes (`mpsc`), relit toutes les mains non brouillons, `parse_line(ctx_json)` + `analyse_hand` en `spawn_blocking`, remplace leurs décisions dans une transaction par main en vérifiant que `notation` n'a pas changé depuis la lecture (sinon relit et recommence la main). Déclenchée à chaque solution acceptée, au démarrage si `settings.analysis_solver_key` ≠ clé courante, et par `POST /api/reanalyze` (202).
- `POST`/`PUT` de main : `analyse_hand(…, &SolverCache, &*library)`.

- [ ] **Step 1 : tests qui échouent.** `preflop_node_view` (solution `uniform` téléversée → 169 × A, `interpolated` entre 13 et 14) ; `hand_analysed_with_library` (main B à 9 bb → `ApproxTree`) ; `reanalysis_after_upload` (critère § 14.6 : main 20 bb `s k9s 800` saisie → `NoReference` « pas encore calculée » ; téléversement de 20 bb ; attendre la fin de la ré-analyse (≤ 5 s, sondage) → `ApproxTree`, état de session inchangé, brouillons sans décision) ; `reanalysis_on_key_change` ; `concurrent_edit_wins` (modification d'une main pendant la ré-analyse : décisions finales = analyse de la nouvelle ligne) ; `container_memory_proxy` (`#[ignore]` : 46 solutions `uniform` chargées, taille en mémoire estimée < 50 Mo, imprimée).
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p server --release` vert.
- [ ] **Step 5 : commit** `feat(server): in-memory preflop library, node API, background re-analysis`.

---

### Task 12: Binaire `worker`

**Files:** Create `crates/worker/{Cargo.toml,src/main.rs,src/lib.rs,src/client.rs,src/run.rs,src/solve.rs,src/mirror.rs,src/abstraction_cmd.rs}` ; Test `crates/worker/tests/queue.rs`.

**Interfaces (CLI, messages en français) :**

```
worker run --server <url> --token <jeton> --name <nom> --threads <n> --ram-mb <m> [--data-dir ~/poker-solver-data] [--abstraction trivial]
worker solve <spec.json> -o <fichier.pfsol> [--threads n] [--abstraction trivial]
worker abstraction build [--threads n] [--yes]        # affiche l'estimation ; sans --yes, s'arrête si > 30 min
worker abstraction verify                            # recalcule le hash, compare à data/abstraction.json
worker push-mirror --server <url> --token <jeton>     # re-téléverse ~/poker-solver-data/solutions/*
worker bench r1|r2|r3|r4 …                            # tâche 13
```

`run` : au démarrage, charge l'abstraction (tables du dossier de données, hash vérifié contre l'id attendu, refus sinon : « Tables d'abstraction absentes ou différentes de celles attendues : lancer worker abstraction build. ») ; boucle `claim` → calcul dans un fil, heartbeat toutes les 30 s (progression), `cancel` → arrêt ; point de contrôle dans `checkpoints/<clé>/` ; reprise si le point de contrôle existe pour la même clé et la même spec ; fin : écrit `solutions/<sha256>.pfsol`, `PUT`, `complete`, supprime le point de contrôle ; `Ctrl+C` (`ctrlc`) : point de contrôle, `release`, sortie ; erreur : `fail`. `selftest` : lance `engine::selftest` (tous les contrôles longs) et l'étage 4 (b) (tâche 13), `complete` avec `result`.

- [ ] **Step 1 : tests qui échouent** (serveur de la crate `server` lancé dans le test sur `127.0.0.1:0`, abstraction triviale, `LEASE_S=2`, spec de job minuscule : `v1` à 6 bb, `first_check` 10⁴, point de contrôle toutes les 0,5 s) : `runs_a_job_end_to_end` (job → solution en base, fichier dans la copie locale, profondeur « computed ») ; `kill_then_resume` (critère § 14.5 : binaire `CARGO_BIN_EXE_worker` lancé, tué par `kill -9` après un point de contrôle ; le job revient en file à l'expiration du bail ; relancé, l'ouvrier écrit « Reprise au point de contrôle » et l'itération de départ est > 0) ; `cancel_stops_worker` ; `ctrl_c_releases` (SIGINT → job `queued`, point de contrôle présent) ; `push_mirror_is_idempotent` ; `mismatched_key_gets_nothing`.
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p worker --release` vert.
- [ ] **Step 5 : commit** `feat(worker): job runner, offline solve, abstraction build, push-mirror`.

---

### Task 13: `postflop-solver`, étage 4 (b), selftest et bancs R1 à R4

**Files:** Create `crates/postflop-solver/` (copie du commit `9d1509f`, `LICENSE` conservé, `PATCHES.md`), `crates/worker/src/{bench.rs,selftest.rs,abstraction_check.rs}`, `docs/mesures-calcul.md` ; Modify racine `Cargo.toml` (`exclude = ["crates/postflop-solver"]`), `crates/worker/Cargo.toml` (`postflop-solver = { path = "../postflop-solver", default-features = false, features = ["rayon"] }`).

**Interfaces :**
- `selftest::run(threads) -> Vec<Check>` : 7 cartes exhaustif, indexeur turn et river exhaustifs, étage 4 (b).
- Étage 4 (b) : board K♥Q♦7♣4♠2♥, BB (OOP) {A♣A♦, 6♦5♦} à poids égaux, SB (IP) {K♣J♣}, pot 1 (en jetons : pot 100, tapis = mise), mise unique `b` (33 %, 50 %, 100 %, 200 %), pas de mise de la SB après check ; fréquences à ± 0,01 du tableau § 13.4, exploitabilité ≤ 0,01 % du pot.
- `bench r1 [--threads 2,4,8]` : flop `Qh8d3c`, pot 10, tapis 20 (SPR 2), mise 50 % et relance ×2,5 à chaque street, ranges de 1 000 combos ± 5 % par joueur (liste fixée dans le code) ; temps et itérations pour 0,5 / 0,3 / 0,1 % du pot ; pic de RAM réel (`getrusage`) contre `memory_usage()` ; 16 contre 32 bits.
- `bench r2 [--max-ram-mb m] [--soak 3600]` : les solves du rapport § 4.3 (pots limpés 12 et 20 bb, open payé 20 et 50 bb, 3-bet 150 bb… liste fixée dans le code, avec l'estimation `memory_usage()` avant allocation) ; ceux au-dessus du budget sont sautés et listés « pour le PC ».
- `bench r3` : re-résolutions turn (2 tailles, SPR 5 et 10) et river, latence de bout en bout (construction + résolution à 0,3 %) ; à lancer sur le VPS dans un conteneur jetable plafonné à 900 Mo (commande dans `docs/calculs-mac.md`).
- `bench r4 [--depths 5,10,20] [--threads 1,2,4] [--abstraction trivial]` : RAM, itérations par seconde, temps jusqu'à stabilité, écart entre deux graines ; contrôle de l'abstraction (spec § 6.4 : 3 flops `Ks7d2c`, `9h6h3h`, `Td9c8s`, pot limpé de 20 bb, ranges du nœud `BbVsLimp` → check de la solution à 20 bb, EV par classe abstraction contre `postflop-solver` à 0,3 %, médiane / P90 / max) ; arbre `gtow_10bb` (SB joue 88 % ± 5, tapis 22 % ± 5 : un écart s'affiche « ÉCHEC » et est à montrer à l'utilisateur) ; extrapolation aux 46 profondeurs (ajustement du temps et de la RAM en fonction de S). Sortie JSON + paragraphe markdown prêt à coller dans `docs/mesures-calcul.md`.

- [ ] **Step 1 : tests qui échouent.** `river_toy_postflop_solver` (`#[cfg_attr(debug_assertions, ignore)]`, étage 4 (b) pour les quatre `b`) ; `r1_smoke` (`#[ignore]` : spec R1 réduite à 100 itérations, rapport JSON bien formé) ; `r4_smoke` (abstraction triviale, 6 bb, rapport bien formé) ; `ranges_are_about_1000_combos`.
- [ ] **Step 2–4 :** échec, implémentation, `cargo test -p worker --release` vert ; **R1 « à blanc » dans la session cloud** (minutes) et `worker selftest` complet ici : résultats dans `docs/mesures-calcul.md` avec la machine (« session cloud, 4 vCPU x86_64 ») et la mention « à refaire sur le Mac ».
- [ ] **Step 5 : commit** `feat(worker): vendored postflop-solver, stage-4 river check, selftest, R1-R4 benches`.

---

### Task 14: Différentiel contre pokerkit (étage 5)

**Files:** Create `crates/xtask/src/phh.rs` (commande `gen-phh`), `scripts/pokerkit-diff/{replay.py,requirements.txt,README.md}`, `crates/engine/tests/pokerkit_diff.rs`, `crates/engine/tests/data/pokerkit/{hands.phhs,results.json}` (10³ mains).

**Interfaces :** `cargo run -p xtask -- gen-phh --n <n> --seed <s> -o <fichier>` : suites d'actions légales tirées par `rules::HandState` à 2 et 3 sièges, tapis inégaux, montants multiples de 6 jetons (blindes 6/12), cartes tirées, format PHH de pokerkit ; exclut une relance après un tapis incomplet par un joueur qui avait déjà parlé (spec § 13.5). `replay.py` : pokerkit 0.7.8, écrit par main pots (montant, sièges éligibles) et tapis finaux. Le test Rust rejoue chaque main par `rules` et distribue les pots par `eval` (partage égal), compare à `results.json`.

- [ ] **Step 1 : test qui échoue** `matches_pokerkit` (10³ mains figées : pots et tapis finaux identiques).
- [ ] **Step 2–4 :** venv dans le bloc-notes de session (`python3 -m venv`, `pip install -r requirements.txt`), génération des 10³ mains et de leurs résultats, test vert. **10⁵ mains** par le script ici même ; résultat (nombre de divergences, durée, machine) dans `etat.md`. Toute divergence hors exclusion : bogue à corriger ou décision consignée.
- [ ] **Step 5 : commit** `test(engine): differential rules check against pokerkit`.

---

### Task 15: Front — écran de résultat généralisé

**Files:** Modify `web/src/lib/{result.ts,labels.ts,describe.ts,api.ts,format.ts}`, `web/src/lib/components/{Badge,EvTable,RangeGrid}.svelte`, `web/src/routes/s/[id]/h/[hid]/{+page.ts,+page.svelte}` ; tests à côté.

Spec § 11.1 mot pour mot : coup recommandé (« PASSER », « CHECK », « LIMP », « PAYER », « RELANCER À {x} BB », « TAPIS », indifférences « {A} ou {B} (indifférent) », « {A}, {B} ou {C} (indifférent) ») ; ligne de contexte (« SB : limp », « SB : relance à 2,5 bb ») ; tableau des EV, une colonne par action dans l'ordre du § 5.2 ; grille 13 × 13 partagée au prorata (passer bleu ; check / limp / payer vert ; relances orange, plus foncé pour la plus grande ; tapis rouge) ; `G` : range adverse (poids d'atteinte, une teinte, 0 à 100 %) ; infobulle « Approché (arbre préflop) » : phrase de base avec la stabilité, puis `details` ; libellés de liste « Passer », « Check », « Limp », « Payer », « Relance à {x} bb », « Tapis », « {A} ou {B} ». Grille : `getPreflopNode(stack_bb, sb_post, tree_path)` pour `ApproxTree`, `getPushFold` comme avant pour `Exact`/`ApproxModel`.

- [ ] **Step 1 : tests qui échouent** (vitest) : `result.test.ts` (libellés de coups et d'indifférences, `raise:3.5` → « RELANCER À 3,5 BB », couleurs et parts d'une case partagée, ligne de contexte), page de résultat (décision `BbVsLimp` à trois actions, `G`, infobulle avec deux `details`, échec de `getPreflopNode` → page lisible sans grille), `describe.test.ts` (résumés de liste).
- [ ] **Step 2–4 :** échec, implémentation, `npm test`, `npm run check` verts.
- [ ] **Step 5 : commit** `feat(web): result screen for full preflop trees`.

---

### Task 16: Front — page « État » et parcours de bout en bout

**Files:** Create `web/src/routes/etat/{+page.ts,+page.svelte}`, `web/src/lib/status.ts`, `web/e2e/preflop.spec.ts`, `web/e2e/library-setup.ts` ; Modify `web/src/routes/+layout.svelte` (lien « État »), `web/playwright.config.ts`, `web/src/lib/api.ts`.

Textes de la spec § 11.2 mot pour mot (titres, boutons, états, « Aucun ouvrier connecté. », ligne d'ouvrier) ; interrogation toutes les 5 s. Bout en bout : le serveur de Playwright démarre avec `SOLVER_ABSTRACTION=trivial`, `WORKER_TOKENS=e2e:jeton`, `SOLUTIONS_DIR` temporaire ; la mise en place globale lance `worker solve` (abstraction triviale, peu d'itérations) pour 5, 9, 13, 14, 20, 30, 40 bb puis `worker push-mirror`.

- [ ] **Step 1 : tests qui échouent.** Vitest : page « État » (ouvriers, jobs, profondeurs 7/46, bouton qui appelle `POST /api/jobs`, « Aucun ouvrier connecté. »). Playwright (`preflop.spec.ts`) : les huit mains de référence de la tâche 9 saisies au clavier, chacune affichée en moins d'une seconde après `Entrée` (annotation de la durée), badge et textes attendus ; page « État » : 7 profondeurs « calculée ».
- [ ] **Step 2–4 :** échec, implémentation, `npm test`, `npm run check`, `npm run build`, `npm run e2e` verts.
- [ ] **Step 5 : commit** `feat(web): status page and end-to-end preflop flows`.

---

### Task 17: Déploiement, procédure du Mac, documentation de clôture

**Files:** Modify `deploy/{compose.yml,.env.example,Dockerfile}` (`SOLUTIONS_DIR=/data/solutions`, `WORKER_TOKENS`, `SOLVER_ABSTRACTION` absent en production), `docs/deploiement.md` ; Create `docs/calculs-mac.md` (procédure pas à pas : compiler `worker` en natif, `worker abstraction build` avec estimation, commit de `crates/engine/data/abstraction.json`, serveur local, R1, R2 (partie Mac), R4, présentation de l'extrapolation, campagne `worker run` sous `caffeinate -i`, R3 sur le VPS en conteneur jetable, redéploiement à la demande, `push-mirror` vers le VPS) ; Modify `.github/workflows/ci.yml` (job `worker` compilé et testé, `scripts/gen-types.sh` inchangé), `CLAUDE.md` (commandes `worker`, carte du dépôt), `docs/contexte/*`.

- [ ] **Step 1 :** test de mémoire de substitution (critère § 14.7) : serveur release, 46 solutions `uniform` téléversées, 50 mains, RSS du processus (`/proc/self/status` `VmHWM`) < 256 Mo, consigné ; vérifier que le binaire `server` ne lie ni `postflop-solver` ni le code MCCFR (`cargo tree -p server` sans `postflop-solver`, aucune route ne lance `solve_preflop`).
- [ ] **Step 2 :** CI verte après push (`gh api repos/ElieBsd/poker-solver/actions/runs?branch=main`).
- [ ] **Step 3 : commit** `chore(deploy): solutions volume, worker tokens, Mac compute runbook`.

---

## Critères de sortie (spec § 14)

1. Valeurs du § 13 : tâches 1, 2, 3, 4, 5, 7, 8, 13, 14 ; l'arbre GTO Wizard (§ 13.6) attend R4 sur le Mac.
2. R1 (à blanc ici, réel sur le Mac), R2 partie Mac, R3, R4 : préparés (tâche 13, `docs/calculs-mac.md`), à lancer depuis le Mac.
3. Campagne et copie du Mac : préparées, à lancer depuis le Mac.
4. Mains de référence : tâches 9 (moteur), 16 (bout en bout, bibliothèque triviale).
5. File robuste : tâches 10 et 12. 6. Ré-analyse : tâche 11. 7. Mémoire : tâche 17 (mesure de substitution sans Docker). 8. Documentation : chaque tâche, tâche 17.

## Ce que ce plan ne couvre pas

Calculs longs (abstraction réelle, R2 sur plusieurs heures, R4 réel, campagne), import de leurs résultats, redéploiement du VPS : prompt de fin destiné à une session Claude Code sur le Mac. Analyse postflop (jalon 1.3), préflop à 3 avec le bouton dans le coup (V2).
