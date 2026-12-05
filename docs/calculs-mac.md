# Calculs du jalon 1.2 : procédure du Mac

Procédure pas à pas des calculs longs du jalon 1.2 (spec § 6.2, § 8.2, § 12, § 14), écrite le
2026-12-05 pour une session Claude Code sur le Mac de l'utilisateur (MacBook M2, 8 Go). Rien
d'ici n'a été lancé sur le Mac ni sur le VPS à la date d'écriture. Les commandes se lancent depuis
la racine du dépôt, à jour de `origin/main` ; `worker` désigne `./target/release/worker` (mis
dans le `PATH` au § 1).

Règles de l'utilisateur (spec § 12), à respecter à chaque étape :

- **Demander avant tout calcul de plus de 30 minutes** (estimation à l'appui).
- Le Mac entraîne parfois un réseau de neurones à côté : 2 à 4 fils, 2 500 Mo pour l'ouvrier.
- Le VPS ne pré-calcule jamais ; seul R3 y tourne, dans un conteneur jetable, avec son accord.
- Le PC fixe (16 Go) n'est allumé que ponctuellement : dire à l'utilisateur quand il servirait
  (solves de R2 au-delà de 2 500 Mo, contrôle de l'abstraction à 20 bb).
- Redéploiement du VPS seulement à sa demande.

## 0. Où en est-on : ce que la session cloud a peut-être déjà fait

Décision de l'utilisateur du 2026-12-05 (`docs/contexte/decisions.md`, tâche 13) : après le jalon,
la session Claude Code cloud construit les tables d'abstraction, lance R1 à R4 et une première
vague de profondeurs (les petites d'abord), puis publie :

| Quoi | Où |
|---|---|
| Identifiant des tables | champ `id` de `crates/engine/data/abstraction.json` sur `main` (au lieu de `unbuilt`) |
| Tables (`flop.bin`, `turn.bin`, `river.bin`, `manifest.json`, ≈ 140 Mo) | release GitHub `abstraction-<id>`, pièce jointe `abstraction-<id>.tar.gz` (fichiers à la racine de l'archive) |
| Solutions (`<sha256>.pfsol`, moins de 1 Mo chacune) | branche `calculs`, dossier `solutions/` |
| Rapports des bancs (JSON avec la machine) | branche `calculs`, dossier `mesures/` ; paragraphes markdown dans `docs/mesures-calcul.md` sur `main` |
| Liste des profondeurs faites, remarques | branche `calculs`, `LISEZMOI.md` |

La branche `calculs` ne contient que ces fichiers (branche orpheline, sans le code) ; `main` reste
sans solutions. Pour savoir ce qui existe :

```bash
git fetch origin
grep '"id"' crates/engine/data/abstraction.json     # "unbuilt" : tables pas encore construites
git ls-remote origin calculs                         # vide : la session cloud n'a rien publié
git ls-remote --tags origin 'abstraction-*'          # release des tables
git ls-tree -r --name-only origin/calculs | head     # si la branche existe
```

- `id` différent de `unbuilt` **et** release `abstraction-<id>` présente : chemin principal (§ 2 A).
- Sinon : repli, les tables se construisent sur le Mac (§ 2 B).
- Branche `calculs` présente : ses solutions s'importent au § 6, ses mesures se lisent avant de
  refaire R1 et R4 (§ 4).

## 1. Préparer le Mac

```bash
xcode-select --install          # une fois : compilateur C (aws-lc-sys, dépendance TLS de l'ouvrier)
git pull                        # main à jour (abstraction.json compris)
cargo build -p worker -p server --release
export PATH="$PWD/target/release:$PATH"   # « worker » ci-dessous, caffeinate compris
worker --help                   # aide en français de chaque commande : worker <commande> --help
```

Rust se règle seul par `rust-toolchain.toml`. Dossier de données par défaut `~/poker-solver-data/`
(`abstraction/`, `checkpoints/`, `solutions/`, `mesures/`), à changer par `--data-dir <dossier>`
avant la sous-commande (`worker --data-dir /Volumes/x selftest`). Rien de ce dossier ne va dans git.

Jeton de l'ouvrier, une fois (jamais dans git ni dans l'historique du shell) :

```bash
openssl rand -hex 32 > ~/.poker-solver-token && chmod 600 ~/.poker-solver-token
export WORKER_TOKEN=$(cat ~/.poker-solver-token)   # lu par worker run et push-mirror
```

`worker selftest --machine "Mac M2"` (≈ 1 min) : mains de 7 cartes, indexeurs, étage 4 (b) ; tout
doit être « conforme ». Rapport dans `~/poker-solver-data/mesures/`.

## 2. Tables d'abstraction

### A. Chemin principal : télécharger et vérifier

```bash
ID=$(sed -nE 's/.*"id": *"([^"]+)".*/\1/p' crates/engine/data/abstraction.json)
mkdir -p ~/poker-solver-data/abstraction /tmp/pf-tables
gh release download "abstraction-$ID" -R ElieBsd/poker-solver -p "abstraction-$ID.tar.gz" -D /tmp/pf-tables
#   sans gh : curl -fL -o /tmp/pf-tables/abstraction-$ID.tar.gz \
#     https://github.com/ElieBsd/poker-solver/releases/download/abstraction-$ID/abstraction-$ID.tar.gz
tar -xzf "/tmp/pf-tables/abstraction-$ID.tar.gz" -C ~/poker-solver-data/abstraction
worker abstraction verify
```

Attendu : « Tables conformes dans …/abstraction : identifiant `<ID>`, celui de
crates/engine/data/abstraction.json. » `verify` relit les quatre fichiers, recalcule leurs SHA-256
et l'identifiant, et le compare à celui **compilé dans le binaire** : recompiler après chaque
`git pull` qui change `abstraction.json`. Refus : retélécharger (archive tronquée) ; ne jamais
recopier dans `abstraction.json` l'identifiant de tables téléchargées qui ne correspondent pas.

### B. Repli : construire sur le Mac

Seulement si la session cloud n'a pas publié de tables (ou si l'utilisateur le demande).

```bash
worker abstraction build --threads 4
```

La commande affiche d'abord la durée estimée (session cloud : 8 min sur 4 fils, 15 à 17 min sur 2 ;
≈ 1,1 Go au plus fort) et s'arrête sans `--yes` au-delà de 30 minutes : demander alors l'accord de
l'utilisateur. Une construction interrompue reprend aux étapes déjà écrites. À la fin, elle affiche
l'identifiant ; s'il diffère de celui de `abstraction.json` :

1. recopier l'identifiant dans le champ `id` de `crates/engine/data/abstraction.json` ;
2. commiter seul ce fichier (`chore(engine): identifiant des tables d'abstraction`) et pousser sur
   `main` ;
3. recompiler (`cargo build -p worker -p server --release`), puis `worker abstraction verify`.

Attention : des tables construites sur le Mac peuvent avoir un autre identifiant que celles de la
session cloud (calcul flottant d'un autre processeur). Changer l'identifiant change la clé du
solveur : les solutions déjà publiées sur `calculs` ne serviraient plus (`push-mirror` les
« ignore »). Ne pas reconstruire si des tables publiées existent. Publier les nouvelles tables de
la même façon (release `abstraction-<id>`) pour le PC ou une autre machine.

## 3. Serveur local

Pendant les mesures et la campagne, l'ouvrier calcule pour un serveur local (spec § 8.2), base et
solutions sur disque pour survivre aux nuits :

```bash
mkdir -p ~/poker-solver-data/serveur
AUTH_MODE=dev BIND=127.0.0.1:8080 \
  DATABASE_URL=sqlite://$HOME/poker-solver-data/serveur/app.db \
  SOLUTIONS_DIR=$HOME/poker-solver-data/serveur/solutions \
  WORKER_TOKENS=mac:$(cat ~/.poker-solver-token) \
  WEB_DIR=web/build \
  ./target/release/server
```

Pas de `SOLVER_ABSTRACTION` : la clé du solveur prend l'identifiant des tables (`trivial` est
réservé au développement). La ligne de démarrage affiche la `solver_key` (`pf1-<id>-<arbre>`) ;
elle doit contenir l'identifiant de `abstraction.json`. Page « État » (facultative, pour suivre
la campagne) : construire le front une fois (`wasm-pack` requis, `cargo install wasm-pack` ;
puis `npm --prefix web ci && scripts/build-wasm.sh && npm --prefix web run build`), puis ouvrir
`http://127.0.0.1:8080/etat`. Sans front :
`curl -s http://127.0.0.1:8080/api/status | python3 -m json.tool`.

