# État du projet

Dernière mise à jour : 2026-12-05. **Jalon en cours : 1.2 « Préflop HU complet »**, spécification validée par l'utilisateur le 2026-12-05 (`docs/superpowers/specs/2026-12-05-jalon-1-2-preflop-hu-design.md`) ; plan écrit le 2026-12-05 (`docs/superpowers/plans/2026-12-05-jalon-1-2-preflop-hu.md`, 17 tâches), implémentation en cours (tableau « Jalon 1.2 : avancement »). Le jalon 1.1 « Tapis courts » (tableau ci-dessous) est clos côté code et déployé sur le VPS (port Tailscale 10000).

## Jalon 1.2 : reprendre ici

1. Plan écrit (`docs/superpowers/plans/2026-12-05-jalon-1-2-preflop-hu.md`), tâches 1 à 17 faites (tableau ci-dessous). Calculs longs (tables d'abstraction, R1 à R4, campagne des profondeurs) : session cloud d'abord, puis Mac, par la procédure `docs/calculs-mac.md` (décision de l'utilisateur du 2026-12-05, `decisions.md`, tâche 13).
2. Implémenter avec superpowers:subagent-driven-development, tâche par tâche : tests écrits, échec constaté, implémentation, tests verts, revue indépendante (spec et qualité) avant la tâche suivante. Revue de toute la branche à la fin, puis compte rendu honnête (tâches faites, sortie réelle des tests, écarts, reste).
3. **Travail autonome (consigne de l'utilisateur, 2026-12-05)** : l'utilisateur n'est pas disponible. Commencer l'implémentation directement, prendre toutes les décisions sans l'attendre (choix le plus simple, consigné dans `decisions.md` avec date et raison) et ne jamais rester bloqué sur une question. Ce qui exige sa machine (calculs longs, import de calculs faits sur le Mac ou le VPS, redéploiement du VPS) est préparé mais pas exécuté. À la fin, donner à l'utilisateur **le prompt à envoyer depuis une session Claude Code sur son Mac** pour faire ces étapes. Tout ce qui doit être partagé passe par GitHub (commits sur `origin/main`, ou une branche si `main` est refusé), pour être récupéré sur le Mac.
4. L'utilisateur ne veut pas que le travail tourne sur le Mac de développement : il passe par une session Claude Code dans le cloud (décision du 2026-12-05). Calculs longs (R1 à R4 au-delà de quelques minutes, construction de l'abstraction, campagne des 46 profondeurs) : préparés dans la session cloud (commandes `worker`, scripts), lancés plus tard depuis le Mac par le prompt de fin ; les petites mesures qui tiennent en quelques minutes peuvent tourner dans la session cloud, en précisant la machine.

Consignes de l'utilisateur pour ce jalon (valables jusqu'à nouvel ordre) :
- Mesurer d'abord (R1 à R4 sur de petits arbres), extrapoler, puis **demander avant tout calcul de plus de 30 minutes**. Le Mac (M2, 8 Go) entraîne parfois un réseau de neurones à côté.
- Le VPS ne sert qu'à faire tourner l'application, **jamais à pré-calculer**. Le PC fixe (16 Go) n'est allumé que ponctuellement : dire à l'utilisateur quand il serait utile.
- Solutions pré-calculées hors de git (spec § 8), sauf sur la branche orpheline `calculs` (décision de l'utilisateur du 2026-12-05 : `decisions.md`, tâche 13).
- Valeurs attendues des tests du solveur (spec § 13) : ne jamais modifier une valeur ni une tolérance pour faire passer un test ; une valeur jugée fausse se démontre à l'utilisateur, travail arrêté.
- Spec > plan. Écart (ambiguïté, impossibilité, meilleure solution évidente) : choix le plus simple, consigné dans `decisions.md` avec date et raison ; n'interrompre l'utilisateur que si le choix change ce que l'outil fait pour lui.
- Textes visibles en français, mot pour mot depuis la spec ; identifiants en anglais.
- Documentation (CLAUDE.md, `docs/contexte/*`) dans le même commit que le code, à chaque tâche ; un commit par tâche au minimum, stagé par chemin explicite ; ne jamais commiter `prompt-fable-solveur-poker.md`. Commit et push sur `origin/main` permis à la fin de chaque tâche relue.
- Docker par colima, arrêté par défaut : `colima start --vm-type vz --vz-rosetta` seulement si nécessaire, `colima stop` dès qu'on arrête d'implémenter.
- Redéployer sur le VPS seulement à la demande de l'utilisateur (`docs/deploiement.md`, « Installation réelle »).

Valeurs de contrôle de la spec § 13 : calculées ou vérifiées pendant la rédaction (2026-12-05, MacBook M2, scripts Python jetables non versionnés) ; sources relues par un agent de recherche (Wikipedia, Waugh 2013, Johanson 2013, Szafron 2013, Lanctot 2017, GTO Wizard, HoldemResources, Miltersen et Sørensen 2007).

## Jalon 1.2 : avancement

| # | Tâche | État |
|---|---|---|
| 1 | Évaluateur 7 cartes, équités, socle du jalon | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 2 | Indexeur d'isomorphisme | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 3 | Abstraction en buckets | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 4 | Noyau CFR et jeux jouets | Faite, relecture indépendante : approuvée (meilleure réponse vérifiée par force brute sur Kuhn 2/3 ; NashConv uniforme Kuhn 0,916667 et Leduc 4,747222 = OpenSpiel) |
| 5 | MCCFR, parallélisme, points de contrôle | Faite, relecture indépendante : approuvée après une passe de correction (reprise sans double allocation des tables) |
| 6 | Arbre préflop HU et postflop abstrait | Faite, relecture indépendante : approuvée (seuils, règle des 40 %, gains terminaux et règle des 2/3 vérifiés ; mémoire 42,4 Mo à 150 bb recoupée) |
| 7 | Jeu préflop abstrait, solveur, évaluation, stabilité | Faite, relecture indépendante : approuvée après une passe de correction (stabilité finale sur plafond = dernière paire doublante) ; sommes de stratégie en f64 (écart à la spec § 7.2 consigné) |
| 8 | Format des solutions et bibliothèque | Faite, relecture indépendante : approuvée (décodage sans panique ni allocation pilotée par une longueur forgée ; repli § 9.4 confirmé) |
| 9 | Analyse d'une main sur l'arbre préflop | Faite, relecture indépendante : approuvée (fractions de pot, tapis, arrondis, 3 joueurs et textes § 9.6 vérifiés) |
| 10 | Serveur : file de jobs, ouvriers, solutions | Faite, relecture indépendante : approuvée après une passe de correction (dépôt qui solde les jobs de la profondeur ; reprise par l'ouvrier seul détenteur après expiration du bail) |
| 11 | Serveur : bibliothèque, nœud préflop, ré-analyse | Faite, relecture indépendante : approuvée (bibliothèque échangée atomiquement, ré-analyse coalescente avec comparaison de la notation) |
| 12 | Binaire worker | Faite, revue : deux corrections importantes (point de contrôle gardé après un 409, panne en fin de calcul), faites au tour 1, seconde relecture propre |
| 13 | postflop-solver, étage 4 (b), selftest, bancs R1 à R4 | Faite, revue approuvée (contrôle § 6.4 à 20 bb trop gros pour le Mac : choix à faire) |
| 14 | Différentiel contre pokerkit | Faite, revue approuvée |
| 15 | Front : écran de résultat généralisé | Faite, revue approuvée |
| 16 | Front : page État et bouts en bout | Faite, revue approuvée |
| 17 | Déploiement, procédure du Mac, clôture | Faite, revue en attente |

## Tâche 1 (1.2) : faite, relue

Fait : `engine::eval` (évaluateur 5 à 7 cartes écrit à la main : masques de 13 bits par couleur, table des quintes de 8 192 entrées calculée à la compilation, rangs présents 2, 3 ou 4 fois par opérations bit à bit), `engine::selftest` (`Check`, `seven_card_categories` sur 4 fils), dans `engine::equity` : `matchup_counts`, `class_matchup_equity`, `equity_vs_uniform`. Fichier `LICENSE` (AGPL-3.0, copie à l'identique de celui de `postflop-solver` au commit `9d1509f`). CI : seconde passe `cargo test --workspace --release`. Décisions de conception du jalon consignées dans `decisions.md` ; paragraphe « Machines » ajouté à la spec § 12.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64, Intel Xeon 2,10 GHz) :
- Étage 1 : `five_card_categories` (énumération des C(52, 5), comptes exacts de la spec § 13.1), mains connues par catégorie, ordre (quinte flush royale > carré, roue < 6 haute, kickers, full, couleur, égalité au board), propriété `rank_is_suit_invariant` (256 cas).
- Étage 2, en release : comptes AA/KK exacts pour les trois cas de couleurs, `class_matchup_equity` AKs/22 et K9s/AA à 1e-6 de `exact.txt`, `equity_vs_uniform` AA, KK, AKs, 72o à 1e-6 (debug aussi : table seule).
- `cargo test --workspace` (debug) : vert, moteur : 105 passés, 7 ignorés (4 énumérations « release », `eval_timing`, `seven_card_categories`, `timing` du tapis/passe) ; `cargo test --workspace --release` : vert, moteur : 109 passés, 3 ignorés ; clippy `--all-targets -D warnings`, `fmt --check` et `cargo build -p engine --no-default-features` propres.
- Contrôle long `cargo test -p engine --release seven_card -- --ignored --nocapture` : les 9 comptes de la spec, total 133 784 560, en 0,83 s sur 4 fils (1,3 s quand il tourne en même temps que `eval_timing`).
- Débit `cargo test -p engine --release eval_timing -- --ignored --nocapture` (un fil, 52 428 800 mains de 7 cartes tirées au hasard) : 27,8 à 29,9 millions d'évaluations par seconde sur trois passages (cible 20 millions).

Relecture indépendante : approuvée, remarques mineures seulement ; traitées à la tâche 2 (imports redondants des tests de `eval` et `equity`, en-tête de `selftest`, test d'évaluation à 6 cartes `six_card_hands`).

## Tâche 2 (1.2) : faite, relue

Fait : `engine::iso` (`Indexer` : `new`, `size`, `index`, `unindex` ; `flop_indexer`, `turn_indexer`, `river_indexer`), `selftest::indexer_exhaustive(k)`. Principe dans `architecture.md`, choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64, Intel Xeon 2,10 GHz) :
- `cargo test -p engine iso` (debug) : `sizes` (169 / 1 286 792 / 13 960 050 / 123 156 254, égalité exacte), `preflop_exhaustive` (1 326 mains → 169 indices : 78 classes de 4 combos, 13 de 6, 78 de 12 ; aller-retour), `known_classes`, propriété `round_trip_and_suit_invariance` (256 cas, boards de 3 à 5 cartes : aller-retour, permutation des couleurs, cartes privées échangées, board permuté).
- Release : `flop_exhaustive` (C(52, 2) × C(50, 3) = 25 989 600 couples, les 1 286 792 indices atteints, aucun hors bornes, aller-retour sur tous) en 0,61 s.
- Contrôles longs, un passage chacun seul (`cargo test -p engine --release turn_exhaustive -- --ignored --nocapture`, idem `river_exhaustive`), 4 fils : turn, 305 377 800 couples, 13 960 050 indices atteints, 0 échec, **6,6 s** ; river, 2 809 475 760 couples, 123 156 254 indices atteints, 0 échec, **53,1 s**.
- Coût d'`index` (`cargo test -p engine --release index_timing -- --ignored --nocapture`, un fil, 2²⁰ mains de 7 cartes au hasard × 20) : 82 à 87 ns par appel sur trois passages (10⁹ appels ≈ 85 s sur un fil).
- `cargo test --workspace` (debug) : vert, moteur 110 passés, 11 ignorés ; `--release` : vert, moteur 115 passés, 6 ignorés ; clippy `--all-targets -D warnings`, `fmt --check`, `cargo build -p engine --no-default-features` propres.

Relecture indépendante : approuvée, remarques mineures seulement ; traitées à la tâche 3 (contrat d'entrée d'`Indexer::index` documenté).

## Tâche 3 (1.2) : faite, relue

Fait : `engine::abstraction` (`Bucketer`, `TrivialAbstraction`, `TableAbstraction::load`, `AbstractionConfig::expected`/`expected_id`, `river_ehs`, `river_ehs_board`, `ehs_histogram`, `kmeans_cdf`, `build`, `estimate_build_seconds`), `crates/engine/data/abstraction.json` (`"id": "unbuilt"`, 1 024 / 256 / 256, 50 cases, graine 20261205, 30 itérations). Principe dans `architecture.md`, choix dans `decisions.md`. **La vraie construction n'a pas été lancée** (sur le Mac, tâche 12 : `worker abstraction build`).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64, Intel Xeon 2,10 GHz) :
- `cargo test -p engine --release abstraction` : 21 passés, 2 ignorés (estimation, construction minuscule). Dont : `royal_flush_ehs_is_one` (A♥K♥ sur Q♥J♥T♥2♣3♦ = 1,0 exactement, spec § 13.2), `board_batch_matches_reference` (5 boards tirés à graine fixée, les 1 081 mains : `river_ehs_board` = `river_ehs` à 1e-6, soit le même niveau entier), `kmeans_separates_synthetic` (3 familles → 3 étiquettes ; mêmes étiquettes et centroïdes au bit près avec 1 et 3 fils), `trivial_is_single_bucket`, `table_round_trip` (écriture puis `load`, id de 16 hex, fichier altéré, taille inattendue et bucket hors bornes refusés, aucun `.tmp` restant), `expected_config` ; plus : boards canoniques (1 755 flop, 16 432 turn, 134 459 river ; orbites sommant à C(52, k)), masses des 1 286 792 indices flop (toutes entre 1 et 24, total 25 989 600), étape river contre la référence, histogrammes turn de deux boards contre une énumération directe sans indexeur river, quantiles sans bucket vide, k-means sans groupe vide, configuration changée → tables effacées.
- `cargo test -p engine --release build_smoke_tiny_config -- --ignored --nocapture` (vraie construction, 4 buckets par street, 2 itérations, 4 fils) : **72,9 s**, pic de mémoire résidente **1 014 Mo** (`VmHWM`), toutes les étapes ; `load` relit les tables ; A♥K♥ sur Q♥J♥T♥2♣3♦ dans le dernier bucket river ; second appel : seul le manifeste est refait, même id.
- Estimation (`cargo test -p engine --release abstraction_estimate -- --ignored --nocapture`, configuration attendue), deux passages : **4 fils : 477 à 497 s (8 min)** — EHS river 6 s, buckets river 0,2 s, histogrammes turn 23 s, k-means turn 278 à 292 s, histogrammes flop 46 s, k-means flop 130 à 136 s, empreintes 0,1 s ; **2 fils : 905 à 993 s (15 à 17 min)**. Le k-means est compté pour 31 passes complètes (30 itérations + k-means++) : estimation haute si Lloyd converge avant. Sous les 30 minutes de la spec § 6.2 dans les deux cas ; à refaire sur le Mac (`worker abstraction build` l'affiche avant de lancer).
- Mémoire de la vraie construction (calculée) : pic pendant le k-means turn, environ 1,05 Go (EHS river 246 Mo, comptes cumulés turn 698 Mo, poids, distances et étiquettes 98 Mo, sommes partielles 7 Mo), dans le budget de 2 500 Mo.
- `cargo test --workspace` (debug) : vert, moteur 126 passés, 18 ignorés ; `--release` : vert, moteur 136 passés, 8 ignorés ; clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` (sans `sha2` ni `serde_json`) propres.

Relecture indépendante : approuvée, remarques mineures seulement ; traitées à la tâche 4 (`AbstractionConfig::validate` refuse `kmeans_iters = 0`, qui faisait paniquer le k-means ; sections `# Panics` de `kmeans_cdf` et `ehs_histogram` ; mémoire du k-means turn dite de la même façon dans `build` et ici).

Reste : construction réelle et `id` à inscrire dans `data/abstraction.json` (Mac, tâches 12 et 17).

## Tâche 4 (1.2) : faite, relue

Fait : `engine::cfr` (trait `Game` par sièges, `InfosetLayout`, `Strategy`, `solve_full` en parcours complet pour `Variant::Vanilla`, `CfrPlus` et `Dcfr`, `Variant::DCFR_DEFAULT` = α 1,5, β 0, γ 2 ; `expected_values`, `best_response_value`, `exploitability`, `deviation_gains` ; `Rng` xoshiro256** sérialisable) et `engine::games` (`Kuhn::new(2)`, `Kuhn::new(3)`, `Leduc`, `RiverToy { bet }`). Principe dans `architecture.md`, choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- `cargo test -p engine --release -- cfr games` : 12 passés en 5,9 à 6,0 s (presque tout pour `kuhn3_cfr`) ; en debug, 10 passés et 2 ignorés en 0,8 s. Valeurs obtenues (contrôles de la spec § 13.3 et § 13.4, valeurs et tolérances inchangées) :
  - `kuhn2_cfr_plus` (CFR+, 10 000 itérations, 0,05 s) : u₁ = −0,0555556 (−1/18 = −0,0555556), exploitabilité 9,6e-6.
  - `kuhn3_cfr` (vanilla, 100 000 itérations, 6,0 s) : u₁ = −0,029475 (dans [−1/32, −1/48]), u₂ = −0,020676 (−1/48 = −0,020833), u₃ = 0,050150 (dans [1/24, 5/96]) ; gains de déviation 2,3e-4, 3,7e-4, 4,1e-4.
  - `leduc_dcfr` (DCFR, 2 000 itérations, 0,77 s) : u₁ = −0,0856065 (référence −0,085606424078), exploitabilité 5,9e-5 (500 itérations : 4,4e-4 ; 1 000 : 2,0e-4 ; 4 000 : 1,3e-5).
  - `river_toy_dcfr` (DCFR, 10 000 itérations, 3,5 ms par taille) : b = 0,33 : bluff 0,248190, call 0,751907, exploitabilité 8,0e-6 ; b = 0,5 : 0,333432, 0,666682, 1,4e-5 ; b = 1 : 0,500000, 0,500000, 4e-13 ; b = 2 : 0,666568, 0,333318, 2,9e-5. À 1 000 itérations, b = 0,5 et b = 2 dépassent encore 1e-4 d'exploitabilité : 10 000 est le nombre retenu.
  - `rng_is_reproducible` (même suite pour deux `Rng::seeded(7)`, même suite après sérialisation JSON de l'état), `matches_reference_outputs` (11520, 0, 1509978240, 1215971899390074240 depuis l'état 1, 2, 3, 4, comme l'implémentation de référence), `analytic_best_responses` (meilleures réponses et exploitabilité de la river à b = 1 calculées à la main : 0,5 / 0 / 0,25, et 0 à l'équilibre exact), règles et nombre d'ensembles d'information de Kuhn (12 et 48) et Leduc (288).
- `cargo test --workspace` (debug) : vert, moteur 136 passés, 20 ignorés (dont `kuhn3_cfr` et `leduc_dcfr`, « release ») ; `--release` : vert, moteur 148 passés, 8 ignorés ; clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` propres.

Relecture indépendante : approuvée (meilleure réponse vérifiée par force brute sur Kuhn 2 et 3 ; NashConv de la stratégie uniforme : Kuhn 0,916667 et Leduc 4,747222, comme OpenSpiel). Remarques traitées à la tâche 5 : test de régression des meilleures réponses sur plusieurs niveaux d'enchères (exploitabilité uniforme Kuhn 2 = 11/24 à 1e-9, Leduc = 2,373611 à 1e-6 ; obtenu 2,373611111), `debug_assert!` des poids de `Rng::pick` (finis, positifs ou nuls) et de la longueur de plage dans `full::traverse`, `unreachable!()` pour l'ensemble d'information d'un nœud de hasard de la river analytique ; `InfosetLayout` refait en blocs (décision du contrôleur, `decisions.md`).

## Tâche 5 (1.2) : faite, relue

Fait : `engine::cfr::mccfr` (`Mccfr`, `MccfrOptions` : MCCFR à échantillonnage externe, pondération linéaire en option, fils `std::thread::scope`, drapeau d'arrêt, `save_checkpoint`/`load_checkpoint`), `cfr::tables` (`AtomicTables` : regrets et sommes de stratégie `f32` en bits dans des `AtomicU32`, `average`, `memory_bytes`), `cfr::checkpoint` (format binaire, écriture `.tmp` puis renommage). `InfosetLayout` en blocs d'ensembles consécutifs de même nombre d'actions (`push`, `from_counts`, `blocks`, `range` par dichotomie, `ranges` sans recherche) : mémoire en O(blocs) ; Kuhn, Leduc, river, `solve_full` et meilleure réponse adaptés, valeurs de la tâche 4 inchangées (mêmes indices, mêmes décalages). Leduc : 189 blocs pour 288 ensembles (ordre de découverte conservé).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- `cargo test -p engine --release mccfr` : 6 passés en 2,4 s. Graine 20261205, pondération linéaire, 10⁶ itérations (un parcours par siège et par itération) :
  - `kuhn2_mccfr` (1 fil, 0,74 à 1,1 s) : u₁ = −0,0555576 (−1/18 = −0,0555556), exploitabilité 9,1e-4 (< 5e-3).
  - `kuhn3_mccfr` (1 fil, 2,4 à 3,1 s) : u₂ = −0,020583 (−1/48 = −0,020833, tolérance 2e-3), u₁ = −0,028429, u₃ = 0,049012 ; gains de déviation 1,03e-3, 3,8e-4, 5,2e-4 (< 1e-2).
  - `multithread_converges` (Kuhn 2, 4 fils, 0,52 s) : exploitabilité 4,8e-4 à 5,2e-4 (< 1e-2).
  - `deterministic_single_thread` (Leduc, 5 000 itérations, deux fois la graine 7 : tables identiques au bit près ; graine 8 : différentes), `checkpoint_resume_is_bit_identical` (Leduc, 1 fil : 20 000 d'un coup = 10 000, point de contrôle, `load_checkpoint`, 10 000, au bit près ; pas de `.tmp` restant ; refus `InvalidData` si fils, graine, pondération ou jeu diffèrent, ou fichier tronqué), `stop_flag` (drapeau levé avant : 0 itération ; levé après 50 ms : `run` rend la main, et les tables sont au bit près celles d'un calcul neuf de `iteration()` itérations).
- Balayage de graines (1 à 8, 10⁶ itérations, non versionné) : Kuhn 2, |u₁ + 1/18| ≤ 9e-6 et exploitabilité 4,5e-4 à 1,4e-3 ; Kuhn 3 linéaire, u₂ − (−1/48) entre −3e-5 et **+2,06e-3 (graine 2, hors tolérance)**, gains ≤ 3,8e-3 ; Kuhn 3 sans pondération, écart ≤ 1,6e-3, gains ≤ 2,8e-3. u₂ est en moyenne 8e-4 au-dessus de −1/48 (biais de la moyenne échantillonnée à 3 sièges, `pieges.md`) : la graine fixée du test passe avec 2,5e-4.
- Débit sur Leduc (2·10⁵ itérations, linéaire) : 1 fil 0,66 s, 2 fils 0,40 s, 4 fils 0,26 s ; avec une simple lecture-écriture au lieu de la comparaison-échange : 0,50 s, 0,34 s, 0,25 s. Leduc, 10⁶ itérations, 1 fil : exploitabilité 0,014.
- `cargo test -p engine -- cfr games` (debug) : 18 passés, 5 ignorés (« release ») ; `--release` : 23 passés en 7,0 s.
- `cargo test --workspace` (debug) : vert, moteur 144 passés, 23 ignorés ; `--release` : vert, moteur 159 passés, 8 ignorés ; clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` propres.

Revue indépendante : conforme à la spec ; une remarque importante corrigée (reprise depuis un point de contrôle sans seconde paire de tables, pic de mémoire divisé par deux).

Points ouverts : précision des sommes `f32` à grand nombre de visites : mesurée et corrigée à la tâche 7 (sommes en `f64`). **Pour le jalon à 3 joueurs** : la moyenne du MCCFR à 3 sièges est biaisée (moyenne simple aux nœuds des autres sièges, dont le poids contient la portée du troisième siège ; le test Kuhn 3 dépend de la graine, une sur huit hors tolérance) ; il faudra peut-être une moyenne complète à la OpenSpiel (« full averaging »).

## Tâche 6 (1.2) : faite, relue

Fait : `engine::preflop` (`SOLVER_VERSION`, `DEPTHS`) et `preflop::tree` : `TreeConfig` (`v1`, `jam_fold`, `gtow_10bb`, `hash`), `PreflopTree` (préflop de la spec § 5.2 avec règle des 40 % et seuils de profondeur, gains de passe, tapis payés, entrées de flop), un `PostflopTree` par entrée (spec § 5.4 : BB d'abord, 50 % et 100 % du pot, relance × 3 une fois par street, tapis au-delà des 2/3 du tapis restant, trois mises ou relances au plus, abattage après un tapis payé), `node_by_path`, `decision_count`, `memory_bytes`. `NodeKind` gagne `BbVsLimp`, `SbVsIso`, `BbVsLimpReraise`, `BbVsOpen`, `SbVs3bet`, `BbVs4bet`, `VsJam` (type TS régénéré). Choix dans `decisions.md` (arrondi des tailles au centième, règle des 2/3 sur les jetons ajoutés, `PostNode::Decision` avec ses montants).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- `cargo test -p engine preflop::tree` : 14 passés en 0,02 s (rouge d'abord : 13 échecs sur `todo!()`, `depths_grid` seul vert). Tests du plan (`depths_grid`, `sb_open_actions`, `thresholds_and_forty_percent`, `terminal_gains`, `paths_and_kinds`, `postflop_rules`, `jam_fold_tree`, `gtow_tree`, `memory_estimate_monotone`) et en plus : identifiants d'actions, total qui atteint `S` = tapis sans doublon, parcours de tous les arbres postflop (au plus `max_raises` par street, aussi avec 1 ; streets dans l'ordre ; pas de doublon), empreinte (8 hex, stable, distincte pour `jam_fold`, `gtow_10bb` et un `max_raises` changé), comptes de nœuds à 100 bb (20 décisions préflop, 9 entrées de flop).
- Tailles des arbres `v1` et mémoire des tables MCCFR (1 024 / 256 / 256 buckets, regrets et sommes `f32`) : 5 bb : 2 entrées de flop, décisions préflop / flop / turn / river 6 / 20 / 52 / 100, 1,2 Mo ; 20 bb : 5 entrées, 12 / 80 / 328 / 944, 8,3 Mo ; 150 bb : 9 entrées, 20 / 172 / 1 148 / 5 868, 42,4 Mo (sommes de stratégie en `f64` depuis la tâche 7 : 1,8 / 12,5 / 63,6 Mo). Construction instantanée. La mémoire du solveur sera dominée par les tables de l'abstraction (≈ 125 à 250 Mo), pas par celles du MCCFR.
- `cargo test --workspace` (debug) : vert, moteur 158 passés, 23 ignorés ; `cargo test -p engine --release preflop` : vert ; clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` propres ; `scripts/gen-types.sh` (seul `NodeKind.ts` change) ; front : `npm run check` 0 erreur, `npm test` 84 passés (wasm-pack installé dans la session, module wasm non optimisé, `pieges.md`).

Relecture indépendante : approuvée (seuils, règle des 40 %, gains terminaux et règle des 2/3 vérifiés ; mémoire 42,4 Mo à 150 bb recoupée). Remarques traitées à la tâche 7 : empreinte de `v1` figée par un test, `PostNode::Decision` sans `n_actions`, contrôle des gains de passe et des abattages postflop renforcé.

Reste : l'arbre de comparaison GTO Wizard ne se contrôle qu'au R4.

## Tâche 7 (1.2) : faite, relue

Fait : `preflop::game` (`PreflopGame::new(S, cfg, abstraction)`, `Deal`, `PfState`, `At` : jeu `cfr::Game` à 2 sièges, donne tirée à la racine, ensembles d'information préflop = (nœud, classe), postflop = (nœud, bucket de la street courante), `play_postflop`), `preflop::evaluate` (`evaluate`, `Evaluation`, `NodeEval`, `sb_value`, `share`, `Stability`, `stability`), `preflop::solve` (`SolveSpec`, `solve_preflop`, `SolveProgress`, `SolveStats`, `SolveError`, points de contrôle et reprise). Noyau : sommes de stratégie du MCCFR en `f64` (écart à la spec § 7.2, mesure ci-dessous), chemin à un fil sans comparaison-échange, `Game::fingerprint`, points de contrôle `PSMCCFR2` (empreinte du jeu, octets de l'appelant). Remarques de la revue de la tâche 6 traitées. Choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64, Intel Xeon 2,10 GHz) :
- Contrôles de la spec § 13.3 (`cargo test -p engine --release jam_fold_tree_matches -- --nocapture`, MCCFR 10⁷ itérations, 1 fil, graine 20261205, valeurs et tolérances inchangées) : **S = 5** : valeur SB +0,05617 bb (attendu +0,05620 ± 0,001), tapis 71,61 % (71,48 ± 1), call 62,32 % (62,07 ± 1), 3,1 s ; **S = 10** : −0,04548 bb (−0,04537), 57,66 % (58,28), 37,61 % (37,38), 3,4 s.
- `cargo test -p engine --release preflop` : 32 passés, 2 ignorés (mesures `r4_dry` et `sums_precision`) en 3,9 s ; en debug, 30 passés et 4 ignorés (en plus, les deux contrôles ci-dessus, « release ») en 3,1 s. Rouge d'abord : 13 échecs (fonctions en `todo!()`, gains et ensembles d'information du jeu neutralisés). Tests : `terminal_payoffs` (jam_fold et v1 à 10 bb : passe SB −0,5, passe BB −1, tapis payé AA contre KK = 10 × (2 × 0,8194605 − 1), abattage et passe postflop), `strategies_are_distributions` (v1 à 10 bb, 10⁵ itérations : fréquences ≥ 0, somme à 1e-6, EV finies, aussi en debug, 2,4 s), `deterministic_and_resumable` (v1 à 8 bb, 1 fil, 8 000 itérations : deux calculs identiques ; arrêts à 1 500 puis 5 000 itérations, reprises, résultat identique bit à bit), `postflop_info_is_current_bucket_only`, `stability_metric`, et en plus : évaluation exacte du tapis/passe sous stratégie uniforme contre un calcul direct, évaluation indépendante du nombre de fils, disposition (un bloc par nombre d'actions, mémoire = `memory_bytes`, ensembles tous distincts), donnes tirées valides, point de contrôle refusé pour un autre jeu de même disposition, point de contrôle incompatible ignoré, arrêt sur stabilité ou plafonds, spécifications invalides refusées.
- Mesure « à blanc » R4 (`cargo test -p engine --release r4_dry -- --ignored --nocapture`, seul, `v1`, abstraction triviale, itérations par seconde, une itération = un parcours par siège) : **5 bb** 1 fil 494 000, 2 fils 733 000, 4 fils 1 061 000 ; **10 bb** 362 000, 363 000, 582 000 ; **20 bb** 223 000, 216 000, 344 000. Évaluation (10⁶ tirages, 4 fils) : 0,06 / 0,10 / 0,16 s. Avec l'abstraction triviale, tous les fils écrivent dans les mêmes ensembles postflop (un bucket) : le passage à 2 fils ne gagne presque rien à 10 et 20 bb (comparaison-échange en concurrence, alors qu'un fil seul fait de simples écritures) ; à refaire avec les vraies tables sur le Mac (R4).
- Précision des sommes (report de la tâche 5, `cargo test -p engine --release sums_precision -- --ignored --nocapture`, 10 s) : sur `v1` à 10 bb (2·10⁶ itérations), l'ensemble préflop le plus visité l'est 0,0093 fois par itération (classe dépareillée à la racine, 12/1 326 = 0,0090) ; avec l'abstraction triviale, un ensemble postflop 0,69 fois. Cumul simulé à ces fréquences, écart de la fréquence moyenne à un cumul `f64` (stratégie 0,3 ± 0,2) : préflop, `f32` linéaire 0,000 point à 10⁸ itérations, −0,11 à 10⁹, +0,81 à 2·10⁹, −2,2 à 4·10⁹, +5,8 à 10¹⁰ ; forme escomptée de Pluribus +0,28, +0,75, −3,6, +3,3 aux mêmes points ; postflop trivial, 2,6 points dès 10⁸ (les deux formes). D'où les sommes en `f64` (`decisions.md`). Kuhn et Leduc inchangés (Kuhn 2 : u₁ = −0,0555576, exploitabilité 9,1e-4 ; Kuhn 3 : u₂ = −0,020584).
- `cargo test --workspace` (debug) : vert, moteur 173 passés, 27 ignorés ; `cargo test --workspace --release` : vert, moteur 190 passés, 10 ignorés ; clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` propres. Aucun type TS modifié.

Correction de la revue (2026-12-05) : un plafond atteint juste après un point de mesure rendait une stabilité {0, 0} (évaluation comparée à elle-même) ; désormais la stabilité finale est toujours celle des deux derniers points de mesure, `UNKNOWN` avant le deuxième. Test de régression `cap_right_after_a_single_measurement_is_unknown` (arrêt à 1 000 itérations exactement, reprise avec un plafond de temps nul), rouge sur l'ancien code ({0, 0} au lieu de l'infini).

Relecture indépendante : approuvée après une passe de correction (stabilité finale sur plafond = dernière paire doublante) ; sommes de stratégie en `f64` (écart à la spec § 7.2 consigné).

Reste : `solve_preflop` n'a tourné que sur de petits arbres et l'abstraction triviale ; temps jusqu'à stabilité, écart entre graines et vraies tables au R4 (Mac, tâche 13). L'ouvrier (tâche 12) appelle `solve_preflop` et efface le point de contrôle à la fin ; le format de fichier des solutions (tâche 8) sérialise `Evaluation`.

## Tâche 8 (1.2) : faite, relue

Fait : `preflop::solution` (`PreflopSolution`, `SolutionHeader`, `encode`/`decode`, `uniform`, `solver_key`, `sha256_hex`, `SolutionError`) et `preflop::library` (`Library`, `LibNode`, `pseudo_harmonic`) ; dépendance `zstd` 0.13 sous la feature `solver`. Choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- `cargo test -p engine --lib preflop::` : 41 passés, 2 ignorés (mesures). Nouveaux : `encode_decode_round_trip` (bit à bit, NaN compris ; octets altérés au milieu, à la fin et dans l'en-tête, fichier tronqué, texte étranger : erreur), `unknown_stability_survives_json` (stabilité et durée infinies : aller-retour), `solver_key_format`, `sha256_known_value`, `pseudo_harmonic_values` (1/6 à 1e-12, 1 en A, 0 en B), `interpolates_between_depths` (13,4 bb : EV 1,4, `depths == (13, Some(14))`), `no_interpolation_across_structure` (19,6 bb : nœud de 20 bb, égalité 19,5 : 19 bb), `holes_and_bounds`, `latest_solution_per_depth_wins`, `unknown_stability_is_infinite`. Rouge d'abord pour la bibliothèque (6 échecs, fonctions en `todo!()`) ; le format a été écrit d'un bloc avec ses tests (pas de rouge séparé).
- Taille : `uniform(150, v1)` encodé = 685 octets (20 nœuds ; 522 octets à 5 bb, 611 à 20 bb), très en dessous de 1 Mo ; une vraie solution (valeurs non répétitives) pèsera au plus ses tableaux bruts, 20 nœuds × (2 × 169 × actions + 338) f32 ≈ 150 Ko avant compression à 150 bb.
- `cargo test --workspace` vert (moteur 184 passés, 27 ignorés), clippy `--all-targets -D warnings`, fmt, `cargo build -p engine --no-default-features` propres. Aucun type TS modifié.

Relecture indépendante : approuvée (décodage sans panique ni allocation pilotée par une longueur forgée ; repli § 9.4 confirmé). Remarques traitées à la tâche 9 : borne de décompression ramenée de 256 à 16 Mo avec une erreur dédiée (`SolutionError::TooLarge`, test `oversized_payload_is_refused`) ; `no_interpolation_across_structure` couvre désormais un nœud présent à 20 bb seulement (`raise:2/raise:7` : `None` à 19,4 bb, lu à 20 bb à 19,6 bb).

Reste : l'ouvrier (tâche 12) appelle `encode` et `min_ram_mb` (formule dans `decisions.md`).

## Tâche 9 (1.2) : faite, relue

Fait : `engine::analysis` découpé en `analysis/mod.rs` (types, `analyse_hand`, choix de la profondeur, modèle tapis/passe, nœud de l'arbre, textes de la spec § 9.6), `analysis/translate.rs` (ligne réelle vue comme un tête-à-tête SB contre BB, classement des coups, parcours de la ligne dans l'arbre, mapping pseudo-harmonique, mélange des deux nœuds de la dernière action adverse) et `analysis/tree_tests.rs`. `analyse_hand(record, pushfold, library)` ; trait `PreflopSource` (implémenté par `Library`), `NoLibrary` ; `Quality::ApproxTree` ; `DecisionAnalysis` gagne `details`, `stability_bb`, `tree_path` ; `played` vaut `raise:<total en bb>` pour une relance préflop du tête-à-tête. L'arm `unreachable!` sur `NodeKind` a disparu. Serveur : migration `0003_decision_tree_fields.sql` (`details_json`, `stability_bb`, `tree_path` sur `decisions`), écriture et relecture des trois champs, `analyse_hand(…, &NoLibrary)` jusqu'à la tâche 11 (le comportement du serveur suit la spec § 9.2 sans bibliothèque : repli tapis/passe `ApproxModel` jusqu'à 12 bb pour `SbOpen`/`BbVsJam`, `Exact` sous 5 bb seulement, « Profondeur de {S} bb pas encore calculée : voir la page État. » sinon). Front : libellé « ≈ Approché (arbre préflop) » et style du badge (types TS régénérés : `DecisionAnalysis`, `Quality`) ; l'écran de résultat complet est la tâche 15. Choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- `cargo test -p engine --lib analysis` : 41 passés. Rouge d'abord (interface posée, analyse du jalon 1.1 inchangée) : 24 échecs sur 41. Les 17 tests du plan (mains de référence de la spec § 14.4 : `ref_main_b_9bb`, `ref_open_20bb`, `ref_bb_vs_limp_30bb`, `ref_translation_40bb` (f = 3/7, EV = 3/7·EV₂ + 4/7·EV₃), `ref_interpolated_13_4bb` (0,6 × EV(13) + 0,4 × EV(14)), `ref_three_button_folds`, `ref_three_button_opens`, `ref_3bb_bb_vs_limp` ; `below_five_pushfold_exact`, `above_150`, `missing_depth_fallback`, `hero_off_tree`, `min_click_below_smallest`, `covering_raise_is_jam`, `small_blind_note`, `unplaceable_line`, `postflop_reason`) et en plus : héros au bouton à 3 joueurs, changement de structure entre 14 et 20 bb (profondeur la plus proche, aussi pour la traduction), aller-retour serde avec les nouveaux champs, propriété « jamais de panique » (proptest, plus long préfixe enregistrable de jetons tirés, 2 ou 3 joueurs, bibliothèque et `NoLibrary` ; 256 cas par défaut, 20 000 cas en 0,4 s en release, dont 3 558 décisions sur l'arbre). Bibliothèque factice : `uniform` aux EV connues dépendant de la profondeur, du chemin et de la classe ; le mélange a été vérifié par mutation (désactivé : `ref_translation_40bb` échoue). Tests du jalon 1.1 : appel `…, &NoLibrary` et textes de la spec § 9.6 ; `exact_below_seven` devient `exact_below_five` (`Exact` sous 5 bb seulement, `ApproxModel` à 5 bb sans bibliothèque).
- Serveur : `decisions_round_trip_with_tree_fields` (insertion puis relecture d'une décision sur l'arbre, mantisse complète, et d'une décision aux champs vides) : rouge avant la migration, vert après ; `decisions_round_trip_losslessly` et `main_b_end_to_end` inchangés et verts.
- `cargo test --workspace` (debug) : vert, moteur 206 passés, 27 ignorés ; serveur 15 + 10 + 1 + 18 + 5 + 8 passés. `cargo test -p engine --release analysis` : 41 passés en 0,28 s ; `cargo test -p engine --release preflop` : 43 passés, 2 ignorés ; `cargo test -p server --release` : vert. Clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` propres. Front : `npm run check` 0 erreur, `npm test` 84 passés.

Reste : la tâche 15 affiche `details`, `stability_bb`, les identifiants `raise:<x>` (aujourd'hui affichés bruts par l'écran de résultat du jalon 1.1) et la ligne de contexte.

## Tâche 10 (1.2) : faite, relue

Fait : migration `0004_jobs.sql` (`jobs`, `workers`, `solutions` de la spec § 10.1, `jobs.result_json`, index unique `hands(session_id, seq)` à la place de l'ancien index simple) ; `server::jobs` (requêtes de la file : création, revendication, baux, heartbeat, fin, échec, remise en file, annulation, vue d'état, manifeste des solutions, `prepare_solutions_dir`) ; routes `routes/worker.rs` (jeton porteur seul : `claim` en long-polling sur `jobs_notify`, `heartbeat`, `complete`, `fail`, `release`, `PUT solutions/{sha256}` limité à 16 Mo), `routes/jobs.rs` (`POST /api/jobs`, `POST /api/jobs/{id}/cancel`) et `routes/status.rs` (`GET /api/status`), toutes trois derrière l'en-tête Tailscale sauf les routes des ouvriers ; configuration `WORKER_TOKENS`, `SOLUTIONS_DIR`, `SOLVER_ABSTRACTION`, `LEASE_S`, `CLAIM_WAIT_S` (erreur de lecture : arrêt au démarrage) ; `AppState::new` (calcule `solver_key`, crée `jobs_notify`) ; types ts-rs régénérés (15 nouveaux fichiers). Moteur : `PreflopSolution::validate` (sens de l'en-tête, report de la tâche 8), `preflop::min_ram_mb` (formule de la tâche 8) et `TableAbstraction::MEMORY_BYTES`. Déploiement : `WORKER_TOKENS` dans `.env.example` et `compose.yml`, variables décrites dans `docs/deploiement.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- `cargo test -p server --test jobs` : 15 passés en 3,5 s (debug comme release). Rouge d'abord : erreurs de compilation (interface absente), puis, l'implémentation en place mais les routes non branchées, 14 échecs sur 15 ; `unique_seq_index` rouge sans les deux dernières lignes de la migration. Tests : jetons (401 sans jeton, mauvais, vide, sans `Bearer`, même avec l'en-tête Tailscale ; 403 si le nom déclaré n'est pas celui du jeton ; 401 pour tous sans `WORKER_TOKENS`), création idempotente (2 jobs, puis 0, puis 44 sans profondeurs ; `SolveSpec` relue avec les défauts), priorité puis ancienneté, attente de 1 s puis 204 et réveil en moins de 0,8 s par une création, `solver_key` différente, filtre de RAM et de types, bail expiré (même job, `attempts` = 2), échec à la cinquième tentative, ouvrier en retard (`cancel` au heartbeat, 409 à `complete`, `fail`, `release`), solution de mauvaise profondeur refusée à `complete`, échec déclaré puis relance, remise en file qui réveille un ouvrier en attente, annulation depuis la page « État », téléversement vérifié (SHA, fichier illisible, en-tête incohérent : 422 ; autre `solver_key` : 409 ; plus de 16 Mo : 413 ; deux PUT : une ligne, un fichier, aucun `.tmp` ; fichier perdu réécrit), téléversement sans job, vue d'état (46 profondeurs `computed` / `running` / `missing`, ouvrier, jobs, un seul `selftest` à la fois et son rapport), index unique.
- Moteur : `header_semantics_are_checked`, `min_ram_counts_tables_abstraction_and_margin`, `memory_bytes_match_indexer_sizes`. `min_ram_mb` (arbre `v1`) : 513 Mo à toute profondeur avec l'abstraction triviale ; 647 Mo à 5 bb et 706 Mo à 150 bb avec les tables réelles (1 024 / 256 / 256, 133 Mo de tables).
- `cargo test --workspace` (debug) : vert, moteur 209 passés, 27 ignorés ; serveur 17 + 10 + 1 + 18 + 15 + 5 + 8. `cargo test -p server --release` : vert ; `cargo test -p engine --release -- preflop …` : 46 passés. Clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features`, `npm run check` (0 erreur) : verts.
- Serveur de développement (`AUTH_MODE=dev DATABASE_URL=sqlite::memory: cargo run -p server`, sans `WORKER_TOKENS`) : démarre (`solver_key pf1-unbuilt-8d722947`, solutions dans `/tmp/poker-solver-solutions`), `GET /api/status` répond, `POST /api/worker/claim` 401, `POST /api/jobs` crée le job à 5 bb (`min_ram_mb` 647).

Correctifs de la revue (tour 1, 2026-12-05, session cloud, 4 vCPU x86_64) : une profondeur calculée n'est plus remise en file par `POST /api/jobs` ; un téléversement règle les jobs de sa clé (en file, échoués, annulés, ou en cours chez un autre ouvrier) ; un bail expiré garde son dernier détenteur, qui reprend le job (tentatives inchangées) tant que personne d'autre ne l'a revendiqué ; `complete` rejoué sur un job déjà réglé par la même solution : 200 ; `LEASE_S` dans [1, 86 400] s et `CLAIM_WAIT_S` dans [0, 86 400] s ; `PreflopSolution::uniform` prend l'identifiant d'abstraction (en-tête cohérent). Tests ajoutés `lone_late_holder_takes_job_back`, `upload_settles_pending_jobs`, `create_after_computed_does_not_requeue` (rouges avant correction : 3 échecs sur 18), `fifth_attempt_fails` au bail de 1 s ; `cargo test -p server --release --test jobs` : 18 passés en 7,5 s ; `cargo test --workspace` (debug) vert (serveur jobs 18) ; clippy avec et sans `server/ts`, `fmt --check` verts.

Reste : la tâche 12 écrit l'ouvrier (impose ses `--threads` à la spec reçue) ; la tâche 16 affiche la vue d'état.

## Tâche 11 (1.2) : faite, relue

Fait : `server::library` (`LibraryState` : instantané `Arc<Library>` sous `RwLock`, chargé au démarrage par `load_all` depuis le manifeste et `SOLUTIONS_DIR`, complété par chaque solution nouvelle, relu en entier après réécriture d'un fichier perdu) ; `server::reanalyze` (tâche de fond, demandes regroupées, une transaction par main qui relit la ligne) ; `AppState::start` (bibliothèque, tâche, passage du démarrage si `settings.analysis_solver_key` ≠ clé courante) ; `GET /api/preflop/node` (`PreflopNodeView`) et `POST /api/reanalyze` (202) ; `POST`/`PUT` de main analysés sur la bibliothèque (au lieu de `NoLibrary`). Types TS : `PreflopNodeView`, `Seat`. Reports de la tâche 9 : `decisions_round_trip_with_tree_fields` relit aussi une ligne du jalon 1.1 (colonnes de l'arbre nulles) ; `three_short_button_folds` (bouton à 2 000 jetons qui passe : S = 20 bb, celui des blindes) ; `never_panics` tire aussi le niveau 100/300 et vérifie une décision par action du héros (ces trois tests passent d'emblée : ils couvrent un comportement déjà juste). Choix dans `decisions.md` (`Notify` au lieu de `mpsc`, `stability_bb` nullable, pas de migration `0005`).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : `cargo test -p server --test library --test reanalyze` ne compile pas (`AppState::start`, `state.library`, `state.reanalysis`, `server::library` absents : 10 + 7 erreurs). Vert ensuite : `library` 6 passés + 1 ignoré, `reanalyze` 4 passés, unitaire `newest_row_wins_whatever_the_order`. Tests : `preflop_node_view` (404 bibliothèque vide ; 13 et 14 bb téléversés → 13,4 bb : 169 lignes × actions, `depths` [13, 14], `interpolated`, stabilité nulle ; enfant lu à 14 bb ; 404 nœud ou profondeur absents ; 422 paramètres ; 401 sans en-tête), `node_outside_the_grid_reads_the_bounds` (3 bb → arbre de 5, 400 bb → arbre de 150), `hand_analysed_with_library` (main B à 9 bb → `ApproxTree`, `SbOpen`), `startup_loads_latest_valid_solution_per_depth` (plus récente gagne ; corrompue → la précédente ; fichier manquant, en-tête d'une autre profondeur, en-tête incohérent, autre clé : ignorés), `upload_reloads_library`, `rewritten_file_is_reloaded`, `reanalysis_after_upload` (critère § 14.6 : `s k9s 800` à 20 bb « Profondeur de 20 bb pas encore calculée : voir la page État. » → 20 bb téléversé → `ApproxTree`, `raise:2` ; reste de la main, session et brouillon inchangés ; clé d'analyse écrite), `reanalyze_route`, `reanalysis_on_key_change` (même clé au redémarrage : aucun passage ; nouvelle abstraction dont la solution de 20 bb existe : mains ré-analysées au démarrage), `concurrent_edit_wins` (écritures suspendues, main modifiée en `s k9s a` entre lecture et écriture : décisions finales = analyse de la nouvelle ligne, `retried` ≥ 1). Mutations vérifiées : sans relecture de la ligne, `concurrent_edit_wins` échoue ; sans passage au démarrage, `reanalysis_on_key_change` ; sans demande au téléversement, `reanalysis_after_upload` ; plus ancienne d'abord au chargement, `startup_loads…` ; sans relecture après réécriture, `rewritten_file_is_reloaded`. 30 répétitions de `library` + `reanalyze` en release : aucun échec.
- Mesure de substitution (`container_memory_proxy`, release) : 46 solutions `uniform` (tableaux pleins, même taille en mémoire qu'une vraie) : **3,6 Mo** en mémoire (estimation `approx_bytes`), relues depuis le disque en 5 ms (29,5 Ko de fichiers : les `uniform` se compressent bien mieux qu'une vraie solution). La mesure du conteneur (RSS < 256 Mo) est la tâche 17.
- `cargo test --workspace` (debug) : vert, moteur 210 passés, 27 ignorés ; serveur 18 (unitaires) + 10 + 1 + 18 + 18 + 6 + 5 + 4 + 8. `cargo test -p server --release` : vert. `cargo test -p engine --release analysis` : 42 passés ; `never_panics` à 20 000 cas en release : vert. Clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features`, `npm run check` (0 erreur) : verts. Serveur de développement : démarre (« profondeurs chargées : [] »), `GET /api/preflop/node` 404 JSON, `POST /api/reanalyze` 202.

Reste : la tâche 15 lit `GET /api/preflop/node` (`tree_path` et `stack_bb` de la décision) ; la tâche 16 branche « Ré-analyser toutes les mains » sur `POST /api/reanalyze` ; la tâche 17 mesure la mémoire du conteneur.

## Tâche 12 (1.2) : faite, revue approuvée (tour 1)

Fait : crate `crates/worker` (binaire `worker`, bibliothèque du même nom). `worker run` (revendication, calcul dans un fil, heartbeat depuis le fil principal avec la progression, `cancel` → arrêt en gardant le point de contrôle, Ctrl+C → point de contrôle puis `release` et sortie, erreur → `fail`, fin → `solutions/<sha256>.pfsol`, `PUT`, `complete`, point de contrôle effacé ; job `selftest` : `engine::selftest` (7 cartes, indexeurs flop, turn, river) et `complete` avec le rapport) ; `worker solve <spec.json> -o <fichier>` (hors ligne, reprise, Ctrl+C) ; `worker abstraction build` (estimation, arrêt sans `--yes` au-delà de 30 min) et `verify` ; `worker push-mirror`. Moteur : `SolveProgress::start_iteration` (itération de départ du passage, > 0 après reprise d'un point de contrôle). Choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : moteur, `cargo test -p engine --release --lib preflop::solve` ne compile pas (3 erreurs `no field start_iteration`) ; ouvrier, les 8 tests d'intégration contre un binaire souche (`main` qui sort en erreur) : 8 échecs sur 8 (`cargo test -p worker --release --test queue`). Vert ensuite : `cargo test -p worker --release` 6 unitaires + 9 d'intégration en 6,1 s (debug : 6,0 s, binaire debug compris ; aucun test ignoré). Tests (`crates/worker/tests/queue.rs`, serveur de la crate `server` sur 127.0.0.1:0, `LEASE_S` = 2, `CLAIM_WAIT_S` = 0,5, abstraction triviale, spec `v1` à 6 bb, `first_check` 10⁴, point de contrôle toutes les 0,5 s, seuils nuls et plafond en secondes de calcul cumulé) : `runs_a_job_end_to_end` (job `done`, une ligne `solutions`, fichier sur le serveur et dans la copie locale sous son SHA-256, en-tête valide, 6 bb « computed », point de contrôle effacé), `kill_then_resume` (critère § 14.5 : binaire tué par `kill -9` dès un point de contrôle, job revenu en `queued` à l'expiration du bail, relancé : « Reprise au point de contrôle (itération 320000). » à cette exécution, job fini, une seule solution), `cancel_stops_worker` (annulation depuis la page « État » : arrêt au heartbeat suivant, point de contrôle gardé, ouvrier vivant), `ctrl_c_releases` (SIGINT : sortie 0, job `queued` aussitôt, tentative rendue, point de contrôle écrit), `push_mirror_is_idempotent` (3 fichiers dont un d'une autre `solver_key` : 2 téléversés puis 2 déjà présents, 1 ignoré, 2 lignes et 2 fichiers), `mismatched_key_gets_nothing`, `refuses_missing_tables` (message exact), `offline_solve_writes_solution`, `selftest_job_reports_result` (boucle dans le processus du test, contrôles factices). Mutations vérifiées : point de contrôle effacé sur `cancel` → `cancel_stops_worker` échoue ; dossier de point de contrôle toujours effacé → `kill_then_resume` ; rapport `selftest` jamais envoyé → `selftest_job_reports_result`. 15 répétitions de `--test queue` en release : aucun échec.
- `cargo test --workspace` (debug) : vert, moteur 210 passés, 27 ignorés ; serveur 18 + 10 + 1 + 18 + 18 + 6 + 5 + 4 + 8 ; ouvrier 6 + 9 (12 après la revue). `cargo test -p engine --release preflop` : 45 passés. Clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` : verts.
- À la main : `worker abstraction verify` sans tables → message de refus, code 1 ; `worker abstraction build` → « durée estimée 9,4 min avec 4 fil(s) » puis avancement par étape (arrêté au bout de 40 s, dossier effacé : la vraie construction se lance sur le Mac).

Correctifs de la revue (tour 1, 2026-12-05, session cloud, 4 vCPU x86_64) : point de contrôle effacé après un 409 au `complete` ; téléversement et `complete` réessayés sans limite (attente doublée de 5 s à 5 min) tant que le serveur ne répond pas ou répond 5xx, arrêt sur 4xx ou Ctrl+C (solution laissée pour `push-mirror`) ; délais de 15 s par requête (120 s pour la revendication) ; pause portant à 2 s un tour de revendication rendu 204 tout de suite ; jeton par `WORKER_TOKEN`. Tests ajoutés : `complete_conflict_removes_checkpoint` (un second ouvrier téléverse la même profondeur pendant le calcul, sans heartbeat : 409 au `complete`, dossier effacé), `outage_at_the_end_delivers_once` (8 réponses 503 au téléversement puis 8 au `complete`, plus longues que le bail de 2 s : un seul calcul, une ligne `solutions`, une tentative), `ctrl_c_during_outage_keeps_solution` (SIGINT pendant la panne : sortie 0, copie locale, job `queued`, puis `push-mirror` livre la solution et règle le job). Rouge d'abord : avec l'ancien `run.rs`, les deux premiers échouent (2 sur 2). `cargo test -p worker --release` : 6 + 12 passés en 8,5 s ; debug : 6 + 12 ; 10 répétitions en release sans échec ; clippy (avec et sans `server/ts`) et `fmt --check` verts.

Reste : (`worker bench r1..r4` et l'étage 4 (b) du rapport `selftest` : faits à la tâche 13) ; la tâche 17 écrit la procédure du Mac (`caffeinate -i worker run …`, `abstraction build`, `push-mirror`).

## Tâche 13 (1.2) : faite, revue approuvée

Fait : `crates/postflop-solver/` (copie du commit `9d1509f`, `LICENSE` conservé, `PATCHES.md` : trois lignes de `action_tree.rs` et une table `[lints.rust]`), exclu du workspace, dépendance de `worker` seul (`rayon`, sans `bincode`). Dans `worker` : `selftest.rs` (`run(threads)` : 7 cartes, indexeurs flop, turn, river, étage 4 (b) par `postflop-solver` ; `run::selftest_report` du job `selftest` l'appelle), `bench.rs` (R1, R2, R3, machine, pic de RAM `getrusage`), `r4.rs` (R4 : débits, stabilité, écart entre graines, arbre GTO Wizard, extrapolation aux 46 profondeurs), `abstraction_check.rs` (spec § 6.4 : arbre de `postflop-solver` calqué sur l'arbre postflop `v1`, EV par classe des deux côtés). CLI : `worker selftest`, `worker bench r1|r2|r3|r4` (rapport JSON avec la machine, paragraphe markdown), `worker push-mirror --dir`. `docs/mesures-calcul.md` (commandes et résultats). Choix dans `decisions.md` (dont l'écart au § 8.2 décidé par l'utilisateur : solutions sur une branche `calculs`).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : `river_toy_postflop_solver` contre une `river_toy` souche (`Err("étage 4 (b) non implémenté")`) : 1 échec ; `push_mirror_from_dir` : échec, « unexpected argument '--dir' » ; `r4_smoke` contre un `r4` souche : 1 échec (« R4 non implémenté »). `ranges_are_about_1000_combos` et `r1_smoke` écrits avec le code (verts au premier passage).
- Vert : étage 4 (b) (spec § 13.4) pour b = 0,33 / 0,5 / 1 / 2 : bluff 0,2481 / 0,3337 / 0,5000 / 0,6665, call 0,7525 / 0,6667 / 0,5002 / 0,3333, exploitabilité ≤ 0,005 % du pot (critères ± 0,01 et 0,01 %). `uniform_strategies_agree` : sans itération, EV par classe de l'abstraction et de `postflop-solver` égales au bruit près (médiane 0,02 bb, max 0,08 bb, 3 bb). `mirrored_tree_matches_v1` (6 et 20 bb : même nombre de décisions). `r1_smoke` (100 itérations, 4 fils, 16 et 32 bits) en 3 min 48 s. `cargo test -p worker --release` : 18 unitaires (1 ignoré : `r1_smoke`) + 13 d'intégration ; debug : 15 + 13 (4 ignorés « release »/« long ») ; `cargo test --workspace` vert ; clippy `--all-targets -D warnings` avec et sans `server/ts`, `fmt --check`, `cargo build -p engine --no-default-features` : verts.
- `worker selftest` complet : tous conformes en 52,5 s (river 46 s). R1 « à blanc » (`--threads 4 --max-seconds 300`, ≈ 5 min) : 16 bits 835 Mio estimés, pic 845 Mio, 0,5 / 0,3 / 0,1 % en 49 / 56 / 125 s ; 32 bits 1 642 Mio, pic 1 655 Mio, 69 / 109 / 149 s. R2 : estimations seulement (258 Mio à 11 Go, quatre solves dans 2 500 Mo) ; R3 à 2 fils : turn SPR 5 et 10 en 1,3 et 2,4 s, river instantanée. Détail dans `docs/mesures-calcul.md`, à refaire sur le Mac (R1, R2), sur le VPS (R3).
- `worker bench r4 --abstraction trivial --depths 6,20 --threads 1,4 --max-seconds 20 …` (1 min 54 s) : rapport complet ; débits 395 k / 895 k it/s (6 bb, 1 / 4 fils) et 205 k / 274 k (20 bb) ; les trois flops du contrôle sautés (mémoire, ci-dessous) ; arbre GTO Wizard « ÉCHEC » et stabilité loin du critère, attendus avec l'abstraction triviale et 20 s par résolution (chiffres sans valeur hors du Mac).

Bloqué / à présenter à l'utilisateur : le contrôle de l'abstraction à 20 bb (spec § 6.4) demande 14 Gio (16 bits) sur les flops rainbow et connecté, 4 Gio sur le monocolore : impossible sur le Mac (budget 2 500 Mo) et, pour les deux premiers, dans la session cloud (15 Go). Options : `--check-depth` plus petit (6 bb : 2,5 et 0,7 Gio), le PC, ou ranges réduites.

Reste : R1 réel, R2, R4 sur les vraies tables (campagne de l'après-jalon, session cloud puis Mac) ; R3 sur le VPS avec l'accord de l'utilisateur ; procédure dans `docs/calculs-mac.md` (tâche 17, qui reprend la commande R3 de `docs/mesures-calcul.md`).

## Tâche 15 (1.2) : faite, revue approuvée

Fait (front seulement, aucun type sérialisé changé) : écran de résultat généralisé aux arbres préflop (spec § 11.1). `labels.ts` : `actionLabel` (« Relance à 3,5 bb »), `actionShort` (« Relance 3,5 », en-têtes et détail de grille, comme la maquette), `moveLabel` (« RELANCER À 3,5 BB », « CHECK », « LIMP »…), `joinOr` (« A, B ou C »), `bestLabel` (résumé de liste). `result.ts` : coup recommandé et indifférences dans l'ordre du nœud, verdict avec la note de coup rapproché, infobulle « Approché (arbre préflop) » (phrase de base + stabilité, puis `details`), `contextLine` (« SB : limp », « SB : relance à 2,5 bb »), grille commune (`pushFoldGrid`, `treeGrid`, `actionColor`, `cellBackground`, `cellDetail`, `rangeShares`). `api.ts` : `getPreflopNode`. `+page.ts` : un nœud par décision `ApproxTree` (`tree_path`), tapis/passe seulement pour une décision `Exact`/`ApproxModel`. `EvTable` : une colonne par action, « Toute ta range » en parts par action ; `RangeGrid` : cases partagées, `G` = range adverse au nœud (une teinte) ; couleurs dans `app.css`. Choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : `npx vitest run src/lib/result.test.ts` 15 échecs sur 26 (fonctions absentes) ; `describe.test.ts` 1 échec (« raise:3.5 · EV perdue… ») ; page de résultat 5 échecs sur 13 ; `api.test.ts` 1 échec (`getPreflopNode is not a function`).
- Vert : `npm test` 103 passés (9 fichiers), sortie sans avertissement ; `npm run check` : 0 erreur, 0 avertissement. Tests : `raise:3.5` → « RELANCER À 3,5 BB », `raise:16.1`, indifférences à deux et trois actions, couleurs (passer, check/limp/payer, relance, plus grande relance, tapis), case partagée (`linear-gradient` au prorata dans l'ordre des actions), range adverse d'une teinte, parts de range pondérées par combos et poids d'atteinte, ligne de contexte (limp, relance, tapis, deuxième décision), page `BbVsLimp` à trois actions (contexte, en-têtes « Check / Relance 3,5 / Tapis », grille, `G`), infobulle avec deux `details`, chargement par `getPreflopNode(9, 0.5, 'limp')` sans `getPushFold`, nœud absent (404) → page lisible sans grille ni bascule `G`, chemin encodé dans l'URL.
- Pas de Playwright (tâche 16). `scripts/build-wasm.sh` : wasm-opt refusé par le proxy (piège connu), module non optimisé suffisant.

Reste : bouts en bout avec une bibliothèque téléversée (tâche 16).

## Tâche 14 (1.2) : faite, revue approuvée

Fait : `cargo run -p xtask -- gen-phh --n <n> --seed <s> -o <fichier>` (`crates/xtask/src/phh.rs` : mains à 2 et 3 joueurs tirées par `rules::HandState`, bouton au hasard, tapis de 6 à 1 800 jetons par pas de 6, blindes 6/12, relances multiples de 6, format PHH de pokerkit ; exclusion de la spec § 13.5 suivie à la manière de pokerkit) ; `scripts/pokerkit-diff/` (`replay.py`, `requirements.txt` = pokerkit 0.7.8, README avec les commandes) ; `crates/engine/tests/pokerkit_diff.rs` (`matches_pokerkit` : rejoue par `rules`, distribue par `eval`, compare pots et tapis finaux ; `POKERKIT_DIFF_DIR` pour un autre dossier) ; 10³ mains figées dans `crates/engine/tests/data/pokerkit/` (graine 2026 : 690 abattages, 195 avec pots annexes, 9 relances exclues).

**Bogue de `rules` trouvé et corrigé** : une relance était permise quand le seul adversaire qui pouvait encore miser n'avait pas de quoi dépasser la mise courante (3 joueurs ; 10 mains sur 10³ refusées par pokerkit, « There is no reason to complete, bet, or raise… »). Désormais `min_raise_to`/`max_raise_to` valent `None` et un tapis tapé devient un call (`decisions.md`). Test de régression `no_raise_when_the_only_opponent_left_cannot_cover_the_bet` (rouge avant : `(Some(750), Some(750))` au lieu de `(None, None)`). Sans effet à 2 joueurs, donc sur l'analyse préflop.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64, Intel Xeon 2,10 GHz, Python 3.13, pokerkit 0.7.8) :
- Rouge d'abord : `matches_pokerkit` échoue (fixture absente) ; première passe sur 10³ mains : 12 divergences (10 relances refusées, ci-dessus ; 2 checks sans enjeu attendus par pokerkit, convention consignée dans `decisions.md`). Après correction : `cargo test -p engine --test pokerkit_diff` vert, 0 divergence sur 10³.
- L'exclusion sert : générée sans elle, 4 mains sur 10³ sont refusées par pokerkit (« Short all-in cannot be raised. »).
- **10⁵ mains** (graine 20261205 ; 69 309 abattages, 19 168 avec pots annexes, 410 relances exclues, 297 checks sans enjeu ajoutés par `replay.py`) : **0 divergence**. Durées : génération 1,3 s ; `replay.py` 178 s (un fil) ; comparaison Rust en release 0,5 s.
- `cargo test --workspace` (debug) : vert, moteur 211 passés, 27 ignorés, `pokerkit_diff` 1, xtask 1 (`deterministic_and_well_formed`), serveur inchangé (18 + 10 + 1 + 18 + 18 + 6 + 5 + 4 + 8) ; `cargo test -p server --release` et `cargo test -p engine --release rules` / `--test pokerkit_diff` : verts. Clippy `--all-targets -D warnings` (avec et sans `server/ts`), `fmt --check`, `cargo build -p engine --no-default-features` : verts. Front non relancé (le module wasm ne se construit pas ici, `pieges.md`) : le changement ne touche qu'une situation à 3 joueurs.

Reste : refaire les 10³ mains figées (README du script) si `rules` ou le générateur change ; la passe de 10⁵ mains peut être relancée sur le Mac (même commande).

## Tâche 16 (1.2) : faite, revue approuvée

Fait (front et bouts en bout, aucun code Rust ni type sérialisé changé) : page « État » `/etat` (spec § 11.2) : `+page.ts` (première vue, un échec laisse la page ouverte avec le message), `+page.svelte` (ouvriers, calculs avec « Annuler », bibliothèque « ({n} / 46) » en symboles ■ ◐ □, tests longs avec « Lancer », « Ré-analyser toutes les mains » ; interrogation de `GET /api/status` toutes les 5 s, arrêtée en quittant la page), `src/lib/status.ts` (textes : durées, ligne d'ouvrier, détail d'un job tiré du heartbeat, état des profondeurs, tests longs, clé du solveur abrégée) ; `api.ts` : `getStatus`, `createJobs`, `cancelJob`, `reanalyze` ; entête commun (`+layout.svelte`) avec les liens « Sessions » et « État ». Bouts en bout : le serveur de Playwright démarre avec `SOLVER_ABSTRACTION=trivial`, `WORKER_TOKENS=e2e:jeton` et `SOLUTIONS_DIR` dans un dossier temporaire (`e2e/env.ts`, effacé à la fin) ; la mise en place globale (`e2e/library-setup.ts`) compile l'ouvrier, lance `worker solve` (abstraction triviale, 10⁵ itérations sur un fil) pour 5, 9, 13, 14, 20, 30 et 40 bb, puis `worker push-mirror`, et vérifie que `/api/status` voit exactement ces 7 profondeurs calculées. `e2e/preflop.spec.ts` : les huit mains de référence de la tâche 9 saisies au clavier, puis la page « État ». `parcours.spec.ts` : la main B passe à 4 bb (tapis/passe exact), 9 bb étant désormais lu dans l'arbre. Choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : `npx vitest run src/lib/status.test.ts src/lib/api.test.ts src/routes/etat` → 3 fichiers en échec (`./status` et `./+page.svelte` introuvables, `createJobs is not a function`). Vert : `npm test` 120 passés (11 fichiers), `npm run check` 0 erreur 0 avertissement (448 fichiers, `e2e/` compris), `npm run build` vert. Tests : durées (« 12 s », « 3 min », « 2 h 10 », « 1 h 05 », « 1 j 1 h »), ligne d'ouvrier « mac · vu il y a 12 s · 4 fils · 2 500 Mo · calcule 20 bb » (profondeur seulement pour un job `running` de cet ouvrier : ni en file, ni fini, ni d'un autre), détail « 4 100 000 itérations · stabilité 0,05 bb · reste ≈ 2 h 10 » (rien pour un job revenu en file), « Bibliothèque préflop (7 / 46) » et 7 « calculée », tests longs (jamais lancés, en attente, en cours, réussi, échoué avec les contrôles en échec ou l'erreur, annulé), clé abrégée « solveur pf1 · 3f9c… » ; page : titres, ligne d'ouvrier, états des jobs et « Annuler » sur les seuls jobs en file ou en cours, « Aucun ouvrier connecté. », « Aucun calcul. », `POST /api/jobs {kind: "preflop"}` puis relecture, « Rien à mettre en file. », annulation du job de la ligne, `{kind: "selftest"}`, ré-analyse, erreur du serveur affichée, interrogation à 5 s exactement (minuteries simulées) et arrêtée au démontage, serveur injoignable puis page remplie au tour suivant ; routes de `api.ts`.
- Bouts en bout : `npm run build && PLAYWRIGHT_CHROMIUM_PATH=/opt/pw-browsers/chromium-1243/chrome-linux64/chrome npm run e2e` → 12 passés en 13,7 s (ouvrier et serveur déjà compilés ; mise en place globale : 7 calculs de 0,3 à 1 s). Premier passage : 10 sur 12, deux attentes à corriger — la main B du jalon 1.1 (« Tapis », +0,56 bb) lue désormais dans l'arbre de 9 bb, et le nœud `BbVsLimp` de 5 bb qui n'a que « Check » et « Tapis » (la relance à 3,5 bb dépasse 40 % de 5 bb). Délais mesurés (`--reporter=json`, annotations), `Entrée` → résumé dans la liste / `Entrée` → écran de résultat : 9 bb 50 / 65 ms, 20 bb 46 / 113 ms, 30 bb 30 / 109 ms, 40 bb 33 / 127 ms, 13,4 bb 49 / 110 ms, 3 joueurs bouton qui passe 46 / 105 ms, bouton qui ouvre 44 / 101 ms, 3 bb 26 / 105 ms ; main B à 4 bb (tapis/passe) 59 ms. Chaque test borne les deux délais à une seconde.
- Pas de Rust modifié : `cargo fmt --check` et `cargo clippy --workspace --all-targets -- -D warnings` propres ; `cargo test --workspace` (debug) vert, 316 passés, 28 ignorés (moteur 210 + 27 ignorés).

Reste : rien pour la tâche ; la page « État » affiche « Calculs » sans pourcentage (le heartbeat ne porte pas d'avancement en %, voir `decisions.md`).

## Tâche 17 (1.2) : faite, revue en attente

Fait : `deploy/` (`SOLUTIONS_DIR=/data/solutions` dans l'image et `compose.yml`, `WORKER_TOKENS` commenté, `SOLVER_ABSTRACTION` jamais en production, dit dans `compose.yml` et `.env.example` ; Dockerfile : seul `server` compilé, dit en commentaire) ; `docs/calculs-mac.md` (procédure pas à pas : ce que la session cloud a publié et comment le voir, tables téléchargées puis `worker abstraction verify` ou construites en repli, serveur local, R1, R2 partie Mac, R4, choix du contrôle § 6.4, extrapolation, file, campagne sous `caffeinate -i`, R3 sur le VPS en conteneur jetable, redéploiement et `push-mirror` vers le VPS, prompt pour une session Claude Code sur le Mac) ; `docs/deploiement.md` (variables 1.2, solutions hors Litestream, mesure de substitution) ; mesure de mémoire `crates/server/tests/memory.rs` ; CI : contrôle « le serveur n'embarque pas le solveur » et job `worker` sur macOS arm64 ; CLAUDE.md. Choix dans `decisions.md`.

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Docker : `docker info` → « failed to connect to the docker API at unix:///var/run/docker.sock » (démon absent) ; mesure de substitution sans Docker, comme le prévoit le plan. `docker compose config` (CLI seul) relit `compose.yml` : `SOLUTIONS_DIR: /data/solutions`, `WORKER_TOKENS`, limites 256 Mio inchangées.
- Critère § 14.7, `cargo test -p server --release --test memory -- --nocapture` (binaire release, base sur disque, 46 profondeurs brouillées téléversées, 3,1 Mo de fichiers, 50 mains `s k9s a` à 10 profondeurs de 5 à 150 bb), trois passages : RSS 9,0 à 9,1 Mio au démarrage, 14,5 à 14,7 Mio bibliothèque chargée, 14,8 à 15,0 Mio après les mains (0,33 à 0,46 s pour les 50) ; **pic `VmHWM` 14,8 à 15,0 Mio** (plafond 256 Mio). Avec des solutions `uniform` non brouillées (30 Ko de fichiers) : pic 13,9 à 14,4 Mio. Le test échoue bien quand le plafond est abaissé à 10 Mio (« pic 15492 kio », essai jetable, non commité). En debug, le test est ignoré (« release »).
- Serveur sans solveur : `cargo tree -p server -e normal | grep postflop-solver` vide ; `nm -C target/release/server` : 0 symbole `solve_preflop|Mccfr|postflop_solver` (606 symboles `engine::` : `preflop::solution`, `tree`, `library`, `analysis`, `notation`… ; de `preflop::solve`, seulement `SolveSpec` sérialisée et `min_ram_mb`) ; le même motif trouve 301 symboles dans `target/release/worker`. Aucune route n'appelle `solve_preflop` ni `cfr::` (`grep -rn` sur `crates/server/src`).
- Ce que lance la CI, rejoué ici : `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo clippy --workspace --all-targets -- -D warnings` (avec et sans `--features server/ts`), `cargo build -p engine --no-default-features` : propres ; `cargo test --workspace` (debug) : 329 passés, 33 ignorés ; `cargo test --workspace --release` : 350 passés, 12 ignorés (2 min 8 s) ; contrôle « serveur sans solveur » : OK ; `wasm-pack test --node crates/engine-wasm` : 2 passés ; `scripts/gen-types.sh` puis `git diff --exit-code web/src/lib/types` : aucun écart ; front : `npm test` 172 passés (14 fichiers), `npm run check` 0 erreur 0 avertissement, `npm run build` vert, `npm run e2e` 12 passés en 13,8 s (`scripts/build-wasm.sh` : wasm-opt refusé par le proxy, piège connu, module non optimisé). Non rejoué : le job `worker` sur macOS (pas de Mac ici) ; à surveiller au premier passage de la CI après le push.
- Procédure : serveur release lancé comme au § 3 de `docs/calculs-mac.md` (base sur disque, mode dev, `WORKER_TOKENS`), puis `curl -X POST /api/jobs` du § 5 avec `{"kind":"preflop","depths":[5,6]}` : deux jobs en file, `min_ram_mb` 647 à 5 bb (avec la `solver_key` `pf1-unbuilt-8d722947` : identifiant des tables pas encore inscrit).

Reste : (après la revue finale) campagne de calcul selon `docs/calculs-mac.md` : tables, R1 à R4, première vague dans la session cloud, publication sur la release `abstraction-<id>` et la branche `calculs`, puis le Mac ; R3 et redéploiement du VPS à la demande de l'utilisateur ; mesure § 6 de `docs/deploiement.md` sur le VPS, bibliothèque chargée.

## Lot interface table : avancement

Spec `docs/superpowers/specs/2026-12-05-interface-table-design.md` (approuvée le 2026-12-05), plan `docs/superpowers/plans/2026-12-05-interface-table.md` (5 tâches).

| # | Tâche | État |
|---|---|---|
| 1 | Logique pure (vue de table, édition de la ligne, montants prédéfinis) | Faite, revue approuvée |
| 2 | Table et disposition | Faite, revue approuvée |
| 3 | Zone de commande | À faire |
| 4 | Bouts en bout, mesure, documentation | À faire |
| 5 | Table compacte du résultat | Faite, revue en attente |

### Tâche 1 : faite, revue approuvée

Fait (front seulement, aucun type sérialisé ni code Rust changé) : `table.ts` (`tableView`, `pendingCards`, `assumedSuits`, `sidePots`, `pickState`, `heroPosition`, `cardName`, `PICKER_RANKS`, `PICKER_SUITS`), `presets.ts` (`presets`, `previewAmount`), `line.ts` (`appendToken`, `cardGlue`, `dropLastToken`, `setHeadLetter`), `engine.parseOrError`, `describe.speakerTitle` (`guideText` s'en sert, texte inchangé). Choix dans `decisions.md` (glu des cartes adverses, dernière action, cartes supposées, pots annexes sur les jetons ramassés).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : `npx vitest run src/lib/table.test.ts src/lib/line.test.ts src/lib/presets.test.ts src/lib/describe.test.ts` → 4 fichiers en échec (`table.ts`, `presets.ts` introuvables ; 7 tests de `line.test.ts` et `speaker title` : fonctions absentes).
- Vert : `npm test` 142 passés (11 fichiers), sortie sans avertissement ; `npm run check` 0 erreur, 0 avertissement. Les valeurs du brief (§ 8.1 de la spec : « Min · 1 200 », « 33 % · 1 442 », pots 12 450 / 4 500, tapis finaux 8 200 / 4 050 / 8 100…) passent telles quelles ; ajoutés : `parseOrError`, pots annexes d'une street ouverte, `pickState(null)`, constantes du sélecteur.
- Rust inchangé, contrôles relancés : `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build -p engine --no-default-features` verts ; `cargo test --workspace` (debug) vert (moteur 211 passés, 27 ignorés ; serveur, ouvrier, xtask inchangés).
- `scripts/build-wasm.sh` : wasm-opt refusé par le proxy (piège connu), module non optimisé suffisant.

Reste : tâches 2 à 5 (composants, page, Playwright, mesure du coût par frappe).

### Tâche 2 : faite, revue en attente

Fait (front seulement) : `PlayingCard.svelte` (face à 4 couleurs, dos, emplacement en creux, liserés « supposée » et « en cours »), `PokerTable.svelte` (rendu de `tableView` : rebord, feutre, plaques, mises et jetons, bouton, board, pot, total, pots annexes, mention centrale, « État avant l'erreur »), page `/s/{id}` en deux colonnes (table, panneau « Relecture ») puis ligne, guide provisoire, liste ; largeur 76 rem sur cette page. La page analyse la ligne (`parseOrError`) et la passe à `HandLine`, à la table, à la relecture et au guide. Remarques mineures de la revue de la tâche 1 réglées (`decisions.md`).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : `npx vitest run src/lib/components src/routes/s/\[id\]/page.test.ts` → `PokerTable.svelte` introuvable, `seat-0` et `bet-0` introuvables dans la page (2 tests en échec) ; les 12 tests de `HandLine` passent déjà par le harnais.
- Vert : `npm test` 172 passés (14 fichiers), sortie sans avertissement ; `npm run check` 0 erreur, 0 avertissement ; `npm run build` vert.
- Non-régression : `npm run build && PLAYWRIGHT_CHROMIUM_PATH=… npm run e2e` → 12 passés sans modification des parcours (1,4 min).
- Contrôle visuel (serveur release en mode dev, `WEB_DIR=web/build`, Chromium 1243 par Playwright, facteur 2) à 1 440 × 900 et 1 280 × 800, mains A à 3 joueurs (flop, tapis à trois avec pots annexes) et en tête-à-tête : rien ne se chevauche ; à 1 280 × 800 la ligne, la forme canonique et le guide tiennent sans défilement (bas du guide à 687 px), pas de défilement horizontal.

Reste : tâches 3 à 5.

### Tâche 5 : faite, revue en attente

Fait (front seulement) : `decisionView(record, canonical, idx)` dans `table.ts` (record coupé juste avant la `idx`-ième action du héros, construit par le même `recordView` que `tableView`, qui reçoit désormais l'attente sous forme d'étape `Step` au lieu d'un `Expect`) ; écran de résultat : table compacte en lecture seule sous l'entête, pour la décision affichée (`←`/`→`) ; mode `compact` de `PokerTable` terminé (règles sous `.compact` seulement, rendu normal inchangé).

Vérifié le 2026-12-05 (session cloud, 4 vCPU x86_64) :
- Rouge d'abord : `npx vitest run src/lib/table.test.ts "src/routes/s/[id]/h/[hid]/page.test.ts"` → 3 tests `decisionView` en échec (`decisionView is not a function`), `poker-table` introuvable sur la page (1 test).
- Vert : `npm test` 176 passés (14 fichiers), sortie sans avertissement ; `npm run check` 0 erreur, 0 avertissement ; `npm run build` vert ; `npm run build && PLAYWRIGHT_CHROMIUM_PATH=… npm run e2e` → 12 passés sans modification des parcours (53 s). Tests existants de l'écran de résultat inchangés.
- Rust inchangé : `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build -p engine --no-default-features` verts ; `cargo test --workspace` (debug) 319 passés, 28 ignorés.
- Contrôle visuel (serveur release en mode dev, `WEB_DIR=web/build`, Chromium 1243, 1 440 × 900, facteur 2) : main A à 3 joueurs aux quatre décisions (préflop, flop, turn, river face à 900), relance du BB face au bouton, tête-à-tête face à une sur-relance (mention et mise du héros, bouton) : rien ne se chevauche dans les 180 px.

Correction de revue (2026-12-05, même machine) : pots annexes sur leur propre ligne en mode compact et étiquette de street ancrée au board (elle passait sous la plaque du siège en haut à gauche avec des pots annexes) ; surcharges compactes rendues indépendantes de la grande table ; tests ajoutés (décision implicite du héros, deuxième décision sur la même street, tapis/passe en tête-à-tête, `←`/`→` qui redessinent la table, pots annexes sur leur ligne). `npm test` 180 passés, `npm run check` 0 erreur, `npm run e2e` 12 passés ; contrôle visuel du cas de la revue (piles 10 000 / 10 000 / 3 000, `g asjd 500 a 6000 c / kh7s2d 1500 c / 9s x x / jc x x g`, décision du flop) à 1 280 × 800 et 1 440 × 900, et du tête-à-tête : rien ne se chevauche (pots annexes à 6 px au-dessus de la pastille « À parler »).

Reste : tâches 3 et 4 ; puis la recette manuelle du § 8.4 (utilisateur).

## Jalon 1.1 « Tapis courts » (clos)

| # | Tâche | État |
|---|---|---|
| 1 | Dépôt, CI, cartes et classes de mains | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 2 | Table d'équités préflop | Faite, relecture indépendante : approuvée (table entière recalculée en Python, écart max 3e-8), remarques mineures seulement |
| 3 | Solveur tapis/passe heads-up | Faite, relecture indépendante : approuvée après correction (arrêt à 1e-7 bb) |
| 4 | Moteur de règles | Faite, relecture indépendante : approuvée, remarques mineures (trois corrigées à la tâche 5) |
| 5 | Notation de saisie | Faite, relecture indépendante : approuvée, corrections de relecture faites |
| 6 | Analyse d'une main | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 7 | Serveur : socle, base, authentification | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 8 | Serveur : sessions | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 9 | Serveur : mains, tapis/passe, export | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 10 | Types partagés et module WebAssembly | Faite, relecture indépendante : corrections nécessaires (profil wasm ignoré, contrôle de fraîcheur en CI), faites au tour 1, seconde relecture propre |
| 11 | Front : socle et sessions | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 12 | Front : écran de saisie | Faite, relecture indépendante : une correction nécessaire (avertissements masqués jamais vus), faite au tour 1, seconde relecture propre |
| 13 | Front : écran de résultat et parcours de bout en bout | Faite, relecture indépendante : une correction nécessaire (solution demandée sans décision modélisée), faite au tour 1, seconde relecture propre |
| 14 | Déploiement, sauvegardes et recette | Faite en local (image, compose, scripts, runbook, CI de l'image), relecture indépendante : une correction critique (build sans `CARGO_BUILD_JOBS`) et une importante (contrôle d'exposition qui échoue fermé), faites, seconde relecture propre ; déploiement sur le VPS, sauvegarde réelle, mémoire VPS et recette chronométrée : à faire par l'utilisateur |

**Revue finale de toute la branche** (tâches 6 à 14, 2026-12-05) : prête après corrections ; aucun défaut critique, deux importants (élimination d'un joueur, correction des mains plus anciennes) et des mineurs, tous traités par les correctifs de clôture (dernière section).

Le libellé exact des tâches est dans `docs/superpowers/plans/2026-11-30-jalon-1-1-tapis-courts.md`.

**CI** : verte sur `main` le 2026-12-03 après le push des tâches 6 à 13 (run 47200337540 : job `rust` 4 min 29, job `web` avec tests de bout en bout 4 min 00 ; `cargo install wasm-pack` n'a pas posé problème).

## Jalon 1.1 : reprise

Code du jalon 1.1 complet et relu (voir la dernière section). L'application tourne sur le VPS depuis le 2026-12-05 (voir « Déploiement » dans la section de la tâche 14). Reste la partie de l'utilisateur (« Reste à faire par l'utilisateur », tâche 14). Suite : jalon 1.2 (section en tête de ce fichier).

Consignes et limites connues :

- **Remarques mineures différées par la revue finale** (jugées sans urgence) : tests manquants dans `analysis.rs` (BB face à une relance non-tapis `g k2s 1200 c`, deuxième décision de la SB `s k9s c 1600 c`, relance non-tapis de la SB `s k9s 1200` ; comportement vérifié à la main) et condition `is_sb_first` dupliquée ; `build.rs` : `rerun-if-changed` inopérant en worktree ou avec des refs compactées ; pas de test d'`open_db` sur fichier (WAL) ; contexte de session lu hors de la transaction à l'enregistrement d'une main et pas d'index UNIQUE sur `hands(session_id, seq)` (à ajouter avec la prochaine migration) ; réponse 422 sans `expect` pour une ligne tronquée ; tests manquants : `PUT {draft: true}` sur la dernière main, `delete_cascades` ne prouve rien sur `decisions` ; modifier la dernière main repart de l'état courant pour le niveau (un `n…` retiré ne restaure pas le niveau) ; `cargo install wasm-pack` lent en CI ; formulaire de session : message générique si la navigation échoue après création ; cases de la grille non atteignables au clavier ; pas de suppression de main depuis l'interface (`DELETE` existe, aucune touche dans la spec).
- **Grille (écran de résultat).** Le solveur peut atteindre le plafond de 50 000 itérations au-delà d'environ 130 bb sans le signaler. Seuls les champs `iterations` et `exploitability_bb` de `GET /api/pushfold` le révèlent (sans effet au jalon 1.1 : la grille ne s'affiche que jusqu'à 12 bb).

Questions ouvertes pour l'utilisateur : aucune. L'élimination d'un joueur, laissée ouverte à la tâche 13, est tranchée (le joueur éliminé quitte la table, session terminée si le héros est éliminé ou reste seul ; voir decisions.md, 2026-12-05).

Outillage du poste (2026-11-30, MacBook Apple M2) : rustup et Rust 1.100.1 avec la cible wasm32, dans `~/.cargo/bin` (désormais dans le PATH, voir CLAUDE.md) ; wasm-pack 0.15.1 (`cargo install`) ; Node 26.13, npm 11.20 ; Docker 29 via colima 0.10.3.

## Tâche 1 : faite

Vérifié le 2026-11-30 (MacBook Apple M2) :
- `cargo test -p engine` : 8 tests verts (cartes : parse, rejet, aller-retour Display, serde en chaîne ; classes : indices de la grille, poids de retrait dont total 1 624 350, tailles sommant à 1326, combos cohérents).
- `cargo clippy --workspace -- -D warnings` : aucune alerte (hors avertissement cargo « unused dependency thiserror », voir pieges.md).
- `cargo fmt --check` : propre.
- Le workflow CI `.github/workflows/ci.yml` : exécuté depuis (voir « CI » en tête de ce fichier).

## Tâche 2 : faite

Vérifié le 2026-11-30 (MacBook Apple M2) :
- `data/vendor/exact.txt` : 1 764 083 octets (taille attendue), 14 365 blocs ; licence BSD copiée dans `data/vendor/LICENSE-girving-poker.txt`.
- `cargo run -p xtask -- gen-equity data/vendor/exact.txt crates/engine/data/equity169.bin` : produit 114 244 octets ; échoue si le nombre de blocs ≠ 14 365 ou si une case reste vide.
- `cargo test --workspace` : 10 tests verts dont `known_equities` (tolérance 1e-6) et `table_is_antisymmetric`.
- clippy (`--all-targets`, `-D warnings`) et `fmt --check` propres ; `cargo build -p engine --no-default-features` compile.
- Corrections de relecture de la tâche 1 : CI à source unique de toolchain, phrase wasm de decisions.md corrigée.
- Remarques mineures de relecture laissées en l'état : `xtask gen-equity` ne contrôle pas `victoires + défaites + égalités = total`, n'a pas de test unitaire du parseur et ne détecte pas les doublons.

## Tâche 3 : faite

`engine::pushfold::solve_pushfold` (feature `solver`). Vérifié le 2026-11-30 (MacBook Apple M2) :
- `cargo test -p engine pushfold --release` : 5 tests verts (table de contrôle de la spec § 6.4 aux 7 tapis, contrôles par main, S = 0,8, hors domaine, petite blinde 0,25).
- `cargo test --workspace` (debug, 20 s depuis l'arrêt à 1e-7) : 15 tests verts, 1 ignoré (`timing`). clippy `--all-targets -D warnings` et `fmt --check` propres.
- Temps de `s(10.0)` en release (`cargo test -p engine --release timing -- --ignored --nocapture`) : 50 à 55 ms (5 200 itérations, arrêt à 1e-7 bb). Cible du plan : < 500 ms. (Avec l'arrêt initial à 1e-6 de la spec : 16 ms, 1 500 itérations.)
- Relecture indépendante : approuvée. Le relecteur a exécuté le script Python de référence (venv numpy) ; à règles d'arrêt identiques, le solveur Rust le reproduit à ≤ 5e-6 près avec les mêmes nombres d'itérations. Correction demandée et faite : arrêt à 1e-7 bb au lieu de 1e-6 (voir `decisions.md`).

Mesures (2026-11-30, MacBook Apple M2, release, q = 0,5, arrêt à 1e-7 bb, plafond 50 000) :

| S (bb) | Itérations | Temps | Exploitabilité atteinte | Valeur SB | Tapis % | Call % |
|---|---|---|---|---|---|---|
| 0,8 | 100 | 5 ms | 0 | 0 | 100 | 100 |
| 2 | 4 000 | 41 ms | 9,96e-8 | +0,009549 | 89,47 | 100,00 |
| 5 | 5 100 | 56 ms | 9,82e-8 | +0,056201 | 71,49 | 62,07 |
| 7 | 6 000 | 68 ms | 9,92e-8 | +0,016863 | 66,31 | 48,61 |
| 10 | 5 200 | 50 ms | 9,21e-8 | −0,045371 | 58,28 | 37,38 |
| 12 | 4 500 | 87 ms | 9,78e-8 | −0,082529 | 53,24 | 33,03 |
| 15 | 6 800 | 122 ms | 9,00e-8 | −0,127227 | 45,66 | 28,55 |
| 20 | 6 700 | 71 ms | 9,86e-8 | −0,183190 | 40,23 | 21,72 |
| 25 | 7 400 | 72 ms | 9,96e-8 | −0,229293 | 36,35 | 17,35 |
| 50 | 20 900 | 236 ms | 9,19e-8 | −0,360169 | 20,13 | 8,82 |
| 100 | 42 600 | 425 ms | 9,96e-8 | −0,434500 | 9,99 | 4,03 |
| 135 | 50 000 (plafond) | 483 ms | 3,78e-7 | | | |
| 200 | 50 000 (plafond) | 603 ms | 3,02e-7 | | | |
| 300 | 50 000 (plafond) | 491 ms | 1,22e-7 | | | |
| 500 | 50 000 (plafond) | 490 à 515 ms | 4,55e-7 | −0,486455 | 1,84 | 0,78 |

Les temps de 12 et 15 bb sont bruités (passage unique). Le plafond n'est jamais atteint pour S ≤ 120 ; au-delà, le nombre d'itérations n'est pas monotone (110 : 39 400 ; 135 : plafond ; 150 : 31 000 ; 175 : 42 100 ; 400 : 48 600), et l'exploitabilité reste ≤ 1e-6 partout. À S = 2, la part de tapis vaut 89,47 % (spec : 89,47 %).

## Tâche 4 : faite

`engine::rules::HandState` (sans feature). Vérifié le 2026-11-30 (MacBook Apple M2) :
- `cargo test -p engine rules` : 19 tests verts, dont les 13 du plan (main A de la spec § 5.7 : pots 1 000 / 1 700 / 1 700, tapis finaux 8 200 / 4 050 / 8 100), 5 tests de cas limites (tapis ou relance qui ne fait que payer, tapis incomplet, abattage à 2 dans une main à 3, jeton impair, serde) et la propriété `chips_are_conserved` (256 cas ; passée aussi à 50 000 cas en local avec `PROPTEST_CASES=50000`). La propriété vérifie aussi que les pots couvrent le pot hors enchères et que des tapis finaux calculés somment au total de départ.
- `cargo test --workspace` : 34 tests verts, 1 ignoré (`timing`). clippy `--all-targets -D warnings` et `fmt --check` propres. `cargo build -p engine --no-default-features` compile, `cargo test -p engine --no-default-features rules` passe.
- Relecture indépendante : approuvée, remarques mineures seulement ; trois corrigées à la tâche 5 (`ClippedToAllIn` véridique, dérivés serde/`PartialEq` de `HandState`, formulation « WebAssembly » au futur).

## Tâche 5 : faite

`engine::notation::parse_line` (sans feature). Vérifié le 2026-11-30 (MacBook Apple M2) :
- `cargo test -p engine notation` : 43 tests verts : les 3 tests de référence et les 26 tests de détail du brief, 13 tests complémentaires (dont ceux de la ronde de correction : séparateurs dans les jetons, résultat refusé quand le héros est couché, définition de `truncated`) (entre autres : messages au format U+202F, fold gratuit, action après la fin, résultat sans board après un tapis, jetons inachevés non enregistrables, couleurs supposées impossibles, montants et contexte invalides, sérialisation) et la propriété `canonical_is_stable` (256 cas ; passée aussi avec `PROPTEST_CASES=50000` en release) : une suite aléatoire d'actions légales rendue en forme canonique se relit sans diagnostic, à l'identique, et redonne le même enregistrement.
- Reliquats de la tâche 4 corrigés dans `rules.rs` : `ClippedToAllIn` ne ment plus quand un montant trop grand devient un simple call (test `raise_that_becomes_a_call_reports_a_true_amount`) ; `HandState` dérive `Serialize, Deserialize, PartialEq, Eq` (test `hand_state_serde_round_trip`) ; commentaire « compilé aussi en WebAssembly » reformulé en intention. `cargo test -p engine rules` : 21 tests verts.
- `cargo test --workspace` : 79 tests verts, 1 ignoré (`timing`). `cargo test -p engine --no-default-features` : 72 verts. clippy `--all-targets -D warnings` (avec et sans feature) et `fmt --check` propres.
- Relecture indépendante : approuvée. Le relecteur a passé 1,1 million de lignes au fuzz : aucune panique, et l'aller-retour par la forme canonique tient. Corrections demandées et faites (voir `decisions.md`) : séparateurs ignorés à l'intérieur des jetons de cartes et d'entête (spec § 5.1), résultat refusé quand le héros est couché (`expect == Done` à un abattage sans lui), `truncated` limité aux décisions d'enchère non tapées. Le contrôleur a ratifié les codes `montant_invalide`/`contexte_invalide` et l'abattage anticipé après un tapis.
- Reste : rien pour la tâche.

## Tâche 6 : faite

`engine::analysis::analyse_hand` (feature `solver`). Vérifié le 2026-12-03 (MacBook Apple M2) :
- `cargo test -p engine analysis` : 19 tests verts (les 15 du brief, plus S ≤ 1 : SB à tapis pour une grosse blinde entière ou moins, BB à tapis après sa blinde, source qui refuse, sérialisation JSON).
- `cargo test --workspace --release` : 98 verts, 1 ignoré (`timing`). `cargo test -p engine --no-default-features` : 72 verts. clippy `--all-targets -D warnings` (avec et sans feature) et `fmt --check` propres.
- Relecture indépendante : approuvée, remarques mineures seulement. Le relecteur a vérifié empiriquement que le BB face à une relance (ou un limp) qui n'est pas un tapis, et la seconde décision préflop de la SB, sont classés « hors du modèle ».

## Tâche 7 : faite

`crates/server` (axum 0.8.9, sqlx 0.9.1, tower-http 0.7.1). Vérifié le 2026-12-03 (MacBook Apple M2) :
- `cargo test -p server` : 12 tests verts (7 du brief, plus : 404 JSON refusé en 401 sans en-tête, 4 tables migrées, suppression en cascade session → mains → décisions, 2 tests de `Config`). Rouge constaté avant implémentation (`unresolved import server`).
- `cargo test --workspace --release` : 98 + 12 verts, 1 ignoré (`timing`). clippy `--workspace --all-targets -D warnings`, clippy engine sans feature et `fmt --check` propres.
- Contrôle manuel : `AUTH_MODE=dev DATABASE_URL=sqlite::memory: BIND=127.0.0.1:8080 cargo run -p server`, `curl /api/health` donne `{"engine_version":"0.1.0+043ea28","status":"ok"}` ; une route hors `/api` sert `index.html` de `WEB_DIR` ; `/api/nope` donne un 404 JSON. Processus tué ensuite.
- Relecture indépendante : approuvée, remarques mineures seulement. Le relecteur a vérifié les repli de `build.rs` sans `.git` (`+unknown`, variable `GIT_HASH`) et une base fichier en WAL.

## Tâche 8 : faite

Routes `GET/POST /api/sessions`, `GET/PATCH /api/sessions/{id}` (`routes/sessions.rs`, modèles dans `models.rs`). Vérifié le 2026-12-03 (MacBook Apple M2) :
- `cargo test -p server --test sessions` : 8 tests verts (les 5 du brief, plus : PATCH des niveaux qui garde `level_index` valide, 401 sans en-tête, compteurs et ordre lus dans la table `hands` avec des lignes insérées à la main). Rouge constaté avant implémentation (5 échecs sur 7 : 200 `[]`/404 du squelette).
- `cargo test --workspace` (`cargo test -p server` : 20 tests verts), clippy `--workspace --all-targets -D warnings` et `fmt --check` propres.
- Relecture indépendante : approuvée, remarques mineures seulement. La course signalée sur PATCH (lecture puis réécriture de toute la ligne) est corrigée à la tâche 9 : PATCH lit, valide et écrit dans une transaction, seulement les colonnes demandées. Un `{id}` non numérique répond désormais 400 JSON.
- Reste : rien (les types dérivent ts-rs depuis la tâche 10).

## Tâche 9 : faite

Routes `POST /api/sessions/{id}/hands`, `GET/PUT/DELETE /api/hands/{id}`, `GET /api/pushfold`, `GET /api/export` ; `session_state.rs` (`next_state`), `solver_cache.rs` ; migration `0002` (colonnes de décision, voir `decisions.md`). Vérifié le 2026-12-03 (MacBook Apple M2) :
- `cargo test -p server --release` : 47 tests verts : `hands` 15 (les 12 du brief, plus : 404/400 JSON, décisions relues identiques à `analyse_hand` champ par champ, brouillon plus récent qui ne bloque pas la mise à jour de l'état), `pushfold` 5 (les 4 du brief, plus 401), 7 tests unitaires (`next_state`, cache : clé arrondie, vidage quand plein, erreurs non mises en cache), et les 20 des tâches 7 et 8. Rouge constaté avant implémentation (13 échecs sur 13 dans `hands`, 3 sur 5 dans `pushfold` : 404 « Route inconnue »).
- `cargo test --workspace --release` : engine 98 verts (1 ignoré), server 47 verts. `cargo test -p server` en debug : vert, environ 20 s d'exécution (le solveur est lent en debug). clippy `--workspace --all-targets -D warnings` et `fmt --check` propres.
- Mesures (2026-12-03, MacBook Apple M2, binaire release, base en mémoire, `curl`) : `POST` de la main B (`s k9s a`, S = 9) 47 à 59 ms quand la solution n'est pas en cache, 0,9 ms quand elle l'est ; `GET /api/pushfold` 68 ms (15 bb) et 74 ms (25 bb) au premier appel, < 1 ms ensuite ; export de 3 mains 1,3 ms.
- Reste : rien pour la tâche.
- Relecture indépendante : approuvée, remarques mineures seulement, reportées à la relecture finale : contexte lu hors transaction, pas de `UNIQUE(session_id, seq)`.

## Tâche 10 : faite

Crate `crates/engine-wasm` (`parse_line(ctx_json, line) -> String`, `engine_version()`), dépendance `engine` sans feature par défaut ; features `ts` dans `engine` et `server` ; `scripts/gen-types.sh`, `scripts/build-wasm.sh` ; 33 types dans `web/src/lib/types/` (versionnés). Vérifié le 2026-12-03 (MacBook Apple M2) :
- Rouge : `wasm-pack test --node crates/engine-wasm` avec les tests seuls et un `lib.rs` vide : `unresolved import engine_wasm::parse_line`. Vert : 2 tests (`parses_main_a`, `bad_context_is_reported`).
- `scripts/build-wasm.sh` : `engine_wasm_bg.wasm` = 165 523 octets (< 1 Mo ; release, `CARGO_PROFILE_RELEASE_OPT_LEVEL=s` et `LTO=true` posés par le script, puis wasm-opt de wasm-pack). Mesure du 2026-12-03, MacBook Apple M2 (195 570 octets avant correction du profil, qui était ignoré).
- `scripts/gen-types.sh` : 33 fichiers `.ts`, régénération identique (idempotente). Contrôle du TS contre le JSON serde : `Option<T>` donne `T | null`, enums unitaires en chaînes (`"Won"`), variantes à données en `{ "RaiseTo": number }`, `Card` en `string`, `[Card; 2]` en `[Card, Card]`, `i64` en `number`. Deux écarts voulus de la sortie brute : `SessionPatch` (`optional_fields` : `name?: string`, le serveur accepte l'absence comme `null`) et `HandInput.draft?: boolean` (`#[serde(default)]`).
- `cargo clippy --workspace --all-targets -D warnings` (avec et sans `--features server/ts`), `cargo fmt --check`, `cargo build -p engine --no-default-features` propres ; `cargo test --workspace --release` vert (engine 98, server 47, engine-wasm compile et passe aussi sur l'hôte) ; `cargo tree -p engine-wasm` ne contient pas ts-rs.
- CI : étapes ajoutées dans `.github/workflows/ci.yml` (clippy avec `server/ts`, installation de wasm-pack si absent, `wasm-pack test --node`, `scripts/gen-types.sh && git diff --exit-code web/src/lib/types` et `git status --porcelain` vide, pour attraper aussi les fichiers non suivis). Verte au premier push (2026-12-03, run 47200337540).
- Reste : le front charge le module (tâches 11 et 12) ; le script npm doit appeler `scripts/build-wasm.sh`.

## Tâche 11 : faite

`web/` : SvelteKit 3.4.1, Svelte 5.60, Vite 8.4, TypeScript 6.0, adapter-static (`fallback: index.html`), vitest 5. `format.ts` (`fmtChips`, `fmtBb`, `fmtEv`, `fmtPct`, `parseLevels`), `api.ts` (neuf fonctions, `ApiFailure`), page `/` (liste des sessions, formulaire « Nouvelle session » aux cinq libellés de la spec, `<label for>` liés), page provisoire `/s/[id]` (remplacée à la tâche 12), job CI `web`. Vérifié le 2026-12-03 (MacBook Apple M2, Node 26.13) :
- Rouge : `npm test` sans `format.ts` : `Failed to resolve import "./format"`. Vert : `npm test` 8 tests (5 de format, 3 de `api.ts`).
- `npm run check` : 0 erreur, 0 avertissement ; `npm run build` : `web/build/index.html` + `_app/`.
- Serveur (`AUTH_MODE=dev DATABASE_URL=sqlite::memory: WEB_DIR=web/build BIND=127.0.0.1:8080 cargo run -p server`, tué ensuite) : `curl /` et `/s/1` rendent l'`index.html` du build ; `POST /api/sessions` 201 ; `GET /api/sessions` rend la session.
- Vérification visuelle du contrôleur (2026-12-03, navigateur) : formulaire soumis au clavier, navigation vers `/s/1`, la liste affiche « 3 déc. 2026, 18:34 · aucune main ». Relecture indépendante : approuvée, remarques mineures seulement. Job CI `web` vert au premier push (2026-12-03).
- Reste : rien pour la tâche. Aucun conseil ni analyse affichés sur cette page.

## Tâche 12 : faite

Écran de saisie `/s/[id]` : `engine.ts` (chargement du wasm, `parseLine`), `keys.ts`, `describe.ts` (relecture, guide, résumé), `line.ts` (affichage différé des diagnostics, insertion au curseur, soulignement, contexte d'une main rappelée), `labels.ts` (libellés partagés avec la tâche 13), composants `Ribbon`, `HandLine` (qui inclut `ReviewBand` et `GuideBand`), `HandList`, `HelpPanel` ; `fmtEvLoss` dans `format.ts`. Vérifié le 2026-12-03 (MacBook Apple M2, Node 26.13) :
- Rouge : `npm test` sans les modules : `Failed to resolve import "./describe"` (et `./keys`, `./engine`). Vert : `npm test` 52 tests (7 fichiers : keys 4, describe 11, line 12, HandLine 13, page de saisie 3, format 6, api 3), avec le vrai module wasm (`scripts/build-wasm.sh` d'abord).
- `npm run check` : 0 erreur, 0 avertissement ; `npm run build` : le `.wasm` (165 523 octets) est émis dans `build/_app/immutable/assets/`.
- Serveur release (`AUTH_MODE=dev DATABASE_URL=sqlite::memory: WEB_DIR=web/build`, tué ensuite), à `curl` seulement : `/s/1` rend `index.html` ; le `.wasm` est servi en `application/wasm` ; session à 3 joueurs + main A (`v4150v9800basjd…cg`) : tapis 8 200 / 4 050 / 8 100, résumé `NoReference` ; `s aj a` : 422 « Précise s (assorties) ou o (dépareillées) » ; brouillon accepté ; session HU + `v8000 s k9s a` : `best ["jam"]`, EV perdue 0, `ApproxModel` (le résumé affiché sera « Tapis · EV perdue 0,00 bb · ≈ Approché (modèle tapis/passe) », testé dans `describe.test.ts`).
- Vérification du contrôleur dans un navigateur (2026-12-03) : main A tapée en 32 caractères, bandeau de relecture conforme aux formats du plan, tapis 8 200 / 4 050 / 8 100, « Pas de référence » dans la liste ; `basjd4` n'affiche aucune erreur, puis soulignement sous « 4 » et « La relance doit dépasser 200 » après une espace ; main B : « Tapis · EV perdue 0,00 bb · ≈ Approché (modèle tapis/passe) » ; `Entrée` sur ligne vide affiche pour l'instant l'erreur SvelteKit `navigation_route_missing`, jusqu'à ce que la tâche 13 crée la route de résultat.
- Relecture indépendante : une correction nécessaire, faite au tour 1 avec trois remarques mineures, seconde relecture propre. Tour 1 (corrigé) : un avertissement masqué sur un montant final n'était jamais vu sur une ligne enregistrable (le premier `Entrée` le révèle désormais sans enregistrer) ; le mode modification survivait à une ligne vidée (il prend fin) ; l'état local survivait au passage d'une session à l'autre (remis à zéro). Tests ajoutés : `HandLine` (2) et `src/routes/s/[id]/page.test.ts` (3, API simulée par `vi.mock`).
- Reste : rien pour la tâche (la route de résultat est venue à la tâche 13). Remarque mineure laissée : le cas exact `s k9s 9000` sans espace n'est pas testé (même chemin que `basjd300`).

## Tâche 13 : faite

Écran de résultat `/s/[id]/h/[hid]` (`+page.ts` charge main, session et, si une décision relève du modèle, `GET /api/pushfold`), `result.ts` (coup recommandé, verdict, badge, grille, part de range), composants `Badge`, `EvTable`, `RangeGrid` ; `fmtBbFixed`, `fmtTinyBb` dans `format.ts` ; Playwright (`playwright.config.ts`, `e2e/parcours.spec.ts`, script `npm run e2e`) ; étapes CI. Vérifié le 2026-12-03 (MacBook Apple M2, Node 26.13, Playwright 1.65.2, Chromium headless 159) :
- Rouge : `npx vitest run src/lib/result.test.ts` sans `result.ts` : `Failed to resolve import "./result"`. Vert : `npm test` 77 tests (9 fichiers, dont `result.test.ts` 15, `format.test.ts` 8 (2 nouveaux) et la page de résultat 8 : main B, `G` et survol, `Échap`/`↑`/`↓`, main A sans référence avec `←`/`→`, main sans décision et brouillon, chargement (solution demandée à S = 9 ; aucune demande pour une décision `SbOpen` au-delà de 12 bb, page lisible ; solution refusée par le serveur → page sans grille)).
- `npm run check` : 0 erreur, 0 avertissement ; `npm run build` ; `npm run e2e` : 2 tests verts (le serveur release est compilé et lancé par Playwright sur `127.0.0.1:18080`, puis arrêté : aucun processus restant, contrôlé par `lsof`).
- Critères de la spec § 12 : point 1 (main B) vérifié de bout en bout : résumé dans la liste, puis « TAPIS », +0,56 bb, −0,50 bb, EV perdue 0,00 bb, badge « Approché », case K9s encadrée ; `Échap` rend la ligne de saisie avec le focus. Mesure de `Entrée` à l'apparition du résumé (2026-12-03, MacBook Apple M2, serveur release, cache froid, donc résolution S = 9 comprise) : 190 ms au premier lancement, 78 à 84 ms ensuite (quatre lancements) (cible < 1 s ; le test exige < 3 s depuis la première frappe ; la mesure est une annotation Playwright, visible avec `npx playwright test --reporter=json` : 81 ms au tour de correction). Point 2 (main A) vérifié : ligne de 32 caractères + `Entrée`, forme canonique `b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g`, tapis 8 200 / 4 050 / 8 100, « Pas de référence » (tapis de Léa et Marc posés par `PATCH`, voir decisions.md). Point 3 (valeurs du § 6.4) : vérifié aux tâches 3 et 6 (`cargo test -p engine pushfold --release`), code Rust non modifié ici.
- Vérification du contrôleur dans un navigateur (2026-12-03) : l'écran de résultat de la main B suit la maquette de la spec § 10.3 (TAPIS, +0,56 / −0,50 bb, 100 % / 0 %, range 60 % / 40 %, badge Approché, K9s encadrée) ; `G` → range de call adverse, AA « EV payer +6,24 bb » ; `Échap` → `/s/1` avec le focus sur la ligne.
- Contrôle visuel (captures Playwright, 2026-12-03) : main B (grille de tapis, détail K9s, `G` → range de call adverse, survol AA), main A (raison, badge, relecture des quatre streets, pas de grille).
- CI : `npx playwright install --with-deps chromium` et `npm run e2e` ajoutés au job `web`, verts au premier push (2026-12-03).
- Relecture indépendante, tour 1 (corrigé) : la solution était demandée pour une décision qui a un `node` mais pas d'actions (`SbOpen` au-delà de 12 bb : résolution inutile jusqu'à 500 bb, et 422 au-delà qui rendait la page d'erreur au lieu de la relecture). Désormais seulement si `node` et `actions` non vide ; un échec de `getPushFold` laisse la solution nulle (page lisible, sans grille).
- Reste : rien pour la tâche.

## Tâche 14 : faite en local, déploiement à faire par l'utilisateur

`deploy/` (`Dockerfile` à quatre étapes `wasm`, `web`, `server`, exécution ; `compose.yml` ; `litestream.yml` ; `.env.example` ; `check-exposure.sh` ; `restore-test.sh`), `.dockerignore`, `.github/workflows/image.yml`, `docs/deploiement.md`, `docs/mesures-saisie.md` (tableau vide). Aucun accès au VPS, aucun push, aucune connexion à un registre : tout ce qui suit a été vérifié en local le 2026-12-05 (MacBook Apple M2, colima arm64 4 CPU / 6 Gio, Docker 29.5, build natif arm64 seulement).
- Rouge d'abord : `docker run … poker-solver:dev` avant l'existence du Dockerfile : `Unable to find image 'poker-solver:dev' locally … pull access denied`.
- Vert : build `docker-buildx build --load -f deploy/Dockerfile --build-arg CARGO_BUILD_JOBS=3 --build-arg GIT_HASH=33f912d -t poker-solver:dev .` réussi (image 161 Mo ; module wasm de 165,50 ko, identique au développement), puis la commande du brief : `{"engine_version":"0.1.0+33f912d","status":"ok"}` et `200` sur `/` (donc `GIT_HASH` bien transmis). Relecture indépendante : build impossible sans `--build-arg CARGO_BUILD_JOBS` (variable vide refusée par cargo) ; corrigé (`ARG CARGO_BUILD_JOBS=default`) et revérifié le 2026-12-05 par `docker-buildx build --load -f deploy/Dockerfile -t poker-solver:dev .` sans aucun argument (3 min environ, pas de manque de mémoire) : `/api/health` `{"engine_version":"0.1.0+unknown","status":"ok"}`, `200`.
- `docker-compose -f deploy/compose.yml config` valide avec un `.env` factice tiré de `.env.example` (non commité, supprimé) ; échoue avec un message clair sans `.env`. `shellcheck` absent : `bash -n` sur les deux scripts.
- Restauration, bout en bout local : compose (projet de test, surcharge de `litestream.yml` par une réplique de type fichier, le script lui-même inchangé), 50 mains saisies par la boucle `curl` de `docs/deploiement.md` (en `AUTH_MODE=tailscale`, avec l'en-tête), puis `deploy/restore-test.sh` : `integrity_check: ok`, `hands: 50 = 50`, `OK`. Chemin d'échec : litestream arrêté, une main de plus, le script affiche `hands: 50 = 51`, `ÉCHEC` et sort en erreur. Non testé : le type S3 réel (config lue et variables développées vérifiées : litestream tente bien `http://…/<bucket>?…` avec l'endpoint donné).
- `check-exposure.sh` : essayé sur le Mac avec des faux `ss`, `docker`, `tailscale` (cas sain : `OK` code 0 ; `ÉCHEC` code 1 pour : port 8080 sur `0.0.0.0`, publication `0.0.0.0` ou `[::]`, Funnel actif, et, sondes fermées, `ss`/`docker`/`tailscale` en échec ou absents). Le vrai `ss -ltnH` et le vrai `tailscale funnel status` n'ont pas été vus (macOS, pas de Tailscale) : à confirmer sur le VPS.
- Mémoire, **mesure locale, pas celle du VPS** : sous `mem_limit: 256m`, après 50 mains `s k9s a` : `docker stats` 1,8 à 2,3 MiB pour `app` (pic du processus 7,5 Mo, `VmHWM`), 10 MiB pour `litestream`.
- L'image `linux/amd64` n'a pas été construite en local (Rosetta trop lent) : elle n'est vérifiée que par le workflow `image.yml`, qui n'a pas encore tourné.

**Déploiement (2026-12-05, fait par Claude à la demande de l'utilisateur).** `main` poussé : CI verte et `image.yml` vert (image amd64 publiée sur GHCR, paquet privé, non utilisée). Sur le VPS (`ml-vps`, x86_64, Ubuntu 26.04), le dépôt est cloné dans `~/poker-solver` et l'image `poker-solver:311a7ad` y est construite (14 min, `CARGO_BUILD_JOBS=1`). Seul le service `app` tourne (`.env` dans `deploy/`). Il est servi par `tailscale serve` en HTTPS sur le port **10000** (443 et 8443 déjà pris par d'autres applications du VPS). Vérifié :
- `/api/health` renvoie `0.1.0+311a7ad` et `/` renvoie 200 depuis le Mac via le tailnet (critère 5).
- `/api/sessions` répond 401 sans en-tête en local, 200 via Tailscale.
- `sudo deploy/check-exposure.sh` affiche `OK` (code 0), et les ports 443 et 8443 répondent toujours.
- Mémoire : 50 mains sur un conteneur jetable aux mêmes limites, 2,0 MiB, pic 8,9 Mo (critère 7, voir `docs/deploiement.md`).

**Reste à faire par l'utilisateur** (détails copiables dans `docs/deploiement.md`) :
1. Créer le compartiment S3 et ses clés, remplir les variables `REPLICA_*` et `LITESTREAM_*` de `~/poker-solver/deploy/.env` (valeurs factices pour l'instant), puis lancer `sudo docker compose up -d`. **Tant que ce n'est pas fait, aucune sauvegarde n'existe.**
2. Créer une session et 3 mains, puis lancer `sudo deploy/restore-test.sh` : `integrity_check: ok`, `hands: 3 = 3` (critère 6).
3. Essais hors tailnet : Tailscale coupé, la page ne s'ouvre pas ; scan de l'IP publique depuis un téléphone en 4G (étape 4 du runbook).
4. Facultatif : donner un nom neutre à la machine dans la console Tailscale (le nom figure dans les journaux publics de certificats).
5. Saisir 20 mains réelles et remplir `docs/mesures-saisie.md` (critère 8 ; un échec ne bloque pas le jalon).

## Clôture du jalon 1.1 : correctifs de la revue finale

Faits le 2026-12-05 (MacBook Apple M2), après la revue finale de la branche (voir decisions.md pour les arbitrages) :
- Élimination : un joueur à 0 jeton quitte la table (session à 3 → tête-à-tête), bouton suivant sur le premier siège vivant ; héros éliminé ou joueur seul : session terminée (`SessionView.ended`, `POST` en 409, message à l'écran de saisie). Tests : 5 tests unitaires de `next_state`/`session_end`, 3 tests HTTP (`busted_player_leaves_and_play_goes_heads_up` : main à 3 qui élimine Léa, puis main HU analysée `BbVsJam` à 11,5 bb et PATCH à 2 tapis ; `busted_hero_ends_the_session` : 409, brouillon accepté, correction de la dernière main qui rouvre la session ; `last_player_standing_ends_the_session`).
- Correction des mains plus anciennes : `↑`/`↓` parcourent les mains tant que la ligne rappelée est intacte, analyse avec `HandView.ctx` (types TS régénérés). Tests : `keys` (1), `HandLine` (3, dont message de session terminée et 422 sans diagnostic), page de saisie (5 : parcours ↑/↓, main à 3 corrigée dans son contexte par `PUT`, brouillon complété, `Ctrl+D`, session terminée), e2e (élimination, main HU analysée, `↑ ↑` puis correction de la main 1).
- Mineurs : login comparé sans la casse (test `login_comparison_ignores_case`) ; `fmt_bb_fr` ne dit plus « 12 bb : au-delà de 12 bb » (test `beyond_reason_never_reads_twelve`) ; actions de `ci.yml` en `checkout@v7` / `setup-node@v7` ; documentation relue (lignes périmées retirées).
- Vérifié : `cargo test --workspace --release` (engine 99 verts, 1 ignoré ; server 56 verts), `cargo test --workspace` (debug) vert, `cargo test -p engine --no-default-features` 72 verts, clippy `--workspace --all-targets -D warnings` avec et sans `--features server/ts`, `cargo fmt --check` ; `scripts/build-wasm.sh`, puis dans `web/` : `npm test` 84 verts, `npm run check` 0 erreur, `npm run build`, `npm run e2e` 3 verts.

**Jalon 1.1 : code complet et relu.** Reste, côté utilisateur : pousser `main` (CI et `image.yml`, seule vérification de l'image `linux/amd64`), dérouler les étapes VPS de `docs/deploiement.md` (critères 5 à 7 de la spec § 12), puis la recette chronométrée dans `docs/mesures-saisie.md` (critère 8). Ensuite : jalon 1.2 dans une nouvelle session.
