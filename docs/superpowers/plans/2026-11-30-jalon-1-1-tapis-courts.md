# Jalon 1.1 « Tapis courts » — plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Saisir une main de poker au clavier, la stocker, et afficher pour les décisions préflop heads-up à tapis court le coup recommandé, l'EV de chaque action et l'EV perdue, d'après l'équilibre tapis/passe résolu au tapis exact ; le tout déployé sur le VPS, joignable par Tailscale seulement.

**Architecture:** Une bibliothèque Rust `engine` porte tout le métier (classes de mains, équités, solveur tapis/passe, règles, notation de saisie, analyse). Un serveur axum la lie, possède la base SQLite et sert un front SvelteKit statique. La notation tourne aussi dans le navigateur, compilée en WebAssembly, pour valider chaque frappe.

**Tech Stack:** Rust stable 1.100, axum 0.8, sqlx 0.9 (SQLite), ts-rs 12, proptest, wasm-bindgen + wasm-pack ; Svelte 5, SvelteKit 3 (adapter-static), Vite 8, TypeScript 6, Vitest, Playwright ; Docker ≥ 28, Litestream 0.5.18, Tailscale Serve.

**Spec:** `docs/superpowers/specs/2026-11-30-jalon-1-1-tapis-courts-design.md` (noté « spec § n » ci-dessous). Contexte général : `rapport-recherche-solveur-poker.md`.

## Global Constraints

- Dépôt Git neuf `poker-solver`, hors du dossier de recherche. Copier la spec et ce plan dans `docs/` du nouveau dépôt à la tâche 1.
- Prérequis du poste : `rustup` (toolchain 1.100 + cible `wasm32-unknown-unknown`), `wasm-pack`, Node ≥ 24, Docker ≥ 28.
- Versions : celles de l'en-tête ; la dernière version corrective de chaque ligne au moment du scaffold, ensuite figée par `Cargo.lock` et `package-lock.json` (tous deux versionnés).
- Jetons : entiers `u32`. Montants en bb : `f64`, calculés à l'affichage, jamais stockés comme source de vérité.
- Identifiants de code en anglais ; tout texte visible par l'utilisateur en français, copié mot pour mot depuis la spec (§ 5.5, § 7.2, § 7.3, § 10).
- Nombres affichés au format français : virgule décimale, espace fine insécable U+202F pour les milliers et avant `%`, signe moins U+2212.
- L'écran de saisie n'affiche aucun conseil avant la validation de la main.
- Toutes les routes HTTP sous `/api` ; seule `/api/health` est accessible sans l'en-tête `Tailscale-User-Login`.
- Tout port Docker publié est préfixé par `127.0.0.1`. Aucun secret dans le dépôt.
- `data/vendor/exact.txt` garde sa notice de licence BSD dans `data/vendor/LICENSE-girving-poker.txt`. Les données brutes de HoldemResources ne sont pas versionnées.
- `cargo clippy --workspace -- -D warnings` et `cargo fmt --check` passent à chaque commit.
- Un commit par tâche au minimum, message au format `feat(engine): …`, `feat(server): …`, `feat(web): …`, `chore(deploy): …`.

## Review Focus

Cinq classes d'entrées que la spec implique et qui mordront un utilisateur ; chacune a son test dans la tâche indiquée.

1. **Tapis inférieur ou égal à une blinde** (fin de tournoi) : le solveur ne plante pas, la grosse blinde paie d'office quand S ≤ 1, un tapis ≤ à la petite blinde ne produit aucune décision. → tâches 3, 4, 6.
2. **Montants tapés de plusieurs façons** : `1,2k`, `1.2k`, `2,5b`, `p66`, chiffres de la rangée du haut en AZERTY sans Maj. → tâches 5, 12.
3. **Cartes en double**, y compris des couleurs supposées (`ajo`, `k72r`) qui heurtent une carte tapée ensuite. → tâche 5.
4. **Tapis inégaux en heads-up** : mise non suivie rendue, tapis effectif = le plus petit, tapis du gros stack traité comme un tapis. → tâches 4, 6.
5. **État de session qui dérive** : modification d'une ancienne main, brouillon invalide, double `Entrée` rapide. → tâches 9, 12.

---

### Task 1: Dépôt, CI, cartes et classes de mains

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `.gitignore`, `.github/workflows/ci.yml`
- Create: `crates/engine/Cargo.toml`, `crates/engine/src/lib.rs`, `crates/engine/src/cards.rs`, `crates/engine/src/classes.rs`
- Create: `docs/spec-jalon-1-1.md`, `docs/plan-jalon-1-1.md` (copies)

**Interfaces:**
- Produces (`engine::cards`) : `pub struct Card(pub u8)` avec `id = 4 × rang + couleur`, rang 0 = « 2 » … 12 = « A », couleur 0 = s, 1 = h, 2 = d, 3 = c ; `Card::new(rank: u8, suit: u8) -> Card`, `rank()`, `suit()`, `Card::parse(&str) -> Option<Card>` (insensible à la casse), `Display` → `"As"`. `Card` se sérialise en chaîne (`"As"`).
- Produces (`engine::classes`) : `pub const N_CLASSES: usize = 169` ; `class_index(a: Card, b: Card) -> usize` ; `class_label(i: usize) -> &'static str` ; `class_from_label(&str) -> Option<usize>` ; `class_combos(i: usize) -> Vec<(Card, Card)>` ; `class_size(i: usize) -> u8` (6, 4 ou 12) ; `removal_weights() -> &'static [[u16; 169]; 169]`.

