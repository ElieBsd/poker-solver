# Architecture

État au 2026-12-03 (tâche 10) : crates `engine`, `xtask`, `server` et `engine-wasm`.

## `engine::cards`
`Card(u8)`, `id = 4 × rang + couleur` (rang 0 = « 2 » … 12 = « A » ; couleur s, h, d, c = 0..3). Sérialisé en chaîne (« As »).

## `engine::classes`
169 classes de mains indexées par la grille 13×13 de la spec § 6.1 : `index = ligne × 13 + colonne`. Paires et assorties au-dessus de la diagonale (ligne ≤ colonne), dépareillées en dessous (ligne et colonne échangées). `AA` = 0, `AKs` = 1, `AKo` = 13, `22` = 168.
`removal_weights()[i][j]` = nombre de couples ordonnés (combo de i, combo de j) sans carte commune ; somme totale 1 624 350 = 1326 × 1225. Calculée une fois (`OnceLock`).

## `engine::equity` (feature `solver`)
`equity(i, j) -> f32` : équité all-in préflop de la classe i contre j, égalités pour moitié. Table 169×169 en `f32` petit-boutiste dans `crates/engine/data/equity169.bin` (versionné, `include_bytes!`, décodée une fois). Régénérable : `cargo run -p xtask -- gen-equity data/vendor/exact.txt crates/engine/data/equity169.bin`. Source : `data/vendor/exact.txt` (girving/poker, BSD). La table ignore le retrait de cartes entre classes : c'est déjà inclus dans les fractions exactes de la source.

## `engine::pushfold` (feature `solver`)
`solve_pushfold(PushFoldParams { stack_bb, sb_post_bb })` → `PushFoldSolution` (spec § 6). Construit à chaque appel le jeu `P = W / 1 624 350`, `A = S × (2E − 1)` (≈ 1 Mo de matrices `f64`, rien n'est mis en cache : le cache de solutions viendra côté serveur), puis RM+ simultané jusqu'à exploitabilité ≤ 1e-7 bb (contrôle toutes les 100 itérations ; 1e-6 dans la spec, voir `decisions.md`) ou 50 000 itérations. Toutes les sorties (fréquences, EV, valeur, exploitabilité) portent sur la stratégie moyenne. Fréquences et EV par classe en `f32` ; `jam_share`/`call_share` pondèrent par `class_size` sur 1 326 combos (la part de call n'est pas conditionnée au tapis). Domaine : valeurs finies, `0 < q < S ≤ 500`, sinon `PushFoldError::OutOfDomain` sans calcul.

## `engine::rules` (sans feature, destiné aussi à la build wasm de la tâche 10)
`HandState::new(HandSetup)` poste les blindes puis l'état avance par `apply(Action)` (phase `Betting { seat }`) et `deal()` (phase `Board { street, cards }` : street à venir et nombre de cartes) jusqu'à `Showdown` ou `Finished` (tous couchés sauf un). Le moteur ne connaît pas les cartes : c'est l'appelant (notation, tâche 5) qui les lit et appelle `deal()`.
État interne : tapis, engagé sur la street et sur la main, couchés, « doit encore parler », mise courante, taille de la dernière relance complète. Un joueur à tapis a un tapis nul. Le tour se clôt quand tous ceux qui ont des jetons ont parlé et égalisé, ou dès qu'au plus un joueur a des jetons et n'a rien à payer : les streets suivantes passent alors directement de `Board` en `Board` puis `Showdown`. À chaque clôture, la mise non suivie (plus grosse contribution moins la deuxième) est rendue.
`pots()` découpe les contributions par paliers des joueurs à tapis non couchés ; un joueur qui a encore des jetons est éligible à tous les pots. Invariant testé par propriété : `somme(stacks) + pot() == somme des tapis de départ`.

## `engine::analysis` (feature `solver`)
`analyse_hand(&HandRecord, &mut dyn PushFoldSource) -> Vec<DecisionAnalysis>` : une entrée par action du héros (implicites comprises), dans l'ordre. Deux nœuds couverts : `SbOpen` (héros SB, première action, heads-up) et `BbVsJam` (héros BB, deuxième action préflop, SB ayant fait tapis). Tout le reste est `NoReference` avec la raison de la spec § 7.2 (3 joueurs, postflop, autre nœud préflop, tapis effectif > 12 bb, solveur hors domaine). Qualité : `Exact` si S ≤ 7, sinon `ApproxModel` jusqu'à 12. `PushFoldSource` est le point d'injection du cache de solutions du serveur ; `DirectSolver` résout à chaque appel. Les types produits dérivent serde (le serveur les stocke en JSON).

## `engine::notation` (sans feature)
`parse_line(&SessionCtx, ligne) -> ParseResult`, appelée à chaque frappe (navigateur, tâche 10) et à l'enregistrement (serveur). Un `Parser` lit la ligne en minuscules (`to_ascii_lowercase`, pour garder les indices de caractères) jeton par jeton ; à l'intérieur d'un jeton de carte ou d'entête, les séparateurs sont sautés (`next_sig`), alors qu'ils terminent un nombre. Trois étapes : entête (`b s g m v n`, jusqu'au premier autre caractère, puis `HandState::new`), cartes du héros, jeu ; en jeu, c'est la phase du `HandState` (plus les drapeaux d'abattage) qui choisit le lecteur : action, board ou abattage. Les montants `p` lisent `current_bet()`/`street_bets()`. Les cartes explicites sont contrôlées au fil de l'eau ; les formes abrégées (`ajo`, `k72r`) ne sont résolues qu'en fin de ligne, en évitant toutes les cartes tapées. Fin de ligne : `expect` est calculé AVANT la complétion implicite (passes), puis l'enregistrement est construit. La forme canonique est reconstruite à partir des jetons lus (segments par street), jamais à partir du texte.

