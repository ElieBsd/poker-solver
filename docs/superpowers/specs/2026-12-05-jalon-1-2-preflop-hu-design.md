# Jalon 1.2 « Préflop HU complet » — spécification

*Date : 5 décembre 2026. Sources : `rapport-recherche-solveur-poker.md` (§ 2.1, 2.3, 3.1, 3.3, 3.6.3, 3.6.4, 3.8, 3.9, 4.1, 4.2, 5.1, 7.1), spécification du jalon 1.1 (`2026-11-30-jalon-1-1-tapis-courts-design.md`, citée « spec 1.1 »), échanges avec l'utilisateur du 5 décembre 2026. Les écarts au rapport sont au § 15, les choix pris par défaut au § 16.*

## 1. Objet

L'outil sert à **revoir après coup** les mains d'un tournoi entre amis (NLHE, « le gagnant rafle tout », 2 ou 3 joueurs) : la main est saisie juste après avoir été jouée, et l'outil dit ce qui aurait été optimal. Le jalon 1.1 n'analyse que deux décisions heads-up préflop à tapis court (SB qui ouvre, BB face à un tapis), d'après le modèle tapis/passe, jusqu'à 12 bb.

Le jalon 1.2 analyse **toutes les décisions préflop du héros en tête-à-tête, de 5 à 150 bb**, avec limp, relances, 3-bet, 4-bet et tapis, d'après des arbres préflop complets résolus à l'avance. Le conseil s'affiche aussi vite qu'aujourd'hui (moins d'une seconde) : les solutions sont pré-calculées sur le Mac de l'utilisateur, envoyées au VPS, et le VPS ne fait que les lire.

Le jalon pose aussi l'ossature du calcul lourd que les jalons suivants réutilisent : file de jobs, binaire `worker`, page « État », noyau CFR écrit par sièges, abstraction en buckets, intégration de `postflop-solver`, mesures R1 à R4.

### Dans le périmètre

| Bloc | Contenu |
|---|---|
| Arbres préflop HU | 46 profondeurs de 5 à 150 bb (§ 5), MCCFR, valeurs de continuation postflop en buckets |
| Abstraction | Indexeur d'isomorphisme, évaluateur 7 cartes, buckets flop / turn / river (§ 6) |
| Noyau CFR | Jeu générique à 2 ou 3 sièges ; CFR+, DCFR, MCCFR à échantillonnage externe ; points de contrôle (§ 7) |
| Bibliothèque | Format des solutions, stockage hors git, transfert vers le VPS, copie sur le Mac (§ 8) |
| Analyse | Toutes les décisions préflop du héros en HU, et à 3 joueurs quand le bouton passe d'abord ; tailles hors arbre ; interpolation entre profondeurs (§ 9) |
| File de jobs et ouvrier | Tables, API tirée par les ouvriers, bail, binaire `worker` (§ 10) |
| Interface | Écran de résultat généralisé à N actions ; page « État » (§ 11) |
| `postflop-solver` | Copie à un commit fixe, utilisée par R1 à R3, l'étage 4 et le contrôle de l'abstraction (§ 6.4, § 12) |
| Mesures | R1 à R3 (postflop) et R4 (prototype préflop), extrapolation avant toute campagne (§ 12) |
| Tests | Étages 1 à 5 du rapport, plus les contrôles du préflop complet (§ 13) |

### Hors périmètre (jalons suivants)

Analyse postflop (jalon 1.3), bibliothèque de flops, re-résolutions turn/river à la demande, conteneur `solver-live`, SSE, badge « exact » postflop, barème de notes (1.3) ; préflop à 3 joueurs quand le bouton entre dans le coup, tapis/passe à 3 (V2) ; bilan, explications, quiz, bot (1.4 et V2) ; exécution nocturne automatique et préemption des jobs (§ 15).

## 2. Parcours utilisateur

1. **Saisir et lire une main** : inchangé (spec 1.1 § 2). Une décision préflop HU affiche désormais le coup recommandé parmi toutes les actions de l'arbre, l'EV de chacune, l'EV perdue et la grille de la range à ce nœud.
2. **Remplir la bibliothèque** (une fois par version du solveur, puis rarement) : sur la page « État », bouton « Calculer les profondeurs manquantes » ; sur le Mac, lancer l'ouvrier (`worker run`, § 10.4) ; suivre l'avancement sur la page « État ». L'ouvrier peut être arrêté à tout moment (`Ctrl+C`, veille, réseau coupé) : il reprend au dernier point de contrôle.
3. **Mains anciennes** : dès qu'une profondeur arrive dans la bibliothèque, les mains déjà saisies sont ré-analysées automatiquement ; leur résumé et leur badge changent sans autre action.

## 3. Approches envisagées