- [ ] **Step 1 : créer le workspace.** `Cargo.toml` (membres `crates/*`, `resolver = "3"`), `rust-toolchain.toml` (canal `1.100`, composants `clippy`, `rustfmt`, cible `wasm32-unknown-unknown`), `.gitignore` (`target/`, `node_modules/`, `web/build/`, `web/src/lib/engine-pkg/`, `data/external/`, `*.db*`, `.env`). Crate `engine` avec les features `default = ["solver"]` et `solver = []` (vide pour l'instant) ; dépendances `serde` (derive) et `thiserror`.

- [ ] **Step 2 : écrire les tests qui échouent** dans `crates/engine/src/classes.rs` :

```rust
#[test]
fn indices_follow_the_grid() {
    for (label, idx) in [("AA", 0), ("AKs", 1), ("AKo", 13), ("K9s", 18), ("72o", 163), ("22", 168)] {
        assert_eq!(class_from_label(label), Some(idx));
        assert_eq!(class_label(idx), label);
    }
    assert_eq!(class_index(Card::parse("Ks").unwrap(), Card::parse("9s").unwrap()), 18);
    assert_eq!(class_index(Card::parse("9d").unwrap(), Card::parse("Ks").unwrap()), 13 * 5 + 1); // K9o
    assert_eq!(class_from_label("ajo"), class_from_label("AJo"));
}

#[test]
fn removal_weights_match_spec() {
    let w = removal_weights();
    let i = |l| class_from_label(l).unwrap();
    let total: u64 = w.iter().flatten().map(|&x| x as u64).sum();
    assert_eq!(total, 1_624_350);
    assert_eq!(w[i("AA")][i("AA")], 6);
    assert_eq!(w[i("AKs")][i("AKs")], 12);
    assert_eq!(w[i("AKo")][i("AKo")], 84);
    assert_eq!(w[i("AA")][i("KK")], 36);
    assert_eq!(w[i("AA")][i("AKs")], 12);
    assert_eq!(w[i("AKo")][i("72o")], 144);
}

#[test]
fn class_sizes_sum_to_1326() {
    assert_eq!((0..N_CLASSES).map(|i| class_size(i) as u32).sum::<u32>(), 1326);
}
```

Et dans `cards.rs` : `Card::parse("as")`, `"AS"`, `"Td"` valides ; `"1s"`, `"Ax"`, `"A"` rejetés ; `Card::parse("Kh").unwrap().to_string() == "Kh"`.

- [ ] **Step 3 : vérifier l'échec.** Run : `cargo test -p engine`. Attendu : erreurs de compilation (fonctions absentes).

- [ ] **Step 4 : implémenter `cards.rs` et `classes.rs`.** Grille de la spec § 6.1 : `ligne = 12 − rang_haut` pour une paire ou une main assortie, `colonne = 12 − rang_bas` ; pour une main dépareillée, ligne et colonne échangées. `removal_weights` calculée une fois (`OnceLock`) en comptant les paires de combos sans carte commune.

- [ ] **Step 5 : vérifier.** Run : `cargo test -p engine && cargo clippy --workspace -- -D warnings`. Attendu : tests verts, aucune alerte.

- [ ] **Step 6 : CI.** `.github/workflows/ci.yml` : sur `push` et `pull_request`, job `rust` (`cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`) avec cache Cargo.

- [ ] **Step 7 : commit.** `git init`, copier la spec et le plan dans `docs/`, `git commit -m "feat(engine): workspace, cards and hand classes"`.

---

### Task 2: Table d'équités préflop

**Files:**
- Create: `data/vendor/exact.txt` (téléchargé depuis `https://raw.githubusercontent.com/girving/poker/master/exact.txt`, 1 764 083 octets), `data/vendor/LICENSE-girving-poker.txt` (copie du `LICENSE` du même dépôt)
- Create: `crates/xtask/Cargo.toml`, `crates/xtask/src/main.rs`
- Create: `crates/engine/data/equity169.bin` (généré, versionné), `crates/engine/src/equity.rs`
- Modify: `crates/engine/src/lib.rs`

**Interfaces:**
- Consumes : `class_from_label`, `N_CLASSES` (tâche 1).
- Produces (`engine::equity`, derrière la feature `solver`) : `pub fn equity(i: usize, j: usize) -> f32`, équité all-in préflop de la classe `i` contre la classe `j`.
- Produces : commande `cargo run -p xtask -- gen-equity <exact.txt> <sortie.bin>`.

Format de `exact.txt` : 14 365 blocs, un par paire non ordonnée de classes.

```
AA vs. KK:
  Alice: 16790448/20547648 = 0.817147
  Bob:   3662124/20547648 = 0.178226
  Tie:   95076/20547648 = 0.0046271
```

Format de `equity169.bin` : 28 561 `f32` petit-boutistes, `[i][j]` en ordre ligne par ligne, soit 114 244 octets.

- [ ] **Step 1 : écrire les tests qui échouent** dans `equity.rs` :

```rust
#[test]
fn known_equities() {
    let i = |l| class_from_label(l).unwrap();
    for (a, b, e) in [("AA", "KK", 0.8194605), ("AKs", "22", 0.4989332), ("K9s", "AA", 0.1727304), ("72o", "AKs", 0.3089056)] {
        assert!((equity(i(a), i(b)) - e).abs() < 1e-6, "{a} vs {b}");
    }
}

#[test]
fn table_is_antisymmetric() {
    for i in 0..N_CLASSES {
        assert!((equity(i, i) - 0.5).abs() < 1e-6);
        for j in 0..N_CLASSES {
            assert!((equity(i, j) + equity(j, i) - 1.0).abs() < 1e-6);
        }
    }
}
```

- [ ] **Step 2 : vérifier l'échec.** Run : `cargo test -p engine equity`. Attendu : `equity` introuvable.

- [ ] **Step 3 : écrire `xtask gen-equity`.** Pour chaque bloc `X vs. Y` : `e = (victoires_Alice + égalités / 2) / total` en `f64` ; écrire `E[X][Y] = e` et `E[Y][X] = 1 − e`. Échouer si une des 28 561 cases reste vide ou si le nombre de blocs lus n'est pas 14 365.

- [ ] **Step 4 : générer.** Run : `cargo run -p xtask -- gen-equity data/vendor/exact.txt crates/engine/data/equity169.bin && wc -c crates/engine/data/equity169.bin`. Attendu : `114244`.

- [ ] **Step 5 : implémenter `equity`** avec `include_bytes!("../data/equity169.bin")`, décodé une fois (`OnceLock<Vec<f32>>`).

- [ ] **Step 6 : vérifier.** Run : `cargo test -p engine equity`. Attendu : 2 tests verts.

- [ ] **Step 7 : commit.** `git commit -m "feat(engine): exact preflop equity table"`.

---

### Task 3: Solveur tapis/passe heads-up

**Files:**
- Create: `crates/engine/src/pushfold.rs`
- Modify: `crates/engine/src/lib.rs`

**Interfaces:**
- Consumes : `equity`, `removal_weights`, `class_size`, `class_from_label`.
- Produces (feature `solver`) :

```rust
pub struct PushFoldParams { pub stack_bb: f64, pub sb_post_bb: f64 }
pub struct PushFoldSolution {
    pub stack_bb: f64, pub sb_post_bb: f64,
    pub jam: Vec<f32>, pub call: Vec<f32>,          // 169 fréquences
    pub ev_jam: Vec<f32>, pub ev_call: Vec<f32>,    // 169 EV en bb
    pub ev_fold_sb: f32, pub ev_fold_bb: f32,
    pub sb_value_bb: f64, pub exploitability_bb: f64, pub iterations: u32,
}
pub enum PushFoldError { OutOfDomain { stack_bb: f64, sb_post_bb: f64 } }
pub fn solve_pushfold(p: PushFoldParams) -> Result<PushFoldSolution, PushFoldError>;
impl PushFoldSolution {
    pub fn jam_share(&self) -> f64;   // part des 1 326 combos qui font tapis
    pub fn call_share(&self) -> f64;
}
```

`PushFoldSolution` dérive `Serialize` et `Clone`.

- [ ] **Step 1 : écrire les tests qui échouent** :

```rust
fn s(stack: f64) -> PushFoldSolution { solve_pushfold(PushFoldParams { stack_bb: stack, sb_post_bb: 0.5 }).unwrap() }
fn i(l: &str) -> usize { class_from_label(l).unwrap() }

#[test]
fn values_and_ranges_match_spec_table() {
    for (stack, value, jam, call) in [
        (2.0, 0.00955, 89.47, 100.00), (5.0, 0.05620, 71.48, 62.07), (7.0, 0.01686, 66.31, 48.61),
        (10.0, -0.04537, 58.28, 37.38), (15.0, -0.12723, 45.65, 28.55),
        (20.0, -0.18319, 40.23, 21.72), (25.0, -0.22929, 36.35, 17.35),
    ] {
        let r = s(stack);
        assert!(r.exploitability_bb <= 1e-6, "S={stack}");
        assert!((r.sb_value_bb - value).abs() < 5e-4, "S={stack}");
        assert!((100.0 * r.jam_share() - jam).abs() < 0.3, "S={stack}");
        assert!((100.0 * r.call_share() - call).abs() < 0.3, "S={stack}");
    }
}

#[test]
fn per_hand_controls() {
    let r = s(9.0);
    assert!(r.jam[i("K9s")] > 0.99 && (r.ev_jam[i("K9s")] - 0.5576).abs() < 3e-3);
    assert!((r.ev_jam[i("AA")] - 2.9327).abs() < 3e-3 && (r.ev_call[i("AA")] - 6.2400).abs() < 3e-3);
    assert!(r.jam[i("72o")] < 0.01 && (r.ev_jam[i("72o")] + 0.9756).abs() < 3e-3);
    assert_eq!((r.ev_fold_sb, r.ev_fold_bb), (-0.5, -1.0));
    assert!(s(10.0).call[i("K2s")] > 0.99 && (s(10.0).ev_call[i("K2s")] + 0.7949).abs() < 3e-3);
    assert!(s(12.0).call[i("K2s")] < 0.01 && (s(12.0).ev_call[i("K2s")] + 1.2160).abs() < 3e-3);
    assert!(s(19.0).jam[i("K2s")] > 0.99 && s(20.0).jam[i("K2s")] < 0.01);
    assert!(s(15.0).call[i("A2o")] > 0.99 && s(19.0).call[i("A2o")] < 0.01);
}

#[test]
fn stack_below_one_big_blind_forces_the_call() {
    let r = s(0.8);
    assert!(r.call.iter().all(|&c| c == 1.0));
    assert!(r.jam.iter().all(|&j| j > 0.99));
    assert!(r.sb_value_bb.abs() < 1e-6);
    assert!((r.ev_jam[i("72o")] + 0.2467).abs() < 3e-3);
}

#[test]
fn out_of_domain_is_an_error() {
    for (stack, post) in [(0.5, 0.5), (0.3, 0.5), (f64::NAN, 0.5), (501.0, 0.5), (10.0, 0.0)] {
        assert!(solve_pushfold(PushFoldParams { stack_bb: stack, sb_post_bb: post }).is_err());
    }
}

#[test]
fn non_standard_small_blind_shifts_the_fold_ev() {
    let r = solve_pushfold(PushFoldParams { stack_bb: 10.0, sb_post_bb: 0.25 }).unwrap();
    assert_eq!(r.ev_fold_sb, -0.25);
    assert!(r.jam_share() < s(10.0).jam_share());
}
```

- [ ] **Step 2 : vérifier l'échec.** Run : `cargo test -p engine pushfold`. Attendu : erreurs de compilation.

- [ ] **Step 3 : implémenter `solve_pushfold`** selon la spec § 6.1 à § 6.3. Avec `P = W / 1 624 350` (probabilité jointe des deux classes), `A[i][j] = S × (2 × E[i][j] − 1)`, `g = min(1, S)`, `f = −min(q, S)` :

```
à chaque itération t = 1, 2, … :
  vj[i]  = Σ_j P[i][j] × (call[j] × A[i][j] + (1 − call[j]) × g)      valeur du tapis (SB)
  vf[i]  = f × Σ_j P[i][j]                                            valeur du fold (SB)
  vc[j]  = Σ_i P[i][j] × jam[i] × (−A[i][j])                          valeur du call (BB)
  vb[j]  = Σ_i P[i][j] × jam[i] × (−g)                                valeur du fold (BB)
  regrets : R⁺ ← max(R⁺ + valeur_action − valeur_courante, 0), pour les 4 tableaux
  jam[i]  = Rjam / (Rjam + Rfold), 0,5 si le dénominateur est nul ; idem call[j]
  moyenne : jam_moy += t × jam ; call_moy += t × call ; poids += t
  si S ≤ 1 : call[j] reste à 1 et n'est jamais mis à jour
toutes les 100 itérations : exploitabilité de la stratégie moyenne ; arrêt si ≤ 1e-6 ou si t = 50 000
```

Exploitabilité = `((Σ_i max(vj, vf) − v) + (Σ_j max(vc, vb) + Σ_ij P × (1 − jam[i]) × (−f) + v)) / 2`, avec `v` la valeur de la SB sous la stratégie moyenne ; si `S ≤ 1`, remplacer `max(vc, vb)` par `vc`. Sorties : `ev_jam[i] = vj[i] / Σ_j P[i][j]` ; `ev_call[j] = vc[j] / Σ_i P[i][j] × jam[i]` (0 si le dénominateur est nul) ; `ev_fold_sb = f`, `ev_fold_bb = −g`.

Domaine : `sb_post_bb > 0`, `sb_post_bb < stack_bb ≤ 500`, valeurs finies.

- [ ] **Step 4 : vérifier.** Run : `cargo test -p engine pushfold --release`. Attendu : 5 tests verts.

- [ ] **Step 5 : mesurer le temps.** Ajouter un test `#[ignore]` `timing` qui affiche la durée de `s(10.0)` ; run : `cargo test -p engine --release timing -- --ignored --nocapture`. Attendu : moins de 500 ms sur le poste de développement. Noter la valeur dans le message de commit.

- [ ] **Step 6 : commit.** `git commit -m "feat(engine): heads-up push/fold solver"`.

---

### Task 4: Moteur de règles

**Files:**
- Create: `crates/engine/src/rules.rs`
- Modify: `crates/engine/src/lib.rs`, `crates/engine/Cargo.toml` (dev-dependency `proptest`)

**Interfaces:**
- Produces (`engine::rules`, sans feature) :

```rust
pub enum Street { Preflop, Flop, Turn, River }
pub enum Position { Btn, Sb, Bb }
pub enum Action { Fold, Check, Call, RaiseTo(u32), AllIn }
pub struct HandSetup { pub stacks: Vec<u32>, pub button: usize, pub sb: u32, pub bb: u32 }
pub struct Legal { pub fold: bool, pub check: bool, pub call: Option<u32>, pub min_raise_to: Option<u32>, pub max_raise_to: Option<u32> }
pub enum Phase { Betting { seat: usize }, Board { street: Street, cards: u8 }, Showdown, Finished }
pub struct Applied { pub seat: usize, pub action: Action, pub to: u32, pub added: u32, pub pot_before: u32, pub warnings: Vec<RuleWarning> }
pub enum RuleWarning { RaiseBelowMinimum { min_to: u32 }, ClippedToAllIn { to: u32 }, FoldInsteadOfCheck }
pub enum RuleError { BadSetup(String), NotBetting, CannotCheck { to_call: u32 }, NothingToCall, RaiseTooSmall { current: u32 } }
pub struct Pot { pub amount: u32, pub eligible: Vec<usize> }
pub enum HeroOutcome { Won, Lost, Tie }

impl HandState {
    pub fn new(setup: HandSetup) -> Result<HandState, RuleError>;   // poste les blindes
    pub fn phase(&self) -> Phase;
    pub fn street(&self) -> Street;
    pub fn legal(&self) -> Option<Legal>;                            // None hors phase Betting
    pub fn apply(&mut self, action: Action) -> Result<Applied, RuleError>;
    pub fn deal(&mut self) -> Result<(), RuleError>;                 // phase Board → street suivante
    pub fn pot(&self) -> u32;                                        // total des contributions non rendues
    pub fn stacks(&self) -> &[u32];
    pub fn live_seats(&self) -> Vec<usize>;                          // non couchés
    pub fn position_of(&self, seat: usize) -> Position;             // à 2 joueurs, le bouton est Sb
    pub fn pots(&self) -> Vec<Pot>;
    pub fn final_stacks(&self, hero: usize, outcome: Option<HeroOutcome>) -> Option<Vec<u32>>;
}
```

`Legal.call` est le montant à ajouter ; `Applied.action` est l'action normalisée (`RaiseTo` ramené au tapis devient `AllIn`) ; `Applied.to` est le total engagé sur la street après l'action. Tous les types publics dérivent `Serialize`, `Deserialize`, `Clone`, `Debug`, `PartialEq`.

- [ ] **Step 1 : écrire les tests qui échouent** (un test par ligne, valeurs exactes) :

| Test | Mise en place et actions | Assertions |
|---|---|---|
| `hu_blinds_and_order` | tapis `[3600, 8000]`, bouton 0, 200/400 | `phase() == Betting{seat:0}` ; `stacks() == [3400, 7600]` ; `legal()` = fold, pas de check, `call Some(200)`, `min_raise_to Some(800)`, `max_raise_to Some(3600)` |
| `hu_jam_fold` | idem ; `AllIn`, `Fold` | `Finished` ; `final_stacks(0, None) == Some([4000, 7600])` |
| `hu_unequal_allin_call` | tapis `[8000, 3600]`, bouton 0, 200/400 ; `AllIn`, `Call` | `pots() == [Pot{7200, [0,1]}]` ; `phase() == Board{Flop, 3}` ; `final_stacks(0, Some(Won)) == Some([11600, 0])` ; `Lost` → `[4400, 7200]` ; `Tie` → `[8000, 3600]` ; `None` → `None` |
| `three_way_order` | tapis `[5000; 3]`, bouton 0, 50/100 ; trois `Call`/`Check` | préflop : sièges 0, 1, 2 ; après `deal()` : 1, 2, 0 |
| `main_a` | tapis `[6400, 4150, 9800]`, bouton 0, 100/200 ; actions de la main A (spec § 5.7) | `pot_before` des actions clés 1 000, 1 700, 1 700 ; `final_stacks(0, Some(Won)) == Some([8200, 4050, 8100])` |
| `side_pots` | tapis `[1000, 3000, 5000]`, bouton 0, 50/100 ; `AllIn`, `AllIn`, `Call` | `pots() == [Pot{3000, [0,1,2]}, Pot{4000, [1,2]}]` ; `final_stacks(0, Some(Won)) == None` ; `final_stacks(2, Some(Won)) == Some([0, 0, 9000])` |
| `short_small_blind` | tapis `[150, 8000]`, bouton 0, 200/400 | `phase() == Board{Flop, 3}` (aucune décision) ; `stacks() == [0, 7850]` ; `pot() == 300` |
| `short_big_blind` | tapis `[8000, 300]`, bouton 0, 200/400 | `stacks() == [7800, 0]` ; `legal().call == Some(100)` |
| `min_raise_tracking` | tapis `[10000; 2]`, 100/200 ; `RaiseTo(600)` | `legal().min_raise_to == Some(1000)` |
| `warnings` | `RaiseTo(500)` face à un min de 800 ; `RaiseTo(99999)` ; `Fold` quand le check est gratuit | `RaiseBelowMinimum{min_to: 800}` ; `ClippedToAllIn` et action normalisée `AllIn` ; `FoldInsteadOfCheck` |
| `errors` | `Check` face à une mise ; `Call` sans rien à payer ; `RaiseTo` ≤ mise courante ; action hors phase `Betting` | `CannotCheck`, `NothingToCall`, `RaiseTooSmall`, `NotBetting` |
| `bad_setup` | 1 ou 4 joueurs ; tapis nul ; `sb > bb` ; bouton hors bornes | `BadSetup` |
| `all_in_players_skip_betting` | tapis `[1000, 1000, 5000]` ; deux tapis puis `Call` | phases `Board` jusqu'à la river puis `Showdown`, jamais `Betting` |

Plus un test de propriété :

```rust
proptest! {
    #[test]
    fn chips_are_conserved(setup in arb_setup(), choices in proptest::collection::vec(any::<u32>(), 0..40)) {
        let total: u32 = setup.stacks.iter().sum();
        let mut st = HandState::new(setup).unwrap();
        for c in choices {
            match st.phase() {
                Phase::Betting { .. } => { st.apply(pick_legal(&st.legal().unwrap(), c)).unwrap(); }
                Phase::Board { .. } => st.deal().unwrap(),
                _ => break,
            }
            prop_assert_eq!(st.stacks().iter().sum::<u32>() + st.pot(), total);
        }
    }
}
```

`arb_setup` : 2 ou 3 sièges, tapis de 1 à 20 000, blindes parmi 25/50, 100/200, 200/400, 100/300. `pick_legal` choisit une action légale d'après `c` (fold, check, call, relance entre min et max, tapis).

- [ ] **Step 2 : vérifier l'échec.** Run : `cargo test -p engine rules`. Attendu : erreurs de compilation.

- [ ] **Step 3 : implémenter `HandState`** selon la spec § 4. État interne : tapis, contribution par siège sur la street et sur la main, drapeaux couché et à tapis, mise courante, taille de la dernière relance, sièges qui doivent encore parler. `pots()` et `final_stacks()` rendent d'abord la part non suivie de la plus grosse contribution, puis découpent par paliers de contribution des joueurs à tapis.

- [ ] **Step 4 : vérifier.** Run : `cargo test -p engine rules`. Attendu : tous verts, propriété comprise (256 cas).

- [ ] **Step 5 : commit.** `git commit -m "feat(engine): hand state machine with side pots"`.

---

### Task 5: Notation de saisie

**Files:**
- Create: `crates/engine/src/notation.rs`
- Modify: `crates/engine/src/lib.rs`

**Interfaces:**
- Consumes : `Card`, `class_from_label`, `class_combos`, tout `engine::rules`.
- Produces (`engine::notation`, sans feature) :

```rust
pub struct Level { pub sb: u32, pub bb: u32 }
pub struct SessionCtx { pub players: Vec<String>, pub hero: usize, pub stacks: Vec<u32>, pub levels: Vec<Level>, pub level_index: usize, pub default_button: usize }
pub struct ActionRecord { pub seat: usize, pub action: Action, pub to: u32, pub added: u32, pub implicit: bool }
pub struct StreetRecord { pub street: Street, pub board: Vec<Card>, pub pot_before: u32, pub actions: Vec<ActionRecord> }
pub struct VillainCards { pub seat: usize, pub cards: [Card; 2] }
pub struct HandRecord {
    pub players: Vec<String>, pub hero: usize, pub button: usize, pub sb: u32, pub bb: u32,
    pub start_stacks: Vec<u32>, pub hero_cards: [Card; 2], pub suits_assumed: bool,
    pub streets: Vec<StreetRecord>, pub villain_cards: Vec<VillainCards>,
    pub outcome: Option<HeroOutcome>, pub final_stacks: Option<Vec<u32>>,
    pub truncated: bool, pub saw_flop_3way: bool, pub level_override: Option<Level>,
}
pub enum Expect { HeroCards, Action { seat: usize, legal: Legal, pot: u32 }, Board { street: Street, missing: u8 }, Outcome, Done }
pub enum Severity { Error, Warning }
pub struct Diagnostic { pub severity: Severity, pub start: usize, pub end: usize, pub code: String, pub message: String }
pub struct ParseResult { pub can_save: bool, pub canonical: String, pub record: Option<HandRecord>, pub expect: Expect, pub diagnostics: Vec<Diagnostic> }
pub fn parse_line(ctx: &SessionCtx, line: &str) -> ParseResult;
```

`expect` décrit l'état à la fin du texte tapé. `record` est présent dès que les cartes du héros sont connues et qu'il n'y a aucune erreur ; il contient les complétions implicites de fin de ligne (spec § 5.4). `start` et `end` sont des indices de caractères dans la ligne tapée. `StreetRecord.pot_before` du préflop vaut la somme des blindes postées.

- [ ] **Step 1 : écrire les tests de référence qui échouent** :

```rust
fn ctx_a() -> SessionCtx { SessionCtx { players: vec!["Héros".into(), "Léa".into(), "Marc".into()], hero: 0, stacks: vec![6400, 4150, 9800], levels: vec![Level { sb: 100, bb: 200 }], level_index: 0, default_button: 0 } }
fn ctx_b() -> SessionCtx { SessionCtx { players: vec!["Héros".into(), "Marc".into()], hero: 0, stacks: vec![3600, 8000], levels: vec![Level { sb: 200, bb: 400 }], level_index: 0, default_button: 0 } }

#[test]
fn main_a() {
    let r = parse_line(&ctx_a(), "basjd450fckh7s2dx350c9sxxjc900cg");
    assert!(r.can_save && r.diagnostics.is_empty());
    assert_eq!(r.canonical, "b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g");
    assert_eq!(r.expect, Expect::Done);
    let rec = r.record.unwrap();
    assert_eq!(rec.streets.iter().map(|s| s.pot_before).collect::<Vec<_>>(), vec![300, 1000, 1700, 1700]);
    assert_eq!(rec.final_stacks, Some(vec![8200, 4050, 8100]));
    assert!(!rec.saw_flop_3way && !rec.truncated && !rec.suits_assumed);
    assert_eq!(rec.outcome, Some(HeroOutcome::Won));
}

#[test]
fn main_b() {
    let r = parse_line(&ctx_b(), "s k9s a");
    assert!(r.can_save);
    assert_eq!(r.canonical, "s K9s a");
    assert!(matches!(r.expect, Expect::Action { seat: 1, .. }));
    let rec = r.record.unwrap();
    let acts = &rec.streets[0].actions;
    assert_eq!((acts[0].seat, &acts[0].action, acts[0].implicit), (0, &Action::AllIn, false));
    assert_eq!((acts[1].seat, &acts[1].action, acts[1].implicit), (1, &Action::Fold, true));
    assert_eq!(rec.final_stacks, Some(vec![4000, 7600]));
    assert!(rec.suits_assumed);
}

#[test]
fn canonical_form_round_trips() {
    for (ctx, line) in [(ctx_a(), "basjd450fckh7s2dx350c9sxxjc900cg"), (ctx_b(), "s k9s a"), (ctx_b(), "g ajo a c"), (ctx_a(), "m5000 v3000 n400 s 99 c c x k72r")] {
        let first = parse_line(&ctx, line);
        let second = parse_line(&ctx, &first.canonical);
        assert_eq!(first.record, second.record, "{line}");
        assert_eq!(first.canonical, second.canonical);
    }
}
```

- [ ] **Step 2 : écrire les tests de détail qui échouent** (un test par ligne) :

| Test | Contexte et ligne | Assertions |
|---|---|---|
| `amount_spellings` | `ctx_a`, `b asjd 1,2k` ; `b asjd 1.2k` ; `b asjd 6b` ; `b asjd 2,25b` | relance à 1 200 ; 1 200 ; 1 200 ; 450 |
| `pot_sized_bets` | `ctx_a`, `basjd450fc kh7s2d x p` ; `… x p66` ; `… x p50` | mise à 1 000 ; 660 ; 500 |
| `pot_sized_raise` | `ctx_a`, `basjd450fc kh7s2d 400 p` | relance à `400 + 1 × (1400 + 400) = 2 200` |
| `two_numbers_need_a_space` | `ctx_a`, `b asjd 450 1500` | deux actions : relance à 450 (siège 0), relance à 1 500 (siège 1) |
| `header_amount_then_king` | `ctx_b`, `m3600k9sa` | `start_stacks[0] == 3600`, héros K9 assortis, tapis (le `k` est un roi, pas un suffixe) |
| `pot_then_amount_needs_a_space` | `ctx_a`, `basjd450fc kh7s2d p 2500` | Marc mise 1 000, Héros relance à 2 500 |
| `state_disambiguation` | `ctx_b`, `s asac a` | héros A♠ A♣ puis tapis ; `ctx_a`, `basjd450fc ac2c3c` : flop A♣ 2♣ 3♣ |
| `default_position` | `ctx_a` avec `default_button: 2`, `asjd` | `record.button == 2` (héros en SB) |
| `position_tokens` | `ctx_a` : `b…`, `s…`, `g…` | bouton aux sièges 0, 2, 1 ; `ctx_b` : `b…` et `s…` donnent le bouton 0, `g…` le bouton 1 |
| `header_overrides` | `ctx_a`, `m5000 v3000 v7000 n400 b asjd` | `start_stacks == [5000, 3000, 7000]` ; `sb == 200`, `bb == 400` ; `level_override == Some(200/400)` ; avertissement `niveau_inconnu` |
| `known_level_no_warning` | `ctx_a` avec niveaux `[100/200, 200/400]`, `n400 b asjd` | aucun diagnostic ; `level_override == Some(200/400)` |
| `duplicate_card` | `ctx_a`, `basjd450fc as7s2d` | erreur `carte_double`, plage sur `as`, `can_save == false`, `record == None` |
| `assumed_suits_avoid_collisions` | `ctx_a`, `b ajo 450 f c asjh2d` | aucune erreur ; cartes du héros distinctes de A♠ et J♥ ; `suits_assumed` |
| `abbreviated_flop` | `ctx_a`, `basjd450fc k72r` ; `… k72m` | 3 couleurs distinctes, aucune carte du héros ; une seule couleur ; `suits_assumed` |
| `suitedness_required` | `ctx_b`, `s aj a` | erreur `suited_manquant` |
| `implicit_folds_three_way` | `ctx_a`, `b asjd 450` | Léa et Marc passent, implicites ; `final_stacks == Some([6700, 4050, 9600])` |
| `truncated_hand` | `ctx_a`, `basjd450fc kh7s2d x 350 c` | `truncated`, `final_stacks == None`, `expect == Board{Turn, 1}`, `can_save` |
| `saw_flop_three_way` | `ctx_a`, `b asjd 450 c c kh7s2d` | `saw_flop_3way` |
| `showdown_cards_and_result` | `ctx_b`, `s asks a c 2h7d9cjsqd v kdkc g` | `villain_cards == [seat 1, K♦ K♣]`, `outcome == Won`, `final_stacks == Some([7200, 4400])` |
| `showdown_without_result` | même ligne sans `g` | `final_stacks == None`, `expect == Outcome` |
| `rule_errors_are_diagnostics` | `ctx_a`, `basjd450fc kh7s2d c` | erreur `rien_a_payer` avec le message de la spec § 5.5 |
| `warnings_do_not_block` | `ctx_a`, `b asjd 300` | avertissement `relance_sous_minimum`, `can_save` |
| `unknown_character` | `ctx_a`, `b asjd 450 z` | erreur `jeton_inconnu`, plage d'un caractère |
| `no_hero_decision_when_blind_all_in` | `ctx_b` avec tapis `[150, 8000]`, `s k9s` | `can_save` ; aucune action du héros ; `expect == Board{Flop, 3}` |
| `empty_and_partial_lines` | `""`, `"b"`, `"b a"` | `can_save == false`, `expect == HeroCards`, aucune erreur |
| `case_and_separators` | `ctx_a`, `B ASJD 450 F C / KH7S2D` | même `record` que la version en minuscules sans `/` |

Plus une propriété : pour une suite aléatoire d'actions légales générée comme à la tâche 4 et rendue en ligne canonique, `parse_line(ctx, canonical).canonical == canonical`.

- [ ] **Step 3 : vérifier l'échec.** Run : `cargo test -p engine notation`. Attendu : erreurs de compilation.

- [ ] **Step 4 : implémenter `parse_line`.** Un automate qui avance caractère par caractère et tient un `HandState` : états `Header`, `HeroCards`, `Betting`, `Board`, `Showdown`, `Done`. Chaque état décide de la lecture du caractère courant (spec § 5.3). Les erreurs de `rules` deviennent des diagnostics (table § 5.5, messages mot pour mot). Après la première erreur, l'analyse s'arrête : `record` vaut `None`. Les couleurs supposées sont résolues à la fin, par recherche de la première affectation valide (spec § 5.4). La forme canonique est reconstruite depuis les jetons lus, pas depuis le texte.

- [ ] **Step 5 : vérifier.** Run : `cargo test -p engine notation`. Attendu : tous verts.

- [ ] **Step 6 : commit.** `git commit -m "feat(engine): keyboard hand notation parser"`.

---

### Task 6: Analyse d'une main

**Files:**
- Create: `crates/engine/src/analysis.rs`
- Modify: `crates/engine/src/lib.rs`

**Interfaces:**
- Consumes : `HandRecord`, `ActionRecord`, `Action`, `Street`, `Position` ; `solve_pushfold`, `PushFoldParams`, `PushFoldSolution`, `PushFoldError` ; `class_index`, `class_label`.
- Produces (feature `solver`) :

```rust
pub const JAMFOLD_EXACT_MAX_BB: f64 = 7.0;
pub const JAMFOLD_APPROX_MAX_BB: f64 = 12.0;
pub const INDIFFERENCE_EPS_BB: f64 = 0.01;
pub enum NodeKind { SbOpen, BbVsJam }
pub enum Quality { Exact, ApproxModel, NoReference }
pub struct ActionEv { pub action: String, pub ev_bb: f64, pub gto_freq: f64 }
pub struct DecisionAnalysis {
    pub idx: usize, pub street: Street, pub seat: usize, pub played: String,
    pub node: Option<NodeKind>, pub stack_bb: Option<f64>, pub sb_post_bb: Option<f64>, pub hero_class: String,
    pub actions: Vec<ActionEv>, pub best: Vec<String>, pub ev_loss_bb: Option<f64>,
    pub quality: Quality, pub reason: Option<String>, pub note: Option<String>, pub exploitability_bb: Option<f64>,
}
pub trait PushFoldSource { fn get(&mut self, p: PushFoldParams) -> Result<std::sync::Arc<PushFoldSolution>, PushFoldError>; }
pub struct DirectSolver;                                   // impl PushFoldSource : résout à chaque appel
pub fn analyse_hand(record: &HandRecord, solver: &mut dyn PushFoldSource) -> Vec<DecisionAnalysis>;
pub fn best_actions(evs: &[(&str, f64)]) -> Vec<String>;
pub fn fmt_bb_fr(x: f64) -> String;                        // "9", "20,8" : une décimale au plus, virgule
```

Valeurs de `played` et de `ActionEv.action` : `"jam"`, `"fold"`, `"call"`, `"check"`, `"limp"`, `"raise"`, `"bet"`. `reason` et `note` portent les phrases de la spec § 7.2 et § 7.3, mot pour mot.

- [ ] **Step 1 : écrire les tests qui échouent.** Contextes : `ctx_b` (tâche 5) ; `hu(stacks, default_button)` = 2 joueurs au niveau 200/400.

```rust
#[test]
fn main_b_is_a_jam() {
    let rec = parse_line(&ctx_b(), "s k9s a").record.unwrap();
    let d = &analyse_hand(&rec, &mut DirectSolver)[0];
    assert_eq!((d.node, d.quality), (Some(NodeKind::SbOpen), Quality::ApproxModel));
    assert!((d.stack_bb.unwrap() - 9.0).abs() < 1e-9);
    assert_eq!((d.hero_class.as_str(), d.played.as_str()), ("K9s", "jam"));
    assert_eq!(d.best, vec!["jam"]);
    let ev = |a: &str| d.actions.iter().find(|x| x.action == a).unwrap().ev_bb;
    assert!((ev("jam") - 0.5576).abs() < 3e-3 && (ev("fold") + 0.5).abs() < 1e-9);
    assert!(d.ev_loss_bb.unwrap().abs() < 1e-9);
}
```

| Test | Contexte et ligne | Assertions |
|---|---|---|
| `bb_calls_a_jam` | `hu([4000, 4000], 1)`, `g k2s a c` | `BbVsJam`, S = 10, `played == "call"`, EV call ≈ −0,7949, EV fold = −1, `best == ["call"]`, `ev_loss_bb ≈ 0` |
| `bb_folds_a_call` | même contexte, `g k2s a` | `played == "fold"`, `ev_loss_bb ≈ 0,2051` (±0,003) |
| `limp_is_outside_the_model` | `ctx_b`, `s k9s c` | `node == Some(SbOpen)`, `played == "limp"`, `best == ["jam"]`, `ev_loss_bb == None`, `note` = phrase de la spec § 7.3 |
| `exact_below_seven` | `hu([2000, 8000], 0)`, `s k9s a` | `Quality::Exact`, S = 5 |
| `no_reference_above_twelve` | `hu([8000, 8000], 0)`, `s k9s a` | `NoReference`, `actions` vide, `reason` = « Tapis effectif de 20 bb : au-delà de 12 bb, … » |
| `effective_stack_is_the_smaller` | `hu([8000, 3600], 0)`, `s k9s a` | S = 9, `SbOpen`, `ApproxModel` |
| `covering_raise_counts_as_jam` | `hu([3600, 8000], 1)`, `g k2s 3600 c` | `BbVsJam`, S = 9 : Marc, qui a 8 000, relance à 3 600 sans être à tapis, mais couvre le tapis effectif |
| `bb_after_limp_is_outside` | `hu([4000, 4000], 1)`, `g k2s c x` | `node == None`, `reason` = « Situation préflop hors du modèle tapis/passe (jalon 1.2). » |
| `postflop_decisions` | `hu([4000, 4000], 0)`, `s k9s c x 2h7d9c x 400` | 2 décisions : la première `SbOpen` (limp), la seconde `NoReference` « Décision postflop : … » |
| `three_players` | `ctx_a`, main A | 4 décisions, toutes `NoReference` « Main à 3 joueurs : analyse prévue en V2. » |
| `non_standard_small_blind` | 2 joueurs, niveau 100/300, tapis `[2700, 2700]`, `s k9s a` | `sb_post_bb ≈ 0,3333`, EV fold ≈ −0,3333 |
| `no_decision_no_entry` | `hu([150, 8000], 0)`, `s k9s` | vecteur vide |
| `indifference` | `best_actions(&[("jam", 0.105), ("fold", 0.100)])` | `["jam", "fold"]` ; avec 0,115 : `["jam"]` |
| `fmt_bb_fr` | 9.0, 20.75, 12.04 | `"9"`, `"20,8"`, `"12"` |

- [ ] **Step 2 : vérifier l'échec.** Run : `cargo test -p engine analysis`. Attendu : erreurs de compilation.

- [ ] **Step 3 : implémenter `analyse_hand`.** Parcourir les actions du héros dans l'ordre ; classer chaque décision selon la spec § 7.1 ; `S = min(start_stacks) / bb`, `q = sb / bb` ; appeler le solveur une seule fois par main au plus ; remplir `actions` avec l'EV et la fréquence de la classe du héros ; qualité selon § 7.2.

- [ ] **Step 4 : vérifier.** Run : `cargo test -p engine --release`. Attendu : toute la crate verte.

- [ ] **Step 5 : commit.** `git commit -m "feat(engine): push/fold decision analysis"`.

---

### Task 7: Serveur — socle, base, authentification

**Files:**
- Create: `crates/server/Cargo.toml`, `crates/server/src/main.rs`, `crates/server/src/lib.rs`, `crates/server/src/config.rs`, `crates/server/src/app.rs`, `crates/server/src/auth.rs`, `crates/server/src/db.rs`, `crates/server/src/error.rs`
- Create: `crates/server/migrations/0001_init.sql`
- Test: `crates/server/tests/common/mod.rs`, `crates/server/tests/auth.rs`

**Interfaces:**
- Produces :

```rust
pub enum AuthMode { Tailscale, Dev }
pub struct Config { pub database_url: String, pub bind: String, pub web_dir: String, pub auth_mode: AuthMode, pub allowed_logins: Vec<String> }
impl Config { pub fn from_env() -> Config; }                         // défauts de la spec § 9
pub struct AppState { pub db: sqlx::SqlitePool, pub config: std::sync::Arc<Config>, pub solver: std::sync::Arc<SolverCache> }
pub fn build_app(state: AppState) -> axum::Router;
pub async fn open_db(url: &str) -> sqlx::Result<sqlx::SqlitePool>;  // WAL, foreign_keys, migrations
pub struct ApiError { pub status: axum::http::StatusCode, pub message: String }   // IntoResponse → {"error": message}
pub const ENGINE_VERSION: &str;                                      // version de la crate + hash git court (build.rs)
```

- `SolverCache` est défini à la tâche 9 ; d'ici là, un `struct SolverCache;` vide dans `lib.rs`.
- Produces (tests) : `common::spawn(auth: AuthMode, allowed: &[&str]) -> TestApp` avec base SQLite en mémoire et `TestApp::get/post/put/patch/delete(path, body, login: Option<&str>) -> (StatusCode, serde_json::Value)`, par `tower::ServiceExt::oneshot`.

Migration `0001_init.sql` : les quatre tables de la spec § 8 ; `hands.session_id` et `decisions.hand_id` en clés étrangères `ON DELETE CASCADE` ; index sur `hands(session_id, seq)` et `decisions(hand_id, idx)`.

- [ ] **Step 1 : écrire les tests qui échouent** dans `tests/auth.rs` :

| Test | Requête | Attendu |
|---|---|---|
| `health_is_public` | `GET /api/health` sans en-tête, mode `Tailscale` | `200`, `status == "ok"`, `engine_version` non vide |
| `api_requires_login` | `GET /api/sessions` sans en-tête | `401` |
| `unknown_login_is_refused` | même requête, en-tête `Tailscale-User-Login: x@y.z`, `allowed = ["a@b.c"]` | `403` |
| `known_login_passes` | en-tête `a@b.c` | `200` |
| `empty_allow_list_accepts_any_login` | `allowed = []`, en-tête quelconque | `200` |
| `dev_mode_skips_auth` | mode `Dev`, sans en-tête | `200` |
| `unknown_api_route_is_json_404` | `GET /api/nope` avec en-tête | `404` et corps JSON |

- [ ] **Step 2 : vérifier l'échec.** Run : `cargo test -p server`. Attendu : erreurs de compilation.

- [ ] **Step 3 : implémenter** `config.rs`, `db.rs` (pool à une connexion d'écriture, `journal_mode=WAL`, `foreign_keys=ON`, `sqlx::migrate!`), `auth.rs` (middleware axum sur le routeur `/api` hors `/api/health`), `app.rs` (routeur `/api` avec `GET /api/sessions` renvoyant `[]` pour l'instant, repli `ServeDir` sur `web_dir` avec `index.html` pour toute route hors `/api`), `main.rs` (lit la configuration, ouvre la base, écoute sur `bind`).

- [ ] **Step 4 : vérifier.** Run : `cargo test -p server && AUTH_MODE=dev DATABASE_URL=sqlite::memory: cargo run -p server & sleep 2 && curl -s localhost:8080/api/health`. Attendu : tests verts ; `{"status":"ok",…}`.

- [ ] **Step 5 : commit.** `git commit -m "feat(server): axum skeleton, sqlite, tailscale header auth"`.

---

### Task 8: Serveur — sessions

**Files:**
- Create: `crates/server/src/models.rs`, `crates/server/src/routes/mod.rs`, `crates/server/src/routes/sessions.rs`
- Modify: `crates/server/src/app.rs`
- Test: `crates/server/tests/sessions.rs`

**Interfaces:**
- Consumes : `SessionCtx`, `Level` (tâche 5) ; `AppState`, `ApiError` (tâche 7).
- Produces (`server::models`, sérialisés en JSON) :

```rust
pub struct NewSession { pub name: String, pub players: Vec<String>, pub hero_index: usize, pub start_stack: u32, pub levels: Vec<Level> }
pub struct SessionPatch { pub name: Option<String>, pub level_index: Option<usize>, pub stacks: Option<Vec<u32>>, pub levels: Option<Vec<Level>> }
pub struct SessionListItem { pub id: i64, pub name: String, pub created_at: String, pub hand_count: u32 }
pub struct DecisionHeadline { pub best: Vec<String>, pub ev_loss_bb: Option<f64>, pub quality: Quality }
pub struct HandSummary { pub id: i64, pub seq: u32, pub canonical: String, pub is_draft: bool, pub headline: Option<DecisionHeadline> }
pub struct SessionView { pub id: i64, pub name: String, pub created_at: String, pub ctx: SessionCtx, pub stacks_estimated: Vec<bool>, pub hands: Vec<HandSummary>, pub hand_count: u32, pub flops_3way: u32 }
```

`SessionView.ctx` est le contexte à passer à `parse_line` pour la prochaine main (`default_button` = `next_button`). `hands` est trié du plus récent au plus ancien.

- [ ] **Step 1 : écrire les tests qui échouent** :

| Test | Scénario | Attendu |
|---|---|---|
| `create_and_read` | `POST /api/sessions` : « Vendredi chez Marc », joueurs `["Héros","Léa","Marc"]`, héros 0, tapis 5 000, niveaux `[50/100, 100/200]` ; puis `GET /api/sessions/{id}` | `201` ; `ctx.stacks == [5000, 5000, 5000]`, `ctx.level_index == 0`, `ctx.default_button == 0`, `stacks_estimated == [false; 3]`, `hands == []`, `flops_3way == 0` |
| `list_counts_hands` | créer 2 sessions ; `GET /api/sessions` | 2 éléments, la plus récente en premier, `hand_count == 0` |
| `patch_level_and_stacks` | `PATCH` avec `level_index: 1`, `stacks: [6400, 4150, 9800]` | `200` ; lecture conforme ; `stacks_estimated` remis à faux |
| `validation` | 1 joueur ; 4 joueurs ; noms en double ; nom vide ; `hero_index: 3` ; `start_stack: 0` ; aucun niveau ; niveau `sb > bb` ; `PATCH level_index: 9` ; `PATCH stacks` de mauvaise longueur | `422` et `{"error": …}` à chaque fois |
| `missing_session` | `GET /api/sessions/999` | `404` |

- [ ] **Step 2 : vérifier l'échec.** Run : `cargo test -p server --test sessions`. Attendu : `404` ou erreurs de compilation.

- [ ] **Step 3 : implémenter** `models.rs` et `routes/sessions.rs` (`list`, `create`, `get`, `patch`), brancher dans `build_app`.

- [ ] **Step 4 : vérifier.** Run : `cargo test -p server`. Attendu : tous verts.

- [ ] **Step 5 : commit.** `git commit -m "feat(server): sessions API"`.

---

### Task 9: Serveur — mains, tapis/passe, export

**Files:**
- Create: `crates/server/src/routes/hands.rs`, `crates/server/src/routes/pushfold.rs`, `crates/server/src/routes/export.rs`, `crates/server/src/session_state.rs`, `crates/server/src/solver_cache.rs`
- Modify: `crates/server/src/app.rs`, `crates/server/src/lib.rs`, `crates/server/src/models.rs`
- Test: `crates/server/tests/hands.rs`, `crates/server/tests/pushfold.rs`

**Interfaces:**
- Consumes : `parse_line`, `ParseResult`, `HandRecord`, `Diagnostic` ; `analyse_hand`, `DecisionAnalysis`, `PushFoldSource`, `solve_pushfold`, `PushFoldSolution`, `PushFoldParams` ; modèles de la tâche 8.
- Produces :

```rust
// models.rs
pub struct HandInput { pub line: String, pub draft: bool }
pub struct HandView { pub id: i64, pub session_id: i64, pub seq: u32, pub created_at: String, pub notation: String, pub canonical: String, pub is_draft: bool, pub record: Option<HandRecord>, pub decisions: Vec<DecisionAnalysis>, pub prev_id: Option<i64>, pub next_id: Option<i64> }
pub struct InvalidLine { pub diagnostics: Vec<Diagnostic> }
// session_state.rs
pub struct SessionState { pub level_index: usize, pub levels: Vec<Level>, pub stacks: Vec<u32>, pub stacks_estimated: Vec<bool>, pub next_button: usize }
pub fn next_state(current: &SessionState, record: &HandRecord) -> SessionState;   // spec § 8
// solver_cache.rs
pub struct SolverCache { /* Mutex<HashMap<(i64, i64), Arc<PushFoldSolution>>>, 256 entrées au plus */ }
impl SolverCache { pub fn new() -> Self; }
impl PushFoldSource for &SolverCache { … }   // clé : (S × 100 arrondi, q × 10 000 arrondi)
```

`prev_id` et `next_id` suivent `seq` dans la session. `DecisionHeadline` d'une main : la première décision dont `node` n'est pas nul ; à défaut, la première décision.

- [ ] **Step 1 : écrire les tests qui échouent** dans `tests/hands.rs`. `hu_session()` crée une session « HU » de 2 joueurs, tapis de départ 3 600, niveau 200/400, puis `PATCH stacks: [3600, 8000]`.

| Test | Scénario | Attendu |
|---|---|---|
| `main_b_end_to_end` | `POST …/hands {line: "s k9s a", draft: false}` | `201` ; `canonical == "s K9s a"` ; 1 décision : `node == "SbOpen"`, `best == ["jam"]`, `quality == "ApproxModel"`, EV tapis ≈ 0,5576 ; puis `GET /api/sessions/{id}` : `ctx.stacks == [4000, 7600]`, `ctx.default_button == 1`, 1 main avec `headline.best == ["jam"]` |
| `invalid_line_is_422` | `{line: "s aj a"}` | `422`, `diagnostics[0].code == "suited_manquant"` ; aucune main créée |
| `draft_stores_anything` | `{line: "s aj ???", draft: true}` | `201`, `is_draft`, `record == null`, `decisions == []` ; état de session inchangé |
| `draft_then_complete` | `PUT /api/hands/{id} {line: "s k9s a", draft: false}` sur ce brouillon | `200`, plus brouillon, 1 décision ; l'état de session avance (dernière main) |
| `undetermined_result_flags_stacks` | `{line: "s asks a c"}` | `stacks_estimated == [true, true]`, `ctx.stacks == [3600, 8000]` |
| `editing_an_old_hand_keeps_session_state` | 2 mains enregistrées (`s k9s a` puis `ajo`) ; `PUT` de la première avec `s k9s f` | la première a `played == "fold"` et `ev_loss_bb ≈ 1,0576` ; `ctx.stacks` et `default_button` de la session inchangés |
| `editing_uses_the_stored_context` | après 2 mains, `PUT` de la première avec la même ligne | `record.start_stacks == [3600, 8000]` (contexte d'origine, pas les tapis courants) |
| `delete_cascades` | `DELETE /api/hands/{id}` puis `GET` | `204` puis `404` ; plus aucune ligne dans `decisions` pour cette main |
| `prev_next` | 3 mains | `prev_id` et `next_id` de la deuxième pointent vers la première et la troisième |
| `three_way_flop_counter` | session à 3 joueurs, tapis 5 000, niveau 100/200 ; ligne `b asjd 450 c c kh7s2d` | `flops_3way == 1` |
| `level_override_persists` | session à 2 joueurs, tapis 3 600, niveaux `[100/200, 200/400]` ; ligne `n400 s k9s a` | `ctx.level_index == 1` |
| `export_contains_everything` | `GET /api/export` après 2 sessions et 3 mains | objet avec `sessions` (2), chacune avec ses `hands` et leurs `decisions` ; `notation` et `ctx` présents |

Et dans `tests/pushfold.rs` :

| Test | Requête | Attendu |
|---|---|---|
| `chart` | `GET /api/pushfold?stack_bb=10&sb_post=0.5` | `200` ; `jam` et `call` de longueur 169 ; `sb_value_bb ≈ −0,04537` |
| `default_small_blind` | sans `sb_post` | même réponse |
| `out_of_domain` | `stack_bb=0.3` ; `stack_bb=abc` | `422` |
| `cache_returns_the_same_solution` | deux appels à `stack_bb=10` et `10.004` | même `iterations` et mêmes tableaux (clé arrondie à 0,01) |

- [ ] **Step 2 : vérifier l'échec.** Run : `cargo test -p server`. Attendu : échecs sur les nouvelles routes.

- [ ] **Step 3 : implémenter.** `POST …/hands` : charger la session, construire le `SessionCtx`, `parse_line` ; hors brouillon et `!can_save` → `422 InvalidLine` ; sinon, dans **une transaction** : insérer la main (`seq` = max + 1, `ctx_json` = contexte utilisé), insérer les décisions de `analyse_hand(&record, &mut &*state.solver)`, appliquer `next_state` à la session. `PUT` : ré-analyser avec le `ctx_json` stocké, remplacer les décisions, appliquer `next_state` seulement si la main est la dernière de la session. Le solveur s'exécute dans `tokio::task::spawn_blocking`.

- [ ] **Step 4 : vérifier.** Run : `cargo test -p server --release`. Attendu : tous verts.

- [ ] **Step 5 : commit.** `git commit -m "feat(server): hands, push/fold chart and export endpoints"`.

---

### Task 10: Types partagés et module WebAssembly

**Files:**
- Create: `crates/engine-wasm/Cargo.toml`, `crates/engine-wasm/src/lib.rs`, `crates/engine-wasm/tests/web.rs`
- Create: `scripts/gen-types.sh`, `scripts/build-wasm.sh`
- Create: `web/src/lib/types/` (généré, versionné)
- Modify: `crates/engine/Cargo.toml` (feature `ts` → dépendance optionnelle `ts-rs`), dérivations `TS` dans `engine` et `server::models`, `.github/workflows/ci.yml`

**Interfaces:**
- Produces (WebAssembly) : `parse_line(ctx_json: &str, line: &str) -> String` (JSON d'un `ParseResult` ; si `ctx_json` est invalide, JSON `{"error": "..."}`) ; `engine_version() -> String`. La crate dépend de `engine` avec `default-features = false` : ni table d'équités, ni solveur, ni analyse dans le module.
- Produces (TypeScript, un fichier par type dans `web/src/lib/types/`) : `Card` (= `string`), `Street`, `Position`, `Action`, `Legal`, `Level`, `SessionCtx`, `ActionRecord`, `StreetRecord`, `VillainCards`, `HandRecord`, `HeroOutcome`, `Expect`, `Severity`, `Diagnostic`, `ParseResult`, `NodeKind`, `Quality`, `ActionEv`, `DecisionAnalysis`, `PushFoldSolution`, et tous les modèles des tâches 8 et 9. Les `i64` sont exportés en `number`.
- Produces : `scripts/gen-types.sh` (`TS_RS_EXPORT_DIR=web/src/lib/types cargo test --workspace --features engine/ts export_bindings`) ; `scripts/build-wasm.sh` (`wasm-pack build crates/engine-wasm --release --target web --out-dir ../../web/src/lib/engine-pkg`).

- [ ] **Step 1 : écrire le test WebAssembly qui échoue** dans `crates/engine-wasm/tests/web.rs` (`wasm-bindgen-test`, exécution sous Node) :

```rust
#[wasm_bindgen_test]
fn parses_main_a() {
    let ctx = r#"{"players":["Héros","Léa","Marc"],"hero":0,"stacks":[6400,4150,9800],"levels":[{"sb":100,"bb":200}],"level_index":0,"default_button":0}"#;
    let out: serde_json::Value = serde_json::from_str(&parse_line(ctx, "basjd450fckh7s2dx350c9sxxjc900cg")).unwrap();
    assert_eq!(out["can_save"], true);
    assert_eq!(out["canonical"], "b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g");
    assert_eq!(out["record"]["final_stacks"], serde_json::json!([8200, 4050, 8100]));
}

#[wasm_bindgen_test]
fn bad_context_is_reported() {
    let out: serde_json::Value = serde_json::from_str(&parse_line("{", "b")).unwrap();
    assert!(out["error"].is_string());
}
```

- [ ] **Step 2 : vérifier l'échec.** Run : `wasm-pack test --node crates/engine-wasm`. Attendu : erreurs de compilation.

- [ ] **Step 3 : implémenter** `engine-wasm`, les dérivations `#[derive(TS)] #[ts(export)]` (derrière `cfg_attr(feature = "ts", …)` dans `engine`), les deux scripts.

- [ ] **Step 4 : vérifier.** Run : `wasm-pack test --node crates/engine-wasm && scripts/build-wasm.sh && ls -la web/src/lib/engine-pkg/*.wasm && scripts/gen-types.sh && ls web/src/lib/types | wc -l`. Attendu : 2 tests verts ; un fichier `.wasm` de moins de 1 Mo ; au moins 30 fichiers `.ts`.

- [ ] **Step 5 : CI.** Ajouter au workflow : `wasm-pack test --node crates/engine-wasm`, puis `scripts/gen-types.sh && git diff --exit-code web/src/lib/types`.

- [ ] **Step 6 : commit.** `git commit -m "feat(engine): wasm notation module and shared TypeScript types"`.

---

### Task 11: Front — socle et sessions

**Files:**
- Create: `web/package.json`, `web/svelte.config.js`, `web/vite.config.ts`, `web/tsconfig.json`, `web/src/app.html`, `web/src/app.css`
- Create: `web/src/routes/+layout.ts`, `web/src/routes/+layout.svelte`, `web/src/routes/+page.svelte`
- Create: `web/src/lib/api.ts`, `web/src/lib/format.ts`
- Test: `web/src/lib/format.test.ts`
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes : types de `web/src/lib/types/` (tâche 10) ; API des tâches 8 et 9.
- Produces (`format.ts`) :

```ts
export function fmtChips(n: number): string;                 // 6400 → "6 400" (U+202F)
export function fmtBb(x: number, digits?: number): string;   // 2.25 → "2,25 bb" ; digits par défaut 2, zéros finaux retirés ("32 bb", "20,8 bb")
export function fmtEv(x: number): string;                    // 0.5576 → "+0,56 bb" ; -0.5 → "−0,50 bb" ; 0 → "0,00 bb"
export function fmtPct(x: number, digits?: number): string;  // 0.35 → "35 %" (U+202F avant %)
export function parseLevels(text: string): Level[] | null;   // "25/50, 50/100" → [{sb:25,bb:50},{sb:50,bb:100}]
```

- Produces (`api.ts`) : `listSessions()`, `createSession(body: NewSession)`, `getSession(id)`, `patchSession(id, body: SessionPatch)`, `saveHand(sessionId, body: HandInput)`, `getHand(id)`, `updateHand(id, body: HandInput)`, `deleteHand(id)`, `getPushFold(stackBb, sbPost)`. Chaque fonction renvoie `Promise<T>` et lève `ApiFailure { status: number; body: unknown }` hors 2xx.

Configuration : `adapter-static` avec `fallback: 'index.html'` ; `+layout.ts` exporte `ssr = false` et `prerender = false` ; en développement, Vite relaie `/api` vers `http://127.0.0.1:8080`.

- [ ] **Step 1 : créer le projet.** `npx sv create web` (modèle minimal, TypeScript), ajouter `@sveltejs/adapter-static`, `vitest`, `@testing-library/svelte`, `jsdom`. Scripts npm : `dev`, `build`, `check` (`svelte-check`), `test` (`vitest run`).

- [ ] **Step 2 : écrire les tests qui échouent** dans `format.test.ts` :

```ts
const NNBSP = ' ';
test('chips', () => { expect(fmtChips(6400)).toBe(`6${NNBSP}400`); expect(fmtChips(950)).toBe('950'); expect(fmtChips(1234567)).toBe(`1${NNBSP}234${NNBSP}567`); });
test('bb', () => { expect(fmtBb(2.25)).toBe('2,25 bb'); expect(fmtBb(32)).toBe('32 bb'); expect(fmtBb(20.75, 1)).toBe('20,8 bb'); });
test('ev', () => { expect(fmtEv(0.5576)).toBe('+0,56 bb'); expect(fmtEv(-0.5)).toBe('−0,50 bb'); expect(fmtEv(0)).toBe('0,00 bb'); expect(fmtEv(-0.004)).toBe('0,00 bb'); });
test('pct', () => { expect(fmtPct(0.35)).toBe(`35${NNBSP}%`); expect(fmtPct(0.5294)).toBe(`53${NNBSP}%`); expect(fmtPct(0.5988, 1)).toBe(`59,9${NNBSP}%`); });
test('levels', () => {
  expect(parseLevels('25/50, 50/100,100/200')).toEqual([{ sb: 25, bb: 50 }, { sb: 50, bb: 100 }, { sb: 100, bb: 200 }]);
  expect(parseLevels('100/50')).toBeNull(); expect(parseLevels('abc')).toBeNull(); expect(parseLevels('')).toBeNull();
});
```

- [ ] **Step 3 : vérifier l'échec.** Run : `npm --prefix web test`. Attendu : fonctions absentes.

- [ ] **Step 4 : implémenter** `format.ts`, `api.ts`, la mise en page (police à chasse fixe pour la ligne et la grille, thème sombre, couleurs d'action : rouge `#d9534f`, vert `#3fa66a`, bleu `#4a7fd4`) et la page `/` de la spec § 10.1 : liste des sessions, formulaire « Nouvelle session » aux cinq libellés exacts de la spec (« Nom », « Joueurs », « Siège du héros », « Tapis de départ », « Niveaux »), validé côté client (2 ou 3 joueurs, niveaux par `parseLevels`), `Entrée` pour créer puis navigation vers `/s/{id}`.

- [ ] **Step 5 : vérifier.** Run : `npm --prefix web test && npm --prefix web run check && npm --prefix web run build`. Attendu : tests verts, aucun diagnostic, dossier `web/build/` avec `index.html`. Puis à la main : serveur en mode `dev` avec `WEB_DIR=web/build`, créer une session dans le navigateur.

- [ ] **Step 6 : CI.** Job `web` : `npm ci`, `scripts/build-wasm.sh`, `npm test`, `npm run check`, `npm run build`.

- [ ] **Step 7 : commit.** `git commit -m "feat(web): scaffold, French formatting, sessions page"`.

---

### Task 12: Front — écran de saisie

**Files:**
- Create: `web/src/lib/engine.ts`, `web/src/lib/keys.ts`, `web/src/lib/describe.ts`
- Create: `web/src/lib/components/Ribbon.svelte`, `HandLine.svelte`, `ReviewBand.svelte`, `GuideBand.svelte`, `HandList.svelte`, `HelpPanel.svelte`
- Create: `web/src/routes/s/[id]/+page.svelte`, `web/src/routes/s/[id]/+page.ts`
- Test: `web/src/lib/keys.test.ts`, `web/src/lib/describe.test.ts`, `web/src/lib/components/HandLine.test.ts`

**Interfaces:**
- Consumes : `web/src/lib/engine-pkg` (tâche 10), types, `api.ts`, `format.ts`.
- Produces :

```ts
// engine.ts
export async function initEngine(wasmBytes?: BufferSource): Promise<void>;  // charge le module une fois ; sous Vitest, passer les octets du fichier .wasm (initSync)
export function parseLine(ctx: SessionCtx, line: string): ParseResult;      // lève si le module n'est pas chargé
// keys.ts
export type KeyLike = { code: string; key: string; ctrlKey: boolean; altKey: boolean; metaKey: boolean };
export function digitFromKey(e: KeyLike): string | null;                    // "0".."9" pour Digit0..Digit9 sans Ctrl/Alt/Méta, sinon null
export type Shortcut = 'save' | 'draft' | 'recall' | 'duplicate' | 'levelUp' | 'levelDown' | 'help' | 'clear' | 'openLast';
export function shortcutFromKey(e: KeyLike, lineIsEmpty: boolean): Shortcut | null;
// describe.ts
export function reviewLines(record: HandRecord): { label: string; text: string }[];
export function guideText(expect: Expect, ctx: SessionCtx, record: HandRecord | null): string;
export function summaryText(h: HandSummary): string;
```

Textes de `describe.ts` (mot pour mot) :
- Libellés de street : « Préflop », « Flop », « Turn », « River ».
- Actions : « {nom} ({BTN|SB|BB}) » au préflop, « {nom} » ensuite ; verbes « passe », « check », « paie », « mise {n} ({p} %) », « relance à {n} ({x} bb) » au préflop et « relance à {n} ({p} %) » ensuite, « tapis {n} ». Actions séparées par ` · `. Les actions implicites ne sont pas affichées.
- Guide : « Tes cartes ? (ex. asjd, ajo, 99) » ; « À {nom} de parler : [F] passer · [C] payer {n} · [nombre] relancer à… · [A] tapis {n} » ; sans mise en face : « À {nom} de parler : [X] check · [nombre] miser… · [A] tapis {n} » ; « Flop ? (3 cartes) » ; « Turn ? (1 carte) » ; « River ? (1 carte) » ; « Résultat ? [G] gagné · [P] perdu · [E] égalité » ; « Main terminée » ; seconde ligne constante : « Entrée : valider et analyser · Ctrl+Entrée : brouillon · ↑ : main précédente · ? : aide ».
- Résumé de liste : « {coup recommandé} · EV perdue {ev} · {badge} », ou « Pas de référence », ou « brouillon ».

- [ ] **Step 1 : écrire les tests qui échouent.**

`keys.test.ts` :

```ts
const k = (code: string, key: string, mods: Partial<KeyLike> = {}): KeyLike => ({ code, key, ctrlKey: false, altKey: false, metaKey: false, ...mods });
test('top-row digits work on AZERTY without Shift', () => {
  expect(digitFromKey(k('Digit4', "'"))).toBe('4');
  expect(digitFromKey(k('Digit0', 'à'))).toBe('0');
  expect(digitFromKey(k('Digit4', '4'))).toBe('4');
  expect(digitFromKey(k('Digit4', '4', { ctrlKey: true }))).toBeNull();
  expect(digitFromKey(k('KeyA', 'a'))).toBeNull();
});
test('shortcuts', () => {
  expect(shortcutFromKey(k('Enter', 'Enter'), false)).toBe('save');
  expect(shortcutFromKey(k('Enter', 'Enter'), true)).toBe('openLast');
  expect(shortcutFromKey(k('Enter', 'Enter', { ctrlKey: true }), false)).toBe('draft');
  expect(shortcutFromKey(k('ArrowUp', 'ArrowUp'), true)).toBe('recall');
  expect(shortcutFromKey(k('ArrowUp', 'ArrowUp'), false)).toBeNull();
  expect(shortcutFromKey(k('ArrowUp', 'ArrowUp', { ctrlKey: true }), false)).toBe('levelUp');
  expect(shortcutFromKey(k('ArrowDown', 'ArrowDown', { ctrlKey: true }), false)).toBe('levelDown');
  expect(shortcutFromKey(k('KeyD', 'd', { ctrlKey: true }), false)).toBe('duplicate');
  expect(shortcutFromKey(k('Escape', 'Escape'), false)).toBe('clear');
  expect(shortcutFromKey(k('Slash', '?'), false)).toBe('help');
});
```

`describe.test.ts` (charge le module WebAssembly réel, contexte de la main A) :

```ts
test('review of main A', () => {
  const rec = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900c').record!;
  expect(reviewLines(rec).map((l) => `${l.label}|${l.text}`)).toEqual([
    'Préflop|Héros (BTN) relance à 450 (2,25 bb) · Léa (SB) passe · Marc (BB) paie',
    `Flop|K♥ 7♠ 2♦ · pot 1${NNBSP}000 (5 bb) · Marc check · Héros mise 350 (35${NNBSP}%) · Marc paie`,
    `Turn|9♠ · pot 1${NNBSP}700 (8,5 bb) · Marc check · Héros check`,
    `River|J♣ · pot 1${NNBSP}700 (8,5 bb) · Marc mise 900 (53${NNBSP}%) · Héros paie`,
  ]);
});
test('guide', () => {
  expect(guideText(parseLine(ctxA, '').expect, ctxA, null)).toBe('Tes cartes ? (ex. asjd, ajo, 99)');
  const r = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900');
  expect(guideText(r.expect, ctxA, r.record)).toBe(`À Héros de parler : [F] passer · [C] payer 900 · [nombre] relancer à… · [A] tapis 5${NNBSP}600`);
  expect(guideText(parseLine(ctxA, 'basjd450fc').expect, ctxA, null)).toBe('Flop ? (3 cartes)');
});
```

`HandLine.test.ts` (Testing Library, `saveHand` simulé qui se résout après 50 ms) :

| Test | Geste | Attendu |
|---|---|---|
| `double_enter_saves_once` | taper `s k9s a`, `Entrée` deux fois de suite | `saveHand` appelé 1 fois ; ligne vidée après la réponse |
| `azerty_digit_is_inserted` | `keydown` avec `code: 'Digit4', key: "'"` | la ligne contient `4`, pas `'` |
| `invalid_line_is_not_sent` | taper `s aj a`, `Entrée` | `saveHand` non appelé ; message « Précise s (assorties) ou o (dépareillées) » visible |
| `draft_is_sent_even_when_invalid` | taper `s aj a`, `Ctrl+Entrée` | `saveHand` appelé avec `draft: true` |
| `no_advice_before_validation` | taper `s k9s a` sans valider | le texte de la page ne contient ni « TAPIS » ni « EV » |
| `server_422_shows_diagnostics` | `saveHand` rejette avec `ApiFailure{422, {diagnostics:[…]}}` | message du diagnostic affiché, ligne conservée |

- [ ] **Step 2 : vérifier l'échec.** Run : `scripts/build-wasm.sh && npm --prefix web test`. Attendu : modules absents.

- [ ] **Step 3 : implémenter** `engine.ts`, `keys.ts`, `describe.ts`, les composants et la page `/s/{id}` selon la spec § 10.2. `HandLine` tient le texte brut, appelle `parseLine` à chaque changement, affiche la forme canonique en cours, souligne les plages des diagnostics, garde le focus, et se verrouille pendant un enregistrement. `Ctrl+↑/↓` appelle `patchSession` avec `level_index`. `Ctrl+D` recopie la `notation` de la dernière main dans la ligne, comme nouvelle main. `↑` sur ligne vide recharge la `notation` de la dernière main et passe en mode modification (`updateHand`). Symboles de couleurs : `♠ ♥ ♦ ♣`.

- [ ] **Step 4 : vérifier.** Run : `npm --prefix web test && npm --prefix web run check`. Attendu : tous verts. Puis à la main, serveur en mode `dev` : taper la main A en 32 caractères, vérifier le bandeau de relecture contre la maquette de la spec § 10.2, `Entrée`, la main apparaît dans la liste avec « Pas de référence ».

- [ ] **Step 5 : commit.** `git commit -m "feat(web): keyboard hand entry screen"`.

---

### Task 13: Front — écran de résultat et parcours de bout en bout

**Files:**
- Create: `web/src/lib/result.ts`, `web/src/lib/components/RangeGrid.svelte`, `Badge.svelte`, `EvTable.svelte`
- Create: `web/src/routes/s/[id]/h/[hid]/+page.svelte`, `web/src/routes/s/[id]/h/[hid]/+page.ts`
- Create: `web/playwright.config.ts`, `web/e2e/parcours.spec.ts`
- Test: `web/src/lib/result.test.ts`
- Modify: `web/package.json` (script `e2e`), `.github/workflows/ci.yml`

**Interfaces:**
- Consumes : `DecisionAnalysis`, `PushFoldSolution`, `HandView`, `getHand`, `getPushFold`, `format.ts`, `reviewLines`.
- Produces (`result.ts`) :

```ts
export const ACTION_LABEL: Record<string, string>;   // jam: 'Tapis', fold: 'Passer', call: 'Payer', check: 'Check', limp: 'Limp', raise: 'Relance', bet: 'Mise'
export function recommendedLabel(d: DecisionAnalysis): string;   // 'TAPIS' | 'PASSER' | 'PAYER' | 'TAPIS ou PASSER (indifférent)' | 'PAYER ou PASSER (indifférent)'
export function verdictText(d: DecisionAnalysis): string;        // 'Ton coup : tapis · ✓ Meilleur coup · EV perdue 0,00 bb'
export function badge(d: DecisionAnalysis): { label: string; tooltip: string };
export type Cell = { index: number; label: string; freq: number; evAction: number; evFold: number };
export function gridCells(sol: PushFoldSolution, node: NodeKind, side: 'hero' | 'villain'): Cell[];   // 169 cases, ordre de la grille
export function rangeShare(sol: PushFoldSolution, node: NodeKind, side: 'hero' | 'villain'): number;   // part des 1 326 combos
```

Pour `SbOpen`, côté héros : fréquences de tapis ; côté adversaire : fréquences de call. Pour `BbVsJam`, l'inverse. Textes et couleurs : spec § 7.2, § 7.3, § 10.3.

- [ ] **Step 1 : écrire les tests qui échouent** dans `result.test.ts`, à partir d'un `DecisionAnalysis` de la main B et d'une `PushFoldSolution` de 169 cases construite à la main (`jam[18] = 1`, reste à 0) :

| Test | Entrée | Attendu |
|---|---|---|
| `recommended_single` | `best: ['jam']` | `'TAPIS'` |
| `recommended_indifferent` | `best: ['jam','fold']`, `node: 'SbOpen'` | `'TAPIS ou PASSER (indifférent)'` |
| `verdict_best` | `played: 'jam'`, `ev_loss_bb: 0` | `'Ton coup : tapis · ✓ Meilleur coup · EV perdue 0,00 bb'` |
| `verdict_loss` | `played: 'fold'`, `ev_loss_bb: 1.0576` | `'Ton coup : passer · EV perdue 1,06 bb'` |
| `verdict_outside_model` | `played: 'limp'`, `ev_loss_bb: null`, `note` | `'Ton coup : limp · ' + note` |
| `badge_labels` | qualités `Exact`, `ApproxModel`, `NoReference` | libellés de la spec § 7.2 ; l'infobulle de `ApproxModel` contient la phrase de la spec § 10.3 |
| `grid_order` | `gridCells(sol, 'SbOpen', 'hero')` | 169 cases ; `cells[0].label == 'AA'`, `cells[1].label == 'AKs'`, `cells[13].label == 'AKo'`, `cells[18].freq == 1` |
| `range_share_weights_combos` | solution avec tapis sur AA seulement | `6 / 1326` |
| `villain_side` | `gridCells(sol, 'SbOpen', 'villain')` | fréquences tirées de `sol.call` |

- [ ] **Step 2 : vérifier l'échec.** Run : `npm --prefix web test`. Attendu : module absent.

- [ ] **Step 3 : implémenter** `result.ts`, les composants et la page de résultat (spec § 10.3). `RangeGrid` : grille CSS 13×13, fond de chaque case en dégradé dur au prorata de la fréquence (couleur d'action, puis bleu), case du héros encadrée, survol ou clic → panneau de détail. Touches : `G` bascule le côté ; `←`/`→` décisions ; `↑`/`↓` mains (`prev_id`, `next_id`) ; `Échap` retour à `/s/{id}`. Décision « Pas de référence » : la raison à la place du coup recommandé, relecture complète de la main en dessous, pas de grille.

- [ ] **Step 4 : vérifier.** Run : `npm --prefix web test && npm --prefix web run check`. Attendu : tous verts.

- [ ] **Step 5 : écrire le test de bout en bout** `web/e2e/parcours.spec.ts`. `playwright.config.ts` démarre `cargo run -p server --release` avec `AUTH_MODE=dev`, `DATABASE_URL=sqlite::memory:`, `WEB_DIR=web/build`, et attend `/api/health`.

```ts
test('main B : de la saisie au résultat', async ({ page }) => {
  await page.goto('/');
  await page.getByLabel('Nom').fill('HU test');
  await page.getByLabel('Joueurs').fill('Héros, Marc');
  await page.getByLabel('Tapis de départ').fill('3600');
  await page.getByLabel('Niveaux').fill('200/400');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\/s\/\d+$/);
  const t0 = Date.now();
  await page.keyboard.type('s k9s a');
  await expect(page.getByTestId('hand-row')).toHaveCount(0);     // aucun résultat avant validation
  await expect(page.getByTestId('recommended')).toHaveCount(0);
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('hand-row').first()).toContainText('Tapis');
  expect(Date.now() - t0).toBeLessThan(3000);
  await page.keyboard.press('Enter');                             // ligne vide → résultat
  await expect(page.getByTestId('recommended')).toHaveText('TAPIS');
  await expect(page.getByTestId('ev-table')).toContainText('+0,56 bb');
  await expect(page.getByTestId('ev-table')).toContainText('−0,50 bb');
  await expect(page.getByTestId('verdict')).toContainText('EV perdue 0,00 bb');
  await expect(page.getByTestId('badge')).toContainText('Approché');
  await expect(page.getByTestId('cell-18')).toHaveClass(/hero/);
  await page.keyboard.press('Escape');
  await expect(page).toHaveURL(/\/s\/\d+$/);
});

test('main A : forme canonique et tapis finaux', async ({ page }) => {
  // createSession : fonction locale du fichier, qui remplit le formulaire comme dans le premier test.
  // Tapis de départ 6 400 pour tous ; les deux entêtes « v » fixent ceux de Léa et de Marc.
  await createSession(page, { name: 'Vendredi', players: 'Héros, Léa, Marc', stack: '6400', levels: '100/200' });
  await page.keyboard.type('v4150v9800basjd450fckh7s2dx350c9sxxjc900cg');
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('hand-row').first()).toContainText('b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g');
  await expect(page.getByTestId('ribbon')).toContainText('8 200');
  await expect(page.getByTestId('ribbon')).toContainText('4 050');
  await expect(page.getByTestId('ribbon')).toContainText('8 100');
  await expect(page.getByTestId('hand-row').first()).toContainText('Pas de référence');
});
```

Ajouter les attributs `data-testid` cités (`hand-row`, `ribbon`, `recommended`, `ev-table`, `verdict`, `badge`, `cell-{index}`) aux composants.

- [ ] **Step 6 : vérifier.** Run : `npm --prefix web run build && npm --prefix web run e2e`. Attendu : 2 tests verts.

- [ ] **Step 7 : CI.** Ajouter `npx playwright install --with-deps chromium && npm run e2e` au job `web`.

- [ ] **Step 8 : commit.** `git commit -m "feat(web): result screen with range grid, end-to-end tests"`.

---

### Task 14: Déploiement, sauvegardes et recette

**Files:**
- Create: `deploy/Dockerfile`, `deploy/compose.yml`, `deploy/litestream.yml`, `deploy/.env.example`
- Create: `deploy/check-exposure.sh`, `deploy/restore-test.sh`
- Create: `docs/deploiement.md`, `docs/mesures-saisie.md`
- Create: `.github/workflows/image.yml`

**Interfaces:**
- Consumes : binaire `server`, dossier `web/build`, variables de la spec § 9.
- Produces : image `ghcr.io/<compte>/poker-solver:<sha>` pour `linux/amd64` ; services compose `app` et `litestream` ; base dans le volume `/data/app.db`.

Contenu imposé :
- `Dockerfile`, quatre étapes dans cet ordre : `wasm` (Rust 1.100 + `wasm-pack`, produit le module de la notation) ; `web` (Node 24 : `npm ci`, copie du module depuis l'étape `wasm`, `npm run build`) ; `server` (`cargo build -p server --release`) ; étape finale `debian:bookworm-slim` avec `ca-certificates`, binaire dans `/app/server`, front dans `/app/web`, utilisateur non root, `EXPOSE 8080`.
- `compose.yml` : `app` (`mem_limit: 256m`, `memswap_limit: 256m`, `cpus: 1.0`, `ports: ["127.0.0.1:8080:8080"]`, volume `poker-data:/data`, `restart: unless-stopped`, variables `AUTH_MODE=tailscale`, `ALLOWED_LOGINS` depuis `.env`) ; `litestream` (image `litestream/litestream:0.5.18`, `mem_limit: 128m`, `cpus: 0.25`, même volume, commande `replicate`).
- `litestream.yml` : réplique S3 de `/data/app.db`, point d'accès, compartiment et clés lus dans l'environnement (`LITESTREAM_ACCESS_KEY_ID`, `LITESTREAM_SECRET_ACCESS_KEY`, `REPLICA_BUCKET`, `REPLICA_ENDPOINT`).
- `check-exposure.sh` : échoue si `ss -ltnH` montre le port 8080 ailleurs que sur `127.0.0.1`, si `docker ps --format '{{.Ports}}'` contient `0.0.0.0` ou `:::` pour ce projet, ou si `tailscale funnel status` signale un Funnel actif.
- `restore-test.sh` : `litestream restore` vers un fichier temporaire, `sqlite3 … "PRAGMA integrity_check"` doit répondre `ok`, puis compare `SELECT count(*) FROM hands` avec la base de production ; code de sortie non nul à la moindre différence.
- `image.yml` : sur `push` vers `main`, construit et pousse l'image vers GHCR.

- [ ] **Step 1 : construire et tester l'image en local.** Run : `docker build -f deploy/Dockerfile -t poker-solver:dev . && docker run --rm -d --name ps-test -e AUTH_MODE=dev -e DATABASE_URL=sqlite:///tmp/t.db -p 127.0.0.1:18080:8080 --memory 256m poker-solver:dev && sleep 3 && curl -s 127.0.0.1:18080/api/health && curl -s -o /dev/null -w '%{http_code}\n' 127.0.0.1:18080/ ; docker rm -f ps-test`. Attendu : `{"status":"ok",…}` puis `200`.

- [ ] **Step 2 : écrire `docs/deploiement.md`**, procédure numérotée, dans cet ordre :
  1. **Test du port 443, avant tout le reste** : sur le VPS, `sudo ss -ltnp | grep ':443 '` pour voir qui écoute ; puis `tailscale serve --bg --https=443 http://127.0.0.1:8080` ; vérifier que le site perso répond toujours sur son adresse publique. S'il ne répond plus : `tailscale serve --https=443 off`, puis `tailscale serve --bg --https=8443 http://127.0.0.1:8080`, et noter le port retenu.
  2. Actions de l'utilisateur : activer le HTTPS dans la console Tailscale ; renommer la machine avec un nom neutre ; créer le compartiment de stockage objet et ses clés.
  3. Copier `deploy/` sur le VPS, créer `.env` depuis `.env.example`, `docker compose pull && docker compose up -d`.
  4. Contrôles : `deploy/check-exposure.sh` ; ouvrir `https://<machine>.<tailnet>.ts.net` depuis un appareil du tailnet ; refaire l'essai Tailscale coupé (doit échouer) ; scanner l'IP publique depuis un téléphone en 4G.
  5. Sauvegarde : attendre une minute, `deploy/restore-test.sh`.
  6. Mise à jour : `docker compose pull && docker compose up -d` ; retour arrière par l'étiquette d'image précédente.

- [ ] **Step 3 : déployer sur le VPS** en suivant `docs/deploiement.md`. Attendu : `deploy/check-exposure.sh` affiche `OK` et sort avec le code 0 ; `curl -s https://<machine>.<tailnet>.ts.net/api/health` répond depuis le poste de développement.

- [ ] **Step 4 : vérifier la sauvegarde.** Créer une session et 3 mains dans l'application déployée, puis run : `deploy/restore-test.sh`. Attendu : `integrity_check: ok`, `hands: 3 = 3`.

- [ ] **Step 5 : vérifier la mémoire.** Saisir 50 mains (script `curl` en boucle sur `POST …/hands` depuis le VPS, avec l'en-tête d'identité), puis run : `docker stats --no-stream --format '{{.Name}} {{.MemUsage}}'`. Attendu : `app` sous 256 MiB. Noter la valeur dans `docs/deploiement.md`.

- [ ] **Step 6 : recette chronométrée par l'utilisateur.** Créer `docs/mesures-saisie.md` avec un tableau à remplir (n° de main, type préflop ou river, frappes, secondes, correction après validation oui/non) et les trois cibles de la spec § 12, point 8. L'utilisateur saisit 20 mains réelles et remplit le tableau ; le résultat est commité tel quel, cibles atteintes ou non.

- [ ] **Step 7 : commit.** `git commit -m "chore(deploy): docker image, tailscale serve, litestream backup, runbook"`.

---

## Critères de sortie du jalon

Reprendre un à un les huit points de la spec § 12 et cocher : main B (tâche 13, test de bout en bout) ; main A (tâches 5 et 13) ; valeurs de contrôle du solveur (tâche 3) ; CI verte ; adresse `*.ts.net` et contrôle d'exposition (tâche 14, étape 3) ; restauration (étape 4) ; mémoire (étape 5) ; test chronométré (étape 6).

## Ce que ce plan ne couvre pas

Jalon 1.2 et suivants : crate `worker`, file de jobs, arbres préflop complets, intégration de `postflop-solver`, barème de notes, bilan, export PHH et test différentiel contre pokerkit. Deux mesures du rapport peuvent démarrer en parallèle de ce jalon sans en dépendre : le run de référence R1 et le prototype R4 (rapport § 4.1).