## Features
`engine` : `default = ["solver"]`, `solver` (sans dépendance propre) active `equity`, `pushfold` et `analysis` ; `engine-wasm` la désactive. `ts` (optionnelle `ts-rs`) ajoute les dérivations TypeScript.

## `server` (binaire axum, tâche 7)
`build_app(AppState) -> Router` : `/api` = `/health` public + routes protégées (middleware `auth::require_login` posé sur le sous-routeur, repli JSON 404 inclus, donc une route `/api` inconnue sans en-tête répond 401 et non 404) ; tout le reste tombe sur `ServeDir(WEB_DIR)` avec repli sur `index.html`. `AppState { db, config, solver }`. Mode `Dev` : pas de contrôle. Erreurs : `ApiError` rend `{"error": message}`.
`open_db` : pool à UNE connexion (WAL, `foreign_keys`, migrations `migrations/*.sql` embarquées par `sqlx::migrate!`). Les lectures passent aussi par cette connexion : un handler ne doit jamais en demander une seconde tant qu'il en tient une (transaction comprise), sous peine de s'attendre lui-même. Les fonctions de lecture prennent donc `&mut SqliteConnection` (connexion ou transaction) et non le pool.
`ENGINE_VERSION` = `CARGO_PKG_VERSION+hash` ; `build.rs` prend `GIT_HASH` (env), sinon `git rev-parse --short HEAD`, sinon `unknown`, et ne fait jamais échouer la build. En Docker (tâche 14) : passer `GIT_HASH` en argument de build.

