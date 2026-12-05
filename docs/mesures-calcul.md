# Mesures de calcul (R1 à R4, selftest)

Résultats des mesures de la spec 1.2 § 12 et des contrôles longs (§ 13.7). Chaque résultat porte
sa date et sa machine ; les rapports bruts (JSON, machine comprise) sont produits par l'ouvrier
dans `<données>/mesures/` (`~/poker-solver-data/mesures/` par défaut). Le paragraphe markdown
affiché à la fin de chaque banc se colle tel quel dans la section « Résultats ».

## Comment lancer

Compiler l'ouvrier en natif : `cargo build -p worker --release` (binaire `target/release/worker`).
Options complètes : `worker bench <r1|r2|r3|r4> --help`. `--machine "Mac M2"` nomme la machine dans
le rapport ; `--out f.json` choisit le fichier.

- **selftest** (≈ 1 min sur 4 fils) : `worker selftest`. Mains de 7 cartes, indexeurs flop, turn
  et river exhaustifs, étage 4 (b).
- **R1** (minutes à dizaines de minutes) : `worker bench r1 --threads 2,4,8 --machine "Mac M2"`.
  Flop `Qh8d3c`, pot 10 bb, tapis 20 bb, 50 % et ×2,5 ; 16 puis 32 bits pour chaque nombre de fils ;
  au plus `--max-iterations` (2 000) et `--max-seconds` (1 800) par solve.
