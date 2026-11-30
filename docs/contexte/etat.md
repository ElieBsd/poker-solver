# État du projet

Dernière mise à jour : 2026-11-30 (fin de la tâche 1). Jalon en cours : 1.1 « Tapis courts » (14 tâches du plan).

| # | Tâche | État |
|---|---|---|
| 1 | Dépôt, CI, cartes et classes de mains | Faite (voir ci-dessous) |
| 2 à 14 | Voir le plan | À faire |

Détail des tâches 2 à 14 : à faire, chacune. Le libellé exact est dans `docs/superpowers/plans/2026-11-30-jalon-1-1-tapis-courts.md`.

## Tâche 1 : faite

Vérifié le 2026-11-30 (MacBook Apple M2) :
- `cargo test -p engine` : 8 tests verts (cartes : parse, rejet, aller-retour Display, serde en chaîne ; classes : indices de la grille, poids de retrait dont total 1 624 350, tailles sommant à 1326, combos cohérents).
- `cargo clippy --workspace -- -D warnings` : aucune alerte (hors avertissement cargo « unused dependency thiserror », voir pieges.md).
- `cargo fmt --check` : propre.
- Le workflow CI `.github/workflows/ci.yml` est écrit mais n'a PAS été exécuté (aucun push, par consigne).
