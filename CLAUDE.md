# poker-solver

Outil personnel d'étude du poker (NLHE, heads-up et 3 joueurs, tournoi « le gagnant rafle tout », 5 à 150 bb), usage non commercial. Workspace Rust (`crates/engine`, `crates/server`, `crates/engine-wasm`) + front SvelteKit 3 / Svelte 5 (`web/`). UI en français ; identifiants de code en anglais. On travaille directement sur `main`, on ne pousse jamais.

## Commencer ici

1. `docs/contexte/etat.md` : où en est-on (jalon 1.2 en tête, avec les consignes de l'utilisateur ; puis les tâches 1 à 14 du jalon 1.1), avec les questions ouvertes pour l'utilisateur.
2. `docs/contexte/decisions.md`, `architecture.md`, `pieges.md` : décisions/écarts, assemblage réel, pièges rencontrés.
3. Spec du jalon en cours (fait foi) : `docs/superpowers/specs/2026-12-05-jalon-1-2-preflop-hu-design.md` (plan à écrire). Jalon 1.1 : `docs/superpowers/specs/2026-11-30-jalon-1-1-tapis-courts-design.md` et `docs/superpowers/plans/2026-11-30-jalon-1-1-tapis-courts.md`. Rapport de cadrage : `docs/research/rapport-recherche-solveur-poker.md` (long, à lire par section).

## Commandes

Rust est dans le PATH (`~/.zshenv` source `~/.cargo/env`) ; si `cargo` est introuvable dans un shell, préfixer par `export PATH="$HOME/.cargo/bin:$PATH" &&`.

```
cargo test --workspace
cargo clippy --workspace -- -D warnings
cargo fmt --check
```

Lancer le serveur (depuis la racine) : `AUTH_MODE=dev DATABASE_URL=sqlite::memory: BIND=127.0.0.1:8080 cargo run -p server` (`WEB_DIR` : dossier du front, `/app/web` par défaut ; file de jobs : `WORKER_TOKENS=nom:jeton`, `SOLVER_ABSTRACTION=trivial`, `SOLUTIONS_DIR`, voir `docs/deploiement.md`). Tests : `cargo test -p server --release` (les tests de mains appellent le solveur, lent en debug) ; mémoire estimée des 46 solutions : `cargo test -p server --release --test library container_memory_proxy -- --ignored --nocapture`.

Tests du moteur de règles : `cargo test -p engine rules` ; de la notation : `cargo test -p engine notation` (propriétés proptest, 256 cas ; `PROPTEST_CASES=50000` pour plus). Tests du solveur en release (`cargo test -p engine pushfold --release`) ; chronométrage : `cargo test -p engine --release timing -- --ignored --nocapture`. Tests lourds marqués `ignore = "release"` en debug : `cargo test --workspace --release` (seconde passe de la CI) ; contrôles longs (`engine::selftest`) : `cargo test -p engine --release -- --ignored seven_card --nocapture` (de même `turn_exhaustive`, `river_exhaustive` : indexeur, 7 s et 1 min sur 4 fils). Abstraction en buckets : `cargo test -p engine --release abstraction` ; estimation de la construction : `cargo test -p engine --release abstraction_estimate -- --ignored --nocapture` ; construction complète à 4 buckets (≈ 75 s, 1 Go) : `… build_smoke_tiny_config -- --ignored --nocapture`. La vraie construction (`build`, 1 024 / 256 / 256) ne se lance que sur le Mac. Noyau CFR et jeux jouets (Kuhn, Leduc, river analytique) : `cargo test -p engine --release -- cfr games` (≈ 7 s ; un seul filtre avant `--`) ; MCCFR seul : `cargo test -p engine --release mccfr` (≈ 2,5 s). Arbre préflop : `cargo test -p engine preflop::tree` (tailles et mémoire imprimées avec `-- --nocapture`). Préflop complet (arbre, jeu abstrait, évaluation, boucle de calcul, contrôles tapis/passe du § 13.3 à 10⁷ itérations) : `cargo test -p engine --release preflop` (≈ 4 s) ; mesures : `cargo test -p engine --release r4_dry -- --ignored --nocapture` (débit « à blanc », à lancer seul, ≈ 30 s) et `… sums_precision -- --ignored --nocapture` (précision des sommes de stratégie, ≈ 10 s). Clippy (`--all-targets`) et fmt doivent passer à chaque commit. Node 26 / npm 11 sont dans `/opt/homebrew/bin` (préfixer `export PATH=/opt/homebrew/bin:$PATH &&`).

Front (depuis `web/`, ou `npm --prefix web …`) : `npm ci`, `npm test` (vitest ; charge le vrai module wasm : lancer `scripts/build-wasm.sh` avant), `npm run check` (svelte-check), `npm run build` (génère `web/build/`), `npm run wasm` (= `scripts/build-wasm.sh`, à lancer avant `dev`/`build` dès qu'une page importe `engine-pkg`). Bout en bout : `npm run build && npm run e2e` (Playwright ; une fois `npx playwright install chromium` ; compile et lance lui-même le serveur release sur 127.0.0.1:18080). Développement : `cargo run -p server` en mode dev (voir ci-dessus, port 8080) puis `npm run dev` dans `web/` (Vite relaie `/api` vers 127.0.0.1:8080). Pour servir le build par le serveur : `WEB_DIR=web/build`. SvelteKit 3 : pas de `svelte.config.js` (config dans `vite.config.ts`) et alias `#lib/…ts` au lieu de `$lib` (voir `pieges.md`).

Image Docker et déploiement (depuis la racine) : `docker buildx build --load -f deploy/Dockerfile --build-arg GIT_HASH=$(git rev-parse --short HEAD) -t poker-solver:dev .` (ici `docker buildx` et `docker compose` ne sont pas reliés au CLI : `/opt/homebrew/bin/docker-buildx` et `/opt/homebrew/bin/docker-compose` ; colima à démarrer puis à arrêter, `colima start --vm-type vz --vz-rosetta`). Procédure de mise en ligne, contrôles et sauvegarde : `docs/deploiement.md`.

WebAssembly et types partagés (depuis la racine) : `scripts/build-wasm.sh` (module de notation vers `web/src/lib/engine-pkg/`, ignoré par git) ; `wasm-pack test --node crates/engine-wasm` ; `scripts/gen-types.sh` (types TypeScript ts-rs vers `web/src/lib/types/`, versionnés : à relancer et commiter dès qu'un type sérialisé change ; la CI vérifie). Clippy avec ts : `cargo clippy --workspace --all-targets --features server/ts -- -D warnings`.

## Carte du dépôt

- `crates/engine/` : cartes (`cards.rs`), classes de mains 169 (`classes.rs`), table d'équités (`equity.rs`, `data/equity169.bin`), évaluateur 5 à 7 cartes (`eval.rs`), indexeur d'isomorphisme (`iso.rs`), abstraction en buckets (`abstraction.rs` et `abstraction/` : EHS, k-means, tables, construction ; `data/abstraction.json` = identifiant attendu des tables) et contrôles longs (`selftest.rs`), noyau CFR générique par sièges (`cfr/` : trait `Game`, disposition des tables en blocs, CFR/CFR+/DCFR en parcours complet, MCCFR à échantillonnage externe avec fils et points de contrôle, meilleure réponse, générateur `Rng`) et jeux jouets (`games/`), préflop heads-up (`preflop/` : arbre et arbres postflop abstraits `tree.rs` avec `TreeConfig` et `DEPTHS`, jeu abstrait `game.rs`, évaluation et stabilité `evaluate.rs`, boucle de calcul `solve.rs`, format des solutions `solution.rs`, bibliothèque `library.rs`), solveur tapis/passe heads-up (`pushfold.rs`), analyse d'une main (`analysis/` : `mod.rs`, traduction de la ligne dans l'arbre préflop `translate.rs`, feature `solver` ; tests `cargo test -p engine --release analysis`), moteur de règles d'une main (`rules.rs`) et notation de saisie (`notation.rs`, `parse_line`), tous deux hors feature `solver` : doivent compiler avec `--no-default-features`.
- `crates/server/` : binaire axum + SQLite (`app.rs` routeur, `auth.rs` en-tête Tailscale, `models.rs` types d'API, `routes/` handlers (sessions, mains, tapis/passe, export, `jobs`, `status`, `worker` : routes des ouvriers à jeton porteur, `preflop` : nœud de la bibliothèque et ré-analyse), `jobs.rs` requêtes de la file de jobs, `library.rs` bibliothèque préflop en mémoire, `reanalyze.rs` ré-analyse de fond des mains, `session_state.rs` état de session après une main, `solver_cache.rs` cache de solutions, `db.rs` (une seule connexion), `config.rs`, `error.rs`, `migrations/`, `build.rs` pour `ENGINE_VERSION`).
- `crates/engine-wasm/` : enveloppe wasm-bindgen de `parse_line` (moteur sans feature `solver`). `scripts/` : `build-wasm.sh`, `gen-types.sh`. `web/src/lib/types/` : types TS générés. `web/src/lib/` : `api.ts` (client HTTP), `format.ts` (nombres français), `engine.ts` (wasm), `keys.ts`, `line.ts` et `describe.ts` (écran de saisie), `labels.ts` (libellés partagés), `components/` ; `result.ts` (écran de résultat) ; `web/src/routes/` : pages (`/` sessions, `/s/[id]` saisie, `/s/[id]/h/[hid]` résultat) ; `web/e2e/` : parcours Playwright.
- `deploy/` : `Dockerfile` (4 étapes), `compose.yml` (`app` + `litestream`), `litestream.yml`, `.env.example`, `check-exposure.sh`, `restore-test.sh` ; `.github/workflows/image.yml` pousse l'image `linux/amd64` vers GHCR ; `docs/deploiement.md` (procédure), `docs/mesures-saisie.md` (recette chronométrée, à remplir par l'utilisateur).
- `crates/xtask/` : outils (`cargo run -p xtask -- gen-equity …`). `data/vendor/` : données tierces (exact.txt, licence BSD).
- `docs/contexte/` : documentation de suivi (voir ci-dessus). `docs/research/`, `docs/superpowers/` : cadrage, spec, plan.
- `.superpowers/` : espace de travail local, ignoré par git.
- `prompt-fable-solveur-poker.md` (racine) : fichier de l'utilisateur, non suivi, ne pas commiter ni modifier.

## Conventions non évidentes

- Jetons `u32` ; montants en bb `f64` calculés à l'affichage seulement.
- Textes visibles en français, copiés de la spec. Nombres au format français : virgule décimale, U+202F pour milliers et avant `%`, U+2212 pour le moins.
- Routes HTTP sous `/api` ; seule `/api/health` sans en-tête `Tailscale-User-Login`. Ports Docker publiés en `127.0.0.1`. Aucun secret dans le dépôt.
- Valeurs attendues des tests du solveur (spec § 6.4) : ne jamais les modifier pour faire passer un test.
- Commits : `feat(engine): …`, `feat(server): …`, `feat(web): …`, `chore(deploy): …`. Stager par chemin explicite, jamais `git add -A`.

## Tenir la documentation à jour (obligatoire)

À chaque tâche, dans le même commit que le code : mettre à jour `etat.md` (fait / vérifié et comment / reste / bloqué), `decisions.md` (écarts, avec date et raison), `architecture.md` et `pieges.md` (le README reste une vitrine : installation et lancement, sans suivi d'état). N'écrire que ce qui ne se lit pas dans le code : pourquoi, pièges, état, mesures (avec date et machine). Relire en fin de tâche et retirer ce qui est périmé.
