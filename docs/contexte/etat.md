# État du projet

Dernière mise à jour : 2026-11-30 (fin de la tâche 2). Jalon en cours : 1.1 « Tapis courts » (14 tâches du plan).

| # | Tâche | État |
|---|---|---|
| 1 | Dépôt, CI, cartes et classes de mains | Faite, relecture indépendante : approuvée, remarques mineures seulement |
| 2 | Table d'équités préflop | Faite (voir ci-dessous) |
| 3 | Voir le plan | à faire |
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