- **R2** (heures, accord de l'utilisateur) : `worker bench r2 --max-ram-mb 2500 --soak 3600`. Les
  solves estimés au-dessus du budget sont listés « pour le PC » (y relancer `worker bench r2
  --max-ram-mb 12000`).
- **R3** (VPS, accord de l'utilisateur, conteneur jetable plafonné à 900 Mo) : binaire Linux x86_64
  construit ailleurs (par exemple dans la session cloud, Ubuntu 24.04), copié sur le VPS, puis :
  `docker run --rm --memory 900m --memory-swap 900m --cpus 2 -v "$PWD/worker:/worker:ro" -v
  /tmp/r3:/out ubuntu:24.04 /worker --data-dir /out bench r3 --max-ram-mb 900 --machine "VPS OVH"`,
  rapport dans `/tmp/r3/mesures/`, conteneur et dossier retirés ensuite. (Procédure complète du Mac
  et du VPS : `docs/calculs-mac.md`.)
- **R4** (dizaines de minutes à heures selon `--max-seconds`, accord au-delà de 30 min) : tables
  d'abstraction en place (`worker abstraction verify`), puis `worker bench r4 --depths 5,10,20
  --threads 1,2,4 --machine "Mac M2"`. Contrôle de l'abstraction à `--check-depth` (20 bb) dans
  `--check-ram-mb` (2 500 Mio, budget du processus entier : ce qu'il occupe déjà et une marge de
  512 Mio sont déduits) ; essai « à blanc » : `--abstraction trivial`. Code de sortie 3 si l'arbre
  GTO Wizard est en « ÉCHEC » (la campagne s'arrête). Tous les bancs réécrivent leur rapport
  après chaque mesure (`"complete": false` jusqu'à la fin).

## Résultats

### selftest (2026-12-05, session cloud, 4 vCPU x86_64) — à refaire sur le Mac

`worker selftest` : tous conformes en 52,5 s (Intel Xeon 2,10 GHz, 4 fils logiques, 15,7 Go) :
mains de 7 cartes (comptes exacts du § 13.1) 0,75 s ; indexeur flop 0,50 s, turn 5,1 s, river 46,1 s
(1 286 792, 13 960 050 et 123 156 254 indices, aucun échec d'aller-retour) ; étage 4 (b) 0,01 s :

| b | Bluff (attendu) | Call (attendu) | Exploitabilité |
|---|---|---|---|
| 0,33 | 0,2481 (0,248120) | 0,7525 (0,751880) | 0,0048 % du pot |
| 0,5 | 0,3337 (0,333333) | 0,6667 (0,666667) | 0,0044 % du pot |
| 1 | 0,5000 (0,500000) | 0,5002 (0,500000) | 0,0050 % du pot |
| 2 | 0,6665 (0,666667) | 0,3333 (0,333333) | 0,0050 % du pot |

### R1 « à blanc » (2026-12-05, session cloud, 4 vCPU x86_64) — à refaire sur le Mac

`worker bench r1 --threads 4 --max-seconds 300` (≈ 5 min ; 2 et 8 fils non mesurés ici, 4 vCPU).

Machine : session cloud, 4 vCPU x86_64 (linux x86_64, 4 fils logiques, 16 Go, Intel(R) Xeon(R) Processor @ 2.10GHz), 2026-12-05. `postflop-solver` 9d1509f. Flop `Qh8d3c`, pot 10 bb, tapis 20 bb (SPR 2), mise 50 % et relance ×2,5 à chaque street (tapis seulement quand une relance dépasse le tapis), ranges de 1 001 (BB) et 1 001 (SB) combos ; DCFR, exploitabilité mesurée toutes les 10 itérations (temps compris), au plus 2 000 itérations. Pic de RAM : `getrusage` du processus (base avant le premier solve : 6,4 Mio).

| Précision | Fils | `memory_usage()` | Pic RSS | 0,5 % | 0,3 % | 0,1 % |
|---|---|---|---|---|---|---|
| 16 bits | 4 | 835 Mio | 845 Mio | 49,4 s (70 it.) | 55,8 s (80 it.) | 124,8 s (140 it.) |
| 32 bits | 4 | 1 642 Mio | 1 655 Mio | 68,8 s (60 it.) | 109,0 s (110 it.) | 148,5 s (180 it.) |

Lecture : le pic réel dépasse `memory_usage()` de 10 à 13 Mio (1 %) ; 16 bits deux fois plus
petit et, ici, pas plus lent (moins de mémoire à parcourir). Le rapport § 4.1 estimait ce flop
à 0,42 Gio et 17 s (t_ref, 6 fils de Ryzen) : 2 fois plus de mémoire et ≈ 3 fois plus de temps
sur 4 vCPU partagés.

### R2 : estimations de mémoire seulement (2026-12-05, session cloud) — solves à lancer sur le Mac

`worker bench r2 --max-ram-mb 1` (tout sauté, estimations `memory_usage()` en 16 bits, ranges
supposées de `bench.rs`) : 3-bet 50 bb T3 258 Mio ; open payé 10 bb T3 895 Mio ; 3-bet 150 bb T2
2 116 Mio ; open payé 50 bb T1 2 222 Mio ; limpé 20 bb rainbow T1 2 980 Mio ; limpé 12 bb bicolore
T2 4 478 Mio ; open payé 20 bb T2 4 602 Mio ; limpé 50 bb T1 5 777 Mio ; limpé 12 bb rainbow T2
7 349 Mio (5,6 Gio au rapport) ; limpé 150 bb T1 11 035 Mio. Avec le budget de 2 500 Mo du Mac,
quatre solves tournent sur le Mac, six vont au PC (16 Go), qui les tient tous.

### R3 « à blanc » (2026-12-05, session cloud, 2 fils sur 4 vCPU x86_64) — à refaire sur le VPS

`worker bench r3 --threads 2` (hors conteneur ; plafond 900 Mio respecté par l'estimation) :

| Spot | Précision | Mémoire | Pic RSS (processus) | Construction | Résolution | Total |
|---|---|---|---|---|---|---|
| Turn, 2 tailles, SPR 5 | 32 bits | 19 Mio | 25 Mio | 0,00 s | 1,28 s (140 it.) | 1,30 s |
| Turn, 2 tailles, SPR 10 | 32 bits | 28 Mio | 36 Mio | 0,00 s | 2,34 s (160 it.) | 2,36 s |
| River, 3 tailles, SPR 2 | 32 bits | 0,2 Mio | 36 Mio | 0,00 s | 0,00 s (50 it.) | 0,00 s |

### R4 « à blanc » (2026-12-05, session cloud, 4 vCPU x86_64) — à refaire sur le Mac avec les tables

`worker bench r4 --abstraction trivial --depths 6,20 --threads 1,4 --rate-seconds 2 --first-check
20000 --max-seconds 20 --eval-samples 100000 --check-samples 200 --gtow-max-seconds 20` (1 min
54 s) : vérifie la chaîne complète, pas les valeurs. Débits MCCFR : 6 bb 394 961 / 894 847 it/s
(1 / 4 fils), 20 bb 204 962 / 273 515 it/s ; pic RSS 13 puis 230 Mio. Les résolutions s'arrêtent
au plafond de 20 s (stabilité et écart entre graines loin du critère, l'abstraction triviale ne
distingue aucune main après le flop), l'arbre GTO Wizard sort « ÉCHEC », les trois flops du
contrôle sont sautés (mémoire, ci-dessous) et l'extrapolation, ajustée sur des durées plafonnées,
n'a pas de sens.

### Contrôle de l'abstraction : mémoire de `postflop-solver` (2026-12-05, session cloud) — estimations

`memory_usage()` en 16 bits de l'arbre limp/check (tailles postflop `v1` : 50 % et 100 % du pot,
relance ×3, tapis), ranges larges (abstraction triviale, résolution de quelques secondes) :

| S | `Ks7d2c` et `Td9c8s` | `9h6h3h` |
|---|---|---|
| 6 bb | 2 496 Mio | 733 Mio |
| 10 bb | 6 162 Mio | 1 790 Mio |
| 12 bb | 7 931 Mio | 2 300 Mio |
| 20 bb | 14 034 Mio | 4 056 Mio |

À 20 bb (spec § 6.4), aucun flop ne tient dans le budget du Mac (2 500 Mo) ; les deux non
monocolores dépassent aussi les 15 Go de la session cloud, et même 16 Go une fois comptés le
processus et la marge (revue finale du jalon : le budget compte le processus entier). Choix à présenter à l'utilisateur avec
R4 (profondeur plus petite par `--check-depth`, PC, ou ranges réduites).