### Sessions (tâche 8)
`routes/sessions.rs` : `list`, `create`, `get`, `patch`. Une seule fonction, `load_view`, convertit les lignes `sessions` + `hands` en `SessionView` ; `create` et `patch` écrivent puis relisent par elle, de sorte que la réponse est exactement ce que `GET` renverra. Les colonnes `*_json` portent les types du moteur (`Level`, `Vec<u32>`, …) et `SessionView.ctx` est directement un `engine::notation::SessionCtx` (prêt pour `parse_line`). `ApiJson<T>` remplace `Json<T>` en entrée pour rendre les rejets de corps en `{"error": …}`. `models.rs` : types d'API, dérivés serde. `routes/mod.rs` : extracteurs `ApiJson` (corps, 422) et `ApiPath` (identifiant, 400) et conversions JSON communes. PATCH : transaction, colonnes demandées seulement.


### Mains, tapis/passe, export (tâche 9)
`routes/hands.rs` : `create` / `update` suivent toujours le même ordre : lecture courte du contexte (`sessions` pour une nouvelle main, `hands.ctx_json` pour une modification), `parse_line`, `analyse_hand` dans `spawn_blocking` (solveur derrière `&SolverCache`), puis UNE transaction qui relit ce qu'elle doit (`seq = max + 1`, « dernière main », état de session), écrit main et décisions, applique `session_state::next_state` et relit la `HandView` renvoyée. `ctx_json` et `notation` sont la source de vérité : une modification ré-analyse avec le contexte d'origine, jamais l'état courant. Les décisions sont des colonnes (migrations 0001 + 0002) reconverties en `DecisionAnalysis` par `decision_from_row` ; `load_headlines` en tire le résumé de chaque main pour `SessionView`. `delete` : cascade SQL vers `decisions`, état de session intact.
`session_state::next_state` : fonction pure (niveau tapé s'il existe dans la session, tapis finaux ou tapis de départ « estimés », bouton suivant).
`solver_cache::SolverCache` : `Mutex<HashMap<(S×100, q×10 000), Arc<PushFoldSolution>>>`, partagé par l'analyse (`impl PushFoldSource for &SolverCache`) et `GET /api/pushfold` (`routes/pushfold.rs`, aussi en `spawn_blocking`).
`routes/export.rs` : relit tout (sessions, mains avec `notation` et `ctx`, décisions) en un `Export`.

### Types partagés et WebAssembly (tâche 10)
`crates/engine-wasm` : enveloppe `wasm-bindgen` de `engine::notation::parse_line` (`ctx_json` et résultat en JSON, `{"error": …}` si le contexte ne se lit pas) ; dépend de `engine` sans feature par défaut, donc ni équités, ni solveur, ni analyse (165 Ko). `scripts/build-wasm.sh` le compile vers `web/src/lib/engine-pkg/` (ignoré par git). Le front y appelle la même `parse_line` que le serveur : une seule implémentation de la notation.
Types TypeScript : `#[cfg_attr(feature = "ts", derive(TS), ts(export))]` sur les types du moteur et de `server::models` ; `scripts/gen-types.sh` les écrit un par fichier dans `web/src/lib/types/` (versionné, vérifié en CI). La forme TS suit serde (enums externes : `"Won"`, `{ "RaiseTo": number }`). Modifier un type sérialisé impose de relancer le script et de commiter les fichiers.

### Front (tâche 11)
`web/` : SvelteKit 3 en génération statique (`adapter-static`, `fallback: 'index.html'`, `ssr = false` dans `+layout.ts`) ; le serveur Rust sert `web/build/` et répond `index.html` à toute route hors `/api`, donc le routage est côté navigateur. En développement, Vite (`npm run dev`) relaie `/api` vers `127.0.0.1:8080`. `src/lib/api.ts` : une fonction par route, types importés de `src/lib/types/` (générés, jamais réécrits à la main), erreur hors 2xx = `ApiFailure { status, body }` (`body` : `{ error }`, `{ diagnostics }` ou null). `src/lib/format.ts` : seule source du format français des nombres (U+202F, U+2212, virgule). `src/routes/+page.svelte` : liste des sessions + formulaire de création, qui navigue vers `/s/{id}`. Tests : vitest + jsdom, fichiers `*.test.ts` à côté du code.
