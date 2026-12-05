# Déploiement (VPS, Tailscale Serve, Litestream)

Procédure de la spec § 11. Les étapes 1 à 6 se font sur le VPS ou depuis le poste de développement ; les commandes sont à copier telles quelles (remplacer ce qui est entre `<…>`). Rien d'ici n'a été exécuté sur le VPS à la date d'écriture (2026-12-05) : l'image et les scripts ont été vérifiés en local (voir `docs/contexte/etat.md`).

Le dépôt GitHub est `ElieBsd/poker-solver` ; l'image est publiée par `.github/workflows/image.yml` à chaque push sur `main`, en `ghcr.io/eliebsd/poker-solver:<sha>` (hash court du commit, `linux/amd64`).

## 0. Construire l'image en local (facultatif)

Depuis la racine du dépôt. L'argument `GIT_HASH` donne la version affichée par `/api/health` (le dossier `.git` n'est pas dans l'image ; sans l'argument, elle vaut `+unknown`).

```bash
docker buildx build --load -f deploy/Dockerfile \
  --build-arg GIT_HASH=$(git rev-parse --short HEAD) -t poker-solver:dev .
```

(Sur le poste de développement, `docker buildx` n'est pas relié au CLI : utiliser `/opt/homebrew/bin/docker-buildx build …`.) Ajouter `--build-arg CARGO_BUILD_JOBS=3` pour limiter la charge ; compter 5 à 10 minutes à froid. Essai rapide :

```bash
docker run --rm -d --name ps-test -e AUTH_MODE=dev -e DATABASE_URL=sqlite:///tmp/t.db \
  -p 127.0.0.1:18080:8080 --memory 256m poker-solver:dev
sleep 3; curl -s 127.0.0.1:18080/api/health; curl -s -o /dev/null -w '%{http_code}\n' 127.0.0.1:18080/
docker rm -f ps-test
```

Attendu : `{"engine_version":"0.1.0+<hash>","status":"ok"}` puis `200`.

## 1. Tester le port 443, avant tout le reste

Sur le VPS (le site personnel y tourne peut-être déjà) :

```bash
sudo ss -ltnp | grep ':443 '            # qui écoute déjà sur le port 443 ?
tailscale serve --bg --https=443 http://127.0.0.1:8080
```

Vérifier ensuite que le site personnel répond toujours sur son adresse publique. S'il ne répond plus :

```bash
tailscale serve --https=443 off
tailscale serve --bg --https=8443 http://127.0.0.1:8080
```

et noter ici le port retenu (443 ou 8443) : l'adresse devient `https://<machine>.<tailnet>.ts.net:8443`. (Tant que l'application ne tourne pas, la commande `serve` enregistre quand même la règle ; l'ordre n'a pas d'importance pour ce test.) `tailscale serve status` montre la configuration en cours.

Port retenu : **10000** (2026-12-05). Sur le VPS, 443 et 8443 servent déjà d'autres applications, et Tailscale Serve n'accepte en HTTPS que 443, 8443 et 10000. Commande : `sudo tailscale serve --bg --https=10000 http://127.0.0.1:8080` ; adresse `https://<machine>.<tailnet>.ts.net:10000`.

## 2. Actions de l'utilisateur (une fois)

1. Console d'administration Tailscale, onglet DNS : activer **HTTPS Certificates**.
2. Renommer la machine avec un nom neutre (le nom figure dans les journaux publics de certificats) : console Tailscale, menu de la machine, « Edit machine name ».
3. Créer le compartiment de stockage objet compatible S3 et une clé d'accès limitée à ce compartiment (lecture et écriture). Noter le point d'accès (endpoint), le nom du compartiment, l'identifiant et le secret de la clé.
4. Le paquet GHCR est privé par défaut. Soit le rendre public (GitHub, Packages, `poker-solver`, Package settings, Change visibility : il ne contient aucun secret), soit créer un jeton classique avec la seule portée `read:packages` et, sur le VPS, `echo <jeton> | docker login ghcr.io -u <compte-github> --password-stdin`.

## 3. Installer sur le VPS

Depuis le poste de développement, copier le dossier `deploy/` :

```bash
scp -r deploy <utilisateur>@<machine>:poker-solver-deploy
```

Sur le VPS :

```bash
cd ~/poker-solver-deploy
cp .env.example .env
chmod 600 .env
nano .env        # IMAGE (hash court du dernier commit sur main, voir l'onglet Actions de GitHub),
                 # ALLOWED_LOGINS (votre adresse de connexion Tailscale), WORKER_TOKENS (1.2),
                 # REPLICA_*, LITESTREAM_*
docker compose pull
docker compose up -d
docker compose ps
curl -s http://127.0.0.1:8080/api/health
```

`ALLOWED_LOGINS` vide autorise tout compte du tailnet ; la comparaison avec l'en-tête `Tailscale-User-Login` ignore la casse. Ne jamais commiter `.env`.

### Variables des ouvriers de calcul (jalon 1.2)

À partir de la version 1.2. Calculs, copie des solutions vers le VPS et redéploiement qui les accompagne : `docs/calculs-mac.md` (§ 8).

- `WORKER_TOKENS` (`.env`, passée par `compose.yml`) : `nom:jeton,nom:jeton`, un jeton long et aléatoire par machine de calcul (`openssl rand -hex 32`). Vide : les routes `/api/worker/…` répondent 401 à tous. Ces routes n'exigent pas l'en-tête Tailscale (le jeton porteur suffit). Le nom est celui que l'ouvrier déclare (`worker run --name`). Une entrée mal formée arrête le serveur au démarrage.
- `SOLUTIONS_DIR` : dossier des solutions, fixé à `/data/solutions` (dans le volume `poker-data`) par l'image et par `compose.yml`, créé au démarrage ; rien à mettre dans `.env`. Hors de l'image, sans la variable, `AUTH_MODE=dev` prend `<dossier temporaire>/poker-solver-solutions`.
- `SOLVER_ABSTRACTION` : jamais en production (défaut : l'identifiant des tables de `crates/engine/data/abstraction.json`, compilé dans l'image : l'image doit être construite depuis un commit où ce fichier porte l'identifiant des tables réelles, pas `unbuilt`) ; `trivial` en développement et en bout en bout seulement.
- Les solutions ne sont pas dans la réplique Litestream (seule la base, donc le manifeste, l'est) : après une perte du volume, `worker push-mirror` depuis le Mac les re-téléverse (copie du Mac et branche `calculs`, `docs/calculs-mac.md` § 8).
- Aucun calcul ne tourne dans le conteneur `app` : l'image ne compile que `server`, qui ne lie ni `postflop-solver` ni le solveur préflop (contrôlé par la CI).
- `LEASE_S` (120) et `CLAIM_WAIT_S` (30) : bail d'un job et attente d'une revendication, en secondes ; défauts à garder.

### Installation réelle (2026-12-05)

L'image n'a pas été tirée de GHCR (paquet privé) mais construite sur le VPS depuis un clone du dépôt public :

```bash
git clone https://github.com/ElieBsd/poker-solver.git ~/poker-solver
cd ~/poker-solver
sudo docker build -f deploy/Dockerfile --build-arg CARGO_BUILD_JOBS=1 \
  --build-arg GIT_HASH=$(git rev-parse --short HEAD) -t poker-solver:$(git rev-parse --short HEAD) .
cd deploy && sudo docker compose up -d app
```

- Le paquet Docker d'Ubuntu n'a pas `buildx` : `docker build` passe par l'ancien constructeur (avertissement « legacy builder is deprecated »), qui construit les étapes l'une après l'autre. Avec `CARGO_BUILD_JOBS=1`, il faut 14 minutes, et la mémoire disponible n'est jamais descendue sous 2 Go (le VPS n'a pas de swap et fait tourner d'autres services).
- `.env` est dans `~/poker-solver/deploy/` avec `IMAGE=poker-solver:<hash>`. Litestream n'est pas encore configuré : ses variables portent des valeurs factices pour que compose accepte le fichier, et seul le service `app` est lancé. Une fois le compartiment créé, remplir les variables, puis lancer `sudo docker compose up -d`.
- Mise à jour : `git pull`, reconstruire avec le nouveau hash, changer `IMAGE` dans `.env`, puis `sudo docker compose up -d app`. Retour arrière : remettre l'ancien `IMAGE` (les anciennes images restent dans `docker images`).
- L'utilisateur `ubuntu` n'est pas dans le groupe `docker` : préfixer par `sudo`, y compris pour `deploy/check-exposure.sh`.

## 4. Contrôles d'exposition

À refaire après chaque changement de configuration.

```bash
./check-exposure.sh        # attendu : OK, code de sortie 0 (echo $?)
```

Puis à la main :

1. Depuis un appareil du tailnet : ouvrir `https://<machine>.<tailnet>.ts.net` (ajouter `:8443` si ce port a été retenu). Depuis le poste de développement : `curl -s https://<machine>.<tailnet>.ts.net/api/health` répond `status ok` (c'est le critère 5 de la spec).
2. Couper Tailscale sur cet appareil et recharger : la page ne doit **pas** s'ouvrir.
3. Depuis un téléphone en 4G (Wi-Fi coupé, Tailscale coupé), ouvrir `http://<ip-publique-du-VPS>:8080` et `https://<ip-publique-du-VPS>` : aucune réponse de l'application. Pour un scan complet depuis un autre réseau : `nmap -p 1-10000 <ip-publique>` ne doit pas montrer le port 8080.

## 5. Sauvegarde

Créer une session et 3 mains dans l'application, attendre une minute (Litestream réplique en continu), puis lancer :

```bash
./restore-test.sh
```

Attendu : `integrity_check: ok`, puis `hands: 3 = 3` et `OK` (code de sortie 0). Un écart donne `ÉCHEC` et un code non nul (si une main vient d'être saisie, réessayer après quelques secondes). Le script restaure la réplique dans un dossier temporaire, effacé ensuite ; il n'écrit rien en production. Export JSON à la demande : `curl -s -H 'Tailscale-User-Login: <login>' http://127.0.0.1:8080/api/export > export.json`.

## 6. Mesure de la mémoire (50 mains)

Sur le VPS, avec l'en-tête d'identité (le serveur n'est joignable qu'en local, `127.0.0.1:8080`). Le script crée une session, remet les tapis à 3 600 / 8 000 avant chaque main (sinon la session évolue et finit par ne plus pouvoir continuer), puis saisit 50 fois la main B :

```bash
H='Tailscale-User-Login: <login>'
J='Content-Type: application/json'
B=http://127.0.0.1:8080
sid=$(curl -fsS -H "$H" -H "$J" -X POST $B/api/sessions \
  -d '{"name":"Mesure mémoire","players":["Héros","Léa"],"hero_index":0,"start_stack":3600,"levels":[{"sb":200,"bb":400}]}' \
  | sed -E 's/.*"id":([0-9]+).*/\1/')
for i in $(seq 1 50); do
  curl -fsS -o /dev/null -H "$H" -H "$J" -X PATCH $B/api/sessions/$sid -d '{"stacks":[3600,8000]}'
  curl -fsS -o /dev/null -H "$H" -H "$J" -X POST $B/api/sessions/$sid/hands -d '{"line":"s k9s a","draft":false}'
done
docker stats --no-stream --format '{{.Name}} {{.MemUsage}}'
```

Attendu : `app` sous 256 MiB. Reporter la valeur dans la section « Mesures » ci-dessous. Depuis la version 1.2, refaire la mesure une fois la bibliothèque copiée (`docs/calculs-mac.md` § 8) : toutes les solutions copiées (46 quand la campagne est finie) sont chargées en mémoire au démarrage. Pour contrôler aussi le pic : `docker exec poker-solver-app-1 grep VmHWM /proc/1/status`.

L'API ne permet pas de supprimer une session : lancée sur le conteneur de production, la mesure y laisse une session « Mesure mémoire » définitive. Pour l'éviter, faire la mesure sur un conteneur jetable de la même image et avec les mêmes limites (`docker run -d --rm --name ps-mem -e AUTH_MODE=tailscale -e ALLOWED_LOGINS=t@x -e DATABASE_URL=sqlite:///tmp/m.db --memory 256m --memory-swap 256m --cpus 1 -p 127.0.0.1:18080:8080 <image>`, `B=http://127.0.0.1:18080`, login `t@x`), puis `docker rm -f ps-mem` ; c'est ainsi qu'a été faite la mesure du VPS du 2026-12-05 (jalon 1.1, tableau « Mesures »). Avec la bibliothèque 1.2, le conteneur jetable ne voit les solutions que si on les lui copie (`worker push-mirror` vers son port, jetons `WORKER_TOKENS` en variable du `docker run`).

Sans Docker (mesure de substitution du jalon 1.2, critère § 14.7, pas une mesure du VPS) : `cargo test -p server --release --test memory -- --nocapture` lance le binaire release, téléverse 46 solutions de la taille des vraies, saisit 50 mains à 10 profondeurs et lit le pic `VmHWM` du processus (Linux ; échoue au-delà de 256 Mio, et tourne dans la seconde passe de la CI). Il ne mesure pas la relecture des fichiers au démarrage (même décodage que le téléversement).

## 7. Mise à jour et retour arrière

```bash
cd ~/poker-solver-deploy
nano .env                  # IMAGE=ghcr.io/eliebsd/poker-solver:<nouveau-hash>
docker compose pull && docker compose up -d
curl -s http://127.0.0.1:8080/api/health        # engine_version doit afficher le nouveau hash
```

Retour arrière : remettre dans `.env` l'étiquette de l'image précédente (garder la liste des hash déployés ci-dessous) et relancer les deux commandes. Les migrations de la base ne reviennent pas en arrière : ne revenir qu'à une image dont le schéma est compatible.

Hash déployés : _à noter à chaque mise à jour_.

## Mesures

| Date | Machine | Conditions | `app` (MemUsage) |
|---|---|---|---|
| 2026-12-05 | MacBook Apple M2, colima arm64 (mesure **locale**, pas celle du VPS) | image `poker-solver:dev`, compose avec `mem_limit: 256m`, 50 mains `s k9s a` (même solution en cache), `docker stats` juste après | 1,8 à 2,3 MiB ; pic du processus (`VmHWM`) 7,5 Mo |
| 2026-12-05 | VPS (x86_64, 2 vCPU, 3,8 Go, Ubuntu 26.04, Docker 29.1) | image `poker-solver:311a7ad` construite sur le VPS, conteneur jetable aux mêmes limites (256 Mio, 1 CPU), 50 mains `s k9s a` en 1,7 s, `docker stats` juste après | 2,0 MiB ; pic du processus (`VmHWM`) 8,9 Mo ; conteneur de production au repos : 1,3 MiB |
| 2026-12-05 | Session cloud, 4 vCPU x86_64 (Ubuntu 24.04), **sans Docker** (démon absent) : mesure de substitution du critère § 14.7 | binaire `server` release (commit `2e37d71` + tâche 17), base SQLite sur disque, 46 profondeurs téléversées (solutions brouillées, 3,1 Mo de fichiers), 50 mains `s k9s a` de 5 à 150 bb en 0,33 à 0,46 s (`tests/memory.rs`), trois passages | RSS 9,0 à 9,1 Mio au démarrage, 14,5 à 14,7 Mio bibliothèque chargée, 14,8 à 15,0 Mio après les mains ; pic (`VmHWM`) 14,8 à 15,0 Mio |

## Pièges connus

- `docker compose` lit `.env` dans le dossier de `compose.yml` : lancer toutes les commandes depuis ce dossier.
- Le volume `poker-data` est partagé par `app` et `litestream` (la base est en mode WAL) : ne jamais ouvrir `/data/app.db` en écriture depuis un troisième processus.
- `docker compose down -v` supprime le volume, donc la base : à ne faire qu'après vérification de la réplique (`restore-test.sh`).
