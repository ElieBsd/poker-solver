# Architecture

État au 2026-11-30 (tâche 4) : crates `engine` et `xtask`.

## `engine::cards`
`Card(u8)`, `id = 4 × rang + couleur` (rang 0 = « 2 » … 12 = « A » ; couleur s, h, d, c = 0..3). Sérialisé en chaîne (« As »).

## `engine::classes`
169 classes de mains indexées par la grille 13×13 de la spec § 6.1 : `index = ligne × 13 + colonne`. Paires et assorties au-dessus de la diagonale (ligne ≤ colonne), dépareillées en dessous (ligne et colonne échangées). `AA` = 0, `AKs` = 1, `AKo` = 13, `22` = 168.
`removal_weights()[i][j]` = nombre de couples ordonnés (combo de i, combo de j) sans carte commune ; somme totale 1 624 350 = 1326 × 1225. Calculée une fois (`OnceLock`).

## `engine::equity` (feature `solver`)
`equity(i, j) -> f32` : équité all-in préflop de la classe i contre j, égalités pour moitié. Table 169×169 en `f32` petit-boutiste dans `crates/engine/data/equity169.bin` (versionné, `include_bytes!`, décodée une fois). Régénérable : `cargo run -p xtask -- gen-equity data/vendor/exact.txt crates/engine/data/equity169.bin`. Source : `data/vendor/exact.txt` (girving/poker, BSD). La table ignore le retrait de cartes entre classes : c'est déjà inclus dans les fractions exactes de la source.

## `engine::pushfold` (feature `solver`)
`solve_pushfold(PushFoldParams { stack_bb, sb_post_bb })` → `PushFoldSolution` (spec § 6). Construit à chaque appel le jeu `P = W / 1 624 350`, `A = S × (2E − 1)` (≈ 1 Mo de matrices `f64`, rien n'est mis en cache : le cache de solutions viendra côté serveur), puis RM+ simultané jusqu'à exploitabilité ≤ 1e-7 bb (contrôle toutes les 100 itérations ; 1e-6 dans la spec, voir `decisions.md`) ou 50 000 itérations. Toutes les sorties (fréquences, EV, valeur, exploitabilité) portent sur la stratégie moyenne. Fréquences et EV par classe en `f32` ; `jam_share`/`call_share` pondèrent par `class_size` sur 1 326 combos (la part de call n'est pas conditionnée au tapis). Domaine : valeurs finies, `0 < q < S ≤ 500`, sinon `PushFoldError::OutOfDomain` sans calcul.

## `engine::rules` (sans feature, compilé aussi pour wasm)
`HandState::new(HandSetup)` poste les blindes puis l'état avance par `apply(Action)` (phase `Betting { seat }`) et `deal()` (phase `Board { street, cards }` : street à venir et nombre de cartes) jusqu'à `Showdown` ou `Finished` (tous couchés sauf un). Le moteur ne connaît pas les cartes : c'est l'appelant (notation, tâche 5) qui les lit et appelle `deal()`.
État interne : tapis, engagé sur la street et sur la main, couchés, « doit encore parler », mise courante, taille de la dernière relance complète. Un joueur à tapis a un tapis nul. Le tour se clôt quand tous ceux qui ont des jetons ont parlé et égalisé, ou dès qu'au plus un joueur a des jetons et n'a rien à payer : les streets suivantes passent alors directement de `Board` en `Board` puis `Showdown`. À chaque clôture, la mise non suivie (plus grosse contribution moins la deuxième) est rendue.
`pots()` découpe les contributions par paliers des joueurs à tapis non couchés ; un joueur qui a encore des jetons est éligible à tous les pots. Invariant testé par propriété : `somme(stacks) + pot() == somme des tapis de départ`.

## Features
`engine` : `default = ["solver"]`, `solver` (sans dépendance propre) active `equity` et `pushfold` ; servira à exclure le solveur de la build wasm.
