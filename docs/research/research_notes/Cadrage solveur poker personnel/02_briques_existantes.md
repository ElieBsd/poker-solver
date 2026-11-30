# Inventaire des briques open source pour un solveur / IA de NLHE (état au 30 novembre 2026)

Méthode : métadonnées (étoiles, licence SPDX, dernier push, archivage) lues via l'API GitHub le 2026-11-30 ; README, `Cargo.toml`, `LICENSE` et sources lus directement dans les dépôts (fichiers bruts). Les chiffres de performance sont ceux **publiés par les auteurs ou par des tiers** ; je n'ai exécuté aucun solveur. « Non vérifié » = je n'ai pas pu confirmer sur une source primaire.

Convention : « dernier commit » = dernier commit de la branche par défaut quand je l'ai lu ; « dernier push » = champ `pushed_at` de l'API (peut concerner une autre branche).

---

## Q1. `b-inary/postflop-solver` est-il encore la meilleure base fin 2026 ? Existe-t-il un fork maintenu ou un moteur Rust/C++ plus récent qui le remplace ? Que couvre-t-il exactement ?

### Takeaway
`postflop-solver` reste le cœur HU postflop open source le mieux **validé par des tiers** (résultats alignés sur PioSOLVER et GTO+, vitesse équivalente ou supérieure), et il couvre déjà rake, donk bets, arbres de mises riches, node locking, sauvegarde/chargement et stockage tronqué ; mais il est gelé depuis le 2023-10-01 et **aucun fork ne s'est imposé** (le mieux noté a 16 étoiles, dernier commit 2024-10). Le seul challenger sérieux apparu est **GTOpen** (Rust, Apache-2.0, juin 2026) : beaucoup plus large (préflop 2–9 joueurs, 3-way postflop bêta, CUDA, API HTTP) mais très jeune, auto-évalué, et son préflop est un **modèle** qui ne joue pas les flops.

### Cited Findings

#### 1.1 `b-inary/postflop-solver` (+ `desktop-postflop`, `wasm-postflop`)

