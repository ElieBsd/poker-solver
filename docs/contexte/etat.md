# État du projet

Dernière mise à jour : 2026-11-30 (fin de la tâche 3). Jalon en cours : 1.1 « Tapis courts » (14 tâches du plan).

| # | Tâche | État |
|---|---|---|
| 1 | Dépôt, CI, cartes et classes de mains | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 2 | Table d'équités préflop | Faite, relecture indépendante : approuvée (table entière recalculée en Python, écart max 3e-8), remarques mineures seulement |
| 3 | Solveur tapis/passe heads-up | Faite (voir ci-dessous), relecture à venir |
| 4 | Voir le plan | à faire |
| 5 | Voir le plan | à faire |
| 6 | Voir le plan | à faire |
| 7 | Voir le plan | à faire |
| 8 | Voir le plan | à faire |
| 9 | Voir le plan | à faire |
| 10 | Voir le plan | à faire |
| 11 | Voir le plan | à faire |
| 12 | Voir le plan | à faire |
| 13 | Voir le plan | à faire |
| 14 | Voir le plan | à faire |

Le libellé exact des tâches est dans `docs/superpowers/plans/2026-11-30-jalon-1-1-tapis-courts.md`.

## Tâche 1 : faite

Vérifié le 2026-11-30 (MacBook Apple M2) :
- `cargo test -p engine` : 8 tests verts (cartes : parse, rejet, aller-retour Display, serde en chaîne ; classes : indices de la grille, poids de retrait dont total 1 624 350, tailles sommant à 1326, combos cohérents).
- `cargo clippy --workspace -- -D warnings` : aucune alerte (hors avertissement cargo « unused dependency thiserror », voir pieges.md).
- `cargo fmt --check` : propre.
- Le workflow CI `.github/workflows/ci.yml` est écrit mais n'a PAS été exécuté (aucun push, par consigne).

## Tâche 2 : faite

Vérifié le 2026-11-30 (MacBook Apple M2) :
- `data/vendor/exact.txt` : 1 764 083 octets (taille attendue), 14 365 blocs ; licence BSD copiée dans `data/vendor/LICENSE-girving-poker.txt`.
- `cargo run -p xtask -- gen-equity data/vendor/exact.txt crates/engine/data/equity169.bin` : produit 114 244 octets ; échoue si le nombre de blocs ≠ 14 365 ou si une case reste vide.
- `cargo test --workspace` : 10 tests verts dont `known_equities` (tolérance 1e-6) et `table_is_antisymmetric`.
- clippy (`--all-targets`, `-D warnings`) et `fmt --check` propres ; `cargo build -p engine --no-default-features` compile.
- Corrections de relecture de la tâche 1 : CI à source unique de toolchain, phrase wasm de decisions.md corrigée. CI toujours non exécutée.
- Remarques mineures de relecture laissées en l'état : `xtask gen-equity` ne contrôle pas `victoires + défaites + égalités = total`, n'a pas de test unitaire du parseur et ne détecte pas les doublons.

## Tâche 3 : faite

`engine::pushfold::solve_pushfold` (feature `solver`). Vérifié le 2026-11-30 (MacBook Apple M2) :
- `cargo test -p engine pushfold --release` : 5 tests verts (table de contrôle de la spec § 6.4 aux 7 tapis, contrôles par main, S = 0,8, hors domaine, petite blinde 0,25).
- `cargo test --workspace` (debug, 6 s) : 15 tests verts, 1 ignoré (`timing`). clippy `--all-targets -D warnings` et `fmt --check` propres.
- Temps de `s(10.0)` en release (`cargo test -p engine --release timing -- --ignored --nocapture`) : 16 à 29 ms (1 500 itérations), le premier appel d'un processus incluant la construction des tables d'équités et de retrait. Cible du plan : < 500 ms.

Mesures (2026-11-30, MacBook Apple M2, release, q = 0,5, arrêt à 1e-6 bb) :

| S (bb) | Itérations | Temps | Valeur SB | Tapis % | Call % |
|---|---|---|---|---|---|
| 0,8 | 100 | 6 ms | 0 | 100 | 100 |
| 2 | 1 300 | 23 ms | +0,009548 | 89,70 | 100,00 |
| 5 | 1 100 | 15 ms | +0,056201 | 71,49 | 62,02 |
| 7 | 1 400 | 17 ms | +0,016863 | 66,31 | 48,61 |
| 10 | 1 500 | 15 ms | −0,045371 | 58,28 | 37,38 |
| 15 | 1 900 | 19 ms | −0,127227 | 45,66 | 28,54 |
| 20 | 2 100 | 21 ms | −0,183190 | 40,19 | 21,72 |
| 25 | 2 400 | 24 ms | −0,229293 | 36,35 | 17,35 |
| 50 | 4 700 | 46 ms | −0,360169 | 20,13 | 8,82 |
| 100 | 9 200 | 92 ms | −0,434501 | 9,99 | 4,05 |
| 500 | 24 200 | 243 ms | −0,486456 | 1,84 | 0,78 |

Le plafond de 50 000 itérations n'est atteint à aucun tapis du domaine mesuré (500 bb : 24 200). À S = 2, la part de tapis (89,70 %) s'écarte de 0,23 point de la valeur de la spec (89,47 %, tolérance 0,3) : voir `pieges.md`.
