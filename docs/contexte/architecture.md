# Architecture

État au 2026-11-30 (tâche 2) : crates `engine` et `xtask`.

## `engine::cards`
`Card(u8)`, `id = 4 × rang + couleur` (rang 0 = « 2 » … 12 = « A » ; couleur s, h, d, c = 0..3). Sérialisé en chaîne (« As »).

## `engine::classes`
169 classes de mains indexées par la grille 13×13 de la spec § 6.1 : `index = ligne × 13 + colonne`. Paires et assorties au-dessus de la diagonale (ligne ≤ colonne), dépareillées en dessous (ligne et colonne échangées). `AA` = 0, `AKs` = 1, `AKo` = 13, `22` = 168.
`removal_weights()[i][j]` = nombre de couples ordonnés (combo de i, combo de j) sans carte commune ; somme totale 1 624 350 = 1326 × 1225. Calculée une fois (`OnceLock`).

## `engine::equity` (feature `solver`)
`equity(i, j) -> f32` : équité all-in préflop de la classe i contre j, égalités pour moitié. Table 169×169 en `f32` petit-boutiste dans `crates/engine/data/equity169.bin` (versionné, `include_bytes!`, décodée une fois). Régénérable : `cargo run -p xtask -- gen-equity data/vendor/exact.txt crates/engine/data/equity169.bin`. Source : `data/vendor/exact.txt` (girving/poker, BSD). La table ignore le retrait de cartes entre classes : c'est déjà inclus dans les fractions exactes de la source.

## Features
`engine` : `default = ["solver"]`, `solver` vide pour l'instant (servira à exclure le solveur de la build wasm).