| Approche | Principe | Pour | Contre | Verdict |
|---|---|---|---|---|
| **A. MCCFR + buckets** | Arbre préflop complet ; après le flop, le jeu continue dans une abstraction (groupes de mains par street, tailles de mise réduites), le tout résolu par MCCFR à échantillonnage externe | Méthode de HRC et Pluribus (rapport § 2.1) ; limp et calls valorisés par un vrai jeu postflop | Calcul long, durée inconnue avant R4 ; résultat approché (exploitabilité dans l'abstraction seulement) | **Retenue** (rapport § 4.2, § 7.1) |
| B. Équité réalisée | Arbre préflop seul ; un pot qui voit le flop vaut équité × coefficient de réalisation | Rapide, quelques minutes par profondeur | L'équité seule surévalue limps et calls dès qu'un flop est vu (rapport § 4.2) ; coefficients sans source | Écartée |
| C. Postflop exact échantillonné | Continuation par `postflop-solver` sur un sous-ensemble de flops | Postflop exact | ≈ 64 Go pour 60 à 70 flops chez PioSOLVER (rapport § 4.2) : hors de portée du Mac (8 Go) | Écartée |

## 4. Architecture du jalon

```
crates/
├── engine/            + eval (évaluateur 7 cartes), iso (indexeur d'isomorphisme), abstraction (buckets),
│                        cfr (noyau générique : jeu, CFR+, DCFR, MCCFR, points de contrôle),
│                        preflop (arbre HU, jeu abstrait, lecture de la bibliothèque), analysis étendue
├── postflop-solver/   copie de b-inary/postflop-solver à un commit fixe (AGPL-3.0, licence conservée)
├── worker/            binaire : `run` (file de jobs), `solve` (hors ligne), `bench` (R1 à R4), `abstraction`, `push-mirror`
├── server/            + jobs, ouvriers, solutions, page d'état, ré-analyse
└── engine-wasm/       inchangé (notation seulement, sans solveur)
```

- **Le VPS lit, il ne calcule pas** : le serveur charge en mémoire les solutions préflop (quelques Mo, § 8) et répond par lecture et interpolation. Aucun MCCFR, aucune abstraction, aucun `postflop-solver` ne tourne sur le VPS, hors la mesure R3 (§ 12) faite avec l'accord de l'utilisateur.
- **Le Mac calcule** : le binaire `worker`, compilé en natif sur le Mac (et sur le PC fixe quand il sert), tire les jobs du serveur par HTTPS dans le tailnet, calcule, garde une copie locale et téléverse le résultat.
- **Feature `solver`** de `engine` : abstraction, CFR et préflop en relèvent ; `engine-wasm` reste sans. Les tables d'abstraction (≈ 150 Mo) ne vont que sur les machines qui calculent ; le serveur n'en a pas besoin (§ 8.3).
- **Version du solveur** : une constante `SOLVER_VERSION` (chaîne, ex. `pf1`) incrémentée à chaque changement d'arbre, d'abstraction ou d'algorithme, combinée au hash des tables d'abstraction et de la configuration d'arbre en une `solver_key`. Le hash des tables est inscrit dans le dépôt (fichier de données de `engine`) après le premier `worker abstraction build` : le serveur connaît ainsi la `solver_key` attendue sans posséder les tables. Un ouvrier dont la `solver_key` diffère de celle du serveur ne reçoit pas de job ; au démarrage, l'ouvrier recalcule le hash de ses tables et refuse de travailler s'il ne correspond pas. (La version du moteur du jalon 1.1, `crate+hash git`, change à chaque commit : elle ne convient pas.)

## 5. Arbre préflop heads-up

### 5.1 Conventions

- Montants en bb, « relance à X » = total engagé par le relanceur sur le préflop. `S` = tapis effectif en bb (minimum des deux tapis de départ ÷ grosse blinde). Petite blinde `q` = 0,5 bb pour toute la bibliothèque (§ 9.5 pour une autre valeur). Pas d'ante, pas de rake. Gains en bb par rapport au début de la main (comme le jalon 1.1).
- **Règle des 40 %** : une relance dimensionnée dont le total dépasse 40 % de `S` est retirée de l'arbre ; le tapis la remplace. Une relance qui atteint `S` est le tapis.
- **Profondeurs** (46, rapport § 4.2) : 5 à 25 par pas de 1 (21) ; 27,5 à 50 par pas de 2,5 (10) ; 55 à 100 par pas de 5 (10) ; 110 à 150 par pas de 10 (5).

### 5.2 Actions par nœud

| Nœud (`NodeKind`) | Qui | Actions |
|---|---|---|
| `SbOpen` | SB, première action | passer ; limp ; relance à 2 ; relance à 3 si `S ≥ 15` ; tapis |
| `BbVsLimp` | BB après un limp | check ; relance à 3,5 ; tapis |
| `SbVsIso` | SB après limp puis relance de la BB | passer ; payer ; relance à 3 × la relance si `S ≥ 30` ; tapis |
| `BbVsLimpReraise` | BB après limp, relance, sur-relance | passer ; payer ; tapis |
| `BbVsOpen` | BB face à une relance à 2 ou 3 | passer ; payer ; 3-bet à 3,5 × l'ouverture si `S ≥ 20` ; tapis |
| `SbVs3bet` | SB face au 3-bet | passer ; payer ; 4-bet à 2,3 × le 3-bet si `S ≥ 30` ; tapis |
| `BbVs4bet` | BB face au 4-bet | passer ; payer ; tapis |
| `BbVsJam` | BB face au tapis de la SB en première action | passer ; payer |
| `VsJam` | Tout autre joueur face à un tapis | passer ; payer |

Les seuils de profondeur et la règle des 40 % s'appliquent ensemble : à 30 bb, le 4-bet (2 → 7 → 16,1) dépasse 40 % et disparaît. Les tailles viennent du tableau du rapport (§ 4.2) ; la grande ouverture à 3 bb sert à encadrer les relances irrégulières des parties entre amis. **Ce sont des valeurs de départ** : R4 peut les faire réduire (mémoire, temps) ; toute modification passe par `decisions.md` et une nouvelle `SOLVER_VERSION`.

### 5.3 Fin du préflop et gains

- Passe : gain immédiat.
- Tapis payé au préflop : `S × (2 × E[i][j] − 1)` côté SB, avec la table d'équités exacte des classes (jalon 1.1, `equity.rs`), sans buckets ni tirage du board.
- Call non tapis, ou limp puis check : le jeu continue au flop dans l'abstraction (§ 5.4), avec le pot et les tapis restants exacts.

### 5.4 Postflop abstrait (valeurs de continuation)

- BB parle en premier à chaque street, SB (bouton) en dernier.
- Mises : 50 % et 100 % du pot, tapis. Relance : à 3 × la mise, une seule fois par street, puis tapis. Une mise ou relance qui engagerait plus des 2/3 du tapis restant devient le tapis. Au plus trois mises ou relances par street.
- Information du joueur : au préflop, sa classe ; après le flop, **son seul bucket de la street courante** et toute la suite d'actions publique (rappel imparfait : ni la classe préflop ni les buckets des streets précédentes ne sont gardés). C'est ce qui tient la mémoire dans le budget du § 12.
- Abattage : évaluation exacte des 7 cartes réellement tirées (§ 6.1), pas du bucket.
- Comme le § 5.2, ces tailles sont des valeurs de départ révisables après R4.

## 6. Abstraction en buckets

### 6.1 Briques

- **Évaluateur 7 cartes** : candidat retenu par le rapport, `b-inary/holdem-hand-evaluator` (MIT, rapport § 2.3), copié à un commit fixe ou écrit à la main ; le constructeur choisit, l'étage 1 (§ 13) fait foi.
- **Indexeur d'isomorphisme** : bijection entre (main, board non ordonné) à symétrie des couleurs près et `0..N−1`. Tailles attendues : préflop 169, flop 1 286 792, turn 13 960 050, river 123 156 254 (§ 13, étage 1).

### 6.2 Construction

- **River** : EHS = équité de la main contre une main adverse uniforme compatible (énumération exacte des 990 mains adverses). Buckets = quantiles d'EHS de même masse.
- **Turn** : histogramme (50 cases) de l'EHS river sur les 46 rivers ; k-means sur les fonctions de répartition (distance L2 entre fonctions de répartition, proche de l'EMD en une dimension).
- **Flop** : même méthode, histogramme de l'EHS river sur toutes les turns et rivers.
- Nombres de buckets de départ : **1 024 / 256 / 256** (flop / turn / river), le défaut de HRC Pro (rapport § 4.2). R4 peut les réduire pour la mémoire ; consigné dans `decisions.md`.
- Tables : un octet (ou deux si plus de 256 buckets) par indice canonique, ≈ 125 à 250 Mo au total, dans le dossier de données de l'ouvrier (`~/poker-solver-data/abstraction/`), jamais dans git ni sur le VPS. Construites une seule fois, sur le Mac, par `worker abstraction build` (graine fixée), hachées : le hash entre dans la `solver_key` (§ 4). Une autre machine qui calcule (le PC) reçoit une **copie** de ces tables ; elle ne les reconstruit pas (le déterminisme entre architectures n'est pas exigé).
- Durée de construction estimée avant lancement ; si plus de 30 minutes, l'utilisateur est consulté.

