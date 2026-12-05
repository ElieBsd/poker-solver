# Différentiel du moteur de règles contre pokerkit

Étage 5 du plan de contrôle (spec 1.2 § 13.5) : des mains légales tirées par `engine::rules`
(2 et 3 joueurs, tapis inégaux, pots annexes) sont rejouées dans [pokerkit 0.7.8](https://pypi.org/project/pokerkit/) ;
pots et tapis finaux doivent être identiques. Outil de développement, hors production.

- `cargo run -p xtask -- gen-phh --n <n> --seed <s> -o <fichier.phhs>` écrit les mains au format PHH.
- `replay.py <fichier.phhs> <résultats.json>` les rejoue dans pokerkit.
- `crates/engine/tests/pokerkit_diff.rs` (`matches_pokerkit`) rejoue les mêmes mains par `rules`,
  distribue les pots par `eval` et compare. En CI, il lit les 10³ mains figées de
  `crates/engine/tests/data/pokerkit/` (sans Python) ; `POKERKIT_DIFF_DIR` lui donne un autre dossier.

## Régénérer les 10³ mains figées

Depuis la racine du dépôt, venv hors du dépôt :

```
python3 -m venv /tmp/pokerkit-venv
/tmp/pokerkit-venv/bin/pip install -r scripts/pokerkit-diff/requirements.txt
cargo run -p xtask --release -- gen-phh --n 1000 --seed 2026 -o crates/engine/tests/data/pokerkit/hands.phhs
/tmp/pokerkit-venv/bin/python scripts/pokerkit-diff/replay.py crates/engine/tests/data/pokerkit/hands.phhs crates/engine/tests/data/pokerkit/results.json
cargo test -p engine --test pokerkit_diff
```

À refaire (et à commiter) dès que le générateur ou le comportement de `rules` change.

## Passe de 10⁵ mains (à la main)

```
mkdir -p /tmp/pokerkit-big
cargo run -p xtask --release -- gen-phh --n 100000 --seed 20261205 -o /tmp/pokerkit-big/hands.phhs
/tmp/pokerkit-venv/bin/python scripts/pokerkit-diff/replay.py /tmp/pokerkit-big/hands.phhs /tmp/pokerkit-big/results.json
POKERKIT_DIFF_DIR=/tmp/pokerkit-big cargo test -p engine --release --test pokerkit_diff -- --nocapture
```

Le test affiche le nombre de divergences et les 20 premières. Résultat consigné dans `docs/contexte/etat.md`.

## Conventions

- Joueurs dans l'ordre de pokerkit : `p1` est le premier après le bouton, le bouton est le dernier
  (à 2 joueurs, `p1` est la BB, `p2` le bouton et la SB) ; `seats` donne le siège de chacun.
- Blindes 6/12, tapis et montants multiples de 6 : aucun jeton impair dans les partages.
- Exclu du générateur (spec § 13.5) : un joueur qui a déjà parlé ne relance pas face à un tapis
  incomplet qui, selon pokerkit, ne rouvre pas les enchères.
- Deux différences de convention sans effet sur les tapis, absorbées par `replay.py`
  (`docs/contexte/decisions.md`, 2026-12-05) : le pot d'une main finie par abandons, et le check
  sans enjeu que pokerkit demande au dernier joueur qui peut miser.