- **État** : Rust, 387 étoiles, 205 forks, non archivé ; dernier commit sur `main` le 2023-10-01 (« docs: update README ») ; `pushed_at` = 2024-07-09 (push hors branche par défaut, contenu non identifié). `wasm-postflop` : 607 étoiles, dernier push 2023-10-01. `desktop-postflop` : 358 étoiles, dernier push 2023-11-13. — [postflop-solver](https://github.com/b-inary/postflop-solver), [wasm-postflop](https://github.com/b-inary/wasm-postflop), [desktop-postflop](https://github.com/b-inary/desktop-postflop)
- **Licence** : `license = "AGPL-3.0-or-later"` dans `Cargo.toml` ; copyright « 2022 Wataru Inariba ». Le README ne contient **aucune restriction supplémentaire** d'usage commercial ou non commercial au-delà de l'AGPL. — [Cargo.toml](https://github.com/b-inary/postflop-solver/blob/main/Cargo.toml), [README](https://github.com/b-inary/postflop-solver#license)
- **Annonce de suspension (issue #46, 2023-10-01, toujours ouverte, 12 commentaires)** : l'auteur développe désormais un solveur « as a business », ne mettra plus à jour les trois dépôts et ne répondra plus aux issues/PR ; il précise que les dépôts restent publics, qu'il est « perfectly fine to fork, redistribute, modify, etc., under the AGPL license », et qu'il pourrait lier un « worthy successor » dans le README. Aucun successeur n'est lié dans le README au 2026-11-30. — [issue #46](https://github.com/b-inary/postflop-solver/issues/46)
- **Avertissement de l'auteur sur la réutilisation** : « The direct use of this library by the users/developers is not a critical purpose by design. Therefore, breaking changes are often made without version changes. » La crate n'est pas publiée sur crates.io : le README demande une dépendance `git`. Version `0.1.0`. — [README](https://github.com/b-inary/postflop-solver#readme)
- **Algorithme** : Discounted CFR avec γ = 3,0 (au lieu de 2,0 dans l'article) et remise à zéro de la stratégie cumulée quand le nombre d'itérations est une puissance de 4. Aucune abstraction de mains ; seules les cartes turn/river isomorphes sont fusionnées. — [README, « Implementation details »](https://github.com/b-inary/postflop-solver#implementation-details)
- **Précision / mémoire** : flottants 32 bits, ou mode compressé « 16-bit integers with a single 32-bit floating-point scaling factor » par nœud. `memory_usage()` renvoie les deux estimations (4 octets vs 2 octets par élément) avant allocation ; `allocate_memory(enable_compression)`. — [README](https://github.com/b-inary/postflop-solver#implementation-details), [src/game/base.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/base.rs)
- **Features Cargo** : `bincode` (2.0.0-rc.3, sérialisation, par défaut), `rayon` (parallélisme, par défaut), `zstd` (compression des sauvegardes, désactivé par défaut), `custom-alloc` (allocateur dédié, **Rust nightly uniquement**, suppose une seule instance de `PostFlopGame` en cours de solve). Desktop Postflop l'active et note que sans lui « performance will be sacrificed ». — [README, « Crate features »](https://github.com/b-inary/postflop-solver#crate-features), [desktop-postflop README](https://github.com/b-inary/desktop-postflop#build)
- **Arbre de mises (`TreeConfig`)** : état initial flop / turn / river ; pot et stack effectif ; `rake_rate` et `rake_cap` ; tailles de mise par joueur et par street ; `turn_donk_sizes` / `river_donk_sizes` ; `add_allin_threshold`, `force_allin_threshold`, `merging_threshold` (algorithme « same as PioSOLVER »). Types de taille : relatif au pot, relatif à la mise précédente, `Additive`, `Geometric`, `AllIn`. `ActionTree` accepte des lignes ajoutées/supprimées à la main. — [src/action_tree.rs](https://github.com/b-inary/postflop-solver/blob/main/src/action_tree.rs), [CHANGES.md](https://github.com/b-inary/postflop-solver/blob/main/CHANGES.md)
- **Node locking** : présent en amont. `lock_current_strategy(&[f32])` verrouille main par main (une main dont toutes les fréquences sont ≤ 0 reste libre), `unlock_current_strategy()`, `current_locking_strategy()` ; à appeler après allocation et avant le solve. — [src/game/interpreter.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/interpreter.rs)
- **Sauvegarde / chargement** : `save_data_to_file` / `load_data_from_file` (niveau zstd 1–22 optionnel, plafond mémoire au chargement). **Stockage tronqué** : `set_target_storage_mode(BoardState::Turn)` supprime l'information river à la sérialisation ; l'exemple officiel passe de 11,50 MB à 0,79 MB, et précise que l'arbre rechargé « cannot access information after the river deal ». — [examples/file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs), [src/game/serialization.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/serialization.rs)
- **API de solve et de lecture** : `solve(game, max_iter, target_exploitability, print)` et `solve_step` (une itération, permet un solve interruptible) ; `compute_exploitability` ; navigation `play` / `back_to_root` / `apply_history` ; par nœud : `strategy()`, `expected_values(player)`, `equity(player)`, `weights`, `normalized_weights`. — [src/solver.rs](https://github.com/b-inary/postflop-solver/blob/main/src/solver.rs), [src/game/interpreter.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/interpreter.rs)
- **Parseur de ranges** intégré : `impl FromStr for Range`, `from_sanitized_str`, `to_string`. — [src/range.rs](https://github.com/b-inary/postflop-solver/blob/main/src/range.rs)
- **Bunching effect** : supporté jusqu'à 4 joueurs couchés (6-max), au prix d'un net ralentissement des nœuds terminaux. — [README](https://github.com/b-inary/postflop-solver#implementation-details)
- **Plateformes** : Desktop Postflop annonce x86-64 avec AVX2 (Haswell 2013+, Zen 2017+) et **Apple silicon M1+** (pas de binaire macOS distribué, à compiler soi-même) ; WASM Postflop tourne dans le navigateur, limité à 4 Go de mémoire. — [desktop-postflop README](https://github.com/b-inary/desktop-postflop#supported-environments)
- **Feuille de route abandonnée** (titre barré dans le README de Desktop Postflop) : sauvegarde/chargement des résultats, filtre de mains, « Node-locking feature », short deck, rapports agrégés multi-flops, mode entraînement GTO. L'API de node locking et de sauvegarde existe dans la bibliothèque ; l'état de chaque item dans l'interface n'a pas été vérifié. — [desktop-postflop README, « Roadmap »](https://github.com/b-inary/desktop-postflop#roadmap-in-order-of-priority)
- **Hors périmètre du moteur** : postflop **heads-up uniquement** (`[BetSizeOptions; 2]`, deux joueurs OOP/IP) ; pas de préflop ; pas de multiway. — [src/action_tree.rs](https://github.com/b-inary/postflop-solver/blob/main/src/action_tree.rs)

#### 1.2 Forks de `postflop-solver` (194 forks listés sur 205)

- **Aucun fork dominant** : le plus étoilé est `bkushigian/postflop-solver` (16 étoiles, « a fork … that I will be maintaining »), dernier commit sur `main` le 2024-10-07 (corrections clippy), dernier push 2025-01-03 ; branches de travail non fusionnées `jacob/aggregate_reports`, `bkushigian/issue14-serde-tree-config`, `v0.1.1`. — [bkushigian/postflop-solver](https://github.com/bkushigian/postflop-solver)
- `tonyyet/postflop-solver` (0 étoile, 2 commits des 2026-10-03/04) : « Node locking: hard/soft (RRN) locks, restricted vs unrestricted metrics, verification tests ». Code non relu. — [tonyyet/postflop-solver](https://github.com/tonyyet/postflop-solver)
- `moritzburghardt/postflop-solver` (1 étoile, push 2025-07-11) : lit une config et écrit les résultats en JSON. — [moritzburghardt/postflop-solver](https://github.com/moritzburghardt/postflop-solver)
- `sally358/postflop-solver-dpfe` (1 étoile, push 2026-07-18) : README parodique, contenu réel non établi. — [sally358/postflop-solver-dpfe](https://github.com/sally358/postflop-solver-dpfe)
- **Dérivés qui prouvent que le cœur est encore utilisé en 2026** : `DeepBorys/SparseSolver` (Rust, AGPL-3.0-or-later, push 2026-11-17) ajoute des réseaux de neurones par flop au-dessus du moteur (exemples « in Wataru's style ») et annonce 0,1–0,3 % de perte « flop-locked » en 20–100 ms, mais **seulement sur 8 flops fournis** ; `CisaSettle/bluffking` (Rust, AGPL-3.0, push 2026-11-28) enveloppe `postflop-solver` à un commit épinglé dans sa crate `gto-solver` et précise que cette dépendance impose l'AGPL à tout le dépôt ; `JbCourtois/PokerTrainer` (Rust, GPL-3.0, 2024-02) s'entraîne sur ses fichiers de stratégie. — [SparseSolver](https://github.com/DeepBorys/SparseSolver), [bluffking](https://github.com/CisaSettle/bluffking), [PokerTrainer](https://github.com/JbCourtois/PokerTrainer)

#### 1.3 `bupticybee/TexasSolver`

- C++ (Qt 5 pour la GUI, console MinGW + CMake), AGPL-3.0, 2 631 étoiles, 473 forks, 91 issues ouvertes. Dernier commit 2026-11-06 (fusion du PR #233). Après le 2024-02-19, l'historique ne montre qu'une mise à jour de la liste des licenciés (2024-11-05), des retouches de README à partir du 2026-03-31, puis un correctif de code (2026-10-06, fusionné le 2026-11-06). — [TexasSolver](https://github.com/bupticybee/TexasSolver)
- Le README renvoie désormais vers **TexasSolverGPU** : « more than 20x faster new GPU version ». La page produit dit « 10× the solving speed of PioSolver », « Completely free for personal use », **Windows uniquement**, « All rights reserved » : ce n'est pas un logiciel open source. Elle annonce préflop + postflop, jeu contre la stratégie GTO, node lock, file de boards, formats de données ouverts. — [README](https://github.com/bupticybee/TexasSolver#readme), [TexasSolverGPU](https://bupticybee.github.io/texassolver_gpu_page/)
- Fonctions de la version CPU : Hold'em et short deck, Mac/Linux/Windows, export JSON de la stratégie, appels inter-langages, isomorphisme (`set_use_isomorphism 1`), tailles bet/raise/donk/all-in par joueur et street, `set_allin_threshold`. Rien sur rake ni node locking dans le README ni dans l'exemple de configuration. — [README](https://github.com/bupticybee/TexasSolver#readme), [exemple console](https://github.com/bupticybee/TexasSolver/blob/master/resources/text/commandline_sample_input.txt)
- **Position de l'auteur sur la licence** : gratuit pour les particuliers ; intégrer le **binaire** est permis ; intégrer le **code** ou « provide service through internet » demande selon lui une licence commerciale (« the main profit-making method of this project ») ; il interdit de redistribuer le binaire ailleurs. — [README, « Q & As »](https://github.com/bupticybee/TexasSolver#q--as)
- **Exactitude** : en 2022, b-inary obtient 63,0 % de bet avec TexasSolver v0.2.0 contre 55,2 % (WASM Postflop), 55,19 % (Pio) et 55,2 % (GTO+) sur le même spot, et juge le résultat « presumably incorrect ». Le commit du 2026-10-06 fusionné en novembre 2026 s'intitule « Fix chance-node normalization: exclude both players' hole cards (-4, not -2) ». — [wasm-postflop README, « Results »](https://github.com/b-inary/wasm-postflop#results), [commits TexasSolver](https://github.com/bupticybee/TexasSolver/commits/master)

#### 1.4 `MatthewPDingle/GTOpen` (découvert pendant la recherche)

- Moteur Rust (`crates/solver`), serveur local HTTP + API (`crates/server`), page web sans étape de build ; **Apache-2.0** ; créé le 2026-06-13 ; 111 étoiles, 37 forks, 13 issues ; dernier push 2026-11-30. GitHub l'étiquette « Python » (outils de génération de données). — [GTOpen](https://github.com/MatthewPDingle/GTOpen), [docs/development.md](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/development.md)
- **Rythme** : première version numérotée 1.0.0 le 2026-11-18, version 1.14.3 le 2026-11-29 (au moins cinq versions datées de ce seul jour : 1.13.3 à 1.14.3). Le dépôt contient un `AGENTS.md` destiné aux agents de code. — [CHANGELOG.md](https://github.com/MatthewPDingle/GTOpen/blob/main/CHANGELOG.md), [docs/development.md](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/development.md)
- **Postflop HU** : DCFR (α = 1,5, β = 0, γ = 2), CFR+ et PCFR+ au choix ; aucune abstraction de mains ni de board ; exploitabilité par vraie best response en % du pot ; arènes compressées 16 bits ; isomorphisme de couleurs exact (~1,4× sur flop bicolore, ~2,2× sur monocolore) ; tailles bet/raise/donk par joueur et street, rake % + cap, cap de relances ; node locking par combo, classe ou range, avec « Exploit » (best response immédiate) et « Re-solve » ; solves interruptibles, repris, sauvegardés ; rapports agrégés sur 47 / 95 / 184 / 1 755 flops. — [README](https://github.com/MatthewPDingle/GTOpen#readme), [technical_reference.md, « Engine »](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#engine)
- **Préflop 2–9 joueurs** : stacks par siège, side pots, rake, antes, straddle, ICM, limps. **Les flops ne sont pas joués** : le solveur travaille sur les 169 classes de mains ; les feuilles heads-up sont évaluées par un réseau entraîné sur des solves de flop exacts ; les feuilles à 3 joueurs ou plus sont évaluées en **équité au showdown, sans jeu postflop**. Table d'équité 3-way exacte en option (169³ triplets, 20 000 boards Monte-Carlo par triplet). — [README, « Accuracy and limits »](https://github.com/MatthewPDingle/GTOpen#accuracy-and-limits), [technical_reference.md, « Preflop continuation model »](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#preflop-continuation-model)
- **Limites déclarées par l'auteur** : « Preflop is a model, not a solve through the river » ; « Flatting ranges against an open come out tighter than full-tree solutions » ; « multiway ranges are the least reliable » ; erreur moyenne du réseau v4 de 2,14 % du pot par classe de main sur six parties hors entraînement ; à 3 joueurs ou plus, pas de garantie d'atteindre un équilibre de Nash. — [README](https://github.com/MatthewPDingle/GTOpen#accuracy-and-limits), [technical_reference.md](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#preflop-continuation-model)
- **Postflop 3-way (bêta)** : flop, turn, river à trois joueurs avec stack par siège, side pots, ICM, un seul menu de mises et un seul menu de relances partagés ; node locking, « best size » et rapports restent heads-up seulement. — [README](https://github.com/MatthewPDingle/GTOpen#1--setupsolve-postflop)
- **Plateformes** : GPU = NVIDIA CUDA seulement. Sur Mac Apple silicon : « reported to work … but it has not been thoroughly tested », en CPU. — [README, « macOS »](https://github.com/MatthewPDingle/GTOpen#macos-apple-silicon)

#### 1.5 Autres solveurs postflop HU open source (une entrée par projet)

- **`noambrown/poker_solver`** : MIT, créé et poussé le 2026-01-05 (aucune activité depuis), 173 étoiles. **Solveur de sous-jeu river NLHE uniquement**, validé sur Kuhn et Leduc ; CFR, CFR+, MCCFR external sampling, Fictitious Play, DCFR ; référence Python + C++ optimisé ; entrée JSON (board, pot, stack, tailles, deux ranges pondérées). Aucune mention de GPU. Contient un `AGENTS.md`. — [noambrown/poker_solver](https://github.com/noambrown/poker_solver)
- **« opensolver » = `JoakimMich/opensolver`** : Rust, DCFR postflop, compatible **UPI** (Universal Poker Interface, le protocole de PioSOLVER), isomorphisme turn/river ; « heavily based on » le solveur C++ de Fossana ; 5 étoiles, créé 2022-04-11, push 2026-09-23 ; **aucun fichier de licence**. Le README affirme une vitesse « on par/better than commercial solver » sans chiffres. — [JoakimMich/opensolver](https://github.com/JoakimMich/opensolver)
- **`Fossana/discounted-cfr-poker-solver`** (Java, 39 étoiles, dernier push 2019-07-18) et **`Fossana/cplusplus-cfr-poker-solver`** (C++, 34 étoiles, 2020-03-26) : aucune licence. — [Java](https://github.com/Fossana/discounted-cfr-poker-solver), [C++](https://github.com/Fossana/cplusplus-cfr-poker-solver)
- **Shark 2.0 (`24parida/shark-2.0`)** : C++, GUI, HU postflop, tailles de mise **fixes** (flop 50 %/100 %, raise 100 % ; turn/river 33/66/100 %), 99 étoiles, créé 2025-03-23, push 2026-09-23, aucune licence détectée. — [shark-2.0](https://github.com/24parida/shark-2.0)
- **`quwin/UnderTheGun`** : dérivé de Shark avec CFR sur GPU, voir Q2. — [UnderTheGun](https://github.com/quwin/UnderTheGun)
- **`kfg021/Postflop-Poker-Solver`** : C++20, MIT, DCFR, OpenMP, isomorphisme, CLI + YAML, Kuhn/Leduc ; push 2026-03-13 ; les raccourcis de range (`TT+`) ne sont pas supportés. Fournit un benchmark tiers utile (Q2). — [kfg021](https://github.com/kfg021/Postflop-Poker-Solver)
- **`ucsandman/postflop`** : Rust, MIT, DCFR vectoriel, best response séparée, node locking, chipEV ou ICM, CLI + WASM ; créé 2026-09-01, 5 étoiles. Annonce explicitement : pas de rapports agrégés, pas de préflop, multiway « not implemented and … not planned ». — [ucsandman/postflop](https://github.com/ucsandman/postflop)
- **`hchen13/poker-gto-engine`** : Rust + Python, MIT, push 2026-04-27. CFR+ **avec abstraction** (16 buckets EHS) ; 24 570 tables pré-calculées (14 variantes préflop × 200/500 bb × 1 755 flops) en **~1,4 Go** (msgpack + quantification u8 + zstd) ; river résolue à la demande (~100 ms), turn (~500 ms), flop (~36 s) ; fonction `enumerate_canonical_flops()` (1 755 classes sur 22 100 flops). — [poker-gto-engine](https://github.com/hchen13/poker-gto-engine)
- **`seongminbahk/gto-lite`** : TypeScript + WASM, AGPL-3.0. Flop en ~10 s dans Chrome (Apple M4, 10 cœurs) pour une perte de 0,95 % du pot face à un solve complet ; préflop = estimations calibrées à 20/40/100 bb, sauf ≤ 15 bb où c'est un Nash all-in-or-fold exact ; stacks égaux uniquement. — [gto-lite](https://github.com/seongminbahk/gto-lite)
- **`ZenithPoker/ZippySolver`** : C++, GPL-3.0, dernier push 2020-11-27. — [ZippySolver](https://github.com/ZenithPoker/ZippySolver)
- **`a9876543245/DEEPFOLD-SOLVER`** : 417 étoiles mais **pas open source dans les faits** : aucune licence, installeur Windows, connexion Google et abonnement « DEEPFOLD PRO » requis. — [DEEPFOLD-SOLVER](https://github.com/a9876543245/DEEPFOLD-SOLVER)

#### 1.6 Tableau comparatif (moteurs postflop et plateformes)

| Projet | Langage | Licence (SPDX) | Dernier commit / push | Algo | Préflop | Postflop | Rake | Node lock | Save/load | ARM / WASM | GPU |
|---|---|---|---|---|---|---|---|---|---|---|---|
| [postflop-solver](https://github.com/b-inary/postflop-solver) | Rust | AGPL-3.0-or-later | 2023-10-01 (suspendu) | DCFR γ=3 | non | HU exact | oui | oui (API) | oui, zstd, troncature river | M1+ / oui | non |
| [TexasSolver](https://github.com/bupticybee/TexasSolver) | C++ | AGPL-3.0 | 2026-11-06 (1 correctif depuis 2024-02) | DCFR | non | HU exact | non documenté | non documenté | export JSON | Mac / non | version GPU fermée |
| [GTOpen](https://github.com/MatthewPDingle/GTOpen) | Rust | Apache-2.0 | 2026-11-30 (actif) | DCFR, CFR+, PCFR+ | 2–9 j., modèle sans flop joué | HU exact ; 3-way bêta | oui | oui | oui | Mac peu testé / non | CUDA |
| [noambrown/poker_solver](https://github.com/noambrown/poker_solver) | Python + C++ | MIT | 2026-01-05 | CFR, CFR+, MCCFR, FP, DCFR | non | river seule | non | non | non | — | non |
| [opensolver](https://github.com/JoakimMich/opensolver) | Rust | aucune | 2026-09-23 | DCFR | non | HU | ? | ? | ? | ? | non |
| [ucsandman/postflop](https://github.com/ucsandman/postflop) | Rust | MIT | 2026-09-02 | DCFR | non | HU exact | ? | oui | oui | ? / oui | non |
| [kfg021](https://github.com/kfg021/Postflop-Poker-Solver) | C++20 | MIT | 2026-03-13 | DCFR | non | HU exact | ? | non | ? | Mac Intel testé | non |
| [Shark 2.0](https://github.com/24parida/shark-2.0) | C++ | aucune | 2026-09-23 | CFR | non | HU, tailles fixes | non | non | non | ? | non |
| [UnderTheGun](https://github.com/quwin/UnderTheGun) | C++ | aucune | 2026-11-07 | CFR GPU | non | HU, tailles fixes | non | non | cache | Windows | oui |
| [poker-gto-engine](https://github.com/hchen13/poker-gto-engine) | Rust + Python | MIT | 2026-04-27 | CFR+ abstrait (16 buckets) | variantes fixes | HU abstrait | ? | non | bibliothèque 1,4 Go | ? | non |
| [robopoker](https://github.com/krukah/robopoker) | Rust | MIT | 2026-10-28 | MCCFR + abstraction + re-solve, Deep CFR | blueprint complet | blueprint + search | ? | non | PostgreSQL | ? / partiel (Kuhn) | non |
| [slumbot2019](https://github.com/ericgjackson/slumbot2019) | C++ | MIT | 2023-09-18 | CFR+, MCCFR | oui (abstrait) | oui (abstrait) | ? | non | fichiers | ? | non |

« ? » = non documenté dans le README lu.

### Inferences
- **Recommandation de base** : garder `postflop-solver` comme moteur HU postflop de référence, **vendu dans le dépôt à un commit épinglé** (comme le fait bluffking) plutôt qu'en dépendance d'un fork. Raisons : seul moteur dont l'exactitude a été comparée publiquement à deux solveurs commerciaux ; il a déjà rake, donk, node locking, compression 16 bits, sauvegarde tronquée ; il tourne sur Apple silicon et en WASM. Aucun fork n'apporte assez pour justifier d'en dépendre.
- **GTOpen mérite un essai borné (1–2 jours) avant de figer l'architecture**, pour trois usages : oracle de validation croisée ; ouvrier GPU sur la RTX 2080 ; source d'idées (et de code Apache-2.0 réutilisable) pour le préflop et le 3-way. Je ne le recommande pas comme base unique : il a cinq mois et demi, ses chiffres sont auto-déclarés, il change plusieurs fois par jour, et son préflop reconnaît un biais connu.
- L'AGPL de `postflop-solver` contamine tout binaire qui le lie ; du code Apache-2.0 ou MIT (GTOpen, robopoker, rs-poker) peut y être combiné, l'ensemble restant alors sous AGPL. L'inverse (code AGPL dans un projet Apache) n'est pas possible.
- **Risques de maintenance de `postflop-solver` à prévoir** : dépendance à `bincode 2.0.0-rc.3` (pré-version), `custom-alloc` lié à Rust nightly, pas de version stable de l'API. Écrire son propre format de stockage évite de dépendre de `bincode`.
- « Stockage flop seul + re-solve turn/river » : la troncature existe, mais l'arbre rechargé n'a plus l'information river. Il faut donc écrire soi-même le re-solve : extraire les ranges pondérées au nœud voulu, construire un nouveau `PostFlopGame` turn ou river, le résoudre.
- Les projets sans fichier de licence (opensolver, Fossana, Shark, UnderTheGun) ne donnent aucun droit de réutilisation du code ; ils ne servent que de lecture.
- La correction de normalisation fusionnée dans TexasSolver en novembre 2026 suggère qu'une erreur de comptage des cartes a pu exister longtemps ; c'est cohérent avec l'écart mesuré par b-inary en 2022, sans que je puisse établir que c'est la même cause.

### Gaps
- Le contenu du push du 2024-07-09 sur `b-inary/postflop-solver` n'a pas été identifié (aucun commit sur `main` après le 2023-10-01).
- Le produit commercial de Wataru Inariba n'a pas été identifié (une recherche web n'a rien donné).
- Les 12 commentaires de l'issue #46 n'ont pas été lus : ils peuvent désigner des forks ou successeurs que la liste des forks ne montre pas.
- 11 forks sur 205 n'ont pas été listés (limite de pagination et quota d'API).
- GTOpen n'a été ni compilé ni exécuté ; aucune évaluation indépendante trouvée.
- Aucun fil 2+2 / Reddit récent comparant ces solveurs n'a été consulté.

---

## Q2. Quels sont les temps et la mémoire publiés (flop, tailles données, exploitabilité cible, N threads) ? Comment se compare TexasSolver ? Et les solveurs GPU ?

### Takeaway
Sur le spot de référence « 3betpotFAST » de Pio, Desktop Postflop atteint 0,3 % d'exploitabilité en ~25 s sur 6 threads (Ryzen 7 3700X) avec 1,27 Go en 32 bits ou 679 Mo en 16 bits ; TexasSolver est 3 à 6 fois plus lent selon le benchmark, et consomme 1,4 à 4 fois plus de mémoire. Aucun chiffre publié ne concerne un M2 8 Go, un Haswell 2 vCPU ou une RTX 2080.

### Cited Findings

- **Benchmark de l'auteur (README de WASM Postflop)** : preset PioSOLVER « 3betpotFAST », Windows 10, Ryzen 7 3700X, Chrome 108 pour WASM ; Desktop Postflop v0.2.1, PioSOLVER Free 2.0.8 (limité à 6 threads), GTO+ v1.5.0, TexasSolver v0.2.0. — [wasm-postflop README, « Comparison »](https://github.com/b-inary/wasm-postflop#comparison)

| 6 threads | WASM 32 bits | WASM 16 bits | Desktop 32 bits | Desktop 16 bits | Pio CFR | Pio original | GTO+ | TexasSolver |
|---|---|---|---|---|---|---|---|---|
| Temps, cible 0,5 % | 33,4 s | 42,2 s | 20,0 s | 19,8 s | 22,9 s | 30,3 s | 22,0 s | 103,5 s |
| Temps, cible 0,3 % | 41,2 s | 52,3 s | 24,9 s | 24,7 s | 28,2 s | 42,4 s | 31,4 s | 149,0 s |
| Temps, cible 0,1 % | 71,9 s | 92,6 s | 44,4 s | 44,0 s | 60,1 s | 108,4 s | 67,7 s | 285,9 s |
| Mémoire | 1,25 Go | 660 Mo | 1,27 Go | 679 Mo | 1,41 Go | 634 Mo | 705 Mo | 2,84 Go |

| 16 threads | WASM 32 bits | WASM 16 bits | Desktop 32 bits | Desktop 16 bits | GTO+ | TexasSolver |
|---|---|---|---|---|---|---|
| Temps, cible 0,5 % | 21,1 s | 26,1 s | 12,6 s | 12,2 s | 13,9 s | 67,1 s |
| Temps, cible 0,3 % | 26,0 s | 32,3 s | 15,6 s | 15,1 s | 19,7 s | 95,9 s |
| Temps, cible 0,1 % | 45,5 s | 57,2 s | 27,9 s | 27,0 s | 41,7 s | 182,6 s |

- Dans ce benchmark, le mode 16 bits n'est pas plus lent en natif (19,8 s contre 20,0 s) mais l'est en WASM (42,2 s contre 33,4 s) ; WASM est « about 2x slower » que le natif. — [wasm-postflop README](https://github.com/b-inary/wasm-postflop#execution-time-and-memory-usage)
- **Exactitude** : à 0,1 %, WASM Postflop, PioSOLVER et GTO+ donnent bet 55,2 % / 55,19 % / 55,2 %, équité 55,3 % / 55,347 % / 55,35 %, EV 105,1 / 105,11 / 105,115. — [wasm-postflop README, « Results »](https://github.com/b-inary/wasm-postflop#results)
- **Benchmark tiers indépendant (kfg021)** : pot 3-bet à grand SPR, MacBook Pro Intel, 6 threads, cible 0,3 %, isomorphisme activé, seuils all-in et fusion de mises désactivés. — [kfg021, « Performance »](https://github.com/kfg021/Postflop-Poker-Solver#performance)

| Solveur | Temps | Itérations | It./s | Taille estimée | Mémoire réelle |
|---|---|---|---|---|---|
| kfg021 | 89,79 s | 170 | 1,89 | 1,44 Go | 1,48 Go |
| WASM Postflop (Chrome) | 101,05 s | 150 | 1,48 | 1,50 Go | 1,59 Go |
| postflop-solver (natif) | 79,67 s | 150 | 1,88 | 1,51 Go | 1,46 Go |
| TexasSolver | 238,94 s | 141 | 0,59 | 2,90 Go | 2,04 Go |

- **Benchmark de TexasSolver par son auteur** : flop SPR 10, 6 threads ; PioSOLVER 1.0 : 492 Mo, 0,29 %, 242 s ; TexasSolver 0.1.0 : 1 600 Mo, 0,275 %, 172 s. Il revendique d'être plus rapide que Pio « in a tree with 1~2 bets + allin », et 5× plus rapide que sa version Java pour moins d'un tiers de la mémoire. — [TexasSolver README](https://github.com/bupticybee/TexasSolver#speed-benchmark-with-piosolver)
- **GTOpen, GPU** (RTX 3090 24 Go, Ryzen 5950X, 64 Go, mesures du 2026-09-07) : arbre de flop de 1,35 M de nœuds à 0,3 % du pot en 11,1 s (rainbow) et 6,7 s (bicolore) ; 51,8 / 31,4 ms par itération ; allocation GPU en mode compressé 5 906 Mo (rainbow) et 3 624 Mo (bicolore). Budget VRAM par défaut = VRAM libre − 512 Mo, repli automatique sur CPU en cas d'échec. — [technical_reference.md, « Performance »](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#performance)
- **GTOpen, préflop multiway** : partie de validation à 7 sièges, 1 003 570 nœuds, 200 bb : ~13,1 Go de VRAM et 4,68 s par itération sur RTX 3090. Un solve préflop avec valeurs apprises : 6 à 8 minutes pour 4 000 itérations sur RTX 5090. — [technical_reference.md](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#performance)
- **`ucsandman/postflop`** (machine Windows 24 cœurs logiques) : flop complet de 830 k nœuds (305 contre 196 combos) à 2 524 ms/itération sur 1 thread et 370 ms sur 24 (6,8×) ; pic mémoire 1 513 Mo en f32, ~0,52× avec stockage i16 ; un spot turn de 1 881 nœuds à 0,12 % du pot en 0,2 s. — [ucsandman/postflop, « Measured performance »](https://github.com/ucsandman/postflop#measured-performance)
- **`Ollienel777/poker-solver`** (Rust, personnel, 0 étoile, sans licence) : flop BTN vs BB SRP Ks7d2c avec un arbre réduit (une mise demi-pot par street, pas de relance) : 0,2923 % du pot en 70 itérations et 27,68 s sur 16 threads, pic 1,06 Go ; solution sauvegardée 226,2 Mo en 16 bits, **1,8 Mo sans la river**. — [Ollienel777/poker-solver](https://github.com/Ollienel777/poker-solver)
- **SparseSolver** (AWS C8a.4xlarge, 16 workers) : flop de pot 3-bet QsJh2h, modèle 2×2, 120 itérations, **57 ms**, 157,6 MiB ; l'erreur annoncée (0,2 %) est une « flop-locked best-response loss », distincte de l'exploitabilité complète. Sur Ryzen 7 9700X, le solve classique du même arbre à ≤ 0,5 % prend 53,6 s en 160 itérations. Installation : 30–40 GiB de disque. — [SparseSolver README](https://github.com/DeepBorys/SparseSolver#readme)
- **UnderTheGun** : implémente « GPU-Accelerated Counterfactual Regret Minimization » (arXiv 2408.14778) ; annonce « up to 5x » en vitesse d'itération selon GPU/CPU et jusqu'à −60 % de RAM par rapport à Shark ; résultats « 2s–4minutes » selon range, itérations et street ; tailles fixes, une seule re-relance. — [UnderTheGun README](https://github.com/quwin/UnderTheGun#readme), [arXiv 2408.14778](https://arxiv.org/abs/2408.14778)
- **DEEPFOLD-SOLVER** (fermé) : recommande « NVIDIA RTX 2000 series or newer, 4 GB+ VRAM » ; annonce 6–10× GPU contre CPU sur les arbres avec isomorphisme ; un flop SRP « Lean » exact tient en ~11 Go de RAM en 16 bits. — [DEEPFOLD-SOLVER README](https://github.com/a9876543245/DEEPFOLD-SOLVER#readme)
- **Jesolver** (propriétaire, chiffres de 2015 sur i7-4770K overclocké, cible 0,05 % du pot) : 3betpotFAST en 0:32 contre 7:03 pour PioSOLVER de l'époque (13,1×) ; sauvegarde « sans rivers » réduite de 156 Mo à 26 Mo, et 8 Mo sans les EV. — [jeskola.net/jesolver_beta](https://jeskola.net/jesolver_beta/)
- Autres dépôts GPU repérés, à 0 ou 1 étoile, non évalués : `TejasR11/cuda-poker-solver` (river, CUDA), `EricChen8231/Parallel-MCCFR-for-Multiplayer-NLH` (MCCFR external sampling en CUDA C++), `hareshjoven/parciver-poker` (blueprint MCCFR Rust + search GPU). — [cuda-poker-solver](https://github.com/TejasR11/cuda-poker-solver), [Parallel-MCCFR](https://github.com/EricChen8231/Parallel-MCCFR-for-Multiplayer-NLH), [parciver-poker](https://github.com/hareshjoven/parciver-poker)

### Inferences
- Le mode 16 bits de `postflop-solver` divise la mémoire par ~1,9 sans coût de temps mesurable en natif : c'est le réglage par défaut à retenir sur le M2 8 Go.
- Un flop « 3betpotFAST » (≈ 0,7 Go en 16 bits) tient dans 8 Go ; les 2,3 Go libres du VPS le permettraient en théorie mais sans marge. Les arbres SRP à 100–150 bb avec plusieurs tailles sont nettement plus gros : à mesurer avec `memory_usage()` avant tout solve, l'API le permet sans allouer.
- Les sauvegardes sans river sont 15 à 125 fois plus petites selon les deux exemples cités (11,50 → 0,79 MB ; 226,2 → 1,8 MB). Stocker flop + turn et re-résoudre la river à la demande est donc la voie réaliste pour une bibliothèque sur 25 Go de disque.
- RTX 2080 (8 Go) : les allocations GPU de GTOpen pour un flop de 1,35 M de nœuds (3,6–5,9 Go) tiennent sur le papier, sous réserve du budget « VRAM libre − 512 Mo ». Le gain de vitesse sur cette carte n'est publié nulle part.
- Les comparaisons entre benchmarks sont fragiles : machines, arbres et définitions d'erreur diffèrent (exploitabilité complète contre « locked loss »). Seuls les deux tableaux multi-solveurs (b-inary, kfg021) comparent à conditions égales.

### Gaps
- Aucun benchmark publié de `postflop-solver` sur Apple M2, sur ARM Ampere (Oracle) ni sur Haswell 2 vCPU.
- Aucun chiffre publié pour un flop SRP à 100 bb avec un arbre précis (tailles nommées) : le preset « 3betpotFAST » est le seul point de référence commun, et son arbre exact n'a pas été relu.
- Contenu d'arXiv 2408.14778 (accélérations mesurées) non lu.
- Chiffres CPU de GTOpen pour le postflop non récupérés (`docs/postflop_performance.md` introuvable à ce chemin).
- La vitesse de TexasSolverGPU (« 10× PioSolver », « >20× » la version CPU) n'a aucune mesure tierce.

---

## Q3. Existe-t-il une solution open source mûre pour le préflop HU à arbre complet (avec postflop) et pour le 3-handed ? Sinon, quelles briques partielles s'en approchent ?

### Takeaway
Non. Aucun projet open source mûr ne résout le préflop HU à travers la river sans abstraction, ni le 3-handed. Les briques les plus proches sont : GTOpen (préflop 2–9 joueurs par modèle, 3-way postflop bêta), les blueprints MCCFR avec abstraction (robopoker, slumbot2019, noregrets), et une poignée de petits solveurs push/fold récents à faible audience.

### Cited Findings

#### 3.1 Préflop et jeu complet

- **GTOpen** : voir Q1. Préflop sur 169 classes, feuilles HU évaluées par réseau, feuilles 3+ en équité au showdown ; test de non-régression « preflop CFR vs an independent fictitious-play Nash oracle on HU jam/fold ». — [technical_reference.md, « Engine »](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#engine)
- **`krukah/robopoker`** : Rust, MIT, 237 étoiles, créé 2024-02-19, push 2026-10-28, crates publiées sur crates.io. Chaîne complète de type Pluribus : abstraction hiérarchique k-means par Earth Mover's Distance (« 3.1 T isomorphic situations »), blueprint MCCFR external sampling avec regret linéaire et pruning, re-solve de sous-jeu à profondeur limitée et « safe », Deep CFR, action translation pseudo-harmonique, persistance PostgreSQL, parseur PHH, client Slumbot. **Résultat mesuré contre Slumbot : −13,1 bb/100 ± 14,0 sur 86 000 mains** (meilleure variante) et −28,4 ± 6,0 sur 480 000 mains (sans search) ; suite « litmus » 34 tests réussis, 6 échoués (ex. `AKs` et `AKo` ne jouent pas pareil ; `JJ`/`QQ`/`AKo` partent trop à tapis) ; blueprint de 156 000 infosets à l'époque 151,7 M. Le tableau de bord d'analyse est fermé. — [robopoker README](https://github.com/krukah/robopoker#readme)
- **`ericgjackson/slumbot2019`** : C++17, MIT, 178 étoiles, dernier push 2023-09-18. CFR+ et MCCFR, résolution de fins de partie, création d'abstractions de cartes et de mises, évaluation tête-à-tête, best response en jeu réel, « Supports multiplayer ». Outils en ligne de commande pilotés par fichiers de paramètres. — [slumbot2019](https://github.com/ericgjackson/slumbot2019)
- **`conorarmstrong/noregrets`** : Rust, MIT, 30 étoiles, push 2026-09-08. Pluribus-like 2–6 joueurs : Linear MCCFR + abstraction EMD k-means + re-solve à profondeur limitée. La version publique a **~12 mois de retard** sur le dépôt privé, et **les blueprints entraînés ne sont pas publiés** (licence commerciale). — [noregrets](https://github.com/conorarmstrong/noregrets)
- **`fedden/poker_ai`** : Python, fichier de licence GPL-3.0, 1 584 étoiles, **archivé**, dernier push 2023-04-03. — [fedden/poker_ai](https://github.com/fedden/poker_ai)
- Autres réimplémentations de Pluribus : `whatsdis/pluribus` (Python, 242 étoiles, 2021, sans licence), `zanussbaum/pluribus` (Python, 2020, sans licence), `agnarbjoernstad/Pluribus` (C++, MIT, 2022). — [whatsdis](https://github.com/whatsdis/pluribus), [zanussbaum](https://github.com/zanussbaum/pluribus), [agnarbjoernstad](https://github.com/agnarbjoernstad/Pluribus)
- **`cRITlamb/poker_solver`** : MIT, 0 étoile, push 2026-06-18. HUNL en deux étages, référence Python + cœur Rust exposé par **PyO3 / maturin**, DCFR tabulaire, blueprint préflop, charts push/fold, sous-jeux postflop, parseur de ranges style Pio, GUI NiceGUI ; cible macOS Apple Silicon. — [cRITlamb/poker_solver](https://github.com/cRITlamb/poker_solver)
- **`Ollienel777/poker-solver`** : Rust, sans licence, 0 étoile, push 2026-11-26. Préflop multiway 8-handed par MCCFR + postflop HU par DCFR, cash game uniquement. — [Ollienel777/poker-solver](https://github.com/Ollienel777/poker-solver)
- **`eliottvalette/Poker-GTO`** : Python, sans licence, 3 étoiles. Bot expérimental HU et **3 joueurs** ; le README dit « General poker strength is not certified » et que les anciens modèles ont été supprimés. — [Poker-GTO](https://github.com/eliottvalette/Poker-GTO)

#### 3.2 Push/fold et Nash courts

- **`darkxander/chipev-drill`** (en français) : push/fold **HU chip-EV**, tapis égaux, 1 à 15 bb, avec et sans antes ; matrice d'équité all-in 169×169 avec retrait exact des cartes, convergence par jeu fictif, exploitabilité résiduelle annoncée de 0,01 bb/100. « © 2026 darkxander », sans licence libre. — [chipev-drill](https://github.com/darkxander/chipev-drill)
- **`kangxiangchen/pushfold-solver`** : Python, MIT. All-in-or-fold HU et 4-max à 8 bb fixes sous une structure de rake précise ; calcul d'EV « fully general over any number of live opponents ». Le README note que le HU a des charts publiés pour se vérifier et pas le 4-max. — [pushfold-solver](https://github.com/kangxiangchen/pushfold-solver)
- Autres, tous à 0–1 étoile : `DmitryBarovik/Heads-Up-Push-or-Fold` (C++, MIT, 2025-01), `S4muraj14/poker_solver` (C++20, CFR+, « exact exploitability », sans licence), `kkhanesuraimu-web/poker-push-fold-solver` (4 joueurs, CFR+, Python), `CARL-JOSEPH-LEE/TexasHoldemAoFGTO` (C++, MIT), `benbae300/Preflop-Heads-Up-Solver` (Python, 2020). — [DmitryBarovik](https://github.com/DmitryBarovik/Heads-Up-Push-or-Fold), [S4muraj14](https://github.com/S4muraj14/poker_solver), [kkhanesuraimu-web](https://github.com/kkhanesuraimu-web/poker-push-fold-solver), [TexasHoldemAoFGTO](https://github.com/CARL-JOSEPH-LEE/TexasHoldemAoFGTO), [benbae300](https://github.com/benbae300/Preflop-Heads-Up-Solver)
- **`cbaezp/Pokeria`** : plateforme d'entraînement auto-hébergée (Python 3.12, Next.js 15, PostgreSQL 16, Rust), MIT, push 2026-11-21. Moteur push/fold 5–25 bb en chip-EV et ICM ; solveur DCFR repris de `ucsandman/postflop` ; notation des décisions (Strong / Acceptable / Inaccuracy / Mistake / Blunder), détection de fuites, répétition espacée. — [Pokeria](https://github.com/cbaezp/Pokeria)
- **`hasuwini77/push-fold-ranges`** : jeu de données CC-BY-4.0 de ranges Nash push/fold 6-max et 9-max, 1–25 bb (JSON + CSV). Pas de HU ni de 3-handed d'après la description. — [push-fold-ranges](https://github.com/hasuwini77/push-fold-ranges)
- **Outils web gratuits de HoldemResources** : « HU Push/Fold Tables », « Nash Calculator », « ICM Equity Calculator », « Large Field ICM », listés sous « Free Tools ». — [holdemresources.net](https://www.holdemresources.net/)

#### 3.3 Frameworks de recherche

- **OpenSpiel** (DeepMind) : Apache-2.0, 5 629 étoiles, push 2026-11-14. La liste des jeux contient Kuhn, Leduc et « Poker (Hold 'em) » pour 2 à 10 joueurs. — [open_spiel/docs/games.md](https://github.com/google-deepmind/open_spiel/blob/master/docs/games.md)
- **PokerRL** (Steinberger) : MIT, 548 étoiles, dernier push 2023-03-31. Cadre pour NFSP, Deep CFR et Single Deep CFR, distribué via `ray` (Linux seulement en distribué), journalisation via PyCrayon/Docker. — [PokerRL](https://github.com/EricSteinberger/PokerRL)
- **RLCard** : MIT, 3 589 étoiles, dernier push 2024-06-26. Environnement NLHE (10^162 infosets), mais l'exemple CFR (chance sampling) ne porte que sur Leduc ; algorithmes fournis : DMC, NFSP, CFR. — [RLCard](https://github.com/datamllab/rlcard)
- **ReBeL** (Facebook) : Apache-2.0, **archivé**, dernier push 2024-03-20 ; « This repository contains implementation only for Liar's Dice ». — [facebookresearch/rebel](https://github.com/facebookresearch/rebel)
- **DeepStack-Leduc** : Lua/Torch, aucune licence détectée, dernier push 2018-01-06 ; ne couvre que Leduc. Portage communautaire `happypepper/DeepHoldem` pour le NLHE, en Lua/Torch également. — [DeepStack-Leduc](https://github.com/lifrordi/DeepStack-Leduc), [DeepHoldem](https://github.com/happypepper/DeepHoldem)
- **`rs-poker`** (elliottneilclark) : Rust, Apache-2.0, 187 étoiles, push 2026-08-13. « Arena » multi-agents, `CFRAgent` (PCFR+ à pondération quadratique, arbre concurrent sans verrou, exploration parallèle rayon, générateurs d'actions configurables par street), `SingleTableTournament`, simulation ICM, export Open Hand History, CLI `rsp`. — [rs-poker README](https://github.com/elliottneilclark/rs-poker#readme)

#### 3.4 Adversaires de référence pour mesurer un bot

- **Slumbot** : API HTTP `https://slumbot.com/slumbot/api/` (`login`, `new_hand`, `act`) ; blindes 50/100, **stacks de 200 bb remis à chaque main** ; actions `k`, `c`, `f`, `bN`, streets séparées par `/`. — [sample_api.py](https://www.slumbot.com/sample_api.py)
- **GTO Wizard Benchmark** (arXiv 2603.23660, 2026-03-24) : API publique pour jouer en HUNL contre GTO Wizard AI, évaluation par AIVAT ; GTO Wizard AI bat Slumbot de 19,4 ± 4,1 bb/100. Clé d'API sur demande ; « the API only gives access to playing hands and observing the result » et les demandes d'accès au solveur sont refusées. — [arXiv 2603.23660](https://arxiv.org/abs/2603.23660), [researcher-api-client](https://github.com/gtowizard-ai/researcher-api-client)

### Inferences
- **À écrire soi-même (liste explicite)** :
  1. **Solveur push/fold et jam/fold chip-EV, HU et 3-handed** : matrice d'équité 169×169 (HU) et table 169³ (3-way), jeu fictif ou CFR. C'est petit ; plusieurs dépôts montrent la méthode, aucun n'est une dépendance sérieuse.
  2. **Solveur préflop HU 5–150 bb** avec limp, min-raise, 3-bet, 4-bet, tapis, et une **valeur de continuation postflop** : soit une bibliothèque de solves de flop `postflop-solver` agrégée par sous-ensemble de flops, soit un réseau de valeurs à la manière de GTOpen. Aucune brique libre ne fait le couplage préflop ↔ postflop exact.
  3. **Tout le 3-handed** : arbre préflop à trois stacks, side pots, et postflop à trois joueurs. `postflop-solver` est structurellement à deux joueurs ; il faut un autre moteur (MCCFR + abstraction, ou approche GTOpen) et une mesure d'écart par best response par siège, faute de garantie de Nash.
  4. **Canonicalisation des flops (1 755 classes), choix d'un sous-ensemble, mapping du flop réel au plus proche** : `postflop-solver` ne gère que l'isomorphisme turn/river interne.
  5. **Format de bibliothèque** : quantification, troncature river, index, service de requêtes à faible RAM ; puis le **re-solve turn/river à la demande** à partir des ranges stockées.
  6. **Bindings Python (PyO3)** autour du moteur Rust : `postflop-solver` n'en fournit pas ; `cRITlamb/poker_solver` montre le schéma maturin.
  7. **Couche produit** : action translation, notation de saisie, EV perdue et note par décision, bilans, quiz, bot, explications, file de jobs.
  8. **Banc de validation** : comparaison automatique avec WASM Postflop, GTO+, HRC en essai, tables push/fold HU publiées.
- OpenSpiel, PokerRL et RLCard ne sont pas des bases de production pour le NLHE : ils servent à vérifier un algorithme sur Kuhn/Leduc. Le CFR tabulaire d'OpenSpiel sur du NLHE non abstrait est hors de portée en mémoire (inférence tirée des 10^162 infosets cités par RLCard).
- robopoker est la brique Rust la plus aboutie pour un blueprint abstrait, mais son propre résultat (perte contre Slumbot, 6 tests de cohérence échoués) montre le plafond de qualité d'un blueprint abstrait par rapport à un solve exact : peu adapté à un outil d'étude qui doit « toujours mener vers le meilleur coup » en HU.
- Slumbot (200 bb, HU) et le benchmark GTO Wizard ne couvrent ni les tapis courts ni le 3-handed : ils valident un bot HU profond, pas le cœur du périmètre.

### Gaps
- Support réel du 3 joueurs dans robopoker et slumbot2019 (« Supports multiplayer ») non vérifié dans le code.
- `universal_poker` d'OpenSpiel : je n'ai pas relu son code ni confirmé qu'il repose toujours sur le code ACPC ; la liste des jeux confirme seulement « Poker (Hold 'em) », 2–10 joueurs.
- Aucun dépôt de code des travaux Ganzfried & Sandholm sur le jam/fold à 3 joueurs n'a été cherché (couvert par un autre chercheur).
- Aucun clone libre de HRC ou de Simple Preflop n'a été trouvé ; « SnGSolver » n'a pas été retrouvé.
- Métadonnées (étoiles, licence, date) de `happypepper/DeepHoldem` et du code serveur ACPC non vérifiées.
- Conditions d'utilisation de l'API Slumbot au-delà de l'inscription : non trouvées.

---

## Q4. Moteur AGPL + application web personnelle servie uniquement sur un réseau Tailscale privé : y a-t-il une obligation ?

### Takeaway
Pour un usage strictement personnel où l'utilisateur est la seule personne à interagir avec le service, l'AGPL n'impose en pratique rien : exécuter et modifier une copie privée est permis sans condition, et la clause réseau vise les utilisateurs distants d'une version **modifiée**. L'obligation naît dès qu'un tiers (un ami sur le tailnet) utilise l'application modifiée : il faut alors lui offrir le code source correspondant. Ceci est une lecture du texte, pas un avis juridique.

### Cited Findings
- **Clause réseau (AGPL-3.0, article 13)** : « if you modify the Program, your modified version must prominently offer all users interacting with it remotely through a computer network (if your version supports such interaction) an opportunity to receive the Corresponding Source of your version by providing access to the Corresponding Source from a network server at no charge, through some standard or customary means of facilitating copying of software. » — [gnu.org, AGPL-3.0](https://www.gnu.org/licenses/agpl-3.0.txt)
- **Article 2** : « This License explicitly affirms your unlimited permission to run the unmodified Program. » et « You may make, run and propagate covered works that you do not convey, without conditions so long as your license otherwise remains in force. » — [gnu.org, AGPL-3.0](https://www.gnu.org/licenses/agpl-3.0.txt)
- **Article 0** : « propagate » exclut « executing it on a computer or modifying a private copy » ; « Mere interaction with a user through a computer network, with no transfer of a copy, is not conveying. » — [gnu.org, AGPL-3.0](https://www.gnu.org/licenses/agpl-3.0.txt)
- **Article 2, sous-traitance** : on peut transmettre l'œuvre à des tiers « for the sole purpose of having them … provide you with facilities for running those works », à condition qu'ils agissent exclusivement pour vous. — [gnu.org, AGPL-3.0](https://www.gnu.org/licenses/agpl-3.0.txt)
- **`postflop-solver`** : licence « AGPL-3.0-or-later » sans clause additionnelle ; l'auteur confirme qu'il est permis de forker, redistribuer et modifier sous AGPL. — [Cargo.toml](https://github.com/b-inary/postflop-solver/blob/main/Cargo.toml), [issue #46](https://github.com/b-inary/postflop-solver/issues/46)
- **TexasSolver** : sous AGPL-3.0, mais l'auteur écrit qu'intégrer le code ou fournir un service par internet exige de le contacter pour une licence commerciale, et tient une liste de licenciés. — [TexasSolver README](https://github.com/bupticybee/TexasSolver#q--as), [licensed_list.txt](https://github.com/bupticybee/TexasSolver/blob/master/licensed_list.txt)
- **Exemple de propagation de l'AGPL** : bluffking place tout son dépôt sous AGPL-3.0 « because » sa crate `gto-solver` dépend de `postflop-solver`. — [bluffking README](https://github.com/CisaSettle/bluffking#readme)
- **Licences des autres briques** : GTOpen Apache-2.0 ; robopoker, noambrown/poker_solver, pokerkit, PokerRL, RLCard, slumbot2019, holdem-hand-evaluator MIT ; rs-poker, OpenSpiel, PokerHandEvaluator Apache-2.0 ; OMPEval ISC ; fedden/poker_ai GPL-3.0. — pages des dépôts liées en Q1, Q3 et Q5

### Inferences
- **Cas de l'utilisateur seul** : il est le seul « utilisateur interagissant à distance » et possède déjà le source ; l'article 13 est satisfait de fait. Aucune publication n'est requise. Héberger sur un VPS OVH ou une VM Oracle relève de la mise à disposition de moyens d'exécution prévue à l'article 2.
- **Si des amis accèdent à l'application via Tailscale** : ils deviennent des utilisateurs distants d'une version modifiée ; il faut leur offrir le source complet de la version qui tourne (un lien vers un dépôt privé partagé ou une archive suffit). Ce n'est pas une obligation de publication au grand public.
- **Portée du copyleft** : tout ce qui est lié au moteur AGPL dans le même programme (bindings PyO3, backend qui l'importe) suit l'AGPL. Un front TypeScript qui ne parle au backend que par HTTP est un programme distinct selon la lecture courante, mais dans le doute le plus simple est de tout garder sous AGPL, ce qui ne coûte rien pour un projet personnel.
- La position de l'auteur de TexasSolver est une offre de double licence et non une restriction que l'AGPL contient ; le texte de l'AGPL permet l'usage réseau sous condition d'offrir le source. Cela reste un motif de plus pour ne pas bâtir dessus.
- L'usage « non commercial » n'est pas un critère de l'AGPL : la licence ne distingue pas usage commercial et non commercial.

### Gaps
- Aucune analyse juridique française ou jurisprudence consultée ; la frontière exacte entre « œuvre combinée » et programmes séparés communiquant par HTTP n'est pas tranchée par le texte.
- Licences des données dérivées (solutions calculées) : l'article 2 dit que la sortie n'est couverte que si elle constitue elle-même une œuvre couverte ; je n'ai pas cherché de commentaire de la FSF sur le cas des fichiers de stratégie.

---

## Q5. Évaluateurs de mains, calcul d'équité, isomorphismes, parseurs de ranges, formats d'historiques : que réutiliser ?

### Takeaway
En Rust, `holdem-hand-evaluator` de b-inary (MIT, ~1,2 milliard d'évaluations/s en séquentiel, tables de 212 Ko) est le plus rapide publié et s'accorde avec le moteur ; `rs-poker` (Apache-2.0) apporte équité Monte-Carlo, ICM et simulation. Pour l'isomorphisme, la référence reste la bibliothèque C de Kevin Waugh (2013). Pour les historiques, le format PHH de PokerKit (MIT) est le standard ouvert.

### Cited Findings

| Brique | Langage | Licence | Dernier push | Performance publiée | Remarques |
|---|---|---|---|---|---|
| [b-inary/holdem-hand-evaluator](https://github.com/b-inary/holdem-hand-evaluator) | Rust | MIT | 2022-06-02 | « ~1.2G eval/s sequential » sur Ryzen 9 5950X, un thread | tables ~212 Ko, 5 à 7 cartes, sans dépendance, dépendance `git` |
| [HenryRLee/PokerHandEvaluator](https://github.com/HenryRLee/PokerHandEvaluator) | C / C++ / Python | Apache-2.0 | 2026-11-15 | 7 cartes : 60 M/s (toutes les mains), 56 M/s (aléatoire) ; 5 cartes : 77 M/s | hachage parfait ; PLO4/5/6 ; 529 étoiles |
| [zekyll/OMPEval](https://github.com/zekyll/OMPEval) | C++ | ISC (+ libdivide) | 2020-06-30 | i7-3770K, un thread : 775 M/s séquentiel, 272 M/s aléatoire | inclut un calculateur d'équité range contre range (Monte-Carlo et exact) |
| 2+2 Evaluator (mesuré par OMPEval) | C | — | — | 1 588 M/s séquentiel, **19 M/s aléatoire** | grosse table, s'effondre en accès aléatoire |
| ACE eval (mesuré par OMPEval) | C | — | — | 80 M/s séquentiel, 43 M/s aléatoire | — |
| SKPokerEval (mesuré par OMPEval) | C++ | — | — | 223 M/s séquentiel, 146 M/s aléatoire | — |
| [elliottneilclark/rs-poker](https://github.com/elliottneilclark/rs-poker) | Rust | Apache-2.0 | 2026-08-13 | « 50M+ hands/sec per core » | crate `rs_poker` sur crates.io ; équité Monte-Carlo, Omaha, ICM, arena |
| [krukah/robopoker](https://github.com/krukah/robopoker) (`deuce`) | Rust | MIT | 2026-10-28 | « Nanosecond evaluation, outperforming Cactus Kev » (sans chiffre) | itère l'espace des mains isomorphes |
| [ucsandman/postflop](https://github.com/ucsandman/postflop) | Rust | MIT | 2026-09-02 | 77 M éval./s sur 7 cartes | évaluateur interne |
| [uoftcprg/pokerkit](https://github.com/uoftcprg/pokerkit) | Python | MIT | 2026-11-29 | « High-speed hand evaluations » (sans chiffre) | simulation de nombreuses variantes, 530 étoiles |

- Sources des chiffres : [holdem-hand-evaluator README](https://github.com/b-inary/holdem-hand-evaluator#readme), [PokerHandEvaluator README](https://github.com/HenryRLee/PokerHandEvaluator#readme), [OMPEval README](https://github.com/zekyll/OMPEval#readme), [rs-poker README](https://github.com/elliottneilclark/rs-poker#readme), [robopoker README](https://github.com/krukah/robopoker#readme), [ucsandman/postflop](https://github.com/ucsandman/postflop#measured-performance).
- Autres crates Rust d'évaluation repérées : `deus-x-mackina/poker` (MIT, 2025-06), `dtrifuno/aya-poker` (Apache-2.0, 2023-11), `BuckleFace/eval7-rs` (Apache-2.0, 2026-10, canonicalisation de couleurs + tables), `pokerinfra/poker-eval` (MIT, 2026-10). — [poker](https://github.com/deus-x-mackina/poker), [aya-poker](https://github.com/dtrifuno/aya-poker), [eval7-rs](https://github.com/BuckleFace/eval7-rs), [poker-eval](https://github.com/pokerinfra/poker-eval)
- **Isomorphisme de mains** : `kdub0/hand-isomorphism` (Kevin Waugh, C, 2013 ; 73 étoiles ; dernier push 2014-08-01) indexe les mains à permutation de couleurs près, street par street (« AsKs, KdAd and KhAh all map to the same index preflop ») ; licence de type BSD ancienne (redistribution source et binaire permise en conservant la notice). Article : Waugh, « A Fast and Optimal Hand Isomorphism Algorithm », AAAI 2013. — [hand-isomorphism](https://github.com/kdub0/hand-isomorphism), [LICENSE.txt](https://github.com/kdub0/hand-isomorphism/blob/master/LICENSE.txt)
- Enveloppes et équivalents : `cleverpiggy/poker-hand-indexer` (wrapper Rust, 5 étoiles, sans licence, 2022) ; `botm/hand-isomorphism` (Java, 2016) ; `conradbkay/poker-utils` (TypeScript, MIT, push 2026-09-27 : évaluation, isomorphisme, utilitaires de ranges). — [poker-hand-indexer](https://github.com/cleverpiggy/poker-hand-indexer), [botm](https://github.com/botm/hand-isomorphism), [poker-utils](https://github.com/conradbkay/poker-utils)
- **Canonicalisation des flops** : `poker-gto-engine` expose `enumerate_canonical_flops()` (1 755 représentants pour 22 100 flops, clé de 6 octets invariante par permutation) sous MIT ; GTOpen embarque des sous-ensembles de 47, 95, 184 et 1 755 flops sous Apache-2.0 ; Simple Postflop réduit aussi à 1 755 types de flops. — [poker-gto-engine](https://github.com/hchen13/poker-gto-engine#how-it-works), [GTOpen README](https://github.com/MatthewPDingle/GTOpen#3--postflop-reports), [Simple Postflop](https://simplepoker.com/en/Solutions/Simple_Postflop)
- **Parseurs de ranges** : `postflop-solver` (`"…".parse::<Range>()`), GTOpen (`AA,KQs:0.5,A5s-A2s,AhKh`), TexasSolver (`AA,KK,99:0.75,AQo:0.75`), `thlorenz/prange` (JavaScript, MIT, 2017). kfg021 ne supporte pas `TT+` ni `22-55`. — [src/range.rs](https://github.com/b-inary/postflop-solver/blob/main/src/range.rs), [GTOpen README](https://github.com/MatthewPDingle/GTOpen#1--setupsolve-postflop), [exemple TexasSolver](https://github.com/bupticybee/TexasSolver/blob/master/resources/text/commandline_sample_input.txt), [prange](https://github.com/thlorenz/prange), [kfg021](https://github.com/kfg021/Postflop-Poker-Solver#readme)
- **Historiques de mains** : spécification **PHH** (`uoftcprg/phh-std`, MIT, push 2026-11-28), parseur dans PokerKit, jeu de données `uoftcprg/phh-dataset` (MIT, 122 étoiles) ; `rs-poker` exporte en **Open Hand History** (`.ohh`) ; robopoker a une crate interne `phh` (« parsing and chip-exact replay »). — [phh-std](https://github.com/uoftcprg/phh-std), [phh-dataset](https://github.com/uoftcprg/phh-dataset), [rs-poker README](https://github.com/elliottneilclark/rs-poker#readme), [robopoker README](https://github.com/krukah/robopoker#internal-crates)

### Inferences
- Les débits ne sont pas comparables entre eux : séquentiel contre aléatoire, processeurs de 2012 à 2021. Le seul comparatif à matériel égal est celui d'OMPEval, et il montre que le 2+2 n'est rapide qu'en parcours séquentiel.
- Pour un solveur, l'évaluateur n'est pas le goulot : `postflop-solver` et GTOpen pré-calculent les forces à 7 cartes par runout. Il compte surtout pour les tables d'équité préflop (169×169, 169³) et les calculs push/fold, où `holdem-hand-evaluator` ou OMPEval suffisent largement.
- Côté interface TypeScript, `conradbkay/poker-utils` (MIT) évite de réécrire ranges et isomorphisme dans le navigateur ; à évaluer, audience faible (4 étoiles).
- PHH est le bon format de stockage interne des mains saisies : texte lisible, spécifié, licence MIT, parseurs Python et Rust existants.

### Gaps
- Aucun benchmark commun récent (2024–2026) des évaluateurs sur ARM / Apple silicon.
- Licences de 2+2 Evaluator, ACE eval et SKPokerEval non vérifiées.
- `phevaluator` : je n'ai pas vérifié s'il existe un portage Rust officiel dans le dépôt PokerHandEvaluator.
- API de ranges et d'analyse de PokerKit (équité, parsing de ranges) non relue en détail.

---

## Q6. Quels outils commerciaux ou gratuits peuvent servir de référence pour VALIDER les solutions (prix, couverture, offres gratuites) ?

### Takeaway
Pour valider sans payer : WASM Postflop (gratuit, même moteur, sert de test de non-régression), la version gratuite de MonkerSolver et de Simple Postflop (turn et river), Jesolver gratuit (turn et river), les tables HU push/fold et le calculateur Nash gratuits de HoldemResources, et l'essai gratuit de HRC pour le préflop court. Aucune offre gratuite vérifiée ne couvre le préflop HU profond ni le 3-handed postflop.

### Cited Findings

| Outil | Prix relevé | Couverture | Gratuit / essai utile à la validation | Source |
|---|---|---|---|---|
| WASM Postflop | gratuit | postflop HU, navigateur, ≤ 4 Go | oui, complet | [wasm-postflop.pages.dev](https://wasm-postflop.pages.dev/), [README](https://github.com/b-inary/wasm-postflop) |
| TexasSolver GPU | « free for personal use » | préflop + postflop, node lock, Windows | oui, binaire fermé | [page produit](https://bupticybee.github.io/texassolver_gpu_page/) |
| PioSOLVER 3 Pro | 450 € HT | postflop flop/turn/river, 16 cœurs, scripting | non constaté sur la page | [piosolver.com/products](https://piosolver.com/products/) |
| PioSOLVER 3 Edge | 800 € HT | idem + **solveur préflop HU**, 64 cœurs | non constaté | [piosolver.com/products](https://piosolver.com/products/) |
| GTO+ | 75 $ une fois (2e licence 40 $) | postflop HU, inclut CREV | non mentionné | [gtoplus.com/purchase](https://www.gtoplus.com/purchase/) |
| MonkerSolver | 499 € | Hold'em et Omaha, « from any street with any number of players », avec abstractions ; ≥ 8 Go RAM | **version gratuite limitée à turn et river** | [monkerware.com](https://monkerware.com/solver.html) |
| HRC Classic | 16,66 $/mois, ou 119,90 $/an | préflop tournoi, « best for stacks up to 30 big blinds », arbres ≤ 50 000 nœuds, réalisation postflop à 256 buckets | **essai gratuit sans moyen de paiement** | [HRC pricing](https://www.holdemresources.net/hrc/pricing) |
| HRC Pro | 49,99 $/mois, ou 359,90 $/an | toute profondeur, arbres limités par la RAM, jusqu'à 16 384 buckets, solves postflop dédiés | garantie de remboursement 14 jours | [HRC pricing](https://www.holdemresources.net/hrc/pricing) |
| HoldemResources web | gratuit | tables HU push/fold, calculateur Nash, ICM | oui | [holdemresources.net](https://www.holdemresources.net/) |
| Simple Postflop | 299 $ (2 PC) | postflop + préflop ; le préflop local peut demander « hundreds of gigabytes of RAM » | **version gratuite : turn et river**, 3 flops résolus, un arbre préflop de Will Tipton | [simplepoker.com](https://simplepoker.com/en/Solutions/Simple_Postflop) |
| Jesolver | 499 000 USD affichés (sic) | moteur UPI compatible PioViewer 2.x, Windows / Linux | **gratuit : turn et river complets**, flop limité à QsJh2h, sauvegarde désactivée | [jeskola.net](https://jeskola.net/jesolver_beta/) |
| Deepsolver | non relevé | cloud, NLHE, postflop HU uniquement, nodelocking, bibliothèque de ranges préflop | essai 2 jours **avec moyen de paiement et facturation automatique** | [deepsolver.com](https://deepsolver.com/) |
| GTO Wizard | Starter 39 $/mois, Premium 79 $/mois d'après un résumé de recherche attribué à PokerNews (page non relue) ; chiffres divergents ailleurs | bibliothèque pré-calculée, entraînement, analyse | plan gratuit existant, limites non confirmées ; semaine « Elite » gratuite du 16 au 23 novembre 2026 | [PokerNews, plans](https://www.pokernews.com/poker-tools/gto-wizard/plans-and-pricing.htm), [PokerNews, Open Week](https://www.pokernews.com/news/2026/11/gto-wizard-open-week-get-free-elite-access-52810.htm) |

- La durée de l'essai HRC est donnée à 14 jours par une source tierce (PokerStrategy), pas par la page de tarifs. — [PokerStrategy, HRC](https://www.pokerstrategy.com/poker-software-tools/holdem-resources-calculator/)
- En 2022, un « PioSOLVER Free » 2.0.8 limité à 6 threads existait (utilisé dans le benchmark de b-inary). — [wasm-postflop README](https://github.com/b-inary/wasm-postflop#comparison)
- PioSOLVER est en version 3.12 (ajout du 6-Plus Hold'em, sauvegardes sans river ou sans turn deux fois plus petites). — [piosolver.com](https://www.piosolver.com/)

### Inferences
- **Plan de validation à 0 €** : (1) postflop HU : comparer à WASM Postflop sur les mêmes arbres (attendu identique, même moteur) puis à un second moteur indépendant, GTOpen ou `ucsandman/postflop` ; (2) turn et river : MonkerSolver gratuit, Simple Postflop gratuit ou Jesolver gratuit ; (3) push/fold HU : tables gratuites HoldemResources et `chipev-drill` ; (4) préflop court avec limps et relances : essai gratuit HRC Classic, à garder pour une campagne de validation groupée ; (5) 3-handed : le calculateur Nash gratuit de HoldemResources pour le push/fold, rien de gratuit vérifié pour le postflop.
- L'essai Deepsolver comporte un risque de facturation automatique ; à éviter ou à annuler aussitôt.
- Le prix affiché de Jesolver est manifestement dissuasif ; seule la version gratuite est pertinente.

### Gaps
- Limites exactes du plan gratuit de GTO Wizard (solutions par jour, formats HU/3-handed disponibles) : page officielle inaccessible sans connexion, sources tierces vagues ou contradictoires.
- Existence actuelle d'une version gratuite de PioSOLVER et de GTO+ : non confirmée.
- Simple Preflop Holdem, Simple 3-Way, Simple Nash : prix, version gratuite et couverture non récupérés. Odin et GTOBase : non vérifiés.
- Le calculateur Nash gratuit de HoldemResources : nombre de joueurs et options chipEV non vérifiés sur la page de l'outil.