### 6.3 Contrôles de l'abstraction

Voir § 13 (étage 1 et contrôles d'abstraction) : comptes de l'indexeur, aucun bucket vide, EHS de références.

### 6.4 Contrôle par `postflop-solver`

Mesure, sans seuil bloquant, faite au R4 : sur 3 flops (rainbow sec, monocolore, connecté), pot limpé à 20 bb, mêmes tailles postflop et mêmes ranges d'entrée (celles du nœud `BbVsLimp` → check de la solution à 20 bb), EV par classe à la racine du flop selon l'abstraction contre `postflop-solver` à 0,3 % du pot. Écarts rapportés (médiane, P90, max par classe) dans `docs/mesures-calcul.md` : c'est la mesure d'erreur de l'abstraction annoncée à l'utilisateur.

## 7. Noyau CFR

### 7.1 Jeu générique par sièges

Un trait de jeu à **N sièges (2 ou 3)** : nœuds de hasard, joueur qui parle, clé d'ensemble d'information, actions, gains par siège. Kuhn à 2 et 3 joueurs, Leduc, la river analytique (§ 13, étage 4) et l'arbre préflop abstrait l'implémentent. Aucun schéma, type ni nom ne parle de « héros » ni d'« adversaire » dans le noyau (rapport § 3.9).

### 7.2 Algorithmes

- **CFR+** et **DCFR** (α = 1,5 ; β = 0 ; γ = 2, rapport § 2.1) en parcours complet : jeux jouets et rivers ; exploitabilité exacte par meilleure réponse.
- **MCCFR à échantillonnage externe**, pondération linéaire (LCFR), pour l'arbre préflop : un tirage complet des cartes (2 + 2 + 5) par itération ; regrets et stratégie cumulée en `f32`.
- Exploitabilité = (gain de meilleure réponse du joueur 1 + gain du joueur 2) / 2 (même convention que le jalon 1.1) ; à 3 joueurs, gain de déviation de chaque siège séparément.

### 7.3 Parallélisme, déterminisme, reprise

- Plusieurs fils partagent les tables (courses tolérées, comme Pluribus). Avec **un fil et une graine fixée, le calcul est déterministe** (testé).
- **Point de contrôle** toutes les 10 minutes (réglable) dans `~/poker-solver-data/checkpoints/<clé du job>/` : tables, itération, états des générateurs ; écriture atomique (fichier temporaire puis renommage). Avec un fil, reprendre depuis un point de contrôle redonne bit à bit le même résultat que sans interruption (testé).

### 7.4 Mesure de précision et arrêt

- **Stabilité** : écart maximal, sur les 169 classes et les nœuds `SbOpen`, `BbVsLimp`, `BbVsOpen`, des EV de chaque action (bb) et des fréquences (points) entre deux points de mesure dont le nombre d'itérations double.
- **Écart entre graines** : mesuré au R4 sur 3 profondeurs (deux résolutions indépendantes) ; il calibre la stabilité.
- Seuils d'arrêt fixés après R4 et consignés dans `decisions.md` (cible de départ : stabilité ≤ 0,02 bb et ≤ 1 point). Chaque solution porte sa stabilité finale, ses itérations et sa durée ; l'infobulle du badge affiche la stabilité (§ 9.6).

## 8. Bibliothèque de solutions

### 8.1 Contenu d'une solution (une profondeur)

Pour chaque nœud préflop de l'arbre (chemin d'actions abstraites) et chaque classe : fréquence de chaque action, EV de chaque action (bb, pour le joueur qui parle, par rapport au début de la main), poids d'atteinte de la classe (pour la range adverse). Plus : `solver_key`, profondeur, configuration d'arbre, itérations, durée, stabilité, ouvrier.

Format maison versionné (en-tête JSON + tableaux `f32`, compressé zstd), **moins de 1 Mo par profondeur**, moins de 50 Mo pour les 46 (le rapport estime moins de 5 Mo).

### 8.2 Stockage, transfert, sauvegarde

- **Hors de git** : les solutions changent à chaque `SOLVER_VERSION` et sont reproductibles.
- **Sur le VPS** : fichiers immuables nommés par leur SHA-256 dans `SOLUTIONS_DIR` (`/data/solutions`, dans le volume `poker-data` déjà monté) ; table `solutions` en base (manifeste).
- **Transfert** : par la file de jobs elle-même. L'ouvrier téléverse le fichier au serveur par HTTPS dans le tailnet (§ 10.3) ; aucune copie manuelle, aucun `scp`.
- **Quel serveur** : pendant le développement et R4, un serveur local sur le Mac. La campagne vise le serveur du VPS une fois celui-ci redéployé avec la version 1.2, **à la demande de l'utilisateur** ; d'ici là, elle alimente le serveur local, et `worker push-mirror` reporte ensuite toute la copie du Mac vers le VPS.
- **Copie sur le Mac** : l'ouvrier écrit chaque solution dans `~/poker-solver-data/solutions/` avant de la téléverser. `worker push-mirror` re-téléverse tout le dossier (VPS reconstruit, volume perdu) ; c'est idempotent.
- **Sauvegarde** : Litestream sauvegarde déjà la base, donc le manifeste ; les fichiers sont reconstituables depuis la copie du Mac (ou recalculables).

### 8.3 Chargement par le serveur

Au démarrage et à chaque solution reçue, le serveur charge en mémoire, pour la `solver_key` courante, la dernière solution de chaque profondeur. Le conteneur `app` reste sous 256 Mo (critère § 14).

## 9. Analyse d'une main

### 9.1 Mains couvertes

| Situation | Analyse |
|---|---|
| 2 joueurs, décisions préflop du héros | Arbre préflop (§ 5) |
| 3 joueurs, le bouton passe en première action, décisions préflop du héros en SB ou BB | Arbre préflop, comme un tête-à-tête SB contre BB au tapis effectif des deux blindes (en chipEV, le bouton couché ne change rien) |
| 3 joueurs, le bouton entre dans le coup, ou décision du héros au bouton | Pas de référence |
| Décision postflop | Pas de référence (jalon 1.3) |

### 9.2 Profondeur

- `S < 5` : nœuds `SbOpen` et `BbVsJam` par le solveur tapis/passe exact du jalon 1.1 (inchangé, qualité `Exact`) ; tout autre nœud par l'arbre de 5 bb, qualité approchée, note « Tapis effectif sous 5 bb : arbre de 5 bb. »
- `5 ≤ S ≤ 150` : arbres de la bibliothèque, interpolés (§ 9.4).
- `S > 150` : arbre de 150 bb, note « Tapis effectif au-delà de 150 bb : arbre de 150 bb. »
- Profondeur nécessaire pas encore calculée : comportement du jalon 1.1 si le nœud est `SbOpen` ou `BbVsJam` et `S ≤ 12` (qualité `ApproxModel`) ; sinon « Pas de référence », raison « Profondeur de {S} bb pas encore calculée : voir la page État. »

### 9.3 Traduction de la ligne jouée dans l'arbre