## 4. Mesures R1, R2, R4

Chaque banc écrit un rapport JSON (machine comprise) dans `~/poker-solver-data/mesures/` et
affiche à la fin un paragraphe markdown à coller dans `docs/mesures-calcul.md` (section
« Résultats », avec date et machine) ; commiter ce fichier sur `main` (`docs: mesures …`) et
recopier les JSON dans `mesures/` de la branche `calculs` (§ 6). Lire d'abord les mesures déjà
publiées par la session cloud : les refaire sur le Mac sert au débit propre au Mac (extrapolation
de la campagne), pas aux contrôles de valeurs déjà faits.

- **R1** (spec : « minutes » ; session cloud : ≈ 1 à 2,5 min par solve, 6 solves ici) :
  `worker bench r1 --threads 2,4,8 --machine "Mac M2"`. 32 bits demande ≈ 1,7 Go.
- **R2, partie Mac** (heures : accord préalable) :
  `worker bench r2 --max-ram-mb 2500 --soak 3600 --machine "Mac M2"`. Quatre solves tiennent dans
  2 500 Mo (estimations de la session cloud : 258, 895, 2 116 et 2 222 Mio), les six autres sont
  listés « pour le PC » (`worker bench r2 --max-ram-mb 12000` sur le PC). `--soak 3600` : solve
  d'une heure pour l'étranglement thermique.
