# Stack logicielle, déploiement et validation/tests (PROMPT §5, §6 questions 12 et 13) — état au 30 novembre 2026

> Conventions de lecture. « Lu le 30/11/2026 » = page consultée pendant cette session via un outil de fetch qui résume la page (les citations entre guillemets sont celles renvoyées par l'outil). « Non revérifié » = URL de référence connue mais non rechargée pendant la session : à reconfirmer avant de s'en servir comme fait. Les sections *Inferences* sont des choix de conception ou des déductions de ma part, pas des faits sourcés. Les chiffres « calculés dans cette session » proviennent d'un script Python d'énumération exacte que j'ai écrit et exécuté (détail en section 11).

---

## 1. Rust ↔ Python : PyO3 + maturin, binaire CLI/worker, ou backend 100 % Rust ?

### Takeaway
Hypothèse « Python pour les pipelines et l'orchestration » **à remplacer** : mettre tout le chemin critique en Rust (un crate moteur, un binaire `worker` CLI, un serveur axum) et garder Python **hors production**, comme outillage de validation et d'analyse (oracle pokerkit, références OpenSpiel, notebooks), relié au moteur par une frontière fichiers/JSON. PyO3 + maturin sont matures fin 2026 (PyO3 0.30.0, maturin 1.16.0, wheels abi3) mais n'apportent rien en V1 et imposent une matrice de wheels sur 3 architectures.

### Cited Findings
- PyO3 : versions récentes 0.29.0 (2026-06-11), 0.29.1 (2026-08-02), 0.29.2 (2026-08-05), 0.29.3 (2026-09-30), **0.30.0 (2026-10-13)** ; 0.30.0 exige Rust ≥ 1.85, abandonne Python 3.8 et supporte Python 3.15.0 final — [PyO3 changelog](https://pyo3.rs/main/changelog)
- PyO3 0.29 a ajouté l'ABI stable « abi3t » (PEP 803) via les features `abi3t` / `abi3t-py315` et a abandonné Python 3.13t (3.14t et suivants restent supportés) — [PyO3 changelog](https://pyo3.rs/main/changelog)
- Recommandation officielle de distribution : pour chaque OS/architecture, « an abi3 wheel built for your minimum supported Python version, a 3.14t version-specific wheel for free-threaded Python 3.14, and an abi3t wheel to support Python 3.15 » ; le build free-threaded de CPython ne peut pas charger les wheels abi3 — [guide PyO3 0.29.2, building-and-distribution](https://docs.rs/crate/pyo3/0.29.2/source/guide/src/building-and-distribution.md)
- maturin : dernière version listée **1.16.0 (2026-10-29)** — [miroir PyPI CERN](https://simple-repository.app.cern.ch/project/maturin) (source secondaire ; à confirmer sur [pypi.org/project/maturin](https://pypi.org/project/maturin/), non revérifié)
- Cross-compilation : la CI de maturin teste `--zig` vers `aarch64-unknown-linux-gnu` et `aarch64-apple-darwin` ; `maturin-action` est une GitHub Action « with built-in support for cross compilation » et les builds Linux tournent dans des conteneurs manylinux ; la doc maturin précise que la cross-compilation est bien testée pour les bindings pyo3 et bin — [maturin-action](https://github.com/pyo3/maturin-action), [maturin distribution](https://www.maturin.rs/distribution), [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild/)
- Le moteur visé est une bibliothèque Rust pure : `postflop_solver` 0.1.0 expose `solve`, `solve_step`, `compute_exploitability`, `finalize`, `save_data_to_file`, `load_data_from_file`, etc. ; son but déclaré est de servir de backend à WASM Postflop et Desktop Postflop — [docs API](https://b-inary.github.io/postflop_solver/postflop_solver/index.html), [README](https://github.com/b-inary/postflop-solver)
- Rust stable courant : **1.100.0, sorti le 12 novembre 2026** (sources secondaires ; le billet officiel n'est pas apparu dans la recherche) — [Phoronix](https://phoronix.com/news/Rust-1.100-Released)
- PokerKit (la principale raison de garder Python, cf. section 14) est en pur Python, exige Python ≥ 3.11, licence MIT, version 0.7.8 du 20 novembre 2026 — [PyPI pokerkit](https://pypi.org/project/pokerkit/)

### Inferences
- **Recommandation (un seul dev, VPS à 2,3 Go libres, 3 architectures)** : workspace Cargo avec `engine` (lib, fork de postflop-solver + préflop/3-handed maison), `worker` (binaire CLI : `worker run --server https://…` qui tire des jobs, résout, téléverse ; et `worker solve spec.json -o out.bin` pour l'usage hors ligne), `server` (axum). Un binaire par cible suffit ; pas de wheel, pas d'interpréteur sur le VPS, pas de GIL à gérer.
- **Pourquoi pas PyO3 en V1** : (a) la logique d'orchestration (file de jobs, leases, upload) fait quelques centaines de lignes et vit mieux dans le serveur qui possède déjà la base ; (b) PyO3 ajoute 3 wheels abi3 (macOS arm64, linux x86_64, linux aarch64) + éventuellement Windows, donc une CI de packaging ; (c) un process Python sur le VPS coûte de la RAM pour rien.
- **Python reste justifié, mais comme outillage de dev** : tests différentiels contre pokerkit, valeurs de référence OpenSpiel (Kuhn/Leduc), courbes de convergence, analyses ad hoc (DuckDB/Polars), scripts de génération du plan de pré-calcul (qui produisent des specs JSON consommées par le serveur ou le worker). Frontière : JSON + fichiers binaires, `subprocess` sur le CLI. Aucune dépendance Python en production.
- **Quand ajouter PyO3** : seulement si l'on veut manipuler en notebook de gros tableaux (stratégies, EV) sans passer par des fichiers. Dans ce cas : PyO3 0.30 + maturin 1.16, feature `abi3-py311` (une wheel par plateforme), `maturin build --release --zig --target aarch64-unknown-linux-gnu` pour l'ARM Linux, build natif sur le Mac. Relâcher le GIL pendant `solve` (`Python::detach`/`allow_threads` selon la version) — détail d'API non vérifié.
- **gRPC/tonic rejeté** : un seul client (le worker maison) et un seul serveur ; HTTP/JSON + upload binaire suffit, et reste débogable avec `curl`.

### Gaps
- Aucune mesure trouvée du surcoût RAM d'un interpréteur Python + FastAPI au repos vs un binaire axum (cf. section 2) ; l'argument RAM est qualitatif.
- Version exacte de maturin à confirmer sur PyPI (source = miroir).
- Je n'ai pas vérifié si un binding Python de postflop-solver maintenu existe déjà (non cherché ; relève de l'inventaire des briques).

---

## 2. Backend sur le VPS (budget ~0,5–1 Go) : axum vs FastAPI/Litestar vs Bun ; mmap ; SSE vs WebSocket ; solves live

### Takeaway
**axum 0.8.9 + tokio + sqlx 0.9 (SQLite)**, un seul process serveur qui sert l'API, le front statique, la bibliothèque (fichiers `mmap` en lecture seule) et un flux **SSE** pour les mises à jour « approché → exact ». Les petits solves live tournent dans un **conteneur séparé** avec limite mémoire dure (cgroup) et contrôle d'admission via `memory_usage()` avant allocation, pour que le site perso ne soit jamais la victime de l'OOM killer.

### Cited Findings
- axum : version courante **0.8.9** (docs.rs) ; la série 0.8 date du 1er janvier 2025 — [docs.rs axum](https://docs.rs/crate/axum/latest), [annonce axum 0.8.0](https://tokio.rs/blog/2025-01-01-announcing-axum-0-8-0)
- sqlx : **0.9.0** publiée (discussion GitHub « SQLx 0.9.0 Released! ») — [sqlx discussion #4271](https://github.com/launchbadge/sqlx/discussions/4271), [docs.rs sqlx](https://docs.rs/crate/sqlx/latest)
- FastAPI/uvicorn : ajouter des workers améliore débit et latence mais multiplie l'empreinte mémoire par N (un process par worker) ; le dépôt compare débit/latence/CPU, pas la mémoire au repos — [lukehsiao/axum-fastapi](https://github.com/lukehsiao/axum-fastapi)
- Bun : des billets 2026 rapportent environ 35 Mo de RSS au repos (contre ~46 Mo pour Node) et ~71 Mo en régime établi sur une autre charge — fiabilité faible, charges non comparables, attribution exacte des chiffres à chaque billet non vérifiée — [dev.to benchmark runtimes](https://dev.to/johalputt/benchmark-runtime-memory-usage-deno-20-vs-nodejs-24-vs-bun-12-for-apis-2ikm), [kunalganglani.com](https://www.kunalganglani.com/blog/bun-vs-node-performance-2026)
- SSE : hors HTTP/2, limite de **6 connexions ouvertes par navigateur et par domaine** (« Won't fix » dans Chrome et Firefox) ; en HTTP/2 le nombre de streams est négocié (100 par défaut) ; reconnexion automatique par défaut ; format `id` / `event` / `data` / `retry` — [MDN, Using server-sent events](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events)
- postflop-solver permet de connaître la mémoire **avant** d'allouer : `memory_usage()` « Returns the estimated memory usage in bytes (uncompressed, compressed) », puis `allocate_memory(enable_compression)` (16 bits si `true`) — [struct PostFlopGame](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html), [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs)
- Mode compressé : chaque nœud stocke ses valeurs en entiers 16 bits avec un facteur d'échelle 32 bits — [README postflop-solver](https://github.com/b-inary/postflop-solver)
- Docker : `--memory` est une limite dure ; si `--memory-swap` est égal à `--memory`, le conteneur n'a pas de swap ; en cas d'OOM « the kernel kills processes in a container » ; sans limite, « Any process is subject to killing, including Docker and other important applications » ; Docker abaisse la priorité OOM du démon, pas celle des conteneurs — [Docker resource constraints](https://docs.docker.com/engine/containers/resource_constraints/)

### Inferences
- **Choix du framework** : puisque le moteur est en Rust, un serveur axum peut lier le crate `engine` directement (lecture des fichiers de solution, navigation dans l'arbre, EV par main) sans FFI ni second runtime. FastAPI/Litestar imposeraient PyO3 (section 1) ; Bun/Hono imposerait un addon natif ou un binaire sidecar. Rejetés pour cette raison plus que pour la RAM.
- **Service de la bibliothèque par mmap** : fichiers immuables adressés par contenu, ouverts en `mmap` lecture seule (crate `memmap2`). Les pages sont du page cache récupérable : elles ne « consomment » pas durablement les 2,3 Go, le noyau les évince sous pression. Conséquence de format : préférer un format décompressable par blocs/nœud (index + blocs zstd) plutôt qu'un gros bincode qu'il faut désérialiser en entier — le format natif `save_data_to_file` de postflop-solver recharge un `PostFlopGame` complet en RAM (son 2ᵉ argument de chargement est « the maximum memory usage in bytes », cf. [file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)), ce qui ne convient pas au VPS pour les gros arbres. Prévoir un format de **service** distinct du format de **calcul** (extraction des stratégies/EV par nœud, quantifiées).
- **SSE plutôt que WebSocket** : le besoin est unidirectionnel (serveur → navigateur : « job X progress 40 % », « solution exacte prête »). SSE = HTTP simple, reconnexion native, support axum natif (`axum::response::sse`, non revérifié). Pour ne pas buter sur la limite de 6 connexions si `tailscale serve` parle HTTP/1.1 : **un seul EventSource par onglet**, multiplexant tous les jobs, et requêtes normales en `fetch`. WebSocket seulement si un jour le bot temps réel en a besoin.
- **Patron « approché → exact »** : `GET /api/spot?...` répond tout de suite avec `{quality: "approx", solution_key_nearest, distance, job_id}` ; le serveur crée (ou retrouve, par clé idempotente) un job de raffinement ; l'événement SSE `solution_ready {spot_key, solution_id, exploitability}` déclenche un re-fetch ; le badge passe à « exact ». Si aucun worker n'est en ligne, le badge affiche « approché — raffinement en attente (aucun ouvrier disponible) ».
- **Solves live sur le VPS** : conteneur `solver-live` = le même binaire `worker` avec le tag de capacité `live`, `mem_limit` dur, `memswap_limit` égal (pas de swap : un CFR qui swappe est inutilisable), `cpus: 1.5`. Avant chaque job : construire l'arbre, appeler `memory_usage()`, refuser et renvoyer vers la file distante si l'estimation dépasse ~70 % de la limite. Ainsi un OOM tue au pire le conteneur solver, jamais le site.
- **Pas de solve in-process dans le serveur** : un `solve` qui panique ou dépasse la mémoire emporterait l'API ; l'isolation par conteneur coûte ~0.

### Gaps
- **Aucun benchmark fiable** trouvé comparant le RSS au repos d'axum, FastAPI et Bun/Hono sur la même application ; à mesurer soi-même (`ps -o rss`) si la décision devait en dépendre.
- Non vérifié : `tailscale serve` négocie-t-il HTTP/2 avec le navigateur (ce qui lèverait la limite des 6 connexions SSE) ?
- La RAM réelle d'un solve river ou turn court sur le VPS relève du chercheur « dimensionnement » ; la limite du conteneur `solver-live` ci-dessous est un plafond de conception, pas une mesure.
- Comportement exact du page cache des fichiers mmap vis-à-vis de `memory.max` en cgroup v2 non sourcé ici (il est comptabilisé mais récupérable — à vérifier en charge).

---

## 3. Solveur dans le navigateur (WASM) en alternative ou complément

### Takeaway
Techniquement faisable et déjà démontré (b-inary/wasm-postflop : multithread, ~2× plus lent que le natif), mais à garder en **option V2 désactivée par défaut** : build nightly, en-têtes d'isolation cross-origin, plafond 4 Go en wasm32, Memory64 absent de Safari et plus lent. L'intérêt est réel (zéro RAM serveur pour les solves river/turn), la décision dépend de la contrainte « rien d'installé sur la machine où je joue » — à trancher par l'utilisateur.

### Cited Findings
- « WASM Postflop is a free, open-source GTO solver for Texas hold'em poker that works on web browsers » ; licence AGPL-3.0 ; « We also supported multithreading » ; développement suspendu depuis octobre 2023 — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- Benchmark de l'auteur (Chrome 108, 6 threads, cible 0,5 %) : 33,4 s en WASM contre 20,0 s en natif, « WASM Postflop was about 2x slower than Desktop Postflop » ; mémoire de l'exemple : ~1,25 Go en flottants 32 bits, ~660 Mo en entiers 16 bits — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- Build : toolchain Rust nightly, composant `rust-src`, cible `wasm32-unknown-unknown`, `wasm-pack` — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- Threads WASM en Rust : `wasm-bindgen-rayon` exige « the nightly compiler toolchain » et les flags `-C target-feature=+atomics,+bulk-memory` + `-Z build-std=panic_abort,std` ; nightly testée `nightly-2025-11-15` ; pour les navigateurs sans threads, faire deux builds et choisir avec `wasm-feature-detect` — [wasm-bindgen-rayon](https://github.com/RReverser/wasm-bindgen-rayon)
- `SharedArrayBuffer` exige l'isolation cross-origin : en-têtes `Cross-Origin-Embedder-Policy: require-corp` et `Cross-Origin-Opener-Policy: same-origin` sur le document principal — [web.dev, WebAssembly threads](https://web.dev/articles/webassembly-threads)
- Memory64 : livré dans Firefox 134 et Chrome 133 ; pénalité de performance « from just 10% to over 100% » (bounds checks sur chaque accès) ; l'API JS limite les mémoires à 16 Go ; à n'utiliser que si l'on a besoin de plus de 4 Go — [SpiderMonkey blog](https://spidermonkey.dev/blog/2025/01/15/is-memory64-actually-worth-using.html)
- Memory64 **non supporté par Safari** (caniuse : iOS Safari non supporté jusqu'à 26.5) ; travaux WebKit en cours (bugs d'octobre 2025 et d'avril 2026) — [caniuse Memory64](https://caniuse.com/wf-wasm-memory64), [WebKit bug 300538](https://bugs.webkit.org/show_bug.cgi?id=300538)

### Inferences
- **Compatibilité avec le déploiement Tailscale** : l'isolation cross-origin exige un contexte sécurisé ; `tailscale serve` fournit HTTPS sur `*.ts.net` (section 7), et les en-têtes COOP/COEP sont posés par axum (un simple middleware). Aucune ressource tierce (CDN, polices externes) ne doit être chargée, sinon COEP la bloque — ce qui va dans le sens d'un front 100 % auto-hébergé.
- **Ce que ça apporte** : la machine qui affiche l'app (souvent le Mac M2, 8 cœurs) fait les solves river/turn en quelques secondes sans toucher aux 2,3 Go du VPS, et sans dépendre d'un ouvrier en ligne. C'est le meilleur « ouvrier interactif » disponible quand l'utilisateur est devant son écran.
- **Limites** : wasm32 ⇒ 4 Go max (en pratique moins selon le navigateur) : suffisant pour river/turn et petits flops, pas pour les gros flops. Memory64 n'est pas une solution (lent, pas de Safari). Sur mobile : à exclure.
- **Contrainte « rien d'installé sur la machine où je joue »** : un onglet n'est pas une installation, et l'outil n'est de toute façon jamais utilisé pendant une partie. Mais un solve WASM occupe tous les cœurs de cette machine pendant qu'il tourne. Proposition : réglage « calcul local dans le navigateur : désactivé / river seulement / river + turn », **désactivé par défaut**, et jamais de calcul local tant que l'utilisateur ne l'a pas explicitement activé sur cet appareil. **Décision utilisateur.**
- **Coût de dev** : un 4ᵉ build (wasm32 nightly, avec et sans threads) et un chemin de code de plus à valider. D'où V2, pas V1.

### Gaps
- État de `wasm-bindgen-rayon` avec la nightly de fin 2026 non vérifié (le README cite une nightly de novembre 2025).
- Date d'arrivée de Memory64 dans Safari : une prévision « T4 2026 » circule dans un article, non confirmée.
- Aucune mesure WASM sur M2 (les chiffres de l'auteur datent de Chrome 108 sur une autre machine).

---

## 4. Front end : framework, rendu des grilles, clavier, i18n, PWA, partage de types

### Takeaway
SPA statique en **Svelte 5 + SvelteKit 3 (adapter-static)** servie par axum, types générés depuis Rust avec **ts-rs 12** ; grille 13×13 en DOM/CSS grid, canvas réservé aux vues à 1 326 combos. React 19 + Vite 8 est l'alternative sûre si le développeur connaît déjà React ; Solid 2.0 est trop récent (stable depuis deux semaines). SvelteKit 3 n'a que deux mois : figer les versions.

### Cited Findings
- **SvelteKit 3** : stable le 1ᵉʳ octobre 2026 (changelog Netlify du 2 octobre : « SvelteKit 3 is out today ») ; exige Vite 8, Svelte ≥ 5.57.1, Node ≥ 22.17, TypeScript 6 ; configuration déplacée dans la config Vite ; migration par `npx sv migrate sveltekit-3` — [Netlify changelog](https://www.netlify.com/changelog/2026-10-01-sveltekit-3/), [billet RC svelte.dev](https://svelte.dev/blog/sveltekit-3-release-candidate), [InfoQ](https://infoq.com/news/2026/09/sveltekit-3-vite)
- Remote functions SvelteKit : expérimentales depuis 2.27, promues dans la v3 aux côtés des `load` — [docs remote functions](https://svelte.dev/docs/kit/remote-functions) (statut exact en v3 stable : sources secondaires contradictoires)
- **Vite 8** : stable le 12 mars 2026 avec Rolldown comme bundler unique ; Vite 8.1 le 23 juin 2026 — [annonce Vite 8](https://vite.dev/blog/announcing-vite8), [Vite 8.1](https://vite.dev/blog/announcing-vite8-1)
- **Solid 2.0** : stable en novembre 2026 (16 novembre selon une source), après une bêta en mars et 23 release candidates ; l'asynchrone est intégré au graphe réactif — [AlternativeTo](https://alternativeto.net/news/2026/11/solid-2-0-reaches-stable-after-five-years-rebuilding-async-into-its-reactive-core/), [InfoQ bêta](https://www.infoq.com/news/2026/05/solidjs-2-async/)
- **ts-rs 12.0.1** : macro derive, export des `.ts` pendant `cargo test`, compatibilité serde optionnelle ; par défaut les entiers 64/128 bits deviennent `bigint` (configurable) — [docs.rs ts-rs](https://docs.rs/crate/ts-rs/latest)
- **Specta** : export TypeScript marqué stable (`specta-typescript` encore en 0.0.x), `specta_openapi` partiel — [specta-rs/specta](https://github.com/specta-rs/specta)
- **Paraglide JS** (v2.21.0 citée) : i18n par compilation, fonctions de message typées et tree-shakables, plugin Vite agnostique du framework (l'ancien adaptateur SvelteKit est déprécié) — [opral/paraglide-js](https://github.com/opral/paraglide-js)
- **vite-plugin-pwa 1.3.0** : ajoute le support de Vite 8 en peer dependency ; hors-ligne via Workbox — [release 1.3.0](https://newreleases.io/project/npm/vite-plugin-pwa/release/1.3.0), [issue #923](https://github.com/vite-pwa/vite-plugin-pwa/issues/923)
- Le front de wasm-postflop (TypeScript, Tailwind, webpack d'après les fichiers du dépôt) est sous AGPL-3.0 et réutilisable comme référence d'UI de solveur — [wasm-postflop](https://github.com/b-inary/wasm-postflop)

### Inferences
- **Pourquoi une SPA statique** : l'app est privée, mono-utilisateur, derrière Tailscale ; ni SEO ni SSR. `adapter-static` produit des fichiers que le binaire axum sert lui-même (embarqués avec `rust-embed` ou un dossier monté) ⇒ **pas de process Node sur le VPS**. Les remote functions SvelteKit (qui supposent un serveur Node) sont donc hors sujet.
- **Svelte vs React vs Solid pour ce projet** : interface dense, mises à jour fines (survol d'une case ⇒ détail de la main, navigation clavier dans l'arbre) : les trois conviennent. Svelte 5 (runes) donne le moins de code pour ce type d'UI ; React 19 a l'écosystème et la meilleure assistance par LLM ; Solid 2.0 vient de sortir, écosystème en transition. Critère décisif réel : **l'habitude du développeur** (à trancher ; défaut recommandé : Svelte 5 + SvelteKit 3 statique, versions figées dans le lockfile).
- **Rendu** : la grille 13×13 = 169 cellules ⇒ DOM + CSS grid, chaque cellule avec un `linear-gradient` proportionnel aux fréquences d'action (lisible, accessible, stylable, navigable au clavier). Canvas 2D seulement pour : matrice par combo (1 326), heatmaps EV, courbes d'equity, miniatures de nombreuses grilles (liste de spots). SVG pour les graphiques de bilan de session (peu de points).
- **Clavier** : un gestionnaire central maison (table `touche → commande`, contexte par écran, mode saisie façon vim) suffit et évite une dépendance ; `tinykeys` est une option minuscule si l'on veut des séquences (non vérifié en 2026).
- **i18n** : interface uniquement en français ⇒ ne pas installer de framework i18n en V1 ; centraliser les libellés dans un module `messages.fr.ts` typé pour pouvoir brancher Paraglide plus tard. Formatage des nombres avec `Intl.NumberFormat('fr-FR')`.
- **PWA hors-ligne** : faible priorité (mobile occasionnel). Le service worker exige HTTPS, fourni par `tailscale serve`. Portée raisonnable : précacher le shell + les charts préflop consultés ; pas de solve hors-ligne.
- **Partage de types** : `#[derive(TS)]` sur les structs de l'API (spot, action, solution, job) ⇒ génération dans `web/src/lib/api-types/` par `cargo test`, vérifiée en CI (diff git vide). Mettre `#[ts(type = "number")]` sur les u64 qui tiennent dans 2⁵³ (jetons, ids). OpenAPI (utoipa) rejeté : un seul client, généré par nous.

### Gaps
- Version courante de React (19.x) et de `@vite-pwa/sveltekit` (compatibilité Vite 8) non vérifiées.
- Statut « expérimental ou non » des remote functions dans SvelteKit 3 stable : sources secondaires contradictoires (sans incidence si SPA statique).
- Pas de benchmark récent (js-framework-benchmark) retrouvé pour départager Svelte 5 / Solid 2 / React 19.
- Bibliothèques de raccourcis clavier (tinykeys, hotkeys-js) : versions et maintenance 2026 non vérifiées.

---

## 5. Base de données : SQLite + Litestream vs PostgreSQL ; schéma ; fichiers vs blobs ; DuckDB

### Takeaway
**SQLite en mode WAL**, un seul fichier possédé par le serveur axum, répliqué en continu par **Litestream 0.5.18** ; les solutions sont des **fichiers adressés par contenu** référencés par la base ; PostgreSQL et un DuckDB résident sont rejetés (un utilisateur, quelques milliers de mains).

### Cited Findings
- Litestream : dernière version **v0.5.18 (3 novembre 2026)** ; précédentes v0.5.17 (31 août 2026) et v0.5.16 (5 août 2026) ; le changelog mentionne les réplicas S3, GCS, Azure Blob, SFTP, NATS et WebDAV ; la v0.5.18 expose les résultats de validation de réplica en métriques — [releases Litestream](https://github.com/benbjohnson/litestream/releases)
- Litestream 0.5 ne peut pas restaurer depuis les anciens segments WAL 0.3.x (rupture de format) — [Fly.io, Litestream v0.5.0](https://fly.io/blog/litestream-v050-is-here/)
- Litestream VFS : accès lecture seule à une base répliquée directement depuis le stockage objet (pages à la demande) — utile pour consulter la base depuis un autre poste sans restauration — [doc VFS](https://litestream.io/reference/vfs/)
- BLOBs : « For BLOBs smaller than 100KB, reads are faster when the BLOBs are stored directly in the database file. For BLOBs larger than 100KB, reads from a separate file are faster » (mesures anciennes, à revalider sur le matériel cible) — [sqlite.org, Internal vs External BLOBs](https://www.sqlite.org/intern-v-extern-blob.html)
- postflop-solver sérialise un arbre résolu via `save_data_to_file` (bincode ; compression zstd niveau 1–22 avec la feature `zstd`) et peut tronquer à la sauvegarde avec `set_target_storage_mode(BoardState::Turn)` (dans l'exemple : ~11,50 Mo → ~0,79 Mo en abandonnant la river) — [examples/file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)
- DuckDB : série 1.5 (1.5.0 le 9 mars 2026 ; 1.5.6 le 28 septembre 2026) ; Wikipedia indique une 2.0.1 au 20 novembre 2026 (non confirmé sur duckdb.org) — [DuckDB 1.5.6](https://duckdb.org/2026/09/28/announcing-duckdb-156), [Wikipedia DuckDB](https://en.wikipedia.org/wiki/DuckDB)

### Inferences
- **PostgreSQL rejeté** : un démon de plus (RAM, mises à jour, sauvegardes `pg_dump`) pour une charge de quelques écritures par minute au maximum ; ne se justifierait que pour une file de jobs « Postgres-native », que l'on n'adopte pas (section 6).
- **Réglages SQLite** : `journal_mode=WAL`, `synchronous=NORMAL`, `busy_timeout=5000`, `foreign_keys=ON` ; un pool d'une seule connexion en écriture (les revendications de jobs en `BEGIN IMMEDIATE`). Litestream exige le WAL et doit être le seul à faire les checkpoints (non revérifié : [sqlite.org/wal.html](https://www.sqlite.org/wal.html), [litestream.io](https://litestream.io/)).
- **Esquisse de schéma** (noms indicatifs) :

```sql
sessions(id, played_at, label, format, blinds_schedule_json, notes)
hands(id, session_id, seq, n_players, hero_seat, button_seat, sb_chips, bb_chips,
      stacks_json, hero_cards, board, actions_json, notation_src TEXT, created_at)
decisions(id, hand_id, street, action_idx, node_key, hero_action, hero_size_bb,
          best_action, ev_loss_bb, grade, solution_id, quality CHECK(quality IN('approx','exact')),
          approx_distance, engine_version, computed_at)       -- recalculable : cache d'analyse
solutions(id, key_hash UNIQUE, kind, engine_version, tree_config_json, spot_json,
          path, bytes, sha256, exploitability_pct_pot, iterations, solve_seconds,
          worker_id, created_at)                              -- un fichier par ligne
jobs(id, key_hash UNIQUE, kind, priority, spec_json, min_ram_mb, needs_tags,
     state, attempts, lease_owner, lease_expires_at, heartbeat_at, progress_json,
     result_solution_id, error, created_at, updated_at)
workers(id, name, token_hash, caps_json, engine_version, last_seen_at, state)
profiles(id, name, sliders_json, notes)                       -- profils d'adversaires
quiz_attempts(id, spot_key, answered_action, ev_loss_bb, grade, answered_at)
settings(key PRIMARY KEY, value_json)
```

- **Mains saisies = source de vérité** : conserver la notation textuelle d'origine (`notation_src`) en plus de la forme structurée ; `decisions` est un cache recalculable quand le moteur ou la bibliothèque évolue (d'où `engine_version` et `quality` par ligne).
- **Fichiers vs blobs** : charts préflop (quelques Ko) ⇒ possible en BLOB dans SQLite ; solutions postflop (centaines de Ko à dizaines de Mo) ⇒ fichiers `library/ab/cd/<sha256>.sol`, immuables, la base ne garde que chemin + hash + métadonnées. Avantages : la base reste petite (Litestream rapide, restauration en secondes), la bibliothèque se synchronise par simple `rsync`/`rclone`, et l'intégrité se vérifie par hash.
- **Clé de cache** : `key_hash = SHA-256(engine_version ‖ tree_config canonique ‖ ranges canoniques ‖ board canonique sous isomorphisme de couleurs ‖ stacks/pot)` en JSON canonique (clés triées, flottants formatés). C'est aussi la clé d'idempotence des jobs.
- **DuckDB** : inutile en V1 (SQLite agrège sans peine quelques dizaines de milliers de décisions). En V2, l'utiliser **à la demande** depuis le poste de dev (lecture du fichier SQLite restauré ou via l'extension SQLite) pour les bilans exploratoires ; jamais comme service résident sur le VPS.

### Gaps
- Empreinte mémoire du process Litestream 0.5.x au repos non trouvée (à mesurer ; plafonnée par cgroup dans le plan ci-dessous).
- Version DuckDB 2.0.x à confirmer sur duckdb.org.
- La taille réelle d'une solution flop dans un format de service quantifié relève du chercheur « plan de pré-calcul ».

---

## 6. File de jobs pour ouvriers intermittents (Mac qui dort, PC rarement allumé, VM cloud)

### Takeaway
Une **table `jobs` dans SQLite + API HTTP en long-polling tirée par les ouvriers**, avec leases, heartbeats, résultats idempotents adressés par hash : ~200–300 lignes, zéro service supplémentaire. Tout le reste (Redis, NATS, Temporal, Hatchet, files Postgres) est surdimensionné pour un utilisateur et trois ouvriers. Le réveil à distance (Wake-on-LAN) via Tailscale n'est pas possible sans relais sur le LAN : accepter l'intermittence.

### Cited Findings
- Reprise après interruption : postflop-solver sait sauvegarder/charger un arbre **résolu** (`save_data_to_file` / `load_data_from_file`) ; l'exemple officiel ne montre **pas** de reprise d'un solve en cours après rechargement — [examples/file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)
- Boucle manuelle disponible pour le suivi de progression : `solve_step(&game, i)` + `compute_exploitability(&game)` toutes les N itérations, puis `finalize` — [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs)
- Hatchet auto-hébergé : moteur + PostgreSQL (RabbitMQ optionnel grâce à un mode Postgres-only) ; un guide de déploiement tiers donne un minimum de 2 vCPU et 2 Go de RAM au total — [docs Hatchet self-hosting](https://docs.hatchet.run/self-hosting), [mode Postgres-only](https://hatchet.run/launch-week-01/pg-only-mode), [guide Railway (tiers)](https://railway.com/deploy/hatchet-lite)
- Files adossées à Postgres : pgmq = primitives de file (send/read/archive) sur lesquelles on écrit sa propre sémantique d'ouvrier ; River = Go + Postgres, la plus complète — [comparatif pistack, 3 nov. 2026 (blog)](https://www.pistack.xyz/posts/2026-11-03-postgres-job-queues-graphile-worker-pgmq-river-pgqueuer/)
- macOS, `caffeinate` : `-i` « prevent the system from idle sleeping » ; `-s` « prevent the system from sleeping. This assertion is valid only when system is running on AC power » ; `-w pid` attend la fin d'un process ; utilisable en préfixe d'une commande — [ss64 caffeinate](https://ss64.com/mac/caffeinate.html)
- `caffeinate` empêche la mise en veille mais **ne réveille pas** la machine ; `pmset` peut planifier des réveils ; des utilisateurs signalent des réveils planifiés peu fiables sur macOS récents et des « dark wakes » pour les jobs `StartCalendarInterval` (anecdotique) — [Wikipedia pmset](https://en.wikipedia.org/wiki/Pmset), [Apple Developer Forums](https://developer.apple.com/forums/thread/815034), [Apple Community](https://discussions.apple.com/thread/254622716)
- Wake-on-LAN et Tailscale : le paquet magique est de couche 2 (adresse MAC) alors que Tailscale opère en couche 3 ; la solution documentée par Tailscale est un **relais toujours allumé sur le même LAN** (ex. Raspberry Pi + UpSnap en `network_mode: host`) joint par le tailnet — [blog Tailscale, WoL + UpSnap](https://tailscale.com/blog/wake-on-lan-tailscale-upsnap)
- Clés d'authentification Tailscale pour ouvriers : one-off ou réutilisables, expiration 1 à 90 jours (90 par défaut), options éphémère / pré-approuvée / taguée ; « Key expiry for tagged devices is disabled by default » ; alternative : client OAuth — [Tailscale auth keys](https://tailscale.com/kb/1085/auth-keys)
- Les en-têtes d'identité de `tailscale serve` ne sont **pas** renseignés pour le trafic venant d'appareils tagués — [Tailscale Serve](https://tailscale.com/kb/1312/serve)

### Inferences
- **Conception (pull, leases, idempotence)** :
  - `POST /api/worker/claim` `{worker_id, caps:{ram_mb, threads, arch, tags:["gpu","live"], engine_version}}` : long-poll ≤ 30 s. Le serveur fait, en `BEGIN IMMEDIATE` : sélectionner le job `queued` (ou `leased` expiré) compatible (`min_ram_mb ≤ ram_mb`, tags requis ⊆ tags, même `engine_version`), `ORDER BY priority, created_at LIMIT 1` ; le passer `leased` avec `lease_expires_at = now + 120 s`, `attempts += 1`.
  - `POST /api/worker/heartbeat` toutes les 30 s `{job_id, progress:{iter, exploitability}}` ⇒ prolonge le lease ; la réponse peut contenir `{"yield": true}` (préemption) ou `{"cancel": true}`.
  - `PUT /api/worker/result/{job_id}` : upload en streaming du fichier + en-tête `X-Content-SHA256` ; le serveur écrit dans un fichier temporaire, vérifie le hash, `rename` atomique vers `library/…/<sha>.sol`, insère `solutions`, passe le job `done`. Rejouer la requête est sans effet (clé `key_hash` unique ; premier arrivé gagne).
  - Un Mac qui s'endort cesse d'envoyer des heartbeats ⇒ le lease expire ⇒ le job redevient disponible. Après N tentatives (ex. 5) : `failed` + erreur visible dans le tableau de bord.
- **Classes de priorité** : 0 = interactif (spot que l'utilisateur regarde), 1 = raffinement des mains d'une session en cours d'analyse, 2 = pré-calcul de bibliothèque. Préemption simple : si un job de priorité 0 attend depuis > 10 s et qu'un ouvrier capable exécute un job de priorité 2, son prochain heartbeat reçoit `yield` ; il abandonne (ou termine s'il reste < 1 min) et reprend le job interactif.
- **Capacités** : `ram_mb` (Mac : 5 000 utilisables sur 8 Go ; PC : ~12 000 ; Oracle ARM : ~20 000 ; VPS live : ≤ 900), `threads`, `tags` (`gpu` pour le PC, `live` pour le conteneur du VPS, `night-only`), fenêtres horaires déclarées côté ouvrier (le Mac ne réclame des jobs de priorité 2 que la nuit et sur secteur).
- **Checkpoint/reprise** : pour le postflop HU, dimensionner les jobs pour qu'un redémarrage à zéro soit acceptable (un flop = un job ; minutes à dizaines de minutes) plutôt que d'implémenter la reprise dans le fork. Pour le code maison (MCCFR préflop / 3-handed, runs de plusieurs heures), prévoir **dès la conception** un checkpoint périodique (regrets + stratégie cumulée + itération + graine RNG, écrit en `tmp` + `rename`), déposé localement et optionnellement téléversé pour qu'un autre ouvrier reprenne.
- **Reproductibilité** : `engine_version` = hash git + features Cargo + mode de compression (f32 / i16) ; refuser à la revendication tout ouvrier dont la version diffère de celle du job. Ne pas comparer deux résultats octet par octet (la parallélisation rayon peut changer l'ordre des sommes flottantes — hypothèse à tester) : comparer exploitabilité et EV à la racine.
- **Authentification des ouvriers** : jeton porteur par ouvrier (table `workers.token_hash`), en plus de l'appartenance au tailnet ; les en-têtes d'identité Tailscale ne servent que pour le navigateur de l'utilisateur, puisque la VM cloud sera taguée (`tag:worker`) et n'en reçoit pas.
- **macOS** : `~/Library/LaunchAgents/…worker.plist` (`RunAtLoad`, `KeepAlive`) lançant le worker ; le worker exécute chaque job sous `caffeinate -i -s` (ou `caffeinate -w <pid>`), vérifie `pmset -g batt` et refuse les jobs longs sur batterie ; limiter à 4 threads (cœurs P) pour contenir température et bruit la nuit ; capot ouvert ou Mac branché sur écran externe (capot fermé = veille, comportement à vérifier). Référence launchd : [Apple, Creating Launch Daemons and Agents](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html) (non revérifié).
- **PC (16 Go, RTX 2080)** : binaire natif Windows (`x86_64-pc-windows-msvc`) lancé par le Planificateur de tâches à l'ouverture de session = le plus simple ; WSL2 ajoute une VM dont la mémoire est plafonnée par défaut à une fraction de la RAM hôte ([doc .wslconfig](https://learn.microsoft.com/en-us/windows/wsl/wsl-config), non revérifié) — à éviter pour un solveur limité par la RAM. Si le PC est sous Linux : unité systemd utilisateur.
- **VM cloud** : unité systemd, nœud Tailscale **tagué et persistant** (état conservé) plutôt qu'éphémère — voir la remarque sur les minutes éphémères du plan gratuit en section 7.
- **Options rejetées (une ligne chacune)** : *Redis + RQ/Celery/Dramatiq/BullMQ* : un broker résident de plus, et l'upload des résultats reste à écrire ; *NATS JetStream* : un serveur et un modèle de plus pour quelques jobs par heure ; *Temporal* : cluster multi-services, hors de proportion ; *Hatchet* : moteur + Postgres, ~2 Go recommandés, soit tout le budget du VPS ; *pgmq / River / Procrastinate / Graphile Worker* : imposent PostgreSQL et des ouvriers connectés directement à la base ; *dossier partagé + rsync/Syncthing* : ni lease, ni priorité, ni préemption (acceptable uniquement pour amorcer le pré-calcul en masse : une liste de specs en fichiers, un dossier de résultats).

### Gaps
- **Reprise d'un solve postflop-solver après `load_data_from_file`** : non démontrée par les exemples ; à vérifier dans `file.rs`/`solver.rs` (les regrets sont-ils sérialisés avant `finalize` ?) avant de promettre du checkpointing postflop.
- Comportement du MacBook M2 capot fermé sur secteur sans écran externe, et fiabilité de `pmset repeat wake` sur la version de macOS installée : non sourcés de façon fiable ; à tester sur la machine.
- Empreintes mémoire de Redis, NATS, Temporal non recherchées (rejetés sur la complexité, pas sur des chiffres).
- Déterminisme bit à bit de postflop-solver en multithread : non vérifié.
- Usage CFR de la RTX 2080 : relève d'un autre chercheur ; ici simple tag de capacité.

---

## 7. Exposition uniquement via Tailscale

### Takeaway
Patron recommandé par Tailscale lui-même et le plus économe : **tailscaled au niveau de l'hôte** (déjà installé) + conteneur publié sur **`127.0.0.1` uniquement** + `tailscale serve` pour le HTTPS `*.ts.net` et les en-têtes d'identité, ce qui dispense de tout système de mot de passe. Le piège principal est Docker, qui contourne UFW pour tout port publié sur `0.0.0.0`.

### Cited Findings
- `tailscale serve` route le trafic des autres appareils du tailnet vers un service local (`tailscale serve 3000` ⇒ proxy vers `http://127.0.0.1:3000`) ; HTTPS doit être activé sur le tailnet (activation proposée automatiquement) ; Serve = tailnet uniquement, Funnel = public — [Tailscale Serve](https://tailscale.com/kb/1312/serve)
- En-têtes d'identité ajoutés par Serve : `Tailscale-User-Login`, `Tailscale-User-Name`, `Tailscale-User-Profile-Pic` ; **non renseignés pour le trafic venant d'appareils tagués** ; absents du trafic Funnel ; le backend doit n'écouter que sur localhost, sinon un client joignant le service en direct pourrait forger ces en-têtes — [Tailscale Serve](https://tailscale.com/kb/1312/serve)
- Guide officiel « Host a private web server with Docker » : Docker ≥ 28.0.0 ; publier sur la boucle locale (`-p 127.0.0.1:8080:80`) car `-p 8080:80` écoute sur toutes les interfaces et les règles Docker contournent `ufw` ; puis `tailscale serve --bg 8080` (« Serve handles HTTPS using a certificate for your device's MagicDNS name and proxies requests to the local port ») ; accès par `https://<machine>.<tailnet>.ts.net` ; restriction optionnelle par *grant* sur le port TCP 443 d'un tag (« Grants and ACLs are additive ») — [Tailscale, host private server with Docker](https://tailscale.com/docs/solutions/host-private-server-docker)
- Docker : par défaut les ports publiés écoutent sur toutes les adresses (`0.0.0.0` et `[::]`) ; « Publishing container ports is insecure by default » ; avec `127.0.0.1`, « only the Docker host can access the published container port » ; avant la 28.0.0, des hôtes du même segment L2 pouvaient atteindre les ports publiés sur localhost — [Docker port publishing](https://docs.docker.com/engine/network/port-publishing/)
- « Docker and ufw use firewall rules in ways that make them incompatible with each other » ; les paquets sont routés avant l'application des règles ufw — [Docker packet filtering and firewalls](https://docs.docker.com/engine/network/packet-filtering-firewalls/)
- Certificats HTTPS : émis par Let's Encrypt pour le nom MagicDNS ; validité 90 jours ; **les noms de machines sont publiés dans le registre public Certificate Transparency** (« Do not enable the HTTPS feature if any of your machine names contain sensitive information ») ; MagicDNS requis ; les certificats obtenus à la main par `tailscale cert` sont à renouveler soi-même — [Tailscale, enabling HTTPS](https://tailscale.com/kb/1153/enabling-https)
- Image Docker `tailscale/tailscale` (patron sidecar) : `TS_AUTHKEY` (clé ou secret OAuth ; les secrets OAuth créent des nœuds éphémères par défaut et exigent un tag), `TS_STATE_DIR` (doit persister, sinon nouveau nœud à chaque redémarrage), `TS_USERSPACE` (« Enabled by default » ; le mode noyau exige `/dev/net/tun` et `cap_add`), `TS_SERVE_CONFIG` (« Accepts a JSON file to programmatically configure Tailscale Serve and Tailscale Funnel functionality »), `TS_ENABLE_HEALTH_CHECK` (`/healthz`, ≥ 1.78) — [Tailscale Docker params](https://tailscale.com/docs/features/containers/docker/docker-params)
- Plan gratuit **Personal** (page tarifs lue le 30/11/2026) : jusqu'à 6 utilisateurs, appareils utilisateur illimités, 50 ressources taguées incluses, **1 000 minutes par mois de ressources éphémères**, Tailscale SSH basique sur 5 hôtes, 3 groupes d'ACL — [Tailscale pricing](https://tailscale.com/pricing)
- Clés d'auth : expiration maximale 90 jours ; expiration de clé désactivée par défaut pour les appareils tagués — [Tailscale auth keys](https://tailscale.com/kb/1085/auth-keys)

### Inferences
- **Disposition recommandée** : `app` écoute dans son conteneur, publié en `127.0.0.1:8080` ; sur l'hôte, `tailscale serve --bg 8080`. Zéro RAM supplémentaire (tailscaled tourne déjà), certificat et renouvellement gérés par Serve. Le sidecar (`network_mode: service:tailscale` + `TS_SERVE_CONFIG`) n'a d'intérêt que pour donner à l'app son propre nom d'hôte (`poker.<tailnet>.ts.net`) ou la rendre portable ; il coûte un second tailscaled et consomme une ressource taguée — rejeté par défaut.
- **Authentification sans mot de passe** : middleware axum qui exige `Tailscale-User-Login == <login de l'utilisateur>` sur les routes navigateur ; routes `/api/worker/*` protégées par jeton porteur (les nœuds tagués n'ont pas d'en-tête d'identité). Comme le conteneur n'est joignable que via la boucle locale de l'hôte, les en-têtes ne sont pas falsifiables depuis le réseau.
- **Politique tailnet (grants)** : taguer le VPS `tag:poker-server`, les VM cloud `tag:worker` ; autoriser `autogroup:member → tag:poker-server:443` et `tag:worker → tag:poker-server:443` uniquement ; aucun accès entrant vers les ouvriers. Ne pas accorder l'attribut `funnel` ; vérifier `tailscale serve status` et `tailscale funnel status`.
- **Nom de machine** : le nom du VPS apparaîtra dans les journaux Certificate Transparency ⇒ choisir un nom neutre (pas « poker-solver-elie »).
- **Vérifier l'absence d'exposition publique** : (1) `ss -tlnp` sur le VPS : aucun port de l'app sur `0.0.0.0`/`[::]` ; (2) `docker ps` : toutes les publications en `127.0.0.1:` ; (3) scan depuis l'extérieur du tailnet (téléphone en 4G, Tailscale coupé : `curl`/`nmap` sur l'IP publique du VPS) ; (4) test que `https://<vps>.<tailnet>.ts.net` ne répond pas hors tailnet ; (5) répéter après chaque modification du compose.
- **Ouvriers cloud** : préférer un nœud tagué persistant (clé one-off taguée, état conservé sur disque) à un nœud éphémère : sur le plan gratuit les ressources éphémères semblent comptées en minutes (1 000 min ≈ 16,7 h/mois), insuffisant pour une VM de calcul qui tourne des jours — lecture de la page tarifs à confirmer.

### Gaps
- **Conflit de port 443 avec le site perso** : si un serveur web de l'hôte écoute déjà sur `0.0.0.0:443`, `tailscale serve` sur 443 fonctionne-t-il (interception par tailscaled sur l'IP 100.x) ou faut-il un autre port (`--https=8443`) ? Non vérifié ; à tester en premier lors du déploiement.
- Limites du plan Personal : les chiffres lus (6 utilisateurs, appareils illimités) diffèrent de ce que citent des documents plus anciens ; je n'ai pas pu confirmer ligne à ligne quelles fonctions (Serve, HTTPS, grants) sont incluses, la page ne les listant pas explicitement pour ce plan. Sémantique exacte des « 1 000 minutes de ressources éphémères » non confirmée.
- Renouvellement automatique des certificats par `tailscale serve` : la page HTTPS ne nomme pas Serve explicitement (elle dit que le renouvellement est automatique quand le certificat n'est pas installé manuellement).
- « Tailscale Services » (publication de services nommés, mentionnée à partir de la 1.96) : non étudié ; pourrait donner un nom stable indépendant de l'hôte.
- Version courante du client Tailscale et pare-feu réseau OVH (couche supplémentaire) : non vérifiés.

---

## 8. Docker sur le VPS : compose, budgets mémoire, swap/zram, build de l'image, CI, AGPL

### Takeaway
Trois conteneurs seulement (`app`, `solver-live`, `litestream`), chacun avec une limite mémoire dure, pour un plafond total d'environ 1,3 Go sur les 2,3 Go libres ; image glibc multi-étapes compilée **ailleurs que sur le VPS** avec `target-cpu=haswell` ; les ouvriers compilent en natif sur leur propre machine. L'AGPL n'impose rien pour un déploiement privé mono-utilisateur ; l'obligation du §13 n'apparaît que si d'autres personnes utilisent l'app à distance.

### Cited Findings
- Limites Docker : `--memory` = limite dure ; `--memory-swap` égal à `--memory` ⇒ pas de swap pour le conteneur ; `--memory-reservation` = limite souple ; `--cpus="1.5"` plafonne le CPU ; en cas d'OOM le noyau tue les process du conteneur — [Docker resource constraints](https://docs.docker.com/engine/containers/resource_constraints/)
- musl : l'allocateur par défaut de musl provoque une forte contention en multithread pour les binaires Rust (un article mesure un facteur 7 de ralentissement) ; remède : allocateur global `mimalloc` ou `jemalloc` sous `cfg(target_env = "musl")` — [engineered.at](https://engineered.at/articles/default-musl-allocator-considered-harmful-to-performance), [Tweag](https://www.tweag.io/blog/2023-08-10-rust-static-link-with-mimalloc)
- postflop-solver : feature `custom-alloc` (allocateur maison) **nightly uniquement**, désactivée par défaut ; `rayon` et `bincode` activées par défaut ; `zstd` optionnelle — [README postflop-solver](https://github.com/b-inary/postflop-solver)
- GitHub Actions : runners standard hébergés **gratuits pour les dépôts publics** ; dépôts privés : crédit inclus de 12 USD/mois (Free) ou 18 USD/mois (Pro), exprimé en montant et non en minutes ; tarifs par minute : Linux x64 2 cœurs 0,006 USD, Linux arm64 2 cœurs 0,005 USD, Windows 0,010 USD, macOS 0,062 USD ; stockage d'artefacts 500 Mo (Free) — [GitHub Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)
- AGPL-3.0 §13 : si vous **modifiez** le programme, « your modified version must prominently offer all users interacting with it remotely through a computer network » la possibilité de recevoir le code source correspondant — [texte AGPL-3.0 (SPDX)](https://spdx.org/licenses/AGPL-3.0-or-later.html), [gnu.org](https://www.gnu.org/licenses/agpl-3.0.en.html)
- AGPL-3.0 §2 : « You may make, run and propagate covered works that you do not convey, without conditions… » ; §0 : « To "convey" a work means any kind of propagation that enables other parties to make or receive copies » — [texte AGPL-3.0 (SPDX)](https://spdx.org/licenses/AGPL-3.0-or-later.html)
- postflop-solver et wasm-postflop sont sous AGPL-3.0 (copyright Wataru Inariba, 2022) ; TexasSolver aussi (avec une FAQ qui renvoie les usages commerciaux/intégrations vers une licence commerciale) — [postflop-solver](https://github.com/b-inary/postflop-solver), [wasm-postflop](https://github.com/b-inary/wasm-postflop), [TexasSolver](https://github.com/bupticybee/TexasSolver)

### Inferences
- **Budget mémoire proposé** (plafonds de conception, à ajuster après mesure ; 3,7 Go au total, ~2,3 Go libres) :

| Conteneur | Rôle | `mem_limit` | `memswap_limit` | CPU | Remarques |
|---|---|---|---|---|---|
| `app` | axum : API, front statique, SSE, file de jobs, lecture mmap de la bibliothèque | 256 Mo | 256 Mo | 1.0 | RSS attendu bien inférieur ; le page cache des fichiers mmap est récupérable |
| `solver-live` | binaire `worker` avec tag `live` (river, turn court, push/fold) | 768 Mo à 1 Go | = limite | 1.5 | contrôle d'admission par `memory_usage()` ; `restart: unless-stopped` ; peut être arrêté sans impact sur l'app |
| `litestream` | réplication continue du fichier SQLite | 128 Mo | 128 Mo | 0.25 | ou lancé en wrapper dans `app` pour économiser un conteneur |
| **Total plafonné** | | **≈ 1,15–1,4 Go** | | | laisse ≥ 0,9 Go pour le site perso, le conteneur existant et le cache disque |

- **Compose** : réseau interne unique ; seule `app` publie un port, en `127.0.0.1:8080:8080` ; volumes : `./data/db` (SQLite), `./data/library` (lecture seule pour `app`, écriture via un dossier `incoming/` puis `rename`), journaux en `json-file` avec `max-size: 10m, max-file: 3` ; `healthcheck` sur `/healthz` ; `init: true`.
- **Swap/zram** : sur 3,7 Go, garder un petit swap disque (1–2 Go) ou zram comme amortisseur pour les services non critiques, mais **jamais** pour le solveur (limite = swap limite ⇒ il est tué proprement plutôt que de s'effondrer). zram (bloc RAM compressé, [doc noyau](https://docs.kernel.org/admin-guide/blockdev/zram.html), non revérifié) aide peu un CFR dont les tableaux se compressent mal — hypothèse non mesurée.
- **Image** : multi-étapes `rust:1.100-slim` → `debian:13-slim` (glibc). Rester en **glibc** pour éviter le problème d'allocateur musl ; si l'on veut un binaire statique musl, imposer `mimalloc` comme allocateur global. Flags : `RUSTFLAGS="-C target-cpu=haswell"` pour le binaire du VPS (AVX2, FMA, BMI2 ; [doc rustc target-cpu](https://doc.rust-lang.org/rustc/codegen-options/index.html#target-cpu), non revérifié), profil release avec `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`. **Vérifier d'abord `grep -o 'avx2\|fma\|bmi2' /proc/cpuinfo` sur le VPS** : un vCPU « Haswell » virtualisé peut masquer des jeux d'instructions.
- **Ne pas compiler sur le VPS** : 2 vCPU et ~2 Go libres ne conviennent pas à un build release avec LTO, et l'image de build pèse plusieurs Go sur 25 Go de disque. Construire l'image linux/amd64 en CI (ou par cross-compilation depuis le Mac avec `cargo-zigbuild`), la pousser dans un registre privé (GHCR) ou la transférer par `docker save | ssh vps docker load` via Tailscale.
- **Trois cibles** : (1) `x86_64-unknown-linux-gnu` + `target-cpu=haswell` (VPS, image Docker) ; (2) `aarch64-apple-darwin` : `cargo build --release` **sur le Mac** avec `target-cpu=native` ; (3) `aarch64-unknown-linux-gnu` : build **sur la VM ARM** elle-même (4 cœurs / 24 Go suffisent) avec `target-cpu=native` ; (4) éventuel `x86_64-pc-windows-msvc` construit sur le PC. Pour un seul développeur, « rustup + git pull + cargo build » sur chaque ouvrier est plus simple qu'une matrice de CI ; la CI ne sert alors qu'aux tests et à l'image du VPS.
- **CI** : dépôt public ⇒ gratuit. Dépôt privé ⇒ 12 USD/mois de crédit ≈ 2 000 min Linux x64 (calcul : 12 / 0,006) ; éviter les runners macOS (≈ 190 min pour le même crédit). Les tests longs de validation (section 11) tournent en local ou la nuit sur un ouvrier, pas en CI.
- **AGPL en pratique** : usage personnel, aucun tiers n'interagit avec l'app, aucune copie n'est transmise ⇒ §2 s'applique (« sans conditions »), §13 sans objet puisque le seul utilisateur distant est le titulaire lui-même. L'obligation naît si l'on ouvre l'accès à des amis (partage de nœud Tailscale, comptes invités) : il faudra alors leur offrir le source de la version modifiée. Parade triviale à prévoir dès maintenant : dépôt git propre, licence AGPL-3.0 sur l'ensemble (moteur dérivé + éventuel front dérivé de wasm-postflop), et un lien « Source » dans le pied de page pointant vers une archive du commit déployé. (Lecture d'ingénieur, pas un avis juridique.)

- **Récapitulatif de la stack recommandée (versions fin novembre 2026)** — recommandations appuyées sur les constats sourcés des sections 1 à 10 :


| Couche | Hypothèse de départ | Verdict | Choix recommandé (version) | Source de version |
|---|---|---|---|---|
| Moteur | Rust, base postflop-solver | **Confirmé** | fork de `postflop_solver` 0.1.0 (AGPL-3.0, suspendu depuis oct. 2023) + code maison préflop/3-handed ; Rust stable 1.100 (nightly seulement si `custom-alloc` ou WASM threads) | [README](https://github.com/b-inary/postflop-solver), [Phoronix](https://phoronix.com/news/Rust-1.100-Released) |
| Orchestration | Python | **Remplacé** | Rust : file de jobs dans le serveur + binaire `worker` | section 1 et 6 |
| Python | pipelines | **Réduit** à l'outillage hors production | Python ≥ 3.11 ; pokerkit 0.7.8 ; OpenSpiel ; PyO3 0.30.0 + maturin 1.16.0 seulement si besoin de bindings | [PyPI pokerkit](https://pypi.org/project/pokerkit/), [PyO3 changelog](https://pyo3.rs/main/changelog) |
| Backend | non précisé | — | axum 0.8.9, tokio, sqlx 0.9.0, SSE | [docs.rs axum](https://docs.rs/crate/axum/latest), [sqlx 0.9.0](https://github.com/launchbadge/sqlx/discussions/4271) |
| Base | non précisé | — | SQLite (WAL) + Litestream 0.5.18 ; pas de Postgres | [releases Litestream](https://github.com/benbjohnson/litestream/releases) |
| File de jobs | « une file de jobs » | **Précisé** | table SQLite + long-polling HTTP, leases/heartbeats, résultats adressés par hash | section 6 |
| Front | TypeScript | **Confirmé** | Svelte 5 (≥ 5.57) + SvelteKit 3 en `adapter-static`, Vite 8, TypeScript 6, ts-rs 12.0.1 ; alternative React 19 + Vite 8 | [Netlify changelog](https://www.netlify.com/changelog/2026-10-01-sveltekit-3/), [ts-rs](https://docs.rs/crate/ts-rs/latest) |
| Solve navigateur | — | **Option V2**, désactivée par défaut | wasm32 + wasm-bindgen-rayon, COOP/COEP | [wasm-postflop](https://github.com/b-inary/wasm-postflop) |
| Réseau | Tailscale uniquement | **Confirmé** | tailscaled hôte + `tailscale serve` + port publié en 127.0.0.1 ; en-têtes d'identité ; Docker ≥ 28.0.0 | [guide Tailscale](https://tailscale.com/docs/solutions/host-private-server-docker) |
| Conteneurs | Docker sur le VPS | **Confirmé** | 3 conteneurs avec limites mémoire dures ; image glibc construite hors VPS, `target-cpu=haswell` | section 8 |
| Ouvriers | Mac, PC, VM gratuite | **Confirmé** | même binaire `worker`, compilé en natif sur chaque machine ; launchd + caffeinate (Mac), tâche planifiée (PC), systemd (VM) | section 6 |
| Sauvegardes | non précisé | — | Litestream → R2/B2 ; restic quotidien → 2ᵉ cible ; miroir de bibliothèque + manifeste ; test de restauration mensuel | section 9 |
| Validation | non précisé | — | jeux jouets (Kuhn, Leduc, Kuhn 3 joueurs), exploitabilité stockée par solution, TexasSolver et données HoldemResources en référence automatisée, proptest, pokerkit en oracle | sections 11 à 15 |

### Gaps
- Consommation réelle de chaque conteneur : aucune mesure ; les limites sont des garde-fous.
- Jeux d'instructions réellement exposés par le vCPU OVH : à vérifier sur la machine.
- Version de Docker fournie avec Ubuntu 26.04 (≥ 28.0.0 requise par le guide Tailscale) non vérifiée.
- Gain réel de `target-cpu=haswell` et de la feature nightly `custom-alloc` sur postflop-solver : non mesuré.
- Le texte de gnu.org n'a pas pu être rechargé pendant la session (HTTP 429) ; les extraits viennent du miroir SPDX, tronqués par l'outil.

---

## 9. Sauvegardes

### Takeaway
Deux classes de données : la **base des mains** (irremplaçable, quelques Mo) répliquée en continu par Litestream vers un stockage objet gratuit, plus un instantané quotidien chiffré par restic vers une seconde cible ; la **bibliothèque de solutions** (reproductible mais coûteuse) simplement dupliquée hors VPS avec un manifeste de hashes. Un test de restauration automatisé mensuel est indispensable.

### Cited Findings
- Litestream v0.5.18 (3 nov. 2026) : cibles mentionnées S3, GCS, Azure Blob, SFTP, NATS, WebDAV ; résultats de validation de réplica exposés en métriques ; nouvelle planification si des fichiers de réplica disparaissent pendant une restauration — [releases Litestream](https://github.com/benbjohnson/litestream/releases)
- Oracle Cloud : « All tenancies get a total of 20 GiB (gibibytes) of Always Free Object Storage » (Object + Archive cumulés pour les comptes gratuits) — [Oracle Always Free Resources](https://docs.oracle.com/en-us/iaas/Content/FreeTier/resourceref.htm)
- Cloudflare R2 : palier gratuit 10 Go-mois de stockage standard, 1 million d'opérations classe A et 10 millions classe B par mois, egress gratuit — sources tierces 2026, à confirmer sur la page officielle — [comparatif merginit](https://merginit.com/blog/17062026-free-object-storage-comparison), [Upstash KB](https://upstash.com/kb/cloudflare-r2-pricing-in-2026-storage-operations-and-real-monthly-bills.md)
- Backblaze B2 : 10 Go gratuits ; les sources divergent sur l'egress gratuit (3× le stockage moyen mensuel selon plusieurs, 1 Go/jour selon une autre) — sources tierces — [Upstash, B2 pricing oct. 2026](https://upstash.com/blog/backblaze-b2-pricing-explained-2026)
- Format de sauvegarde des solutions : un arbre résolu se recharge depuis son fichier et l'exemple vérifie l'égalité des equities avant/après (`assert_eq!`) — utilisable comme test d'intégrité fonctionnel — [examples/file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)

### Inferences
- **Quoi sauvegarder** :

| Donnée | Valeur | Taille attendue | Stratégie |
|---|---|---|---|
| `app.db` (sessions, mains, décisions, profils, quiz, jobs) | **irremplaçable** | Mo | Litestream en continu → bucket S3-compatible (R2 ou B2) + instantané quotidien `VACUUM INTO` chiffré par restic → 2ᵉ cible |
| Config (compose, `.env`, politique tailnet, jetons d'ouvriers) | pénible à refaire | Ko | dépôt git privé + secrets dans un gestionnaire de mots de passe |
| Bibliothèque de solutions | reproductible, coûte des jours de calcul | Go à dizaines de Go | copie miroir hors VPS (`rclone`/`rsync` via Tailscale vers le PC ou la VM ARM, ou Object Storage Oracle 20 GiB) + `manifest.jsonl` (clé, sha256, taille, version moteur) sauvegardé avec la base |
| Specs de pré-calcul + version du moteur | permet de tout régénérer | Ko | git |

- **Cibles gratuites** : principal = R2 ou B2 (10 Go suffisent très largement pour la base) ; secondaire = Object Storage Oracle (20 GiB, si le compte Always Free existe déjà pour l'ouvrier ARM) ou le Mac en SFTP via Tailscale (intermittent ⇒ seulement comme 3ᵉ copie opportuniste). Règle 3-2-1 atteinte : VPS + objet cloud + copie locale.
- **Calendrier** : Litestream en continu (perte maximale de quelques secondes) ; instantané restic quotidien à 4 h, rétention 7 jours / 4 semaines / 6 mois ; miroir de bibliothèque après chaque lot de pré-calcul ; export manuel JSON des mains depuis l'UI (« tout exporter ») comme ceinture supplémentaire, lisible sans l'application.
- **Test de restauration** (mensuel, scripté, sur le Mac ou dans un conteneur jetable) : `litestream restore` vers un fichier temporaire → `PRAGMA integrity_check` → comparer le nombre de mains et la date de la dernière main avec la production → supprimer. Pour la bibliothèque : tirer 20 fichiers au hasard dans le miroir, vérifier le sha256 et recharger l'un d'eux dans le moteur. Consigner le résultat dans la page d'état de l'app.
- **Attention aux montées de version** : Litestream a déjà rompu son format de réplica entre 0.3 et 0.5 ; figer la version de l'image et refaire un test de restauration après chaque mise à jour.

### Gaps
- Conditions exactes des paliers gratuits B2 et R2 fin 2026 (carte bancaire exigée ? egress B2 ?) non confirmées sur les pages officielles.
- Version courante de restic non vérifiée (la recherche n'a rien renvoyé) ; borg écarté sans comparaison approfondie (restic gère nativement les backends S3).
- Taille finale de la bibliothèque (détermine si 20 GiB Oracle suffisent pour le miroir) : relève du plan de pré-calcul.

---

## 10. Observabilité légère

### Takeaway
Pas de pile de monitoring : journaux Docker avec rotation, une page « État » dans l'application (jobs, ouvriers, disque, dernière sauvegarde), et un garde-fou disque codé dans le serveur.

### Cited Findings
- L'image Tailscale expose un `/healthz` (200 si le nœud a une IP de tailnet) et des métriques optionnelles depuis la 1.78 — [Tailscale Docker params](https://tailscale.com/docs/features/containers/docker/docker-params)
- Litestream 0.5.18 expose les résultats de validation de réplica sous forme de métriques — [releases Litestream](https://github.com/benbjohnson/litestream/releases)
- Suivi de convergence disponible côté moteur : `solve(..., print_progress)` renvoie l'exploitabilité atteinte, et la boucle manuelle `solve_step` + `compute_exploitability` permet de publier la progression — [fn solve](https://b-inary.github.io/postflop_solver/postflop_solver/fn.solve.html), [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs)

### Inferences
- **Journaux** : `tracing` en JSON sur stdout, driver `json-file` avec rotation (`max-size`, `max-file`) ; `docker compose logs -f app` suffit. Pas de Loki/Grafana/Prometheus (plusieurs centaines de Mo de RAM pour un seul utilisateur : rejeté).
- **Page « État »** dans l'app (c'est le tableau de bord des jobs) : file par priorité, jobs en cours avec itération/exploitabilité (issues des heartbeats), échecs et nombre de tentatives, ouvriers avec `last_seen` et capacités, débit de la bibliothèque (solutions/jour), espace disque, date du dernier point de réplication Litestream et du dernier test de restauration, version du moteur déployée.
- **Garde-fou disque** : avant d'accepter un upload, `statvfs` ; refuser (HTTP 507) si l'espace libre passerait sous un seuil (ex. 3 Go) et suspendre les jobs de priorité 2 ; quota configurable pour la bibliothèque ; purge LRU des solutions « à la demande » non épinglées. `docker system prune` hebdomadaire par timer systemd.
- **Alertes** : une bannière dans l'UI suffit (ouvrier muet depuis > 24 h, disque < seuil, sauvegarde en retard). Notification push facultative plus tard.

### Gaps
- Aucune recherche sur des outils de supervision ultralégers (Beszel, Uptime Kuma, etc.) : jugés non nécessaires en V1.

---

## 11. Validation (question 12) — vérifier la correction du solveur : exploitabilité, jeux jouets, évaluateur, equity, isomorphisme, action translation

### Takeaway
Trois étages : (1) invariants exacts indépendants du solveur (évaluateur, equity) avec vecteurs de test chiffrés ; (2) jeux jouets à solution connue (Kuhn : −1/18 ; Leduc : −0,0856 ; spots river analytiques) pour tout code CFR maison ; (3) exploitabilité exacte par meilleure réponse sur chaque solve HU réel, exprimée en % du pot, avec seuil d'acceptation. L'hypothèse « AA vs KK = 81,9 % » est exacte en **equity moyenne sur toutes les combinaisons de couleurs**, mais fausse pour une combinaison donnée : les vecteurs de test doivent préciser les couleurs.

### Cited Findings
- postflop-solver : `compute_exploitability` « Computes the exploitability of the current strategy » ; `compute_mes_ev` renvoie l'EV de chaque joueur sous la stratégie maximalement exploitante ; `compute_current_ev` l'EV sous la stratégie courante ; `solve(game, max_num_iterations, target_exploitability, print_progress) -> f32` s'arrête au nombre d'itérations ou à l'exploitabilité cible et renvoie l'exploitabilité obtenue — [docs API](https://b-inary.github.io/postflop_solver/postflop_solver/index.html), [fn solve](https://b-inary.github.io/postflop_solver/postflop_solver/fn.solve.html)
- Unité : l'exemple officiel fixe `target_exploitability = game.tree_config().starting_pot as f32 * 0.005; // 0.5% of the pot` ⇒ l'exploitabilité est en jetons, comparable au pot de départ — [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs)
- postflop-solver ne fait pas d'abstraction de cartes et regroupe les donnes turn/river isomorphes — [README](https://github.com/b-inary/postflop-solver)
- Définition : l'exploitabilité est le gain attendu d'un adversaire de pire cas (meilleure réponse) jouant la moitié du temps chaque position ; OpenSpiel rapporte le **NashConv**, somme des gains de déviation des joueurs, soit 2× l'exploitabilité en jeu à deux joueurs à somme nulle — [Rudolph et al., « Reevaluating Policy Gradient Methods for Imperfect-Information Games »](https://arxiv.org/html/2502.08938v3)
- **Kuhn poker (2 joueurs)** : valeur du jeu pour le premier joueur **−1/18** par main ; famille d'équilibres du joueur 1 paramétrée par α ∈ [0, 1/3] (Valet : mise avec proba α ; Roi : mise avec proba 3α ; Dame : check puis call avec proba α + 1/3) ; stratégie d'équilibre unique du joueur 2 (Roi : toujours mise/call ; Dame : check, call avec proba 1/3 ; Valet : ne paie jamais, bluffe avec proba 1/3) — [Wikipedia, Kuhn poker](https://en.wikipedia.org/wiki/Kuhn_poker)
- **Leduc Hold'em (2 joueurs)** : valeur du jeu **−0,085606424078** pour le premier joueur, calculée par programmation linéaire en forme séquentielle — [Lanctot et al. 2017, « A Unified Game-Theoretic Approach to Multiagent Reinforcement Learning »](https://arxiv.org/pdf/1711.00832)
- **Évaluateur, 7 cartes** : 133 784 560 mains ; quinte flush royale 4 324 ; quinte flush (hors royale) 37 260 ; carré 224 848 ; full 3 473 184 ; couleur 4 047 644 ; quinte 6 180 020 ; brelan 6 461 620 ; double paire 31 433 400 ; paire 58 627 800 ; carte haute 23 294 460 — [Wikipedia, Poker probability](https://en.wikipedia.org/wiki/Poker_probability)
- **Évaluateur, 5 cartes** : 2 598 960 mains ; royale 4 ; quinte flush 36 ; carré 624 ; full 3 744 ; couleur 5 108 ; quinte 10 200 ; brelan 54 912 ; double paire 123 552 ; paire 1 098 240 ; carte haute 1 302 540 — [Wikipedia, Poker probability](https://en.wikipedia.org/wiki/Poker_probability)
- **AA vs KK, les sources publiques divergent** : 81,9 % (un calculateur en ligne, sans méthode) ; 81,06 % sans couleur commune et 82,36 % avec recouvrement de couleurs (DeucesCracked) — [poker-odds-calculator](https://poker-odds-calculator.pages.dev/hands/aa-vs-kk), [DeucesCracked](https://www.deucescracked.com/blog/preflop-poker-equity-matchups-exact-data)
- PokerKit : évaluation de mains et simulation, « extensive doctests and unit tests », 99 % de couverture, mypy strict — utilisable comme oracle indépendant — [PyPI pokerkit](https://pypi.org/project/pokerkit/)

### Inferences
- **Vecteurs de test d'equity calculés dans cette session** (énumération exacte des 1 712 304 boards, script Python maison dont l'évaluateur reproduit exactement la table 5 cartes ci-dessus ; à re-confirmer une fois avec un second outil) :

| Confrontation préflop | AA gagne | Partage | KK gagne | Equity AA (gain + partage/2) |
|---|---|---|---|---|
| A♠A♥ vs K♦K♣ (aucune couleur commune) | 1 388 072 (81,0646 %) | 6 538 (0,3818 %) | 317 694 (18,5536 %) | **81,2555 %** |
| A♠A♥ vs K♠K♦ (une couleur commune) | 1 399 204 (81,7147 %) | 7 923 (0,4627 %) | 305 177 (17,8226 %) | **81,9461 %** |
| A♠A♥ vs K♠K♥ (deux couleurs communes) | 1 410 336 (82,3648 %) | 9 308 (0,5436 %) | 292 660 (17,0916 %) | **82,6366 %** |

  Moyenne sur les 36 paires de combinaisons (pondération 1/6, 4/6, 1/6) = **81,946 %** : c'est le « 81,9 % » de l'hypothèse, valable range contre range. Les 81,06 % et 82,36 % publiés sont des pourcentages de **victoire** (hors partages), cohérents avec le tableau. Leçon pour les tests : toujours préciser couleurs et définition (victoire vs equity).
- **Plan de tests unitaires, par ordre de dépendance** :
  1. *Évaluateur* : énumération exhaustive 5 cartes (2,6 M, < 1 s en Rust) et 7 cartes (133,8 M, quelques secondes) contre les deux tables ; test différentiel contre un second évaluateur sur 10⁶ mains aléatoires ; propriétés : invariance par permutation de couleurs et par ordre des cartes.
  2. *Equity* : les trois lignes ci-dessus au compte exact (entiers, pas de tolérance) ; quelques confrontations range contre range vérifiées contre pokerkit ; somme des equities = 1.
  3. *CFR générique sur jeux jouets* (obligatoire pour le code maison préflop/3-handed, le même noyau devant résoudre Kuhn et Leduc par simple changement de définition de jeu) : Kuhn ⇒ valeur −0,05556 ± 10⁻³, exploitabilité < 10⁻³, stratégie moyenne dans la famille α (rapport mise Roi / mise Valet = 3, call Dame = α + 1/3) ; Leduc ⇒ valeur −0,0856 ± 10⁻³ et courbe exploitabilité/itérations comparée à OpenSpiel (attention : NashConv = 2 × exploitabilité).
  4. *Spots river analytiques sur le moteur postflop* (dérivation standard par indifférence, cf. Chen & Ankenman, *The Mathematics of Poker* — formules redérivées ici, non sourcées par URL) : range polarisée (fraction v de nuts, le reste d'air) contre range de bluff-catchers, pot 1, une seule taille de mise b : le miseur mise toutes ses nuts et bluffe pour un ratio bluffs/values = b/(1+b) (soit b/(1+2b) de bluffs dans la range de mise) ; le payeur paie avec la fréquence 1/(1+b) (MDF) ; EV du miseur = v·(1+2b)/(1+b) tant que cette valeur est ≤ 1. Tester b ∈ {0,33 ; 0,5 ; 1 ; 2} avec des cartes réelles choisies pour neutraliser les bloqueurs, tolérance liée à l'exploitabilité atteinte.
  5. *Exploitabilité de chaque solve réel* : stocker `exploitability_pct_pot` dans `solutions` ; seuil d'acceptation de la bibliothèque (ex. ≤ 0,3–0,5 % du pot, à fixer avec le chercheur « postflop ») ; conversion mbb = exploitabilité_jetons / BB_jetons × 1000.
  6. *Courbes de convergence* : enregistrer (itération, exploitabilité, temps) pour un panier fixe de 10 spots ; toute régression de vitesse de convergence après modification du moteur fait échouer le test.
  7. *Isomorphisme* : résoudre un spot puis le même spot avec couleurs permutées (board et ranges) ⇒ exploitabilités et EV à la racine égales à la tolérance près, stratégies agrégées identiques après permutation inverse ; sur les boards monochromes/arc-en-ciel, les mains équivalentes par symétrie doivent avoir la même stratégie.
  8. *Action translation* (tests de propriétés) : une mise présente dans l'arbre se traduit en elle-même avec probabilité 1 ; les poids somment à 1 et ne portent que sur les deux tailles encadrantes ; monotonie (plus la mise réelle est grosse, plus le poids de la taille supérieure augmente) ; continuité aux bornes ; conversion jetons → bb exacte pour tous les niveaux de blindes ; mise ≥ tapis effectif ⇒ all-in.
- **Limite à écrire noir sur blanc dans le rapport** : l'exploitabilité calculée est celle **dans l'arbre abstrait** (tailles de mise fixées). Elle ne dit rien de l'exploitabilité face à des tailles hors arbre ; c'est l'objet de la section 15.
- **Critère de sortie V1** : 100 % des tests des étages 1–2 verts en CI ; exploitabilité stockée et sous le seuil pour toute solution servie avec le badge « exact ».

### Gaps
- **Convention exacte de `compute_exploitability`** dans postflop-solver (moyenne des gains de meilleure réponse des deux joueurs ? traitement du rake ?) : la doc ne le précise pas ; lire `solver.rs` avant de comparer avec OpenSpiel ou TexasSolver.
- Courbes d'exploitabilité de référence pour Leduc (Southey et al. 2005 décrit le jeu ; pas de courbe « canonique » retrouvée) : produire sa propre référence avec OpenSpiel.
- Valeurs exactes du jeu AKQ et des jeux [0,1] de *The Mathematics of Poker* : livre non consultable en ligne pendant la session ; à reprendre du livre.
- Formule de pseudo-harmonic mapping (Ganzfried & Sandholm 2013) pour l'action translation : relève du chercheur « algorithmes » ; non vérifiée ici.
- Mes chiffres AA vs KK n'ont été recoupés que partiellement (les pourcentages de victoire coïncident avec DeucesCracked) ; un second calculateur doit confirmer les comptes exacts.

---

## 12. Validation croisée contre des outils de référence

### Takeaway
Deux références automatisables et légales : **TexasSolver** (moteur open source indépendant, pour le postflop HU) et les **données brutes Nash push/fold HU de HoldemResources** (1 à 200 bb par pas de 0,05 bb, pour le préflop court). Les outils commerciaux (GTO Wizard gratuit, essai HRC, PioSOLVER gratuit) ne servent qu'à des vérifications ponctuelles manuelles. On compare des **EV et des exploitabilités**, pas des fréquences main par main.

### Cited Findings
- WASM Postflop / Desktop Postflop utilisent le même moteur que la base retenue (« Desktop Postflop is a native port of WASM Postflop ») ⇒ non indépendants — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- **TexasSolver** : C++, AGPL-3.0, « for personal users, the solver is completely opensourced and free » ; version console ; export de la stratégie en JSON ; Texas Hold'em et short deck ; Windows/macOS/Linux — [TexasSolver README](https://github.com/bupticybee/TexasSolver)
- TexasSolver se dit aligné avec PioSOLVER sur un spot (flop, SPR 10) : PioSOLVER 1.0 : 492 Mo, 0,29 %, 242 s ; TexasSolver 0.1.0 : 1 600 Mo, 0,275 %, 172 s (benchmark de l'auteur, un seul spot) — [TexasSolver README](https://github.com/bupticybee/TexasSolver)
- La console TexasSolver affiche l'exploitabilité par joueur et totale en pourcentage à chaque palier d'itérations (d'après le README d'un fork) — [Textcat/TexasSolver](https://github.com/Textcat/TexasSolver)
- **HoldemResources, tables Nash HU push/fold** : SB pousse ou passe, BB paie ou passe ; variantes sans ante et ante 10 % ; chaque case donne le tapis effectif maximal (en bb, avant blindes) auquel la main pousse/paie ; exemples cités par la page : Q2o = 5,6 (payeur), T3s = 7,7 (pousseur) ; solution publiée en 2007, prévue pour ~10 bb, déconseillée au-delà de 20 bb ; **données brutes non simplifiées de 1 à 200 bb par pas de 0,05 bb en téléchargement zip** — [holdemresources.net/hune](https://www.holdemresources.net/hune)
- **HRC (HoldemResources Calculator)** : essai gratuit entièrement fonctionnel de 14 jours selon PokerStrategy et un modérateur du forum (un message de 2017 parlait d'un mois) ; calcule des approximations de Nash push/fold et raise/3-bet avec ranges éditables — [PokerStrategy, HRC](https://www.pokerstrategy.com/poker-software-tools/holdem-resources-calculator/)
- **GTO Wizard gratuit** : d'après des sources tierces, environ **1 spot postflop par jour**, accès préflop limité (une profondeur de tapis selon PokerNews ; « 100 spots préflop » selon un autre guide), 5 à 10 mains d'entraînement par jour ; plan gratuit sans limite de durée ; des délais croissants s'appliquent si l'on consulte trop vite — chiffres non confirmés sur une page officielle — [PokerNews, plans GTO Wizard](https://www.pokernews.com/poker-tools/gto-wizard/plans-and-pricing.htm), [PokerNews, PLO solver](https://www.pokernews.com/poker-tools/gto-wizard/plo-solver.htm), [PokerStrategy](https://www.pokerstrategy.com/?p=37138)
- GTO Wizard a offert un accès Elite gratuit temporaire pour son 6ᵉ anniversaire (novembre 2026) — [PokerNews](https://www.pokernews.com/news/2026/11/gto-wizard-open-week-get-free-elite-access-52810.htm)
- **PioSOLVER** : version courante 3.12 (site officiel) ; selon un blog tiers, la version gratuite est limitée à deux flops d'exemple prédéfinis et l'outil est natif Windows uniquement — [piosolver.com](https://piosolver.com/), [DeucesCracked (tiers)](https://www.deucescracked.com/blog/poker-solver-comparison-data)
- **GTO+** : la page d'accueil annonce une convergence « all the way down to a Nash distance of 0% » et des bases de données d'arbres résolus ; aucune mention d'essai gratuit sur la page lue — [gtoplus.com](https://www.gtoplus.com/)

### Inferences
- **Pourquoi ne pas comparer les fréquences brutes** : en jeu à deux joueurs à somme nulle, tous les équilibres ont la même valeur ([théorème du minimax](https://en.wikipedia.org/wiki/Minimax_theorem), non revérifié) mais pas la même stratégie ; une main indifférente peut être mixée différemment par deux solveurs corrects, et deux solutions à 0,3 % d'exploitabilité diffèrent légitimement.
- **Protocole de comparaison (du plus au moins probant)** :
  1. *EV à la racine par joueur* : écart ≤ somme des deux exploitabilités (même arbre, mêmes ranges, même rake nul).
  2. *Exploitabilité croisée* : importer la stratégie exportée par TexasSolver (JSON) dans notre arbre et calculer **notre** meilleure réponse contre elle ; le résultat doit recouper l'exploitabilité qu'il annonce (valide à la fois leur solution et notre calcul de meilleure réponse). Faisable seulement si les arbres sont strictement identiques.
  3. *EV par main* à la racine : corrélation ≈ 1 et écart absolu moyen faible (en % du pot).
  4. *Fréquences agrégées* par action aux premiers nœuds (bet/check global, répartition des tailles) : tolérance large, de l'ordre de quelques points quand les deux solutions sont sous 0,3 % du pot ; à calibrer en comparant d'abord deux runs de **notre** solveur avec des itérations différentes.
  5. *Fréquences par main* : uniquement pour repérer des erreurs grossières (main pure d'un côté, pure inverse de l'autre avec gros écart d'EV).
- **Jeu de spots de référence** : ~20 spots HU figés (SRP et 3-bet pot, 3 profondeurs, flops secs/coordonnés/monochromes/pairés, plus quelques turn/river), résolus une fois avec TexasSolver, résultats conservés en fichiers « golden » ; rejoués à chaque changement du moteur.
- **Préflop push/fold HU** : télécharger le zip de données brutes HoldemResources et en faire un test de régression automatique du module jam/fold (comparer, à chaque profondeur, la range de push et de call ; tolérer les écarts sur les mains proches de l'indifférence, mesurés en EV et non en appartenance à la range). Vérifier d'abord les conventions (tapis effectif avant blindes, SB = 0,5 bb, sans ante) et lire la page « Legal » du site avant d'embarquer les données dans le dépôt (les garder hors dépôt si le doute subsiste).
- **Préflop 3-handed et raise/fold** : pendant les 14 jours d'essai HRC, exporter manuellement une grille de cas (3 joueurs, chipEV, sans ante, quelques combinaisons de tapis) et les archiver comme golden files. À planifier : l'essai ne se rejoue pas.
- **Respect des CGU** : GTO Wizard, HRC, PioSOLVER, GTO+ ⇒ uniquement des vérifications manuelles, à l'unité, saisies à la main dans un fichier de cas tests ; ni scraping, ni automatisation de l'interface, ni réutilisation de leurs solutions comme bibliothèque. TexasSolver (AGPL, local) et les données publiques HoldemResources sont les seules références automatisées.
- **Calendrier** : GTO Wizard gratuit = 1 spot postflop par jour ⇒ ~30 points de contrôle manuels par mois, à réserver aux spots où TexasSolver et notre moteur divergent, et au 3-handed (que TexasSolver ne couvre pas).
- **ICMIZER** : sans objet ici (format « winner takes all » ⇒ chipEV, pas d'ICM).

### Gaps
- Limites officielles du plan gratuit GTO Wizard : la page tarifs redirige vers l'application (non lisible sans compte) ; chiffres issus de sites affiliés, divergents.
- Conditions de la version gratuite de PioSOLVER et existence/durée d'un essai GTO+ : non confirmées sur les sites officiels.
- Conditions d'utilisation des données brutes HoldemResources (licence de réutilisation) : non lues.
- Charts publiés Spin & Go / HU SNG utilisables comme référence chipEV : aucun jeu de données public fiable identifié pendant la session.
- TexasSolver : dernière version et état de maintenance non déterminés (le README signale une version GPU séparée, « more than 20x faster », dont la licence et la disponibilité n'ont pas été vérifiées) ; l'algorithme exact et la définition de son exploitabilité restent à lire dans le code.

---

## 13. Validation à 3 joueurs (Nash non garanti)

### Takeaway
À trois joueurs on ne valide pas « l'équilibre » mais on **mesure** : gain de meilleure réponse par joueur (ε₁, ε₂, ε₃), stabilité entre graines aléatoires, et recoupement sur les rares références existantes (Kuhn à 3 joueurs résolu analytiquement, jam/fold à 3 via HRC). Ces mesures doivent être affichées comme un niveau de confiance, pas comme une garantie.

### Cited Findings
- « While CFR is guaranteed to converge to a Nash equilibrium in two-player zero-sum games, this guarantee does not hold for general sum games » ; Abou Risk et Szafron ont néanmoins observé que CFR calcule des équilibres de Nash approchés au Kuhn à trois joueurs et des stratégies gagnantes au Hold'em à trois joueurs de l'Annual Computer Poker Competition — [Szafron, Gibson & Sturtevant, AAMAS 2013](https://poker.cs.ualberta.ca/publications/AAMAS13-3pkuhn.pdf)
- **Kuhn à 3 joueurs** : 4 cartes (1 à 4), ante de 1 jeton par joueur ; l'article donne une famille paramétrée de profils d'équilibre, prouvée analytiquement ; dans toute la famille, le joueur 1 ne mise jamais en premier ; l'utilité du joueur 2 est « fixed and negative » ; l'utilité du joueur 1 est toujours ≤ celle du joueur 2 ; le joueur 2 contrôle un transfert d'utilité du joueur 1 vers le joueur 3 ; « It remains open as to whether there exist other » équilibres — [Szafron, Gibson & Sturtevant, AAMAS 2013](https://poker.cs.ualberta.ca/publications/AAMAS13-3pkuhn.pdf)
- Valeurs rapportées par Wikipedia pour cette famille : utilité du joueur 2 = **−1/48** par main ; joueur 1 = −(1+2β)/48 ; joueur 3 = (1+β)/24 ; 4 à 6 paramètres selon la sous-famille ; « It is not known if this equilibrium family covers all Nash equilibria for the game » — [Wikipedia, Kuhn poker](https://en.wikipedia.org/wiki/Kuhn_poker)
- Extension à plus de cartes : la structure des équilibres du Kuhn à trois joueurs devient « very complex » même avec peu de cartes — [Billingham, arXiv 1802.04670](https://ar5iv.labs.arxiv.org/html/1802.04670)
- HRC calcule des approximations de Nash push/fold et raise/fold multi-joueurs (essai de 14 jours) — [PokerStrategy, HRC](https://www.pokerstrategy.com/poker-software-tools/holdem-resources-calculator/)

### Inferences
- Les formules de Wikipedia sont lues à partir d'un rendu de fractions dégradé ; elles sont cohérentes entre elles (somme nulle : −(1+2β)/48 − 1/48 + (2+2β)/48 = 0) et avec l'article (u₁ ≤ u₂ < 0). Le domaine de β n'a pas pu être confirmé (l'article exprime le transfert via des paramètres bornés par 1/4) : **n'utiliser en test que les invariants sûrs**.
- **Tests sur Kuhn à 3 joueurs** (pour le noyau CFR/MCCFR maison, avant tout calcul NLHE à 3) :
  1. ε_i (gain de meilleure réponse exacte de chaque joueur contre la stratégie moyenne des deux autres) → proche de 0 pour i = 1, 2, 3 ; c'est le critère principal, indépendant de la question ouverte sur l'exhaustivité de la famille.
  2. u₂ ≈ −1/48 ≈ −0,02083 et u₁ + u₃ ≈ +1/48, u₁ ≤ u₂ ; le joueur 1 ne mise (presque) jamais en premier. Si ε_i ≈ 0 mais que ces valeurs ne sont pas atteintes, ce n'est pas nécessairement un bug (autres équilibres possibles) : investiguer, ne pas faire échouer la CI.
  3. Lancer 20 graines : consigner la dispersion de (u₁, u₃) — elle illustre concrètement la non-unicité à 3 joueurs et sert d'exemple pédagogique dans le rapport.
- **Leduc à 3 joueurs** : pas de solution analytique ; comparer ε_i et utilités avec une implémentation tierce (OpenSpiel, à vérifier qu'il paramètre Leduc à 3 joueurs) à nombre d'itérations égal.
- **NLHE à 3, ce qu'on peut mesurer** :
  - *ε_i dans l'abstraction* : meilleure réponse exacte d'un joueur contre les deux autres figés (c'est un problème à un seul agent, calculable dans l'arbre abstrait) ; rapporter ε_i en bb/100 et en % du pot par famille de spots.
  - *Jam/fold à 3 joueurs* : comparer ranges et EV avec HRC (chipEV, sans ante) sur une grille de combinaisons de tapis ; le jeu est petit, l'ε_i est calculable exactement.
  - *Stabilité* : N graines / N ordres de mise à jour ⇒ écart-type des fréquences agrégées et des EV à la racine ; un spot « instable » (écart d'EV entre graines > seuil) reçoit un badge de confiance réduit dans l'UI.
  - *Cohérence HU* : quand un joueur se couche, le sous-jeu restant est HU ; comparer la stratégie 3-way restreinte à ce sous-jeu avec un solve HU exact partant des mêmes ranges (mesure la perte due à l'abstraction 3-way).
- **Formulation honnête pour l'utilisateur** : à trois joueurs, « meilleur coup » = meilleure action contre les stratégies de référence calculées pour les deux autres ; ε_i borne ce qu'un joueur peut gagner en déviant seul, mais ne protège pas contre une collusion implicite ni ne garantit le résultat si les deux adversaires jouent autrement.

### Gaps
- Formules d'utilité exactes et domaines des paramètres de l'article (tableau 3) : le PDF n'a pu être extrait que partiellement (texte sans les formules) ; à relire dans l'original avant de coder un test sur u₁/u₃.
- Support de Leduc à 3 joueurs dans OpenSpiel : non vérifié.
- Valeurs publiées de jam/fold à 3 joueurs en chipEV, hors HRC : non trouvées (Ganzfried & Sandholm traitent un tournoi avec ICM ; relève du chercheur « tapis courts »).
- Aucun seuil ε_i « acceptable » à 3 joueurs n'est établi dans la littérature consultée ; à fixer empiriquement.

---

## 14. Tests de bout en bout : golden files, tests de propriétés, test différentiel pokerkit, auto-jeu du bot, benchmarks

### Takeaway
La chaîne « main saisie → nœuds → EV perdue → note » se verrouille par des golden files ; les règles du jeu (machine à états, parseur de saisie, pots annexes) par des tests de propriétés et un test différentiel contre **pokerkit** ; le bot par auto-jeu en donnes dupliquées ; les performances par criterion. C'est ici que Python garde une utilité réelle, comme oracle hors production.

### Cited Findings
- PokerKit 0.7.8 (20 nov. 2026) : pur Python ≥ 3.11, licence MIT, logique de jeu pour de nombreuses variantes dont le NLHE, « extensive doctests and unit tests », 99 % de couverture, mypy strict — [PyPI pokerkit](https://pypi.org/project/pokerkit/), [article PokerKit (arXiv 2308.07327)](https://arxiv.org/pdf/2308.07327v6.pdf)
- postflop-solver fournit les briques de test côté moteur : navigation (`play`, `back_to_root`, `available_actions`), `expected_values(player)` et `equity(player)` par main (après `cache_normalized_weights`), `strategy()` — [struct PostFlopGame](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)
- L'exemple officiel de sérialisation vérifie par `assert_eq!` que l'equity est identique après sauvegarde/rechargement — modèle de test d'aller-retour — [examples/file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)

### Inferences
- **Golden files du pipeline d'analyse** : ~30 mains saisies couvrant HU et 3-handed, tapis courts et profonds, tailles hors arbre, all-in avec pot annexe, main abandonnée préflop. Pour chacune, figer : arbre de nœuds reconnu, action traduite, solution utilisée (clé), EV de chaque action, EV perdue, note. Tout changement de sortie exige une revue explicite du diff (outil `insta` en Rust, ou fichiers JSON comparés). Deux jeux : un « exact » (solutions résolues à la demande) et un « bibliothèque » (solutions approchées) pour détecter séparément les régressions du moteur et celles du mapping.
- **Tests de propriétés (crate `proptest`, [docs.rs/proptest](https://docs.rs/proptest), non revérifié)** :
  - *Machine à états* : pour toute séquence d'actions légales générée aléatoirement (2 ou 3 joueurs, tapis de 5 à 150 bb, blindes arbitraires) : conservation des jetons (Σ tapis + pots = constante), aucune mise > tapis, relance minimale respectée, tour de parole correct quand un joueur est all-in ou couché, la main se termine, Σ gains = Σ mises, pots annexes corrects à 3 joueurs avec tapis inégaux.
  - *Parseur de saisie* : `parse(format(hand)) == hand` (aller-retour) ; aucune entrée arbitraire ne provoque de panique ; toute saisie acceptée donne une main légale ; l'auto-complétion ne propose que des actions légales.
  - *Conversion jetons → bb* et *action translation* : propriétés de la section 11.
- **Test différentiel contre pokerkit** : un script Python génère N mains aléatoires jouées jusqu'au bout (actions tirées parmi les actions légales de pokerkit), exporte en JSON (tapis, actions, board, mains, gains finaux) ; le test Rust rejoue chaque main et compare actions légales à chaque étape, pots et gains à l'abattage. 10⁵ mains la nuit sur un ouvrier, 10³ en CI (fichier de cas pré-généré, pour ne pas dépendre de Python en CI). Les divergences se tranchent en lisant les règles, pas en supposant l'oracle infaillible.
- **Auto-jeu du bot** : bot GTO contre lui-même en **donnes dupliquées** avec rotation des positions (chaque donne jouée une fois par permutation des sièges) ⇒ gain moyen par siège ≈ 0 dans l'intervalle de confiance ; à 3 joueurs, la somme est nulle par construction et chaque politique doit être à ≈ 0 en moyenne sur les rotations. Second contrôle : le résultat par position doit recouper l'EV à la racine des solutions préflop. Bot « profil » contre bot GTO : le bot GTO ne doit pas perdre (HU).
- **Aller-retour de stockage** : solution → format de service (quantifié) → relecture ⇒ écart maximal de fréquence et d'EV sous un seuil ; hash stable.
- **Régression de performance (crate `criterion`, [docs.rs/criterion](https://docs.rs/criterion), non revérifié)** : benchmarks fixes (évaluateur, une itération CFR sur un spot river et un spot flop réduit, calcul de meilleure réponse, lecture d'un nœud depuis un fichier mmap) ; exécutés sur une machine de référence (le Mac), pas sur des runners CI partagés ; alerte au-delà de ±10 %.
- **Déterminisme** : graines explicites pour tout tirage (MCCFR, échantillonnage de spots) ; test « même spec + même graine + 1 thread ⇒ même sortie » ; en multithread, comparer avec tolérance (exploitabilité, EV racine).
- **Pyramide et coût** : étages rapides (< 2 min) à chaque commit ; golden files et différentiel court en CI ; jeux jouets longs, validation croisée TexasSolver, auto-jeu et différentiel 10⁵ mains en tâche nocturne sur un ouvrier via la file de jobs elle-même (type de job `validation`), résultats visibles dans la page « État ».
- **Front** : tests de composants pour la saisie clavier (scénarios « une main complète en N frappes ») avec Vitest/Playwright — utile car la saisie est la fonction critique ; non approfondi ici.

### Gaps
- Versions courantes de `proptest`, `criterion`, `insta` non vérifiées.
- Couverture exacte par pokerkit des cas limites qui nous concernent (relance incomplète à tapis, réouverture des enchères, pots annexes à 3) : à vérifier dans sa documentation avant de le prendre pour oracle sur ces points.
- Pas de source consultée sur les techniques de réduction de variance pour l'auto-jeu (AIVAT, etc.) : jugées superflues à cette échelle.

---

## 15. Mesure de l'erreur d'approximation (calibrage du badge « approché » et de la densité de grille)

### Takeaway
L'erreur du mode « approché » se **mesure** : sur un échantillon aléatoire de spots, comparer la réponse de la bibliothèque à un re-solve exact et calculer la distribution de l'EV perdue en suivant la réponse approchée. Ces mesures fixent à la fois le libellé du badge et la densité de la grille à pré-calculer.

### Cited Findings
- Le moteur fournit ce qu'il faut pour la mesure : EV par main et par action dans une solution exacte (`expected_values`, `strategy`, navigation par `play`) et exploitabilité de la solution exacte (`compute_exploitability`) — [struct PostFlopGame](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html), [docs API](https://b-inary.github.io/postflop_solver/postflop_solver/index.html)
- Le node locking (`lock_current_strategy`) permet d'imposer une stratégie à un nœud, donc d'évaluer une stratégie importée dans un arbre exact — [struct PostFlopGame](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)
- postflop-solver n'applique aucune abstraction de cartes : pour le postflop HU, l'erreur d'approximation vient donc uniquement des choix de la bibliothèque (flop représentatif, profondeur de tapis voisine, tailles de mise, ranges d'entrée), pas du solveur — [README](https://github.com/b-inary/postflop-solver)

### Inferences
- **Sources d'erreur à isoler** (une expérience par source, puis combinées) : (a) flop remplacé par le flop représentatif le plus proche ; (b) profondeur de tapis ou SPR interpolé entre deux points de grille ; (c) taille de mise réelle traduite vers une taille de l'arbre ; (d) ranges d'entrée postflop issues d'un préflop approché ; (e) quantification du format de service ; (f) à 3 joueurs, abstraction de cartes et de mises.
- **Protocole** :
  1. Tirer N ≈ 300–1 000 situations selon la distribution d'usage réelle (tapis courts surreprésentés ; puis rejouer les mains réellement saisies dès qu'il y en a).
  2. Pour chacune : réponse A = bibliothèque (ce que l'UI afficherait avec le badge « approché ») ; réponse E = solve exact du spot réel, à exploitabilité ≤ seuil.
  3. Métriques par main du héros, puis agrégées sur sa range : **EV perdue** = EV_E(meilleure action) − EV_E(action recommandée par A), en bb et en % du pot ; **accord top-1** (même action recommandée) ; **écart de note** (A et E attribuent-ils la même note bon coup / imprécision / erreur au coup réellement joué ?) ; variante stratégie complète : EV dans E de la stratégie mixte de A (par node locking).
  4. Rapporter médiane, P90, P99 et maximum par famille de spot (préflop / flop / turn / river × court / profond × HU / 3-way) et par « distance » au point de grille utilisé.
- **Calibrage du badge** : remplacer le binaire approché/exact par une indication quantifiée, p. ex. « approché (±0,05 bb typique) » d'après la médiane/P90 mesurés pour cette famille et cette distance ; au-delà d'un seuil de distance (P90 > seuil d'« imprécision » de l'échelle de notes), afficher « approximation grossière — calcul exact en cours » et **ne pas attribuer de note définitive** à la décision tant que l'exact n'est pas arrivé. Règle de cohérence : l'erreur d'approximation P90 doit rester inférieure à la moitié du seuil d'EV qui sépare deux notes, sinon la note affichée n'a pas de sens.
- **Densité de grille** : procéder par raffinement adaptatif — partir d'une grille grossière, mesurer, puis ajouter des points là où le P90 dépasse la cible (probablement tapis courts et SPR faibles, où la stratégie change vite) ; arrêter quand le gain marginal par Go de bibliothèque devient négligeable. Ces courbes « erreur vs taille de bibliothèque » sont la donnée d'entrée du plan de pré-calcul.
- **Contrôle continu en production** : chaque raffinement « approché → exact » réellement effectué pour l'utilisateur produit gratuitement une paire (A, E) ; enregistrer l'EV perdue correspondante dans une table `approx_audit` et afficher sa distribution dans la page « État ». La calibration s'améliore ainsi avec l'usage, sans campagne dédiée.
- **Référence « exacte » imparfaite** : E a lui-même une exploitabilité non nulle ; ne conclure à une erreur d'approximation que si l'EV perdue dépasse nettement l'exploitabilité de E (sinon bruit).

### Gaps
- Aucune source publique chiffrant l'erreur d'EV induite par un sous-ensemble de flops ou par l'interpolation de profondeur dans un cadre comparable n'a été recherchée ici (relève des chercheurs « postflop HU » et « plan de pré-calcul ») ; les seuils ci-dessus sont des propositions à calibrer.
- À 3 joueurs il n'existe pas de référence « exacte » calculable sur 8–24 Go pour les gros spots : l'erreur d'approximation ne pourra y être mesurée que sur des sous-jeux réduits (river, tapis courts).