- Un limp est une action distincte, jamais une taille. Un tapis reste un tapis, quel que soit son montant.
- Une relance réelle de taille `x` (fraction du pot : `(montant − mise courante) / (pot + montant à payer)`, la même mesure que la saisie `p`) entre deux tailles voisines de l'arbre `A < B` au même nœud (le call compte comme A = 0 pour un min-click, le tapis comme borne haute) se traduit par le **mapping pseudo-harmonique** : poids `f = (B − x)(1 + A) / ((B − A)(1 + x))` vers A et `1 − f` vers B (rapport § 2.1, § 3.6.4).
- Pour la **dernière** action adverse traduite avant une décision du héros : la décision est calculée dans les deux nœuds et mélangée (`EV = f·EV_A + (1 − f)·EV_B`, de même pour les fréquences), à condition que les deux nœuds aient les mêmes actions ; sinon le nœud de poids ≥ 0,5. Les actions traduites plus tôt dans la ligne sont arrondies au nœud de poids ≥ 0,5. Résultat déterministe : la même main donne toujours la même analyse.
- **Coup du héros hors arbre** (ex. ouverture à 2,5 bb) : l'EV du coup joué est le mélange `f·EV(A) + (1 − f)·EV(B)` ; l'EV perdue est calculée sur cette base, avec la note du § 9.6.
- Le décalage de pot (rapport § 3.6.4) n'est pas corrigé au préflop à ce jalon ; il entre dans la qualité « approchée ».

### 9.4 Interpolation entre profondeurs

On ne considère que les profondeurs **effectivement calculées** (la grille peut être partielle ou plus clairsemée que les 46 si l'utilisateur l'a décidé après R4). `S` égal à une profondeur calculée : lecture directe. Pour `S` entre les deux profondeurs calculées qui l'encadrent `d1 < S < d2` : si le nœud existe dans les deux arbres avec les mêmes actions, EV et fréquences sont interpolées linéairement en `S` ; le coup recommandé est recalculé sur les EV interpolées. Sinon (changement de structure, ex. 19 et 20 bb autour de l'apparition du 3-bet), le nœud de la profondeur la plus proche est lu, sans interpolation à travers le changement (rapport § 4.2). `S` sous la plus petite ou au-dessus de la plus grande profondeur calculée (hors les cas `S < 5` et `S > 150` du § 9.2) : profondeur « pas encore calculée » (§ 9.2).

### 9.5 Petite blinde autre que 0,5 bb

Arbres à `q` = 0,5 ; note « Petite blinde de {q} bb : arbre calculé avec 0,5 bb. »

### 9.6 Qualité, raisons et notes (textes mot pour mot)

| Qualité | Quand | Libellé du badge |
|---|---|---|
| `Exact` | `S < 5`, nœud `SbOpen` ou `BbVsJam`, solveur tapis/passe | « ✓ Exact · tapis/passe » |
| `ApproxTree` | Arbre préflop | « ≈ Approché (arbre préflop) » |
| `ApproxModel` | Repli tapis/passe, profondeur pas encore calculée (§ 9.2) | « ≈ Approché (modèle tapis/passe) » |
| `NoReference` | Voir les raisons | « Pas de référence » |

Infobulle de « Approché (arbre préflop) » : « Arbre préflop complet, postflop simplifié par groupes de mains : résultat approché. Stabilité de la solution : {x} bb. », suivie, selon le cas, de :
- « Tapis effectif entre deux profondeurs calculées ({a} et {b} bb) : EV interpolées. »
- « Relance de {x} bb rapprochée des tailles {a} et {b} bb de l'arbre. »
- « Tapis effectif sous 5 bb : arbre de 5 bb. »
- « Tapis effectif au-delà de 150 bb : arbre de 150 bb. »
- « Petite blinde de {q} bb : arbre calculé avec 0,5 bb. »

Raisons de « Pas de référence » :
- « Décision postflop : analyse prévue au jalon 1.3. » (inchangée)
- « Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2. » (remplace « Main à 3 joueurs : analyse prévue en V2. »)
- « Profondeur de {S} bb pas encore calculée : voir la page État. »
- « Situation préflop hors de l'arbre. » (garde-fou : ligne que la traduction ne sait pas placer)

Notes :
- « Ton coup est rapproché des tailles {a} et {b} bb de l'arbre : EV perdue approchée. »
- « Ton coup n'existe pas dans le modèle tapis/passe : pas d'EV perdue calculée. » (repli `ApproxModel` et `Exact`, inchangée)

Les montants s'affichent au format du jalon 1.1 (virgule décimale, U+202F, U+2212).

### 9.7 Résultat d'une décision

Comme la spec 1.1 § 7.3, généralisé à toutes les actions du nœud : EV et fréquence d'équilibre de chaque action pour la classe du héros ; coup recommandé = EV maximale, actions à moins de 0,01 bb l'une de l'autre déclarées indifférentes ; EV perdue = EV du meilleur coup − EV du coup joué ; « Meilleur coup » si elle est ≤ 0,01 bb. Identifiants d'action : `fold`, `check`, `limp`, `call`, `raise:<total en bb>`, `jam`.

### 9.8 Ré-analyse

Les décisions restent un cache recalculable (rapport § 3.3). À chaque solution ajoutée, et au démarrage si la `solver_key` a changé, le serveur ré-analyse en tâche de fond toutes les mains non brouillons ; l'état des sessions (tapis, niveaux, bouton) n'est pas touché. Bouton « Ré-analyser toutes les mains » sur la page « État ».

## 10. File de jobs et ouvrier

### 10.1 Tables (nouvelle migration)

| Table | Colonnes |
|---|---|
| `jobs` | `id`, `key` (unique, idempotence), `kind` (`preflop`, `selftest`), `priority` (0 interactif, 1 raffinement, 2 bibliothèque), `spec_json`, `min_ram_mb`, `state` (`queued`, `running`, `done`, `failed`, `cancelled`), `attempts`, `worker`, `lease_until`, `heartbeat_at`, `progress_json`, `solution_id`, `error`, `created_at`, `updated_at` |
| `workers` | `name`, `ram_mb`, `threads`, `arch`, `solver_key`, `last_seen` |
| `solutions` | `id`, `sha256` (unique), `kind`, `solver_key`, `depth_bb`, `tree_json`, `path`, `size`, `stability_json`, `iterations`, `duration_s`, `worker`, `created_at` |

Profitée de la migration : index `UNIQUE(session_id, seq)` sur `hands` (remarque différée du jalon 1.1).

### 10.2 Règles