- **R4** (dizaines de minutes à heures : accord au-delà de 30 min ; chaque résolution est plafonnée
  par `--max-seconds`, 1 800 s par défaut, deux graines par profondeur plus l'arbre GTO Wizard) :
  `worker bench r4 --depths 5,10,20 --threads 1,2,4 --machine "Mac M2"`. Exemple plus court à
  proposer : `--max-seconds 600 --gtow-max-seconds 600`. L'arbre GTO Wizard à 10 bb (spec § 13.6) :
  « ÉCHEC » s'affiche et se montre à l'utilisateur, sans rien changer aux valeurs attendues.

### Contrôle de l'abstraction (spec § 6.4) : choix de l'utilisateur

Mesuré à la tâche 13 (estimations `memory_usage()` de `postflop-solver` en 16 bits) : à 20 bb,
le contrôle demande **≈ 14 Gio pour `Ks7d2c` et `Td9c8s`, ≈ 4 Gio pour `9h6h3h`** ; à 10 bb,
6,2 et 1,8 Gio ; à 6 bb, 2,5 et 0,7 Gio. Par défaut (`--check-depth 20 --check-ram-mb 2500`), les
trois flops sont sautés sur le Mac et listés dans le rapport. Options, **à présenter sans
choisir** :

1. le lancer à 20 bb sur une machine d'au moins 16 Go : le PC (16 Go), ou la session cloud
   (15 Go : `9h6h3h` tient, les deux autres sont à la limite et peuvent ne pas tenir) avec
   `--check-ram-mb 14500` ;
2. une profondeur plus petite sur le Mac : `--check-depth 6` (2,5 / 0,7 Gio, tient dans
   2 500 Mio) ou `--check-depth 10 --check-ram-mb 6500` si le réseau de neurones ne tourne pas ;
3. garder le défaut (flops sautés) et le noter comme non fait.

### Présenter l'extrapolation (avant toute campagne)

Le rapport R4 donne, pour les 46 profondeurs, la RAM exacte (`min_ram_mb` : ≈ 650 à 710 Mo par
job avec les vraies tables, dans le budget de 2 500 Mo) et le temps jusqu'à la stabilité ajusté en
`a · S^b`. Présenter à l'utilisateur, avant de lancer quoi que ce soit (spec § 12) : temps total
estimé par nombre de fils, nombre de nuits de Mac, profondeurs à envoyer au PC, densité de la
grille ou tailles d'arbre éventuellement réduites. La campagne ne démarre qu'avec son accord, sur
les profondeurs qu'il valide.

## 5. Ce que fait la file

`POST /api/jobs` (bouton « Calculer les profondeurs manquantes » de la page « État », ou curl
ci-dessous) crée un job par profondeur manquante, dans l'ordre croissant ; la file les sert dans
l'ordre de création. Une profondeur déjà calculée pour la `solver_key` courante est ignorée, un
job en échec ou annulé repart de zéro. Un job dont `min_ram_mb` dépasse `--ram-mb` de l'ouvrier ne
lui est jamais donné (il reste en file, visible sur « État »). Chaque calcul s'arrête sur la
stabilité (0,02 bb, 1 point) ou au plafond de 12 h, écrit un point de contrôle toutes les 10 min,
copie la solution dans `~/poker-solver-data/solutions/` puis la téléverse.

```bash
# Seulement les profondeurs validées par l'utilisateur, par exemple :
curl -s -X POST http://127.0.0.1:8080/api/jobs -H 'Content-Type: application/json' \
  -d '{"kind":"preflop","depths":[5,6,7,8,9,10]}'
```

## 6. Campagne

1. **Importer ce que la session cloud a calculé** (si la branche `calculs` existe) :

   ```bash
   git worktree add ../poker-solver-calculs origin/calculs     # ou : git -C ../poker-solver-calculs pull
   worker push-mirror --server http://127.0.0.1:8080 --dir ../poker-solver-calculs/solutions
   ```

   Attendu : « téléversée » ou « déjà présente » pour chaque fichier. « ignorée (autre
   solver_key) » : tables ou arbre différents de ceux du serveur ; s'arrêter et comprendre (le
   plus souvent : binaires non recompilés après le `git pull` d'`abstraction.json`).
2. **Créer les jobs** des profondeurs validées (§ 5).
3. **Lancer l'ouvrier** sous `caffeinate -i` (pas de veille tant qu'il tourne ; garder le Mac
   branché et l'écran ouvert, fermer le capot met quand même en veille) :

   ```bash
   caffeinate -i worker run --server http://127.0.0.1:8080 --name mac --threads 4 --ram-mb 2500
   ```

   `--threads 2` quand le réseau de neurones tourne. Garder le même `--threads` d'une reprise à
   l'autre : avec un autre nombre de fils, le point de contrôle n'est pas repris et le job repart
   de zéro.
4. **Interrompre** : Ctrl+C une fois (point de contrôle écrit, job rendu à la file, sortie) ; la
   même commande reprend plus tard au point de contrôle (« Reprise au point de contrôle
   (itération N). »). Un arrêt brutal (veille, coupure) ne perd que les 10 dernières minutes : le
   job revient en file à l'expiration du bail (2 min) et reprend au dernier point de contrôle.
5. **Suivre** : page « État » ou `/api/status` (profondeurs « calculées », job en cours, itérations,
   stabilité, reste estimé).
6. **Publier les solutions du Mac** (facultatif, pour une autre machine ou une nouvelle session
   cloud) : les copier dans la branche `calculs`, commiter et pousser cette branche seule
   (autorisé par la décision du 2026-12-05) :

   ```bash
   cp ~/poker-solver-data/solutions/*.pfsol ../poker-solver-calculs/solutions/
   cp ~/poker-solver-data/mesures/*.json ../poker-solver-calculs/mesures/
   git -C ../poker-solver-calculs add solutions mesures
   git -C ../poker-solver-calculs commit -m "calculs: solutions et mesures du Mac"
   git -C ../poker-solver-calculs push origin HEAD:calculs
   ```

Profondeurs au-delà du budget ou à accélérer : le PC (16 Go, WSL2 s'il est sous Windows) lance
le même `worker run` vers le même serveur (adresse Tailscale du Mac, ou du VPS une fois
redéployé), avec son propre nom et son jeton (`WORKER_TOKENS=mac:…,pc:…` côté serveur).

## 7. R3 sur le VPS (accord de l'utilisateur ; mesure, pas pré-calcul)

Binaire Linux x86_64 de l'ouvrier, construit hors du VPS : de préférence par la session cloud
(Ubuntu 24.04, glibc 2.39) et joint à la release des tables (`worker-linux-x86_64`), sinon sur le
Mac dans un conteneur `linux/amd64` (colima, lent sous Rosetta) :
`docker run --rm --platform linux/amd64 -v "$PWD:/src" -w /src rust:1.100-bookworm cargo build -p
worker --release --target-dir /src/target-linux` (binaire `target-linux/release/worker`, glibc de
Debian 12, plus ancienne : il tourne aussi sous Ubuntu 24.04). Le copier sur le VPS, puis :

```bash
mkdir -p /tmp/r3
docker run --rm --memory 900m --memory-swap 900m --cpus 2 -v "$PWD/worker:/worker:ro" \
  -v /tmp/r3:/out ubuntu:24.04 /worker --data-dir /out bench r3 --max-ram-mb 900 --machine "VPS OVH"
cat /tmp/r3/mesures/*.json      # rapport ; recopier le paragraphe markdown affiché
rm -rf /tmp/r3 worker           # rien ne reste sur le VPS
```

(`sudo` devant `docker` sur le VPS, voir `docs/deploiement.md`.) Session cloud, à blanc : turn à
SPR 5 et 10 en 1,3 et 2,4 s, river instantanée, sous 40 Mio.

## 8. Redéploiement du VPS et copie vers le VPS (à la demande de l'utilisateur)

1. Sur `main` : `abstraction.json` porte l'identifiant des tables (§ 2). Mettre à jour le VPS comme
   d'habitude (`docs/deploiement.md`, « Installation réelle » : `git pull`, image construite avec le
   nouveau hash, `IMAGE` dans `.env`, `sudo docker compose up -d app`).
2. Dans `.env` du VPS : `WORKER_TOKENS=mac:<jeton>` (le même que le serveur local, ou un autre).
   `SOLUTIONS_DIR` est fixé par `compose.yml` (`/data/solutions`, dans le volume) ; ne jamais
   définir `SOLVER_ABSTRACTION` en production.
3. Vérifier : `curl -s https://<machine>.<tailnet>.ts.net:10000/api/health` (nouveau hash), puis
   la page « État » : clé du solveur avec l'identifiant des tables, aucune profondeur calculée.
4. Depuis le Mac (dans le tailnet), copier toutes les solutions, celles du Mac puis celles de la
   branche `calculs` (idempotent, à relancer après chaque reconstruction du VPS ou perte du
   volume ; les solutions ne sont pas dans la réplique Litestream, seule la base l'est) :

   ```bash
   S=https://<machine>.<tailnet>.ts.net:10000
   worker push-mirror --server $S
   worker push-mirror --server $S --dir ../poker-solver-calculs/solutions
   ```

   Attendu : « push-mirror : N fichier(s), N téléversé(s) … 0 ignoré(s) …, 0 erreur(s). » ;
   les profondeurs passent « calculées » sur la page « État » et les mains déjà saisies sont
   ré-analysées d'elles-mêmes.
5. Pour la suite de la campagne, l'ouvrier peut viser directement le VPS
   (`worker run --server $S …`) ; le VPS ne calcule rien, il reçoit.

## 9. Prompt pour une session Claude Code sur le Mac

À coller tel quel dans une session Claude Code ouverte à la racine du dépôt sur le Mac :

> Lis `CLAUDE.md`, `docs/contexte/etat.md` et `docs/calculs-mac.md`. Applique `docs/calculs-mac.md`
> dans l'ordre : § 0 (ce que la session cloud a publié), § 1, § 2 (A si les tables sont publiées,
> sinon B), § 3, puis § 4 en me demandant mon accord avant toute étape de plus de 30 minutes et en
> me présentant le choix du contrôle de l'abstraction et l'extrapolation de R4. Ne lance la
> campagne (§ 5, § 6) que sur les profondeurs que je valide, sous `caffeinate -i`. R3 (§ 7) et le
> VPS (§ 8) seulement si je le demande. Consigne les mesures dans `docs/mesures-calcul.md` et
> l'état dans `docs/contexte/etat.md`, commits sur `main` stagés par chemin explicite ; solutions
> et rapports JSON seulement sur la branche `calculs`.
