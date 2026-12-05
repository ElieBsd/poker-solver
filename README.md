<div align="center">

<img src="docs/assets/logo.svg" width="128" alt="Logo de Poker Solver : un jeton de poker marqué d'un pique">

# Poker Solver

**Étudier le no-limit hold'em en tapis courts, de 5 à 150 bb.**

<br>

[![Statut : en développement](https://img.shields.io/badge/statut-en_d%C3%A9veloppement-e8a33d?style=flat-square)](#)
[![Rust 1.100](https://img.shields.io/badge/Rust-1.100-b7410e?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![No-limit hold'em](https://img.shields.io/badge/jeu-no--limit_hold%27em-1d6b48?style=flat-square)](#)
[![Heads-up et 3 joueurs](https://img.shields.io/badge/table-heads--up_%C2%B7_3_joueurs-1d6b48?style=flat-square)](#)
[![Usage personnel](https://img.shields.io/badge/usage-personnel-555?style=flat-square)](#)

</div>

<br>

> [!NOTE]
> Le projet est en phase de développement.

## Installation

Il faut [Rust](https://rustup.rs) (via rustup ; la bonne version s'installe toute seule au premier lancement) et, pour l'interface, Node 22.17 ou plus récent avec [wasm-pack](https://rustwasm.github.io/wasm-pack/).

```bash
git clone https://github.com/ElieBsd/poker-solver.git
cd poker-solver
```

## Lancer

```bash
cargo test --workspace
```

Compile le moteur et vérifie le solveur sur les résultats de référence. Pour les tests du solveur seuls, plus rapides en release :

```bash
cargo test -p engine pushfold --release
```

Serveur (développement) :

```bash
AUTH_MODE=dev DATABASE_URL=sqlite::memory: BIND=127.0.0.1:8080 cargo run -p server
```

Interface web (développement, le serveur ci-dessus tournant sur le port 8080) :

```bash
scripts/build-wasm.sh
cd web && npm ci && npm run dev
```

Pour servir l'interface construite par le serveur : `npm run build` dans `web/`, puis lancer le serveur avec `WEB_DIR=web/build`.

Tests de bout en bout (dans `web/`, Chromium installé une fois par `npx playwright install chromium`) :

```bash
npm run build && npm run e2e
```

Image Docker (serveur et interface, à la racine du dépôt) :

```bash
docker buildx build --load -f deploy/Dockerfile --build-arg GIT_HASH=$(git rev-parse --short HEAD) -t poker-solver:dev .
docker run --rm -p 127.0.0.1:8080:8080 -e AUTH_MODE=dev -e DATABASE_URL=sqlite:///tmp/app.db poker-solver:dev
```

Mise en ligne sur un VPS derrière Tailscale, avec sauvegarde continue : voir [`docs/deploiement.md`](docs/deploiement.md).

<br>

<div align="center">
<sub>♠ ♥ ♦ ♣</sub>
</div>