| Mécanisme | Règle (rapport § 3.3) |
|---|---|
| Revendication | Long-polling ≤ 30 s ; l'ouvrier déclare nom, RAM, fils, architecture, `solver_key`, types de jobs ; il reçoit le job compatible le plus prioritaire, puis le plus ancien. `solver_key` différente : aucun job |
| Bail | 120 s, prolongé par un heartbeat toutes les 30 s qui porte la progression (itérations, stabilité, temps restant estimé). Bail expiré : le job revient en file. Échec définitif après 5 tentatives |
| Résultat | Téléversement du fichier avec son SHA-256, vérifié, renommage atomique, ligne `solutions` ; rejouer la requête ne change rien |
| Annulation | Depuis la page « État » ; l'ouvrier l'apprend au heartbeat suivant et s'arrête |
| Arrêt propre | `Ctrl+C` : point de contrôle, puis le job est rendu à la file |
| Reprise | Un ouvrier qui reprend un job dont il a le point de contrôle repart de là ; un autre repart de zéro |

### 10.3 API

Routes du navigateur (en-tête Tailscale, comme le jalon 1.1) :
- `GET /api/status` : `solver_key`, ouvriers, jobs récents, état des 46 profondeurs, dernier `selftest`.
- `POST /api/jobs` `{kind: "preflop", depths?: [..]}` : crée les jobs manquants (idempotent par clé) ; `{kind: "selftest"}`.
- `POST /api/jobs/{id}/cancel`, `POST /api/reanalyze`.
- `GET /api/preflop/node?stack_bb=…&sb_post=…&path=…` : nœud interpolé, stratégies et EV des deux joueurs, poids d'atteinte (grille de l'écran de résultat).

Routes de l'ouvrier, **jeton porteur** (`Authorization: Bearer`), jetons dans `WORKER_TOKENS` (`nom:jeton,…`, `.env`, jamais dans le dépôt). Ces routes n'exigent pas l'en-tête Tailscale (il manque pour les appareils tagués) : le jeton suffit, et sans jeton valide elles répondent 401 :
- `POST /api/worker/claim`, `POST /api/worker/jobs/{id}/heartbeat` (réponse `continue` ou `cancel`), `PUT /api/worker/solutions/{sha256}` (fichier), `POST /api/worker/jobs/{id}/complete`, `POST /api/worker/jobs/{id}/fail`, `POST /api/worker/jobs/{id}/release`.

### 10.4 Binaire `worker`

- `worker run --server <url> --token <jeton> --threads <n> --ram-mb <m>` : boucle sur la file. Sur le Mac, valeurs conseillées quand le réseau de neurones tourne à côté : 2 à 4 fils, 2 500 Mo ; à lancer sous `caffeinate -i` pour éviter la veille.
- `worker solve <spec.json> -o <fichier>` : calcul hors ligne.
- `worker bench r1|r2|r3|r4 …` : mesures du § 12, rapport JSON.
- `worker abstraction build`, `worker push-mirror`.
- Messages à l'écran en français. Dossier de données `~/poker-solver-data/` (`--data-dir`).
- Plates-formes : macOS (Mac) et Linux. Si le PC fixe est sous Windows, l'ouvrier y tourne dans WSL2 (pas de build Windows natif).
- Le plafond de RAM est respecté par l'estimation avant allocation : un job dont l'estimation dépasse `--ram-mb` est refusé à la revendication (via `min_ram_mb`).

## 11. Interface

### 11.1 Écran de résultat (`/s/{id}/h/{main}`)

