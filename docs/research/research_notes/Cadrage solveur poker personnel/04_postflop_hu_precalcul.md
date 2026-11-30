# Postflop heads-up à grande échelle et bibliothèque de solutions pré-calculées (NLHE, état novembre 2026)

> **Conventions de lecture.** « Cité » = lu dans la source liée. « Code » = lu directement dans le code source de `b-inary/postflop-solver` (dépôt cloné le 30/11/2026, non compilé ni exécuté). « ESTIMATION » = calcul fait par moi, à partir (1) d'une ré-implémentation Python des règles de construction d'arbre et de la formule mémoire de postflop-solver (compte de nœuds uniquement, pas de solve), validée sur un seul exemple documenté (11,83 Mo modélisés contre 11,50 Mo annoncés dans `examples/file_io.rs`, soit +3 %), et (2) d'un seul benchmark public de vitesse (Ryzen 7 3700X). Aucun temps de solve n'a été mesuré sur le M2, le VPS, le PC ou l'ARM Oracle : tous ces temps sont des extrapolations, à ±×2 près au mieux. Les tailles de ranges par ligne préflop sont des hypothèses en attendant les solutions préflop.
> Abréviations d'arbres utilisées partout : **T1** = 1 taille par street (flop 33 %, turn 66 %, river 75 %, raise 3x) ; **T1.5** = flop 33/75 %, turn 75 %, river 50/125 %, raise 3x ; **T2** = flop 33/75 %, turn 50/100 %, river 50/100 %, raise 3x ; **T3** = flop 33/66/100 %, turn 33/75/125 %, river 33/75/150 %, raises 50 % et 100 % pot. Tous avec `add_allin_threshold = 1.5`, `force_allin_threshold = 0.15`, `merging_threshold = 0.1`.

## 1. Isomorphisme de flops : 22 100 → 1 755, canonicalisation, poids, isomorphisme turn/river dans un solve

### Takeaway
Il y a 22 100 flops bruts et 1 755 flops stratégiquement distincts ; la canonicalisation se fait par permutation de couleurs, chaque classe pesant 4, 12 ou 24 flops bruts. postflop-solver applique en plus, sans perte, l'isomorphisme de couleurs sur les cartes turn et river à l'intérieur d'un solve, ce qui réduit le nombre de runouts d'environ 30 % en moyenne (estimation).

