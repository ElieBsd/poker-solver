# poker-solver

Outil personnel d'étude du poker (NLHE, heads-up et 3 joueurs, format tournoi « le gagnant rafle tout », 5 à 150 bb). Usage strictement personnel et non commercial.

## Documents

| Chemin | Contenu |
|---|---|
| [`docs/research/rapport-recherche-solveur-poker.md`](docs/research/rapport-recherche-solveur-poker.md) | Rapport de recherche et de cadrage : état de l'art, architecture, compromis chiffrés, plan de calcul, UX, roadmap V1/V2/V3, risques, décisions |
| [`docs/research/research_notes/`](docs/research/research_notes/) | Notes détaillées 00 à 09 et scripts de vérification cités par le rapport |
| [`docs/research/PROMPT.md`](docs/research/PROMPT.md) | Brief initial de la recherche |
| [`docs/superpowers/specs/2026-11-30-jalon-1-1-tapis-courts-design.md`](docs/superpowers/specs/2026-11-30-jalon-1-1-tapis-courts-design.md) | Spécification du jalon 1.1 « Tapis courts » |
| [`docs/superpowers/plans/2026-11-30-jalon-1-1-tapis-courts.md`](docs/superpowers/plans/2026-11-30-jalon-1-1-tapis-courts.md) | Plan d'implémentation du jalon 1.1 (14 tâches) |

Quand la spec ou le plan citent `rapport-recherche-solveur-poker.md`, il s'agit de `docs/research/rapport-recherche-solveur-poker.md`.

## État

Jalon 1.1, tâches 1 à 5 faites : workspace Rust, CI, cartes, classes de mains, table d'équités préflop, solveur tapis/passe heads-up, moteur de règles d'une main à 2 ou 3 joueurs avec pots annexes et analyseur de la notation de saisie au clavier (crate `engine`). Suivi détaillé dans [`docs/contexte/etat.md`](docs/contexte/etat.md) ; instructions pour les sessions de travail dans [`CLAUDE.md`](CLAUDE.md).