Même disposition que la spec 1.1 § 10.3, généralisée :

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ < > Main 7/12 · décision 2/2 · Préflop                 niveau 100/200        │
│ Héros (BB) · A♠ Q♦ · tapis effectif 31,5 bb · SB : limp                      │
│                                                                              │
│   >>  RELANCER À 3,5 BB                   [≈ Approché (arbre préflop)]       │
│                                                                              │
│ Ton coup : check      EV perdue 0,42 bb                                      │
│                                                                              │
│                     Check     Relance 3,5   Tapis                            │
│ EV de ta main       +1,10     +1,52         +1,31 bb                         │
│ Ta main (AQo)       0 %       100 %         0 %                              │
│ Toute ta range      58 % ███████████░░░░░░░▒▒ 38 % · 4 %                     │
│                                                                              │
│ ┌ Grille 13×13 : ta stratégie ───────────┐  AQo · relance 3,5 100 %         │
│ │ AA  AKs AQs …   (cases partagées par   │  EV check +1,10 bb               │
│ │ AKo KK  KQs …    action, au prorata)   │  EV relance +1,52 bb             │
│ └────────────────────────────────────────┘  [G] ma stratégie / range adverse │
│ ←/→ décision · ↑/↓ main · Échap saisie                                       │
└──────────────────────────────────────────────────────────────────────────────┘
```

*(Valeurs de la maquette fictives.)*

- **Coup recommandé** : « PASSER », « CHECK », « LIMP », « PAYER », « RELANCER À {x} BB », « TAPIS » ; indifférence : « {A} ou {B} (indifférent) », « {A}, {B} ou {C} (indifférent) ».
- **Ligne de contexte** sous l'entête : les actions précédentes du préflop (« SB : limp », « SB : relance à 2,5 bb », etc.).
- **Tableau des EV** : une colonne par action du nœud, dans l'ordre du § 5.2.
- **Grille** : chaque case est partagée entre les actions au prorata des fréquences. Couleurs constantes : passer bleu, check / limp / payer vert, relances orange (plus foncé pour la plus grande taille), tapis rouge. `G` bascule entre la stratégie du héros et la **range adverse** au nœud (poids d'atteinte de chaque classe, une seule teinte, 0 à 100 %).
- **Résumé dans la liste** (écran de saisie) : libellés « Passer », « Check », « Limp », « Payer », « Relance à {x} bb », « Tapis », et « {A} ou {B} » pour une indifférence.

### 11.2 Page « État » (`/etat`, lien « État » dans l'entête)

```
┌ État ─────────────────────────────────────────────── solveur pf1 · 3f9c… ──┐
│ Ouvriers                                                                   │
│   mac · vu il y a 12 s · 4 fils · 2 500 Mo · calcule 20 bb                 │
│ Calculs                                     [Calculer les profondeurs      │
│   20 bb  en cours   41 % · stabilité 0,05 bb · reste ≈ 2 h 10   manquantes]│
│   21 bb  en attente                                      [Annuler]         │
│ Bibliothèque préflop (12 / 46)                                             │
│   5 ■ 6 ■ 7 ■ 8 ■ 9 ■ 10 ■ … 19 ■ 20 ◐ 21 □ … 150 □                        │
│ Tests longs : dernier passage 4 déc. 2026, 23:10 · réussi  [Lancer]        │
│                                          [Ré-analyser toutes les mains]    │
└────────────────────────────────────────────────────────────────────────────┘
```

Textes : titres « Ouvriers », « Calculs », « Bibliothèque préflop ({n} / 46) », « Tests longs » ; boutons « Calculer les profondeurs manquantes », « Annuler », « Lancer », « Ré-analyser toutes les mains » ; états « en attente », « en cours », « terminé », « échoué », « annulé » ; profondeur « calculée », « en cours », « manquante » ; « Aucun ouvrier connecté. » ; ligne d'ouvrier « {nom} · vu il y a {durée} · {n} fils · {ram} Mo ». Rafraîchissement par interrogation toutes les 5 s (pas de SSE à ce jalon).

## 12. Mesures R1 à R4 et budget de calcul

Règles de l'utilisateur, valables pour tout le jalon : **mesurer sur de petits arbres, extrapoler, puis demander avant tout calcul de plus de 30 minutes** ; le Mac (M2, 8 Go) peut entraîner un réseau de neurones en même temps (budget de départ : 2 à 4 fils, 2 500 Mo) ; **le VPS ne pré-calcule jamais** ; le PC fixe (16 Go) n'est allumé que ponctuellement, l'utilisateur est prévenu quand il serait utile. Résultats dans `docs/mesures-calcul.md` (date, machine, versions).

| Run | Machine | Contenu | Durée attendue |
|---|---|---|---|
| R1 | Mac (PC si allumé) | Flop HU de référence (SPR 2, une taille par street, 1 000 combos par joueur) par `postflop-solver` : temps pour 0,5 / 0,3 / 0,1 % du pot, itérations, pic de RAM réel contre `memory_usage()`, 16 contre 32 bits, 2 / 4 / 8 fils | Minutes |
| R2 | Mac ; PC pour ce qui dépasse le budget du Mac | Sous-ensemble des 10 solves du rapport (§ 4.1) qui tient dans le budget, dont un solve d'une heure pour l'étranglement thermique ; le pot limpé à 12 bb (≈ 5,6 Gio) seulement sur le PC | Heures : accord préalable |
| R3 | VPS, conteneur jetable plafonné à 900 Mo, retiré ensuite | Re-résolutions turn (2 tailles, SPR 5 et 10) et river : latence de bout en bout, préparation | Minutes : accord préalable (mesure, pas pré-calcul) |
| R4 | Mac | Prototype de l'arbre préflop à 5, 10 et 20 bb : RAM, itérations par seconde à 1 / 2 / 4 fils, temps jusqu'à stabilité, écart entre deux graines ; contrôle de l'abstraction par `postflop-solver` (§ 6.4) ; arbre de comparaison GTO Wizard (§ 13) ; **extrapolation aux 46 profondeurs** | Dizaines de minutes à quelques heures : chaque passage de plus de 30 min est demandé |

**Machines (précision du 2026-12-05, consigne de travail autonome de l'utilisateur)** : R1 « à blanc » et les mesures de quelques minutes tournent dans la session Claude Code cloud (machine notée avec chaque résultat) ; la construction de l'abstraction, les passages réels de R1, R2 et R4 et la campagne des profondeurs se lancent depuis le Mac, par le prompt de fin remis à l'utilisateur ; R3 sur le VPS, avec son accord, comme indiqué au tableau.

Après R4 : proposition chiffrée à l'utilisateur (nuits de Mac, densité de la grille, tailles d'arbre éventuellement réduites, profondeurs à envoyer au PC). La campagne des 46 profondeurs ne démarre qu'avec son accord.

## 13. Tests et valeurs de contrôle

**Règle** : aucune valeur ni tolérance de ce tableau ne se modifie pour faire passer un test. Une valeur jugée fausse arrête le travail et se démontre à l'utilisateur.

### 13.1 Étage 1 : évaluateur et indexeur

| Contrôle | Valeur attendue | Source | Tolérance |
|---|---|---|---|
| Mains de 5 cartes par catégorie (énumération exhaustive) | Quinte flush (royale comprise) 40 ; carré 624 ; full 3 744 ; couleur 5 108 ; quinte 10 200 ; brelan 54 912 ; deux paires 123 552 ; paire 1 098 240 ; carte haute 1 302 540 ; total 2 598 960 | [Wikipedia, Poker probability](https://en.wikipedia.org/wiki/Poker_probability) | Égalité exacte |
| Mains de 7 cartes par catégorie | Quinte flush 41 584 ; carré 224 848 ; full 3 473 184 ; couleur 4 047 644 ; quinte 6 180 020 ; brelan 6 461 620 ; deux paires 31 433 400 ; paire 58 627 800 ; carte haute 23 294 460 ; total 133 784 560 | Même source | Égalité exacte |
| Invariance par permutation des couleurs | Même rang pour toute permutation des 4 couleurs | Rapport § 3.8 | Exacte (propriété) |
| Indexeur, (main, board non ordonné) | Préflop 169 ; flop 1 286 792 ; turn 13 960 050 ; river 123 156 254 ; bijection (aller-retour) | 169 et 1 286 792 : [Waugh 2013](https://www.cs.cmu.edu/~kwaugh/publications/isomorphism13.pdf), [Johanson 2013](https://arxiv.org/pdf/1302.7008) ; turn et river : calcul propre (lemme de Burnside, deux calculs indépendants pendant la rédaction ; les articles donnent 55 190 538 et 2 428 287 420 pour un board ordonné par street, autre convention) | Égalité exacte |

### 13.2 Étage 2 : équités

| Contrôle | Valeur attendue | Source | Tolérance |
|---|---|---|---|
| A♠A♥ contre K♠K♥ (2 couleurs communes), 1 712 304 boards | AA gagne 1 410 336, égalités 9 308, KK gagne 292 660 (82,6366 %) | Calcul propre pendant la rédaction (énumération exhaustive), identique au rapport § 3.8 à 4 décimales | Comptes exacts |
| A♠A♥ contre K♠K♦ (1 couleur commune) | 1 399 204 / 7 923 / 305 177 (81,9461 %) | Idem | Comptes exacts |
| A♠A♥ contre K♦K♣ (aucune couleur commune) | 1 388 072 / 6 538 / 317 694 (81,2555 %) | Idem ; moyenne pondérée 6/24/6 = E[AA][KK] = 0,8194605 de `exact.txt` (spec 1.1) | Comptes exacts |
| Énumération contre `exact.txt` | E[AKs][22] = 0,4989332 ; E[K9s][AA] = 0,1727304 | Spec 1.1 § 6.1 | 1e-6 |
| Équité contre une main uniforme (table + poids de retrait) | AA 85,2037 % ; KK 82,3957 % ; AKs 67,0446 % ; 72o 34,5836 % | Calcul propre depuis `exact.txt` | 1e-4 point |
| EHS river de A♥K♥ sur Q♥J♥T♥2♣3♦ | 1 exactement | Quinte flush royale | Exacte |

### 13.3 Étage 3 : jeux jouets et noyau

| Jeu, algorithme | Valeur attendue | Source | Critère |
|---|---|---|---|
| Kuhn à 2 (ante 1, mise 1), CFR+ | Valeur du joueur 1 : −1/18 | [Wikipedia, Kuhn poker](https://en.wikipedia.org/wiki/Kuhn_poker) | ± 1e-3 ; exploitabilité < 1e-3 |
| Kuhn à 2, MCCFR, 10⁶ itérations, graine fixée | −1/18 | Idem ; calibré pendant la rédaction (3 graines : valeur à 1e-4 près, exploitabilité ≤ 2,5e-3) | ± 1e-3 ; exploitabilité < 5e-3 |
| Kuhn à 3 (4 cartes, ante 1, mise 1), CFR, ≥ 10⁵ itérations | u₂ = −1/48 ; u₁ ∈ [−1/32, −1/48] ; u₃ ∈ [1/24, 5/96] | [Szafron, Gibson, Sturtevant, AAMAS 2013](https://poker.cs.ualberta.ca/publications/AAMAS13-3pkuhn.pdf), famille d'équilibres du tableau 3 (trouvée par MCCFR) ; reproduit pendant la rédaction (CFR, 5·10⁴ itérations : u₂ = −0,02085, gains ≤ 3e-4) | Bornes ± 1e-3 ; gain de déviation de chaque siège < 1e-3 |
| Kuhn à 3, MCCFR, 10⁶ itérations | u₂ = −1/48 | Idem ; calibré (3 graines : u₂ à 8e-4 près, gains ≤ 3,4e-3) | ± 2e-3 ; gain de chaque siège < 1e-2 |
| Leduc (6 cartes, ante 1, mises 2 puis 4, 2 relances au plus par tour), DCFR | Valeur du joueur 1 : −0,085606424078 | [Lanctot et al., arXiv 1711.00832, annexe E.2](https://arxiv.org/pdf/1711.00832) ; CFR propre pendant la rédaction : −0,08629 à 10⁴ itérations, en convergence vers cette valeur | ± 1e-3 ; exploitabilité < 1e-3 |
| Arbre préflop réduit au tapis/passe (SB : passer, tapis ; BB : passer, payer), MCCFR, 10⁷ itérations, 1 fil, graine fixée | S = 5 : valeur SB +0,05620, tapis 71,48 %, call 62,07 % ; S = 10 : −0,04537, 58,28 %, 37,38 % | Spec 1.1 § 6.4 (solveur exact) ; calibré pendant la rédaction (MCCFR externe, 2 graines : écarts ≤ 0,53 point et ≤ 5e-5 bb) | ± 1 point ; ± 0,001 bb |
| Déterminisme et reprise | Même graine, 1 fil : tables identiques ; reprise depuis un point de contrôle : identique bit à bit | § 7.3 | Exacte |

### 13.4 Étage 4 : rivers analytiques

Jeu : pot 1, la BB (hors position) a une main imbattable ou une main sans valeur, avec poids égaux ; la SB a une main qui bat la main sans valeur et perd contre l'imbattable. La BB checke ou mise `b` (mise = tapis, donc pas de relance) ; après un check, la SB ne peut que checker. Équilibre : la BB mise toutes ses mains imbattables et bluffe avec une fraction `b/(1+b)` de ses mains sans valeur ; la SB paie avec la fréquence `1/(1+b)` (bluffs/valeurs = b/(1+b), défense 1/(1+b), rapport § 3.8).

| b | Bluff (part des mains sans valeur) | Call de la SB |
|---|---|---|
| 0,33 | 0,248120 | 0,751880 |
| 0,5 | 0,333333 | 0,666667 |
| 1 | 0,500000 | 0,500000 |
| 2 | 0,666667 | 0,333333 |

Deux versions : (a) jeu abstrait dans le noyau (DCFR) ; (b) board réel dans `postflop-solver`, mains réduites à un combo chacune, sans carte commune (ex. board K♥Q♦7♣4♠2♥, imbattable A♣A♦, sans valeur 6♦5♦, payeuse K♣J♣), tapis égal à la mise. Critère : fréquences à ± 0,01 avec une exploitabilité ≤ 0,01 % du pot.

### 13.5 Étage 5 : oracle de règles

- Propriétés `proptest` du jalon 1.1 (conservation des jetons, aller-retour de la notation) : conservées.
- **Différentiel contre pokerkit 0.7.8** ([PyPI](https://pypi.org/project/pokerkit/)) : un générateur Rust tire des suites d'actions légales à 2 et 3 sièges (tapis inégaux, pots annexes) et les écrit au format PHH ; un script Python (hors production, `scripts/pokerkit-diff/`, venv) les rejoue dans pokerkit et écrit pots et tapis finaux. **10³ mains** figées dans le dépôt (PHH + résultats de pokerkit) et rejouées par un test Rust en CI ; **10⁵ mains** par le script, lancé à la main sur le Mac (pas par le job `selftest`, qui ne suppose pas Python sur l'ouvrier) ; résultat consigné dans `etat.md`.
- Critère : pots et tapis finaux identiques. Divergence connue exclue du générateur : une relance, après un tapis incomplet, par un joueur qui avait déjà parlé (simplification de la spec 1.1 § 4, documentée dans `decisions.md` du 2026-11-30). Toute autre divergence est un bogue ou une décision à consigner.

### 13.6 Contrôles du préflop complet

| Contrôle | Attendu | Où |
|---|---|---|
| Arbre réduit au tapis/passe | § 13.3 | CI (release) |
| Gains terminaux | Passe de la SB en `SbOpen` : −0,5 exactement ; passe de la BB face à une relance : −1 exactement ; tapis payé : `S(2E − 1)` | CI |
| Stratégies | Fréquences ≥ 0, somme 1 à 1e-6 près à chaque nœud et pour chaque classe | CI |
| Interpolation et traduction (§ 9.3, 9.4) | Valeurs construites à la main sur une petite bibliothèque factice : `f` du mapping (ex. x = 0,2 entre A = 0 et B = 0,25 : f = 1/6, rapport § 2.1), EV interpolées, pas d'interpolation à travers un changement de structure | CI |
| **Arbre de comparaison GTO Wizard à 10 bb** : SB {passer, limp, tapis} ; BB après limp {check, relance à 2,5, relance à 4, tapis} ; SB face à la relance {passer, payer, tapis} ; sans ante | SB joue (ne passe pas) 88 % ± 5 points ; SB fait tapis 22 % ± 5 points | [GTO Wizard, Isolating limpers in short stack HU](https://blog.gtowizard.com/isolating_limpers_in_short_stack_hu/) (« ~88 % », « ~22 % », 10 bb, sans ante) | R4 (pas en CI) ; un échec arrête et se montre à l'utilisateur |

Seuils publiés par HoldemResources (« No Ante », tapis/passe pur, [hune](https://www.holdemresources.net/hune)), déjà couverts par la spec 1.1 et rappelés pour les tests du repli tapis/passe : K2s poussée jusqu'à 19,3 bb, payée jusqu'à 10,7 ; A2o payée jusqu'à 15,8 ; K2o poussée jusqu'à 11,6, payée jusqu'à 8,1 ; 22 payée jusqu'à 15,0. Le jeu tapis/passe est quasi optimal jusqu'à ≈ 6,67 bb (à 1,4 point de probabilité de victoire près, [Miltersen et Sørensen, AAMAS 2007](https://web.archive.org/web/2016id_/http://www.itu.dk/~trbj/papers/poker.pdf), repris par Ganzfried et Sandholm 2008) : c'est la raison de garder le tapis/passe exact sous 5 bb.

Aucune référence libre ne couvre le préflop HU profond (rapport § 3.8) : au-delà de ces contrôles, la qualité des arbres se mesure par la stabilité, l'écart entre graines et le contrôle de l'abstraction (§ 6.4, § 7.4), et s'affiche comme telle.

### 13.7 Où tournent les tests

- **CI à chaque commit** (rapides) : étages 1 (5 cartes, indexeur préflop et flop, propriétés), 2 (comptes AA/KK en release), 3, 4 (a), 5 (10³ mains), contrôles CI du § 13.6, serveur (file de jobs, bail, idempotence, jetons, ré-analyse), front.
- **Release ou `selftest`** (longs) : 7 cartes exhaustif, indexeur turn et river complets, étage 4 (b). Le job `selftest` les lance sur un ouvrier et publie le résultat sur la page « État ». Le différentiel de 10⁵ mains reste un script lancé à la main (§ 13.5).

## 14. Critères d'acceptation

Le jalon est terminé quand :

1. Toutes les valeurs de contrôle du § 13 passent dans leurs tolérances ; la CI est verte.
2. R1, R3 et R4 sont mesurés, R2 pour sa partie sur le Mac ; tout est consigné dans `docs/mesures-calcul.md` ; l'extrapolation a été présentée à l'utilisateur.
3. Les profondeurs validées par l'utilisateur après R4 sont calculées sur le Mac, téléversées par la file de jobs (au serveur du VPS s'il a été redéployé à la demande de l'utilisateur, sinon au serveur local) et affichées « calculées » sur la page « État » ; la copie du Mac existe.
4. Mains de référence (lignes exactes écrites dans le plan), toutes affichées en moins d'une seconde :
   - HU, 9 bb, `s k9s a` (main B du jalon 1.1) : badge « Approché (arbre préflop) », cinq actions au plus, plus de « Approché (modèle tapis/passe) ».
   - HU, 20 bb, héros SB qui ouvre à 2 bb : `SbOpen`, EV de chaque action, EV perdue.
   - HU, 30 bb, héros BB face à un limp : `BbVsLimp`.
   - HU, 40 bb, SB adverse qui ouvre à 2,5 bb, héros BB : traduction entre 2 et 3 bb, infobulle de rapprochement.
   - HU, 13,4 bb : EV interpolées entre 13 et 14 bb.
   - 3 joueurs, bouton qui passe, héros SB : analysée comme un tête-à-tête.
   - 3 joueurs, bouton qui ouvre : « Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2. »
   - HU, 3 bb, héros BB face à un limp : arbre de 5 bb et sa note.
5. Robustesse de la file : ouvrier tué (`kill -9`) pendant un job → le job revient en file à l'expiration du bail ; relancé, l'ouvrier reprend au point de contrôle ; un téléversement rejoué ne crée pas de doublon ; un ouvrier à `solver_key` différente ne reçoit rien.
6. Ré-analyse : une main saisie avant l'arrivée de sa profondeur change de badge après l'arrivée, sans action de l'utilisateur.
7. Le conteneur `app`, bibliothèque chargée, reste sous 256 Mo (mesure locale) ; aucun calcul de solveur ne tourne dans le conteneur `app`.
8. Documentation à jour (`etat.md`, `decisions.md`, `architecture.md`, `pieges.md`, CLAUDE.md, `docs/deploiement.md` pour `WORKER_TOKENS` et `SOLUTIONS_DIR`). Le redéploiement sur le VPS se fait à la demande de l'utilisateur, pas dans ce critère.

## 15. Écarts par rapport au rapport

| Rapport | Ici | Raison |
|---|---|---|
| R1 sur cinq machines, R2 sur M2, PC et VM GCP (§ 4.1) | R1 sur le Mac (PC si allumé), R2 sur le Mac et le PC | Ni Oracle ni GCP dans le parc de l'utilisateur ; le VPS ne pré-calcule pas |
| Budget du Mac ≈ 5 Gio (§ 4.1) | 2 à 4 fils, 2 500 Mo par défaut | Réseau de neurones entraîné en parallèle sur un Mac de 8 Go |
| SSE pour la progression (§ 3.5) | Interrogation toutes les 5 s | Une seule page la lit ; SSE arrive au jalon 1.3 avec les solves à la demande |
| Préemption « cède » des jobs de priorité 2 (§ 3.3) | Absente ; priorités stockées | Aucun job interactif à ce jalon |
| Exécution nocturne automatique des tests longs, différentiel 10⁵ la nuit (§ 3.8) | Job `selftest` lancé depuis la page « État » ; différentiel 10⁵ par script à la main | Les ouvriers ne sont pas allumés en permanence ; pas de Python exigé sur l'ouvrier |
| Version du moteur dans la clé de cache (§ 3.3) | `solver_key` (constante + hash d'abstraction + arbre) | La version `crate+hash git` change à chaque commit et invaliderait tout |
| Ouvriers Oracle et GCP, tags `night-only` (§ 3.3) | Mac et PC, lancés à la main | Choix de l'utilisateur : rien d'automatique sur le Mac |
| Grille HU commençant à 5 bb (§ 4.2) | Idem, avec tapis/passe exact sous 5 bb pour `SbOpen`/`BbVsJam` et arbre de 5 bb pour les autres nœuds | Couvrir « toutes les profondeurs » sans arbres supplémentaires |
| Mains à 3 joueurs sans analyse jusqu'en V2 (§ 7.1) | Analysées quand le bouton passe d'abord | Pot redevenu HU en chipEV (rapport § 2.2) |

## 16. Décisions prises par défaut (à corriger par l'utilisateur)

1. **Tailles de l'arbre** (§ 5.2, 5.4) : celles du rapport, plus l'ouverture à 3 bb dès 15 bb pour encadrer les relances des amis. L'utilisateur n'a pas encore décrit les tailles jouées à sa table ; une description plus tard peut changer l'arbre (nouvelle `SOLVER_VERSION`, recalcul).
2. **Priorité HU avant le préflop à 3** : le jalon reste le préflop HU du rapport. La partie type de l'utilisateur (tapis de départ, durée de la phase à 3) n'est pas connue ; si la plupart des mains se jouent à 3 avec le bouton dans le coup, le tapis/passe à 3 (V2, peu coûteux) pourrait passer avant le jalon 1.3.
3. **Postflop rapide (jalon 1.3)** : l'utilisateur veut le conseil vite, pas seulement la saisie. Exigence notée pour le jalon 1.3 (flop en bibliothèque, river en secondes, turn pré-calculée ou réponse approchée puis exacte).
4. **Licence** : le dépôt est public et sans licence. Embarquer `postflop-solver` (AGPL-3.0) impose, pour diffuser l'ensemble, de le placer sous AGPL-3.0 ; proposition : ajouter un fichier `LICENSE` AGPL-3.0 au dépôt (lecture du texte de la licence, pas un avis juridique ; rapport § 2.3).
5. **Stockage des solutions** : hors git, sur le volume du VPS, copie sur le Mac, transfert par la file de jobs (§ 8.2).
6. **Ouvrier** : lancé à la main sur le Mac, plafonné en fils et en RAM ; pas d'agent `launchd`.