### Cited Findings
- 22 100 flops possibles, dont 1 755 stratégiquement distincts. — [PioSOLVER, « Flop Subsets » (2015)](https://piosolver.com/blog/2015-11-05-flop-subsets/)
- Les rapports agrégés de GTO Wizard couvrent « all 1755 strategically different flops », pondérés par leur probabilité réelle. — [GTO Wizard Help, Aggregate Reports](https://help.gtowizard.com/aggregate-reports-guide/)
- Algorithme de référence pour l'indexation canonique : K. Waugh, « A Fast and Optimal Hand Isomorphism Algorithm », Computer Poker and Imperfect Information Symposium, AAAI 2013 ; la bibliothèque C associée mappe les mains vers un index identique pour toutes les mains isomorphes (permutation de couleurs et ordre des cartes dans un tour). — [kdub0/hand-isomorphism](https://github.com/kdub0/hand-isomorphism)
- postflop-solver ne fait aucune abstraction, mais « isomorphic chances (turn and river deals) are combined into one » ; exemple donné : sur un flop monotone, deux des trois couleurs absentes peuvent être sautées. — [postflop-solver README](https://github.com/b-inary/postflop-solver)
- Code : deux couleurs sont déclarées isomorphes si elles portent le même ensemble de rangs sur le board courant **et** si les deux ranges sont symétriques pour ces couleurs (`is_suit_isomorphic`) ; les cartes de la couleur redondante sont sautées et leurs valeurs obtenues par échange d'indices de mains (`isomorphism_swap_*`). Le test est refait après chaque turn pour les rivers. — [src/card.rs](https://github.com/b-inary/postflop-solver/blob/main/src/card.rs), [src/solver.rs](https://github.com/b-inary/postflop-solver/blob/main/src/solver.rs)

### Inferences
- **Canonicalisation pratique (clé de bibliothèque)** : trier les 3 cartes par rang décroissant, puis renommer les couleurs dans l'ordre de première apparition (a, b, c). On obtient un identifiant du type `AaKa7b`. Il faut garder la permutation de couleurs appliquée pour traduire les mains du joueur (et les cartes turn/river) dans le repère canonique, puis revenir.
- **Poids par classe (mon calcul, vérifié : total 1 755 classes et 22 100 flops)** :

| Type de flop | Classes | Poids (flops bruts par classe) | Flops bruts | Part |
|---|---|---|---|---|
| Non pairé, rainbow | 286 | 24 | 6 864 | 31,1 % |
| Non pairé, bicolore | 858 | 12 | 10 296 | 46,6 % |
| Non pairé, monotone | 286 | 4 | 1 144 | 5,2 % |
| Pairé, rainbow | 156 | 12 | 1 872 | 8,5 % |
| Pairé, bicolore | 156 | 12 | 1 872 | 8,5 % |
| Brelan | 13 | 4 | 52 | 0,2 % |

- **Effet de l'isomorphisme turn/river sur la taille d'un solve (ESTIMATION, ré-implémentation de la règle de `card.rs`, ranges symétriques en couleurs)** : turns conservées / runouts turn×river conservés = rainbow 49 / 2 316 ; bicolore 36 / 1 417 ; monotone 23 / 675 ; pairé rainbow 37 / 1 452 ; pairé bicolore 36 / 1 406 ; brelan 25 / 732 (brut : 49 / 2 352). Moyenne pondérée : 39,4 turns et 1 658 runouts, soit −30 %. Conséquence : un flop rainbow coûte environ 1,4 fois la moyenne en RAM et en temps, un monotone 0,4 fois.
- L'isomorphisme interne exige des ranges symétriques en couleurs : c'est le cas des ranges issues du préflop, mais plus forcément d'un sous-jeu turn/river re-résolu avec des ranges filtrées par les actions du flop (les ranges dépendent alors des couleurs du board, la réduction est moindre).

### Gaps
- Je n'ai pas pu ouvrir le PDF de l'article de Waugh (seul le README du dépôt a été lu) ; le nombre 1 755 vient de PioSOLVER et de GTO Wizard, pas de l'article.

## 2. Sous-ensembles représentatifs de flops et mapping d'un flop quelconque vers le plus proche

### Takeaway
Les sous-ensembles publiés (PioSOLVER : 25, 49, 75, 95, 184 flops, puis 3 à 362 dans l'installateur) sont optimisés pour reproduire des **agrégats** (EV et équité préflop sur l'ensemble des flops), pas pour servir de « plus proche voisin » ; aucune mesure publique de l'erreur commise en jouant un flop avec la stratégie d'un flop voisin n'a été trouvée. Il faut donc traiter le mapping comme une réponse « approchée » à affiner par un solve exact.

### Cited Findings
- Méthode PioSOLVER : définir des métriques (équité contre range complète, contre 50 % de la range, contre AA… et EV réelles sur les 1 755 flops), puis recherche aléatoire par mutations d'un sous-ensemble de N flops, score = somme des carrés des écarts d'EV sur toutes les mains ; un mélange EV + équité marche mieux que l'un ou l'autre seul ; données séparées en apprentissage et test. — [PioSOLVER, « Flop Subsets »](https://piosolver.com/blog/2015-11-05-flop-subsets/)
- Tailles publiées dans l'article : 25, 49, **75**, 95 et 184 flops (le brief mentionnait 74 ; l'article dit 75). Le sous-ensemble de 184 « performs really well » ; celui de Tipton (103 flops, construit par contraintes de fréquence de cartes et de textures) est « on par with our 25 element subsets ». L'article ne donne **aucun chiffre d'erreur dans le texte** (comparaisons uniquement en images) et ne décrit pas les poids. — [PioSOLVER, « Flop Subsets »](https://piosolver.com/blog/2015-11-05-flop-subsets/)
- Les sous-ensembles du dossier `preflop_subsets` de l'installation « perform much better than those from the article » et vont de 3 à 362 flops. Usage visé : estimer les EV préflop et alimenter un solveur préflop. — [PioSOLVER, « Flop Subsets »](https://piosolver.com/blog/2015-11-05-flop-subsets/)
- Mise en garde des développeurs (extrait de moteur de recherche, page non récupérable : HTTP 403) : le seul but des sous-ensembles est d'approcher équité, EV et stratégie préflop, et il est faux de penser que chaque flop du sous-ensemble « représente » un groupe de flops. — [2+2, fil « Piosolver preflop solving »](https://forumserver.twoplustwo.com/15/poker-theory-amp-gto/piosolver-preflop-solving-1809016/)
- GTO Wizard résout les 1 755 flops pour sa bibliothèque et ses rapports agrégés. — [GTO Wizard Help, Aggregate Reports](https://help.gtowizard.com/aggregate-reports-guide/)
- GTO Wizard vend des rapports agrégés personnalisés sur les 1 755 flops, « solved in minutes », coût minimal 175 crédits, « roughly 1¢ per flop » (moteur neuronal, pas CFR classique). — [GTO Wizard, Custom Aggregated Reports](https://blog.gtowizard.com/introducing_custom_aggregated_reports/)
- Exemple de sensibilité à l'arbre plutôt qu'au flop : sur les 1 755 flops BTN vs BB, c-bet ≈ 53 % avec une mise minimale de 33 % contre ≈ 64 % avec 27 %. — [GTO Wizard, « Why doesn't my solution match GTO Wizard? »](https://blog.gtowizard.com/why-doesnt-my-solution-match-gto-wizard/)

### Inferences
- **Recommandation de sous-ensemble** : prendre les fichiers de poids PioSOLVER (95 ou 184 flops) comme liste de départ, car ils sont pondérés et éprouvés pour les agrégats. Les compléter par les flops les plus fréquents en jeu réel pour l'utilisateur. Attention : ces sous-ensembles ont été optimisés sur des ranges 6-max 100 bb, pas sur des ranges HU courtes ; rien ne garantit la même qualité ici.
- **Méthode de mapping proposée (non mesurée)**, en trois niveaux : (1) correspondance exacte sur l'identifiant canonique ; (2) sinon plus proche voisin dans le sous-ensemble par distance de traits : même classe de couleurs (rainbow / bicolore / monotone) et même classe d'appariement imposées, puis distance pondérée sur carte haute, 2e et 3e rangs, connectivité (écarts entre rangs, tirages quinte possibles) ; (3) mieux : distance entre distributions d'équité des deux ranges du scénario sur chaque flop (histogrammes d'équité range contre range, distance EMD), peu coûteuse à pré-calculer pour les 1 755 flops de chaque scénario.
- Le mapping ne peut donner que la stratégie d'une main « équivalente » approximative (la même main n'a pas la même force sur deux flops différents). Il vaut mieux afficher la stratégie par catégorie de main (paire max, tirage couleur…) ou lancer tout de suite le solve exact, et marquer le résultat « approché ».
- Vu le coût d'un solve flop à tapis courts (10 s à 2 min sur un ouvrier, voir § 4), le mapping n'est qu'un palliatif d'attente, pas une source de notes d'EV.

### Gaps
- Aucune mesure publique trouvée de l'erreur (EV ou fréquences) introduite par le mapping vers un flop voisin. À mesurer soi-même : résoudre 20 à 30 flops hors sous-ensemble et comparer.
- Les tailles de sous-ensembles GTO Wizard (25, 49, 85, 184) apparaissent dans un extrait de recherche mais pas dans les pages que j'ai pu lire ; non confirmé.
- Pas de travail académique trouvé sur le clustering de flops entiers (k-means sur textures ou EMD) avec erreurs chiffrées ; la littérature d'abstraction porte sur les mains, pas sur le choix de flops représentatifs.

## 3. Que pré-calculer : (a) sous-ensemble complet, (b) 1 755 flops grossiers, (c) flop seul + re-solve turn/river à la demande

### Takeaway
Le stockage complet d'un solve flop est hors budget (0,1 à plus de 1 Go par flop) ; le bon compromis est (c) : résoudre l'arbre entier mais ne garder que la couche flop (50 à 300 Ko bruts par flop) et, en option, la couche turn (quelques Mo), puis re-résoudre turn et river à la demande, comme le font PioSOLVER (« saves without rivers/turns ») et GTO Wizard (rivers re-résolues en temps réel). postflop-solver le permet nativement avec `set_target_storage_mode`.

### Cited Findings
- Code : mémoire d'un solve = `B × (2·num_storage + num_storage_ip + num_storage_chance) + divers`, avec B = 4 octets (f32) ou 2 octets (i16 compressé) ; `num_storage` = somme sur les nœuds de décision de (nombre d'actions × nombre de mains du joueur) ; deux tableaux de cette taille (stratégie cumulée ; regrets, remplacés par les cfvalues/EV après `finalize`). — [src/game/base.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/base.rs), [src/game/mod.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/mod.rs)
- Code : sauvegarde complète (mode `River`) = uniquement le tableau des stratégies + la liste des nœuds ; les EV sont recalculées au chargement par un `finalize()` (un parcours complet de l'arbre, mémoire complète réallouée). — [src/game/serialization.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/serialization.rs)
- Code : `set_target_storage_mode(BoardState::Turn)` (ou `Flop`) tronque la sauvegarde : stratégies + cfvalues des seuls nœuds jusqu'à cette street, les nœuds suivants ne sont pas écrits ; l'arbre rechargé « cannot access information after the river deal ». Exemple documenté (arbre turn) : 11,50 Mo complet contre 0,79 Mo tronqué. — [examples/file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)
- Format de fichier : en-tête + corps bincode, compression zstd optionnelle (niveau 1 à 22, feature `zstd`, désactivée par défaut). — [src/file.rs](https://github.com/b-inary/postflop-solver/blob/main/src/file.rs)
- Chargement d'une sauvegarde de 1,8 Go : environ 1 s avec `load_data_from_file` sur MacBook Pro M2 Max. — [postflop-solver issue #31](https://github.com/b-inary/postflop-solver/issues/31)
- PioSOLVER 3.12 (28/10/2026) : une sauvegarde sans rivers re-résout la river à l'ouverture, une sauvegarde sans turns re-résout la turn ; sauvegardes sans rivers ≈ 20 à 35 fois plus petites qu'avant la compression de la 3.10, sans turns ≈ 8 à 16 fois ; 100 à 200 itérations suffisent souvent pour une river ; les lignes rares sont re-résolues « en secondes ». — [PioSOLVER 3.12](https://piosolver.com/blog/2026-10-28-piosolver-3.12/)
- GTO Wizard : les rivers sont « re-solved in real time to 0.1% Nash Distance ». — [GTO Wizard AI Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/)

### Inferences
- **Disque par flop résolu (ESTIMATION, 16 bits, avant zstd, pour 1 000 mains par joueur, flop moyen ; linéaire en nombre de mains)** :

| Arbre, SPR | RAM du solve | (a) Sauvegarde complète (stratégie seule) | Sans rivers (flop + turn, stratégie + EV) | (c) Flop seul (stratégie + EV) |
|---|---|---|---|---|
| T1, SPR 1 | 0,17 Gio | 78 Mo | 4,9 Mo | 0,09 Mo |
| T1, SPR 3,5 | 1,05 Gio | 505 Mo | 13 Mo | 0,09 Mo |
| T1, SPR 10 | 2,6 Gio | 1,26 Go | 29 Mo | 0,12 Mo |
| T2, SPR 2 | 1,1 Gio | 520 Mo | 19 Mo | 0,17 Mo |
| T2, SPR 5 | 4,3 Gio | 2,1 Go | 45 Mo | 0,23 Mo |
| T2, SPR 10 | 9,4 Gio | 4,6 Go | 64 Mo | 0,25 Mo |
| T3, SPR 3,5 | 5,9 Gio | 2,8 Go | 66 Mo | 0,36 Mo |

- **(a) Sous-ensemble résolu et stocké en entier** : exclu. 184 flops × 0,5 à 2 Go = 90 à 370 Go pour un seul scénario.
- **(b) Les 1 755 flops avec petit arbre** : le stockage n'est pas le problème si on ne garde que la couche flop (1 755 × ~0,1 Mo ≈ 0,2 Go par scénario) ; c'est le calcul qui limite (1 755 solves par scénario, voir § 8). Faisable pour les tapis courts sur 1 à 2 mois de calcul gratuit.
- **(c) Couche flop stockée + re-solve** : recommandé. Parcours d'une main : décision flop = lecture bibliothèque ; décision turn = solve turn+river à la demande avec les ranges issues de la stratégie flop (1 à 30 s selon machine, § 4) ; décision river = solve river (moins d'une seconde), qui a besoin des ranges sorties de la turn, donc du solve turn précédent.
- Le re-solve d'un sous-jeu avec les ranges d'entrée fixées par la stratégie amont est exact pour ce sous-jeu, mais peut choisir un autre équilibre que le solve complet d'origine ; les EV de la couche flop et celles du re-solve turn peuvent donc différer d'un montant de l'ordre de l'exploitabilité.
- Une **couche turn** (stratégies sans EV, 1 octet par main-action) coûte ≈ 1 à 14 Mo bruts par flop-scénario (≈ 4 Mo en moyenne) : stockable seulement pour un petit sous-ensemble (§ 8).

### Gaps
- Taux de compression zstd réel sur des stratégies quantifiées : non mesuré (aucun chiffre public pour postflop-solver). Le facteur 20–35 de PioSOLVER porte sur son propre format et ne se transpose pas directement.
- Pas de fonction intégrée « re-résoudre la river d'une sauvegarde tronquée » dans postflop-solver : il faut construire un nouveau `PostFlopGame` (état initial `Turn` ou `River`, ranges = poids au nœud, pot et tapis ajustés). À écrire.

## 4. Benchmarks et estimations temps / RAM par type de solve (M2 8 Go, VPS, ARM Oracle, PC)

### Takeaway
Seul benchmark public exploitable : Desktop Postflop résout un arbre flop de 1,27 Go (32 bits) à 0,3 % du pot en 25 s sur 6 threads de Ryzen 7 3700X (15,6 s sur 16 threads), sans ralentissement en mode 16 bits (679 Mo). Par règle de trois (ESTIMATION), le M2 résout un flop à tapis courts en 10 s à 2 min et tient en RAM jusqu'à SPR ≈ 5 avec 2 tailles ou SPR ≈ 20 avec 1 taille ; le VPS peut faire les rivers (moins d'une seconde) et les turns à petit SPR (quelques secondes à quelques dizaines), pas les flops au-delà de SPR ≈ 1,5.

### Cited Findings
- Benchmark de l'auteur (Windows 10, Ryzen 7 3700X, preset « 3betpotFAST » de PioSOLVER), 6 threads, cibles 0,5 % / 0,3 % / 0,1 % : Desktop Postflop v0.2.1 32 bits 20,0 / 24,9 / 44,4 s (1,27 Go) ; 16 bits 19,8 / 24,7 / 44,0 s (679 Mo) ; PioSOLVER Free 2.0.8 22,9 / 28,2 / 60,1 s (1,41 Go, « Pio CFR ») ou 30,3 / 42,4 / 108,4 s (634 Mo, algorithme d'origine) ; GTO+ 1.5.0 22,0 / 31,4 / 67,7 s (705 Mo) ; TexasSolver 0.2.0 103,5 / 149,0 / 285,9 s (2,84 Go). Sur 16 threads : Desktop Postflop 12,6 / 15,6 / 27,9 s. WASM ≈ 2 fois plus lent que natif. — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- Benchmark TexasSolver (SPR 10, flop) : TexasSolver 0.1.0 172 s et 1 600 Mo pour 0,275 % ; PioSOLVER 1.0 242 s et 492 Mo pour 0,29 %, 6 threads. L'auteur de postflop-solver note que TexasSolver « returned a different solution, which is presumably incorrect » dans son propre test. — [TexasSolver README](https://github.com/bupticybee/TexasSolver), [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- Ordres de grandeur RAM PioSOLVER : arbre SRP complet avec mises 2/3 pot partout ≈ 1,2 Go (ranges 6-max larges) ou 1,9 Go (ranges HU larges, 90 % contre 70 %) ; **arbre HU 25 bb avec 2 tailles partout (30 %–60 %) : 5,9 Go** ; arbre 100 bb, 2 tailles, ranges 6-max : 7,8 Go ; arbres à 1 taille : 500 Mo à 4 Go ; 8 Go de RAM « sometimes » limitant. Les rivers n'utilisaient pas le multi-cœur et atteignent une solution quasi parfaite « in a few seconds ». — [PioSOLVER, Technical details](https://piosolver.com/docs/technical_details/)
- postflop-solver : DCFR avec γ = 3, flottants 32 bits, compression optionnelle en entiers 16 bits avec un facteur d'échelle par nœud, multithread par défaut (rayon). — [postflop-solver README](https://github.com/b-inary/postflop-solver)
- Scores Geekbench 6 (agrégateurs, à ±3 %) : Apple M2 ≈ 2 589 mono / 10 062–10 122 multi ; Ryzen 7 3700X ≈ 1 640 mono / 8 393–8 693 multi. — [nanoreview](https://nanoreview.net/en/cpu-compare/apple-m2-vs-amd-ryzen-7-3700x), [cpu-monkey](https://www.cpu-monkey.com/en/compare_cpu-amd_ryzen_7_3700x-vs-apple_m2)
- Oracle Ampere A1, 4 OCPU / 24 Go : Geekbench 6 ≈ 1 070–1 110 mono et 3 450–3 700 multi (valeurs lues dans des extraits de recherche). — [VPSBenchmarks, A1.Flex 4 OCPU](https://vpsbenchmarks.com/yabs/oracle_cloud-4c-23gb-aa67ad), [Geekbench baseline](https://browser.geekbench.com/v6/cpu/baseline/3114384)
- GTO Wizard AI (réseau de neurones, non reproductible ici) : 1 s pour 0,11 % sur 2 cœurs / 8 Go, contre 4 862 s pour 0,23 % avec PioSOLVER sur 16 cœurs / 128 Go (SRP HU 100 bb, arbre de 95 Go). — [GTO Wizard AI Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/)

### Inferences
- **Constante de vitesse (ESTIMATION)** : temps pour 0,3 % ≈ 20 s par Gio de mémoire 32 bits, soit ≈ 40 s par Gio de mémoire 16 bits, sur 3700X à 6 threads (« t_ref »). 0,5 % ≈ ×0,8 ; 0,1 % ≈ ×1,8 (rapports du même benchmark). Hypothèse forte : même nombre d'itérations que le benchmark (pot 3-bet) ; un arbre profond peut en demander 1,5 à 2 fois plus.
- **Facteurs machine (ESTIMATION, à partir de Geekbench multi, charge CFR limitée par la mémoire)** : M2 (4P+4E) ≈ t_ref ÷ 1,4 (plage ÷1 à ÷1,9) ; Oracle A1 4 OCPU ≈ t_ref × 1,5 (plage ×1,2 à ×2,2) ; VPS 2 vCPU Haswell ≈ t_ref × 3 à ×6 (aucun score trouvé pour ce VPS, charge partagée avec le site) ; PC : CPU non précisé dans le brief, supposé ≈ t_ref × 0,8 à ×1,5. RAM utilisable supposée : M2 ≈ 5 Gio, PC ≈ 12 Gio, Oracle ≈ 20 Gio, VPS ≈ 1 Gio pour le solveur.
- **(iii) Solve flop complet, pour 1 000 mains par joueur (ranges HU larges), flop moyen, mode 16 bits (ESTIMATION ; flop rainbow = ×1,4 ; linéaire en nombre de mains)** :

| SPR | T1 : RAM / t_ref / M2 | T2 : RAM / t_ref / M2 | T3 : RAM / t_ref |
|---|---|---|---|
| 1 | 0,17 Gio / 7 s / ~5 s | 0,35 Gio / 14 s / ~10 s | 0,35 Gio / 14 s |
| 2 | 0,42 Gio / 17 s / ~12 s | 1,1 Gio / 43 s / ~30 s | 1,7 Gio / 67 s |
| 3,5 | 1,05 Gio / 42 s / ~30 s | 2,9 Gio / 115 s / ~80 s | 5,9 Gio / 235 s |
| 5 | 1,6 Gio / 65 s / ~45 s | 4,3 Gio / 170 s / ~2 min (limite M2) | 11,8 Gio / 8 min |
| 10 | 2,6 Gio / 105 s / ~75 s | 9,4 Gio / 6 min (PC ou Oracle) | 31 Gio (hors budget) |
| 13 | 3,5 Gio / 140 s / ~100 s | 12 Gio / 8 min (Oracle) | 51 Gio |
| 20 | 3,7 Gio / 145 s / ~105 s | 17 Gio / 12 min (Oracle, limite) | 93 Gio |
| 30 | 5,9 Gio / 4 min (PC ou Oracle) | 23 Gio (hors budget) | 165 Gio |
| 50 | 6,4 Gio / 4 min (PC ou Oracle) | 33 Gio | 333 Gio |

- Recoupement : pour 25 bb HU à 2 tailles, le modèle donne 3,2 Gio (pot min-raisé, ranges supposées) à 9,3 Gio (pot limpé) ; PioSOLVER annonce 5,9 Go pour « 25bb HU tree, 2 sizes everywhere » sans préciser la ligne ni les ranges : même ordre de grandeur, sans pouvoir dire mieux.
- **Croissance de l'arbre** : nœuds de décision flop / turn / river (par runout) à SPR 10 : T1 10 / 62 / 176 ; T2 20 / 136 / 576 ; T3 62 / 470 / 1 890. Passer de 1 à 2 tailles multiplie la mémoire par ≈ 3,5 ; de 2 à 3 tailles (avec 2 tailles de raise) par ≈ 3,3 de plus. À SPR ≤ 1, les trois arbres se confondent presque (les mises deviennent all-in via `force_allin_threshold`) : 0,06 Gio à SPR 0,5. Les tapis courts écrasent donc l'arbre : d'un facteur 16 entre SPR 10 et SPR 1 en T1, d'un facteur 27 en T2.
- **Leviers mesurés dans le modèle (T2, 1 000 mains)** : `force_allin_threshold` 0,15 → 0,30 : −33 % à SPR 4,5, −18 % à SPR 12 ; raise limité à all-in seulement : −34 % à SPR 4,5, −63 % à SPR 12, −79 % à SPR 24,5 ; `merging_threshold` 0,1 → 0,2 : sans effet sur ces tailles.
- **(ii) Solve turn + river (48 rivers, 16 bits, 1 000 mains par joueur ; ESTIMATION)** : T1 : 1,6 Mo (SPR ≤ 1) à 32 Mo (SPR 30) ; T2 : 7 Mo (SPR 1), 30 Mo (SPR 3,5), 41 Mo (SPR 5), 65 Mo (SPR 10), 100 Mo (SPR 30) ; T3 : 59 Mo (SPR 3,5), 108 Mo (SPR 5), 210 Mo (SPR 10), 790 Mo (SPR 30). Temps t_ref ≈ 0,1 à 2,5 s pour T1/T2, 2 à 30 s pour T3 ; M2 ≈ moins d'une seconde à 2 s pour T2, 2 à 20 s pour T3 ; **VPS ≈ 1 à 15 s pour T2 jusqu'à SPR 10, 15 à 50 s pour T3 à SPR 5–10**. Le SPR d'un spot turn est plus bas que celui du flop (le pot a grossi), et les ranges sont réduites par l'action du flop : le cas courant est plus petit que ces chiffres.
- **(i) Solve river seul (16 bits, 1 000 mains)** : 0,03 à 0,2 Mo (T1/T2), 1,2 Mo au pire (T3, SPR 20). Temps attendu : bien moins d'une seconde sur toutes les machines, VPS compris (le calcul proportionnel donne quelques dizaines de millisecondes ; le coût fixe de préparation des tables de mains dominera).
- **Ce que le VPS peut résoudre en direct** : toutes les rivers ; les turns avec T2 jusqu'à SPR ≈ 10 (RAM ≤ 130 Mo en 32 bits) ; un flop seulement si SPR ≤ ~1,5 (T3 à SPR 1 : 0,35 Gio, t_ref 14 s, soit ≈ 45 à 90 s sur le VPS). Plafonner chaque job à ~1 Gio et à 1 solve à la fois.
- **Par scénario HU réaliste** (voir tableau § 8) : presque tous les spots de tapis ≤ 25 bb tiennent dans 5 Gio sur le M2 avec T2 ou T3 ; seuls les pots limpés à 10–12 bb en T2 frôlent ou dépassent la limite sur flop rainbow (4,9 et 5,6 Gio), à traiter sur le PC ou Oracle, ou avec raise all-in seulement.

### Gaps
- Aucun benchmark public trouvé de postflop-solver, TexasSolver ou GTO+ sur Apple Silicon ou sur Ampere ; aucun score trouvé pour le VPS Haswell. Premier travail à faire : lancer le même arbre de référence sur les quatre machines pour remplacer mes facteurs.
- Le contenu exact du preset « 3betpotFAST » (ranges, tailles) n'est pas donné ; ma constante de vitesse suppose que le temps est proportionnel à la mémoire de l'arbre.
- Comportement du M2 sous pression mémoire (swap, étranglement thermique sur plusieurs heures) : non documenté.

## 5. Techniques de réduction mémoire : ce que postflop-solver supporte réellement

### Takeaway
postflop-solver fournit trois leviers sans perte ou quasi : compression 16 bits (mémoire ÷2, vitesse inchangée dans le benchmark), isomorphisme des cartes turn/river, sauvegarde tronquée par street ; tout le reste (quantification 8 bits, top-k, bucketing, EV recalculées à la demande sur une couche) est à écrire soi-même dans un format de bibliothèque.

### Cited Findings
- Compression : « each game node stores the values by 16-bit integers with a single 32-bit floating-point scaling factor » ; `allocate_memory(true)` l'active ; `memory_usage()` renvoie les deux tailles (non compressée, compressée). — [postflop-solver README](https://github.com/b-inary/postflop-solver), [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs)
- 16 bits : 679 Mo contre 1,27 Go, temps identiques (19,8 s contre 20,0 s à 0,5 %) et mêmes résultats que PioSOLVER et GTO+ à 0,1 % (bet 55,2 %, EV 105,1). — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- Code : la sauvegarde complète n'écrit que les stratégies (les regrets et cfvalues sont omis, les EV recalculées au chargement) ; la sauvegarde tronquée écrit stratégies + cfvalues des streets gardées. — [src/game/serialization.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/serialization.rs)
- Code : `remove_lines()` supprime des lignes après construction (par exemple pas d'overbet sur certaines turns) et `ActionTree::add_line / remove_line` éditent l'arbre ; `merging_threshold` fusionne les tailles proches (même algorithme que PioSOLVER) ; `force_allin_threshold` (recommandation de l'auteur : 0,1 à 0,2) ; `add_allin_threshold`. — [src/action_tree.rs](https://github.com/b-inary/postflop-solver/blob/main/src/action_tree.rs), [src/game/base.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/base.rs)
- Feature `custom-alloc` (allocateur à pile pour le solve, Rust nightly seulement) et feature `zstd` (désactivée par défaut). — [postflop-solver README](https://github.com/b-inary/postflop-solver)
- Développement suspendu depuis octobre 2023 (l'auteur développe un solveur commercial) ; licence AGPL-3.0. — [postflop-solver README](https://github.com/b-inary/postflop-solver)

### Inferences
- **Non supporté nativement** : bucketing de mains sur turn/river (le solveur est sans abstraction), demi-précision f16, stockage 8 bits, top-k actions, stockage de la seule stratégie sur une couche tronquée (la troncature écrit toujours stratégie + cfvalues).
- **Format de bibliothèque avec perte (à écrire)** : stratégie en u8 (pas de 1/255, erreur ≤ 0,4 % de fréquence, sans effet visible pour l'étude) ; omettre la dernière action (complément à 255) ; EV par action en i16 avec échelle par nœud (comme le solveur) ; ne stocker que les mains de poids non nul. Gain attendu contre la sauvegarde tronquée 16 bits : ≈ ×1,3 avec EV par action (3 octets contre 4), ≈ ×4 sans EV, avant zstd.
- Supprimer les EV de la couche flop est une mauvaise économie : la note d'une décision a besoin de l'EV de chaque action pour la main jouée, et les recalculer exige l'arbre complet.
- Ne garder que la stratégie finale (pas les regrets) interdit de reprendre un solve depuis un fichier (voir § 10).

### Gaps
- Pas de mesure publiée de la perte de précision de la compression 16 bits pendant un solve long (au-delà de la comparaison à 0,1 % ci-dessus).

## 6. Cibles de précision (exploitabilité en % du pot)

### Takeaway
La pratique du marché se situe entre 0,1 % et 0,5 % du pot : 0,5 % est la valeur d'exemple de postflop-solver, 0,3 % le seuil des solutions pré-calculées de GTO Wizard, 0,1 % la cible des rivers re-résolues. Pour une bibliothèque d'étude, 0,3 à 0,5 % au flop et 0,1 à 0,2 % pour les re-solves turn/river est un bon compromis ; passer de 0,3 % à 0,1 % coûte ≈ 1,8 fois plus de temps.

### Cited Findings
- GTO Wizard : solutions pré-résolues à au moins 0,3 % du pot, souvent 0,1 % en pots 3-bet/4-bet ; rivers à 0,1 % ; moyenne flop 0,21 % (2023–2024), 0,165 % (fin 2024), 0,12 % depuis avril 2025 (moteur QRE), la plupart des spots entre 0,06 % et 0,18 % ; 0,3 % d'un pot de 5 bb = 0,015 bb par main au plus, soit ≈ 1,5 bb/100. — [GTO Wizard AI Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/)
- GTO Wizard 2020 (cash 6-max, daté) : SRP, 3-bet et 4-bet résolus à 0,4 % du pot, spots très rares à 0,8 %. — [GTO Wizard, « All you need to know about our solutions »](https://blog.gtowizard.com/all-you-need-to-know-about-our-solutions/)
- postflop-solver : exemple avec cible 0,5 % du pot, exploitabilité recalculée toutes les 10 itérations. — [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs), [src/solver.rs](https://github.com/b-inary/postflop-solver/blob/main/src/solver.rs)
- PioSOLVER : l'auteur résout en général à ≈ 1 bb/100 ; exemple d'une exploitabilité de 0,25 $ sur un pot de 65 $ (≈ 0,38 % du pot, calcul dérivé) = 2,5 bb/100 ; on peut toujours reprendre un solve pour l'affiner. — [PioSOLVER, Technical details](https://piosolver.com/docs/technical_details/)
- Rendements décroissants : 20,0 s pour 0,5 %, 24,9 s pour 0,3 %, 44,4 s pour 0,1 % (Desktop Postflop, 6 threads). — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- Deux solves corrects peuvent différer : « There is not just one correct strategy, there are often multiple » ; même une précision très supérieure à la pratique standard ne garantit pas des sorties identiques ; à 0,3 % sur un pot de 5,5 bb, chaque stratégie est exploitable d'au plus 0,017 bb. — [GTO Wizard, « Why doesn't my solution match GTO Wizard? »](https://blog.gtowizard.com/why-doesnt-my-solution-match-gto-wizard/)
- PioSOLVER 3.12 : 100 à 200 itérations suffisent souvent pour une river à la précision cible. — [PioSOLVER 3.12](https://piosolver.com/blog/2026-10-28-piosolver-3.12/)

### Inferences
- **Cibles proposées** : bibliothèque flop à 0,3 % (0,5 % acceptable pour le palier minimal) ; re-solve turn à 0,2 % ; re-solve river à 0,1 % (coût négligeable).
- **Plancher de bruit pour la notation des coups** : l'exploitabilité est une moyenne sur la range, pas une garantie par main ; près de l'indifférence, les fréquences d'une main peuvent varier fortement d'un solve à l'autre alors que les EV des actions restent quasi égales. Il faut donc noter sur la **perte d'EV**, jamais sur l'écart de fréquence, et ne rien signaler en dessous d'un seuil de l'ordre de l'exploitabilité du solve (par exemple « imprécision » seulement au-delà de max(0,5 % du pot ; 0,02 bb)). À tapis courts, les pots sont petits en bb : 0,3 % d'un pot de 4 bb = 0,012 bb.
- Une action jouée à moins de ~2 à 3 % de fréquence par le solveur avec une EV égale au meilleur coup doit être traitée comme correcte.

### Gaps
- Pas de source chiffrant le bruit d'EV par main (et non en moyenne de range) en fonction de l'exploitabilité ; les seuils de notation sont à calibrer en comparant deux solves du même spot à 0,5 % et 0,1 %.

## 7. Arbres de mises recommandés par SPR (HU tournoi, chipEV, sans ante)

### Takeaway
Les mesures publiques montrent qu'une seule taille bien choisie perd très peu : au flop, le plus souvent moins de 0,01 bb et 0,02 bb au pire sur l'exemple étudié ; à la river, ≈ 0,3 % du pot en moyenne contre une stratégie à 8 tailles. Les tailles comptent le plus à la river, moins à la turn, le moins au flop. Il est donc rationnel de mettre 1 à 2 tailles au flop et à la turn dans la bibliothèque et de garder la richesse (3 tailles + all-in) pour les re-solves river, quasi gratuits.

### Cited Findings
- Flop (cash 100 bb, UTG vs BB) : stratégie à 3 tailles (40 / 67 / 127 %) contre 1 taille automatique : EV « within one one-hundredth of a big blind » sur la plupart des flops, pire cas 0,02 bb ; certaines mains perdent plus (QTs : 3,96 bb contre 3,84 bb). Turn : écart maximal sur une carte donnée ≈ 0,6 bb pour une classe de mains (8,9 contre 8,3 bb). Conclusion : les tailles multiples comptent surtout à la river, moins à la turn, le moins au flop. — [GTO Wizard, « Do Multiple Sizes Matter? »](https://blog.gtowizard.com/do-multiple-sizes-matter/)
- River (500 spots HU 100 bb, CFR à 0,05 %) : une seule taille dynamique perd en moyenne 0,30 % du pot contre 8 tailles de mise et 5 de relance (99,7 % de l'EV), le plus souvent 0,1 à 0,5 %, rarement plus de 1 % ; meilleure taille fixe ≈ 75–100 % pot en position, ≈ 50 % hors de position. Les flops et turns ne sont pas mesurés dans cet article. — [GTO Wizard, Dynamic Sizing Benchmarks](https://blog.gtowizard.com/dynamic-sizing-benchmarks/)
- GTO Wizard a généralisé en 2026 des « Single Size Solutions » (une taille optimale par spot, choisie par son algorithme Dynamic Sizing) à tous les formats, HU SNG et Spin & Go compris ; aucun chiffre de perte d'EV publié sur cette page. — [GTO Wizard, Single Size Solutions](https://blog.gtowizard.com/single-size-solutions-are-live-new-pricing-50x-more-solutions/)
- Tailles GTO Wizard 2020 (cash 6-max, daté) qui montrent le rétrécissement avec le SPR : pot 3-bet flop 20 / 56 / 122 % ; pot 4-bet flop 13 / 38 / 67 % / all-in ; SRP turn 27 / 73 / 127 %. — [GTO Wizard, « All you need to know about our solutions »](https://blog.gtowizard.com/all-you-need-to-know-about-our-solutions/)
- Syntaxe postflop-solver : `%` (pot), `x` (multiple de la mise précédente, raises), `c` (constante), `e` (taille géométrique, `3e`, `2e200%`), `a` (all-in) ; options de donk séparées pour turn et river ; `add_allin_threshold` ajoute l'all-in si le tapis ≤ X fois le pot. — [src/bet_size.rs](https://github.com/b-inary/postflop-solver/blob/main/src/bet_size.rs), [src/action_tree.rs](https://github.com/b-inary/postflop-solver/blob/main/src/action_tree.rs)
- Supprimer une petite taille déplace les fréquences (c-bet 53 % contre 64 %) : les fréquences agrégées dépendent de l'arbre, pas seulement du spot. — [GTO Wizard, « Why doesn't my solution match GTO Wizard? »](https://blog.gtowizard.com/why-doesnt-my-solution-match-gto-wizard/)

### Inferences
- **SPR au flop en HU sans ante (calcul)** : pot limpé = 2 bb, SPR = (S−1)/2 ; min-raise payé = 4 bb, SPR = (S−2)/4 ; limp-raise à 3,5 bb payé = 7 bb, SPR = (S−3,5)/7 ; pot 3-bet (à 8–10 bb) = 16–20 bb, SPR = (S−8)/16.

| Tapis S | Limpé | Min-raise payé | Limp / raise / call | 3-bet payé |
|---|---|---|---|---|
| 10 bb | 4,5 | 2,0 | (0,9) | – |
| 15 bb | 7,0 | 3,2 | 1,6 | – |
| 20 bb | 9,5 | 4,5 | 2,4 | (0,75) |
| 30 bb | 14,5 | 7,0 | 3,8 | 1,4 |
| 50 bb | 24,5 | 9,5 (open 2,5x) | 6,6 | 2,0 |
| 100 bb | 49,5 | 19,5 | 13,8 | 4,5 |
| 150 bb | 74,5 | 29,5 | 20,9 | 7,0 |

- Point contre-intuitif : même à 20 bb, un pot limpé a un SPR de 9,5 ; les « tapis courts » ne donnent de tout petits arbres que dans les pots relancés.
- **Arbres recommandés par tranche de SPR (proposition, non validée par mesure d'EV)** :

| SPR flop | Flop | Turn | River | Raises | Arbre du modèle |
|---|---|---|---|---|---|
| ≤ 1 | 33 %, all-in | all-in | all-in | all-in | ≈ T3 (se réduit seul) |
| 1 – 2,5 | 33 %, 66 %, all-in | 50 %, all-in | 50 %, all-in | all-in | T3 |
| 2,5 – 6 | 33 %, 75 % | 50 %, 100 % | 50 %, 100 %, all-in | 1 taille (3x) + all-in | T2 |
| 6 – 13 | 33 %, 75 % | 75 % | 50 %, 125 % | 1 taille (3x) | T1.5 (PC/Oracle) ou T1 (M2) |
| > 13 | 33 % (ou `e`) | 66–75 % | 75 % | 1 taille (3x) | T1 |

- Compléments : laisser `add_allin_threshold = 1.5` (all-in ajouté dès que le tapis ≤ 150 % du pot), `force_allin_threshold = 0.15–0.2`, `merging_threshold = 0.1`. Donk bets : en pot limpé, la mise OOP du flop est un lead normal, à garder ; en pot relancé, limiter le donk flop à une petite taille ou le retirer pour alléger l'arbre ; turn/river donk à 33–50 % via `turn_donk_sizes` / `river_donk_sizes`.
- Les **re-solves à la demande** peuvent utiliser un arbre plus riche que la bibliothèque (turn : T2 ou T3 ; river : 33 / 75 / 150 % + all-in, 2 tailles de raise), puisque leur coût est faible (§ 4). Les tailles irrégulières jouées entre amis peuvent même être injectées telles quelles dans le re-solve (taille exacte de la mise adverse), ce qui évite l'action translation sur turn et river.

### Gaps
- Aucune source publique trouvée donnant les arbres de mises des solutions HU SNG / Spin & Go de GTO Wizard, ni une mesure de perte d'EV des arbres simplifiés à tapis courts (les mesures citées sont à 100 bb cash).
- La perte d'EV au flop et à la turn d'une taille unique n'est mesurée que sur des exemples, pas sur un échantillon large.

## 8. Dimensionnement de la bibliothèque HU (paliers minimal / standard / complet)

### Takeaway
Avec 4 lignes préflop × 13 profondeurs (43 scénarios), le palier standard (184 flops, ≈ 7 900 solves) coûte de l'ordre de 180 heures-machine de référence, soit ≈ 1 semaine en combinant Oracle 24 h/24 et le M2 la nuit ; le palier complet (1 755 flops, ≈ 75 500 solves) ≈ 1 700 heures, soit 2 à 3 mois. En ne stockant que la couche flop, même le palier complet tient en ≈ 5 Go bruts ; c'est la couche turn qui ne passe pas (32 Go bruts au palier standard).

### Cited Findings
- Formule mémoire et sauvegarde tronquée utilisées pour les tailles : voir § 3. — [src/game/base.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/base.rs), [src/game/serialization.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/serialization.rs)
- Vitesse de référence utilisée : 24,9 s pour 1,27 Go à 0,3 % sur 3700X 6 threads. — [wasm-postflop README](https://github.com/b-inary/wasm-postflop)
- GTO Wizard 2020 : « over 300.000 flops from 300+ different heads up postflop situations », chaque board résolu séparément, sans approximation (ordre de grandeur d'une bibliothèque commerciale). — [GTO Wizard, « All you need to know about our solutions »](https://blog.gtowizard.com/all-you-need-to-know-about-our-solutions/)

### Inferences
Tout ce qui suit est une **ESTIMATION** (modèle de taille + règle de trois de vitesse ; incertitude ±×2 sur les temps).

- **Hypothèses de scénarios.** Lignes : L1 limp / check ; L2 min-raise (2x jusqu'à 40 bb, 2,5x au-delà) / call ; L3 limp / raise à 3,5 bb / call (à partir de 12 bb) ; L4 raise / 3-bet / call (à partir de 25 bb). Profondeurs : 6, 8, 10, 12, 15, 20, 25, 30, 40, 50, 75, 100, 150 bb. Mains par joueur au flop (OOP, IP), hypothèses à remplacer par les ranges préflop réelles : L1 880 / 820 ; L2 620 / 750 ; L3 270 / 410 ; L4 210 / 330. Arbre : T3 si SPR ≤ 2,5 ; T2 si SPR ≤ 6 ; T1 au-delà. Lignes non couvertes ici : pots 4-bet, limp-reraise non all-in (rares, petits SPR, peu coûteux à ajouter).
- **Coût par solve (RAM 16 bits flop moyen, flop rainbow entre parenthèses ; t_ref à 0,3 %)** :

| Ligne | S | SPR | Arbre | RAM Gio | t_ref | Sauvegarde native tronquée au flop (16 bits) | Sauvegarde native sans rivers (flop + turn, 16 bits) |
|---|---|---|---|---|---|---|---|
| L1 | 8 | 3,5 | T2 | 2,4 (3,4) | 97 s | 173 Ko | 29 Mo |
| L1 | 10 | 4,5 | T2 | 3,5 (4,9) | 139 s | 220 Ko | 40 Mo |
| L1 | 12 | 5,5 | T2 | 4,0 (5,6) | 162 s | 173 Ko | 40 Mo |
| L1 | 15 | 7,0 | T1 | 1,7 (2,4) | 68 s | 103 Ko | 18 Mo |
| L1 | 20 | 9,5 | T1 | 2,1 (2,9) | 82 s | 103 Ko | 21 Mo |
| L1 | 20 | 9,5 | T1.5 | 4,8 (6,7) | 193 s | 220 Ko | 35 Mo |
| L1 | 50 | 24,5 | T1 | 4,4 (6,2) | 177 s | 127 Ko | 34 Mo |
| L1 | 100 | 49,5 | T1 | 5,4 (7,6) | 217 s | 150 Ko | 36 Mo |
| L1 | 150 | 74,5 | T1 | 7,6 (10,6) | 304 s | 150 Ko | 46 Mo |
| L2 | 8 | 1,5 | T3 | 0,9 (1,2) | 35 s | 137 Ko | 13 Mo |
| L2 | 10 | 2,0 | T3 | 1,2 (1,6) | 47 s | 156 Ko | 18 Mo |
| L2 | 15 | 3,2 | T2 | 1,5 (2,1) | 61 s | 137 Ko | 20 Mo |
| L2 | 20 | 4,5 | T2 | 2,8 (3,9) | 113 s | 174 Ko | 32 Mo |
| L2 | 25 | 5,8 | T2 | 3,2 (4,5) | 128 s | 137 Ko | 31 Mo |
| L2 | 50 | 9,5 | T1 | 1,7 (2,3) | 67 s | 82 Ko | 17 Mo |
| L2 | 100 | 19,5 | T1 | 2,5 (3,5) | 101 s | 100 Ko | 20 Mo |
| L2 | 150 | 29,5 | T1 | 4,1 (5,7) | 163 s | 100 Ko | 28 Mo |
| L3 | 20 | 2,4 | T3 | 1,0 (1,4) | 39 s | 76 Ko | 11 Mo |
| L3 | 50 | 6,6 | T1 | 0,7 (1,0) | 28 s | 40 Ko | 7 Mo |
| L4 | 50 | 2,0 | T3 | 0,5 (0,7) | 19 s | 60 Ko | 7 Mo |
| L4 | 100 | 4,5 | T2 | 1,2 (1,6) | 46 s | 67 Ko | 12 Mo |

- **Paliers (arithmétique : scénarios × flops × temps moyen)** :

| Palier | Scénarios × flops = solves | Temps moyen par solve (t_ref) | Total référence (3700X 6T) | M2 seul (÷1,4) | Oracle A1 seul (×1,5) | Couche flop (3 o par main-action, brut) | Couche turn (1 o, stratégie seule, brut) |
|---|---|---|---|---|---|---|---|
| Minimal : 6 profondeurs (8, 12, 20, 30, 50, 100), 95 flops | 20 × 95 = 1 900 | 78 s | 41 h | ≈ 30 h | ≈ 62 h | 0,13 Go | 7,7 Go |
| Standard : 13 profondeurs, 184 flops | 43 × 184 = 7 912 | 81 s | 178 h | ≈ 127 h | ≈ 267 h | 0,53 Go | 32 Go |
| Standard avec T1.5 au-delà de SPR 6 | 7 912 | 148 s | 326 h | ≈ 233 h | ≈ 489 h | 0,72 Go | 42 Go |
| Tapis courts complets : S ≤ 25 bb, 1 755 flops | 19 × 1 755 = 33 345 | 71 s | 654 h | ≈ 467 h | ≈ 981 h | 2,7 Go | 143 Go |
| Complet : 13 profondeurs, 1 755 flops | 43 × 1 755 = 75 465 | 81 s | 1 698 h | ≈ 1 213 h | ≈ 2 546 h | 5,0 Go | 307 Go |

- **Débit combiné** : Oracle 24 h/24 (24 ÷ 1,5 = 16 h de référence par jour) + M2 8 h par nuit (8 × 1,4 ≈ 11 h) ≈ 27 h de référence par jour, soit minimal ≈ 2 jours, standard ≈ 7 jours, tapis courts complets ≈ 24 jours, complet ≈ 63 jours. PC : CPU inconnu, non compté.
- **Affectation RAM** : avec ces hypothèses, 6 scénarios sur 43 dépassent 5 Gio sur flop rainbow (pot limpé à 12 bb en T2 ; pots limpés à 50, 75, 100 et 150 bb et pot min-raisé à 150 bb en T1) : à envoyer sur Oracle (24 Go) ou le PC (16 Go) ; le reste tient sur le M2. Avec T1.5 en profondeur, 15 scénarios sur 43 dépassent.
- **Budget disque ≤ 20 Go sur le VPS (proposition)** : couche flop pour le palier standard (≈ 0,5 Go brut) + tapis courts sur les 1 755 flops (≈ 2,7 Go brut) ; couche turn seulement pour le palier minimal (7,7 Go bruts, moins après zstd) ou seulement pour les lignes de flop les plus fréquentes (check-check, mise-call) ; total visé 5 à 10 Go, le reste en marge pour la base des mains et les caches de re-solve.
- La couche turn avec EV par action (3 octets) triple ces chiffres (23 Go au palier minimal) : à éviter ; préférer le re-solve turn.
- Passer la cible de 0,3 % à 0,5 % économise ≈ 20 % de temps ; à 0,1 %, ×1,8.

### Gaps
- Les tailles de ranges par ligne et par profondeur sont des hypothèses ; la mémoire et le temps leur sont proportionnels (un pot limpé avec des ranges à 60 % au lieu de 65–70 % coûte ~15 % de moins).
- Fréquences réelles des lignes préflop HU à chaque profondeur (pour pondérer les priorités de calcul) : dépendent du solveur préflop, hors de mon périmètre.
- Aucune validation empirique des temps : à faire sur 10 solves par machine avant de lancer la campagne.

## 9. Format de stockage et service depuis le VPS (2 Go de RAM)

### Takeaway
Rien de public n'a été trouvé sur le stockage interne de GTO Wizard, GTOBase ou PioCloud. Pour des objets de 50 à 300 Ko lus par clé, une base SQLite (ou un fichier par scénario avec index) contenant des blobs zstd est simple et suffisante ; pour démarrer sans écrire de format, les sauvegardes tronquées natives de postflop-solver (mode `Flop`, zstd) sont directement rechargeables et navigables.

### Cited Findings
- SQLite lit et écrit des petits blobs (≈ 10 Ko) environ 35 % plus vite que des fichiers individuels et occupe ≈ 20 % d'espace en moins ; l'avantage diminue quand les blobs grossissent, et SQLite est moins bon que le système de fichiers à cache froid. — [SQLite, « 35% Faster Than The Filesystem »](https://www.sqlite.org/fasterthanfs.html)
- zstd 1.5.7 niveau 1 : ratio 2,9 sur le corpus Silesia, ≈ 510 Mo/s en compression et ≈ 1 550 Mo/s en décompression (Core i7-9700K) ; la vitesse de décompression reste à peu près constante quel que soit le niveau ; les dictionnaires améliorent « dramatically » le ratio sur les petites données (enregistrements d'environ 1 Ko), surtout sur les premiers Ko, et il faut un dictionnaire par type de données. — [Zstandard](https://meta.github.io/zstd/)
- postflop-solver : fichier = en-tête (magic, version, type de compression, mémoire estimée, mémo) + corps bincode, zstd en flux optionnel ; le chargeur accepte un plafond mémoire (`max_memory_usage`). — [src/file.rs](https://github.com/b-inary/postflop-solver/blob/main/src/file.rs)
- Chargement natif : ≈ 1 s pour 1,8 Go sur un M2 Max ; le chargement en parallèle n'accélère pas (limité par le SSD) ; deux autres issues s'intitulent « Extremely slow serialization with bincode v2 » (#40) et « Decompression speed improvements » (#41), contenu non lu. — [issue #31](https://github.com/b-inary/postflop-solver/issues/31), [liste des issues](https://github.com/b-inary/postflop-solver/issues?q=is%3Aissue)
- PioSOLVER : les sauvegardes peuvent omettre des parties de l'arbre, recalculées à la volée à la navigation ; conversion par dossier, un processus par fichier. — [PioSOLVER 3.12](https://piosolver.com/blog/2026-10-28-piosolver-3.12/)
- GTO Wizard pondère ses agrégats par la probabilité réelle de chaque flop (ce qui suppose un poids stocké par flop canonique). — [GTO Wizard Help, Aggregate Reports](https://help.gtowizard.com/aggregate-reports-guide/)

### Inferences
- **Clé** : (version de bibliothèque, ligne préflop, profondeur de tapis, flop canonique) → blob ; à l'intérieur du blob, un index des nœuds par ligne d'action (`x`, `b33`, `b33-r`, …). Métadonnées par blob : arbre de mises utilisé, exploitabilité atteinte, version des ranges préflop (hash), date. Le hash des ranges est indispensable : si le préflop est re-résolu, tous les blobs dépendants deviennent périmés.
- **Deux options de format** :
  1. *Natif* : `set_target_storage_mode(BoardState::Flop)` + zstd. Avantage : aucun code de format, API de navigation existante (stratégie et EV au flop). Inconvénient : 4 octets par main-action (stratégie i16 + cfvalue i16), dépendance à un format versionné par date (`VERSION_STR = "2023-03-19"`) d'un projet gelé.
  2. *Maison* : tableau [action × main] en u8 + EV i16, mains triées dans l'ordre canonique des 1 326 combos, zstd par blob. Pour la couche turn, un sous-blob par carte turn (49 au plus, 20 à 300 Ko chacun) pour ne décompresser que la carte demandée.
- **Tailles** : un blob flop de 22 000 à 60 000 mains-actions × 3 octets = 65 à 180 Ko bruts. Les dictionnaires zstd sont surtout utiles sous quelques Ko : gain probablement faible ici, à tester.
- **Latence attendue (ESTIMATION)** : lecture SQLite d'un blob de ~100 Ko + décompression zstd (≈ 0,1 ms à 1,5 Go/s) + extraction du nœud : quelques millisecondes à cache chaud, quelques dizaines à cache froid sur le disque du VPS. La RAM nécessaire est celle d'un blob décompressé (moins de 1 Mo) : aucun problème avec 2 Go. Pas besoin de mmap explicite à cette taille ; laisser le cache de pages de l'OS faire le travail.
- LMDB ou un fichier binaire mappé en mémoire seraient plus rapides mais sans intérêt à ce volume (dizaines de milliers de blobs) ; Parquet n'apporte rien pour des lectures par clé.
- Écritures : les ouvriers produisent des fichiers par lot, le VPS les ingère en une transaction (les écritures SQLite par transaction unitaire sont lentes selon la même source).

### Gaps
- Aucune information publique trouvée sur le format de stockage ou l'architecture de service de GTO Wizard, GTOBase ou PioCloud.
- Taux zstd réel sur les blobs de stratégie : à mesurer sur les 100 premiers solves avant de figer le budget disque.

## 10. « Instantané puis affinage » : recherche du spot le plus proche, re-solve, warm start

### Takeaway
postflop-solver ne propose pas de warm start depuis un fichier : `finalize` remplace les regrets par les EV et la sauvegarde complète ne garde que la stratégie. L'affinage progressif est possible en mémoire dans un même processus (boucle `solve_step`, stratégie lisible à tout moment), et l'affinage « exact » des streets tardives se fait par re-solve de sous-jeu, rapide.

### Cited Findings
- Code : `solve()` et `solve_step()` paniquent si le jeu est déjà résolu (« Game is already solved ») ; `finalize()` calcule et stocke les EV puis marque le jeu résolu ; le second tableau contient « regrets or cfvalues ». — [src/solver.rs](https://github.com/b-inary/postflop-solver/blob/main/src/solver.rs), [src/utility.rs](https://github.com/b-inary/postflop-solver/blob/main/src/utility.rs), [src/game/mod.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/mod.rs)
- Code : boucle manuelle documentée `solve_step(&game, i)` + `compute_exploitability` toutes les N itérations, puis `finalize` ; `strategy()` exige seulement que la mémoire soit allouée, alors que `expected_values()` exige l'état résolu. — [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs), [src/game/interpreter.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/interpreter.rs)
- Code : node locking disponible (`lock_current_strategy`), à poser après l'allocation et avant le solve. — [src/game/interpreter.rs](https://github.com/b-inary/postflop-solver/blob/main/src/game/interpreter.rs)
- PioSOLVER permet de reprendre un solve (« you can always resume solving for a little more time ») et re-résout turn ou river à l'ouverture d'une sauvegarde tronquée. — [PioSOLVER, Technical details](https://piosolver.com/docs/technical_details/), [PioSOLVER 3.12](https://piosolver.com/blog/2026-10-28-piosolver-3.12/)
- GTO Wizard AI : résolution « in seconds » de spots personnalisés, SPR plafonné (100 selon la FAQ, 125 selon l'annonce de 2023), par un moteur à estimation d'EV non reproductible avec un CFR classique. — [GTO Wizard, Custom Solving FAQ](https://help.gtowizard.com/custom-solving-faq/), [Introducing GTO Wizard AI](https://blog.gtowizard.com/introducing-gto-wizard-ai/)

### Inferences
- **Chaîne de réponse proposée** : (1) normaliser le spot (ligne préflop, profondeur → point de grille le plus proche ; flop → canonique ; tailles de mise → taille de l'arbre la plus proche) ; (2) si le blob existe : réponse immédiate ; badge « exact » si profondeur, flop et tailles coïncident, sinon « approché » ; (3) job d'affinage en file : solve du spot réel (tapis exact, flop exact, tailles réellement jouées).
- **Temps d'affinage (ESTIMATION, § 4)** : river : moins d'une seconde, faisable sur le VPS, donc pratiquement toujours « exact » ; turn : ≈ 1 à 5 s sur le M2, 5 à 30 s sur le VPS à petit SPR ; flop : 10 s à 2 min sur le M2 pour S ≤ 25 bb, 1 à 5 min en profondeur (PC ou Oracle pour les gros arbres). Si aucun ouvrier n'est allumé, seuls river et turn à petit SPR peuvent passer à « exact » ; le flop reste « approché » jusqu'au retour d'un ouvrier.
- **Affinage progressif d'un même solve** : garder le `PostFlopGame` en mémoire sur l'ouvrier, publier la stratégie courante toutes les N itérations avec l'exploitabilité atteinte (par exemple 2 % → 1 % → 0,5 % → 0,3 %). Limite : les EV par action ne sont disponibles qu'après `finalize`, qui détruit les regrets ; pour publier des EV intermédiaires puis continuer, il faut modifier le moteur (calcul des cfvalues dans un tampon séparé), ce que l'AGPL autorise pour un usage personnel.
- **Warm start depuis la bibliothèque** : non supporté. Initialiser les regrets à partir d'une stratégie stockée demanderait du code nouveau et n'a pas de garantie simple avec DCFR ; le gain serait faible face au re-solve de sous-jeu. À ne pas planifier en V1.
- **Interpolation entre profondeurs** : pour un tapis hors grille (par exemple 17 bb entre 15 et 20), afficher la solution du point le plus proche en SPR plutôt qu'une moyenne de stratégies ; l'erreur n'est pas mesurée, d'où le badge « approché ».

### Gaps
- Aucune mesure de l'erreur d'EV introduite par le choix du point de grille voisin (tapis ou taille de mise) : à mesurer en résolvant des couples de profondeurs voisines.
- Je n'ai pas vérifié en exécution que `strategy()` renvoie bien la stratégie moyenne normalisée en cours de solve (lu dans le code seulement).

## 11. Ranges d'entrée : dépendance au préflop et sensibilité

### Takeaway
Chaque solve postflop prend en entrée les deux ranges issues du préflop à la profondeur donnée ; la bibliothèque postflop est donc à recalculer si le préflop change. Les sources montrent par l'exemple que des écarts de ranges ou de tailles préflop déplacent fortement les fréquences postflop (c-bet 72 % contre 48 % selon la taille du 3-bet), mais aucune ne quantifie la sensibilité de façon générale.

### Cited Findings
- Des ranges préflop différentes, surtout construites pour d'autres tailles de mise préflop, produisent des stratégies postflop différentes ; exemples : flop QT8 checké 55 % avec limps dans l'arbre préflop contre 46 % sans ; c-bet SB sur AKK rainbow 72 % (3-bet à 10 bb) contre 48 % (3-bet à 12 bb). — [GTO Wizard, « Why doesn't my solution match GTO Wizard? »](https://blog.gtowizard.com/why-doesnt-my-solution-match-gto-wizard/)
- Avant de comparer deux solutions, il faut aligner ranges, tailles, structure de rake, SPR et précision ; des algorithmes différents peuvent donner des stratégies différentes sur des spots stratégiquement proches. — [GTO Wizard, « Why doesn't my solution match GTO Wizard? »](https://blog.gtowizard.com/why-doesnt-my-solution-match-gto-wizard/)
- postflop-solver prend les ranges sous forme de chaînes avec poids par combo et l'isomorphisme interne exige des ranges symétriques en couleurs. — [examples/basic.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/basic.rs), [src/card.rs](https://github.com/b-inary/postflop-solver/blob/main/src/card.rs)
- La taille de l'arbre, donc la mémoire, est proportionnelle à la taille des ranges (« smaller ranges give proportionally smaller trees »). — [PioSOLVER, Technical details](https://piosolver.com/docs/technical_details/)

### Inferences
- **Ordre des travaux imposé** : figer d'abord l'arbre et les solutions préflop (tailles d'open, de 3-bet, limps) à chaque profondeur, puis lancer la bibliothèque postflop. Stocker le hash des ranges dans chaque blob (§ 9).
- Supprimer des ranges les combos de poids très faible (par exemple moins de 1 à 2 %) réduit la mémoire et le temps à proportion, au prix d'une petite erreur ; à tester.
- Les EV agrégées sont probablement moins sensibles aux erreurs de ranges que les fréquences main par main ; c'est une raison de plus pour noter les décisions sur la perte d'EV et pas sur les fréquences. Non mesuré.
- Pour l'analyse de mains entre amis, les adversaires ne suivent pas les ranges GTO : la référence GTO reste valable comme étalon, mais l'outil de profils (node locking, disponible dans le moteur) répond à une autre question et demande un solve dédié.

### Gaps
- Aucune étude chiffrée trouvée sur la sensibilité des stratégies ou des EV postflop à une erreur de range préflop (par exemple ±5 % de combos) ; à mesurer en perturbant les ranges sur quelques spots.
- Les ranges HU par profondeur (limp, min-raise, 3-bet) viennent du chantier préflop, hors de mon périmètre.
