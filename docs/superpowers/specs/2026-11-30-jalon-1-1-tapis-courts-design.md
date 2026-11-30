# Jalon 1.1 « Tapis courts » — spécification

*Date : 30 novembre 2026. Source : `rapport-recherche-solveur-poker.md` (§ 3.1 à 3.4, 3.8, 4.2, 6.1 à 6.3, 7.1). Quand cette spécification s'écarte du rapport, c'est dit au § 13.*

## 1. Objet

Livrer le premier outil utilisable : saisir une main au clavier, la stocker, et obtenir pour les décisions préflop heads-up à tapis court le coup recommandé, l'EV de chaque action et l'EV perdue, d'après l'équilibre tapis/passe (jam/fold) résolu au tapis exact.

Le jalon pose aussi l'ossature que les jalons suivants réutilisent : dépôt, moteur de règles, notation de saisie, serveur, base, front, déploiement sur le VPS par Tailscale, sauvegardes.

### Dans le périmètre

| Bloc | Contenu |
|---|---|
| Moteur de règles | Mains à 2 ou 3 joueurs, 4 streets, mises en jetons, tapis inégaux, pots annexes |
| Notation de saisie | La « ligne de saisie » du rapport (§ 6.1.4), pour toute main à 2 ou 3 joueurs, jusqu'à la river |
| Solveur | Tapis/passe heads-up, au tapis effectif exact, petite blinde quelconque |
| Analyse | Deux nœuds heads-up préflop : petite blinde première à parler ; grosse blinde face à un tapis |
| Serveur | API, base SQLite, authentification par en-tête Tailscale, export JSON |
| Interface | Sessions, écran de saisie, écran de résultat avec grille 13×13 ; en français |
| Déploiement | Image Docker, `tailscale serve`, Litestream, procédure de restauration |

### Hors périmètre (jalons suivants)

Arbres préflop avec limp et relance, postflop, analyse à 3 joueurs, barème de notes complet, bilan de session, explications, quiz, bot, profils, file de jobs, ouvriers, SSE, bibliothèque de solutions, export PHH, test différentiel contre pokerkit, évaluateur de mains.

Les mains hors analyse (3 joueurs, postflop, plus de 12 bb) sont saisies, validées et stockées dès ce jalon ; elles reçoivent le statut « Pas de référence » avec la raison.

## 2. Parcours utilisateur

1. **Créer une session** : nom, 2 ou 3 joueurs dans l'ordre des sièges, siège du héros, tapis de départ, niveaux de blindes.
2. **Saisir une main** : taper la ligne, suivre la relecture en direct, `Entrée`. La main est enregistrée et analysée ; la ligne se vide ; la main apparaît en tête de liste avec son résumé (coup recommandé, EV perdue, badge).
3. **Lire le résultat** : `Entrée` sur une ligne vide ouvre le résultat de la dernière main ; `Échap` revient à la saisie.

Garde-fou : l'écran de saisie n'affiche aucun conseil tant que la main n'est pas validée.

## 3. Architecture du jalon

Un dépôt Git neuf, `poker-solver` (nom modifiable), distinct du dossier de recherche.

```
poker-solver/
├── Cargo.toml                  workspace
├── crates/
│   ├── engine/                 bibliothèque : cartes, classes, équités, tapis/passe, règles, notation, analyse
│   ├── engine-wasm/            enveloppe wasm-bindgen de la notation (navigateur)
│   ├── server/                 binaire axum : API, base, fichiers statiques
│   └── xtask/                  outils de dépôt : génération de la table d'équités
├── web/                        SvelteKit en génération statique
├── deploy/                     Dockerfile, compose, Litestream, procédures
└── data/vendor/exact.txt       table d'équités de G. Irving (licence BSD, notice conservée)
```

- **Un seul processus sur le VPS** : `server` lie `engine` et résout le tapis/passe dans le processus (quelques millisecondes à quelques centaines de millisecondes, moins de 1 Mo). Pas de conteneur `solver-live`, pas de crate `worker`, pas de file de jobs à ce jalon.
- **La notation est écrite une seule fois, en Rust.** Le navigateur l'exécute via le module WebAssembly `engine-wasm` à chaque frappe ; le serveur ré-analyse la ligne à l'enregistrement et fait foi.
- **Types partagés** : les structures de l'API et du résultat d'analyse syntaxique dérivent `ts-rs` ; les types TypeScript générés sont versionnés et la CI vérifie qu'ils sont à jour.

Versions à figer (relevées dans le rapport, § 3.2) : Rust stable 1.100, axum 0.8, sqlx 0.9 (SQLite), ts-rs 12, Svelte 5 + SvelteKit 3, Vite 8, TypeScript 6, Litestream 0.5.18, Docker ≥ 28. Les versions exactes sont celles du premier `Cargo.lock` et `package-lock.json`, ensuite figées.

## 4. Modèle du jeu et moteur de règles

**Unités.** Les jetons sont des entiers (`u32`). Les montants en bb sont des `f64` calculés à l'affichage.

**Sièges et positions.** Une session liste ses joueurs dans l'ordre des sièges (sens des aiguilles d'une montre). Une main a un siège de bouton.
- À 2 joueurs : le bouton est la petite blinde ; il parle en premier préflop, en second ensuite.
- À 3 joueurs : bouton, puis petite blinde, puis grosse blinde. Préflop : bouton, SB, BB. Postflop : SB, BB, bouton.

**Blindes.** Un joueur dont le tapis est inférieur à sa blinde la poste à tapis. Pas d'antes.

**Actions.** `Fold`, `Check`, `Call`, `RaiseTo(n)` (mise ou relance : `n` est le total engagé sur la street, comme `cbr` en PHH), `AllIn`.

**Relance minimale.** `min_raise_to = mise_courante + max(dernière_relance, bb)`, plafonné au tapis.

| Cas | Comportement |
|---|---|
| Relance sous le minimum | Acceptée, avertissement (partie privée) |
| Montant supérieur au tapis | Ramené au tapis, avertissement |
| Passer alors qu'on peut checker | Accepté, avertissement |
| Check face à une mise ; « payer » sans rien à payer ; relance ≤ mise courante | Erreur |
| Tapis incomplet (inférieur à une relance complète) | Rouvre les enchères pour tous les joueurs restants (simplification assumée) |

**Fin du tour d'enchères.** Quand tous les joueurs non couchés et non à tapis ont parlé et égalisé. La street suivante attend alors ses cartes (3, 1, 1). Si un seul joueur au plus peut encore miser, plus aucune action n'est attendue : seules les cartes puis l'abattage restent.

**Fin de main.** Tous couchés sauf un : il gagne, la mise non suivie lui est rendue. Sinon abattage après la river.

**Pots annexes.** Calculés à partir des contributions totales : une liste de pots, chacun avec son montant et ses sièges éligibles. La part non suivie d'une mise est rendue avant le calcul.

**Résultat et tapis finaux.** Sans évaluateur de mains à ce jalon, le vainqueur d'un abattage vient de l'utilisateur (`g` gagné, `p` perdu, `e` égalité, du point de vue du héros). Les tapis finaux sont calculés seulement s'ils sont déterminés :

| Situation | Tapis finaux |
|---|---|
| Fin par abandons | Calculés |
| Abattage à 2 avec résultat | Calculés (égalité : partage, jeton impair au premier siège après le bouton) |
| Abattage à 3, héros gagnant et éligible à tous les pots | Calculés |
| Tout autre abattage, ou résultat absent, ou main tronquée | Inconnus : la session marque les tapis « ≈ estimés » |

**Invariant.** À tout instant, somme des tapis + somme des contributions = somme des tapis de départ.

## 5. Notation de saisie

### 5.1 Grammaire

```
ligne     = { entête } héros { action } { street } [ abattage ]
entête    = "b" | "s" | "g" | "m" entier | "v" entier | "n" entier
héros     = carte carte | rang rang [ "s" | "o" ]
street    = board { action }
board     = carte carte carte | carte | rang rang rang ( "r" | "m" )
action    = "f" | "x" | "c" | "a" | taille
taille    = montant | nombre "b" | "p" [ entier ]
montant   = nombre [ "k" ]
nombre    = chiffres [ ( "," | "." ) chiffres ]
abattage  = { "v" carte carte } [ "g" | "p" | "e" ]
carte     = rang couleur ;  rang = a k q j t 9 … 2 ;  couleur = s h d c
```

La casse est ignorée. Les espaces et `/` sont de simples séparateurs, ignorés. Un espace n'est obligatoire que dans deux cas : entre deux montants consécutifs (`450 1500`), et entre `p` et un montant qui le suit (`p 660`, car `p66` se lit « 66 % du pot »).

Les montants d'entête sont des entiers sans suffixe : `m3600k9sa` se lit donc « tapis 3 600, K9 assortis, tapis », le `k` étant un roi. Le suffixe `k` et l'unité `b` n'existent que pour les tailles de mise.

### 5.2 Sens des jetons

| Jeton | Sens |
|---|---|
| `b`, `s`, `g` (en tête seulement) | Position du héros : bouton, petite blinde, grosse blinde. À 2 joueurs, `b` et `s` sont synonymes |
| `m6400` | Tapis du héros pour cette main |
| `v4150` | Tapis du joueur suivant le héros ; un second `v` vise le joueur d'après |
| `n200` | Niveau dont la grosse blinde vaut 200 ; s'il n'existe pas dans la session, niveau ad hoc avec SB = BB/2 et avertissement |
| `asjd` | Cartes du héros A♠ J♦ |
| `ajo`, `ajs`, `99` | Forme abrégée ; `s` ou `o` obligatoire hors paire ; couleurs supposées (§ 5.4) |
| `f` `x` `c` `a` | Passer, check, payer, tapis |
| `450` | Mise ou relance **à** 450 jetons (total sur la street) |
| `2,5b` | Mise ou relance à 2,5 bb, arrondie au jeton le plus proche |
| `1,2k` | 1 200 jetons |
| `p`, `p66` | Mise de 100 % ou 66 % du pot. Face à une mise : relance à `mise_courante + pct × (pot + montant_à_payer)` |
| `kh7s2d`, `9s` | Board |
| `k72r`, `k72m` | Flop arc-en-ciel ou monochrome, couleurs supposées |
| `v` + 2 cartes | Cartes montrées par un adversaire, dans l'ordre de parole à l'abattage |
| `g`, `p`, `e` | Résultat pour le héros |

### 5.3 Désambiguïsation par l'état

L'automate sait à tout moment ce qu'il attend : entête ou cartes du héros, action d'un siège, cartes de board, abattage.

- `a` est un as quand une carte est attendue, un tapis quand une action l'est.
- `c` est trèfle après un rang quand une carte est attendue, « payer » quand une action l'est.
- `s` est pique après un rang, « assorties » après deux rangs du héros, petite blinde en tête de ligne.
- `b` est le bouton en tête de ligne, l'unité bb après un nombre.
- `p` est le pot quand une action est attendue, « perdu » à l'abattage.
- `g` est la grosse blinde en tête de ligne, « gagné » à l'abattage ; `v` est un tapis adverse en tête, des cartes adverses à l'abattage.
- Un chiffre ouvre un montant quand une action est attendue, une carte quand une carte l'est.

### 5.4 Valeurs par défaut et complétions

| Élément | Règle |
|---|---|
| Position du héros | Bouton par défaut de la session (rotation depuis la dernière main) ; à la première main, le héros est au bouton |
| Tapis, niveau | Ceux de la session |
| Blindes, acteur, passage de street | Jamais tapés |
| Fin de ligne avec une mise en attente | Tous les joueurs qui doivent encore répondre passent (actions marquées implicites) |
| Fin de ligne sans mise en attente, main non terminée | Main enregistrée comme tronquée |
| Couleurs supposées | Première affectation, dans l'ordre s, h, d, c, qui respecte la forme (assorties, dépareillées, arc-en-ciel, monochrome) sans carte en double ; drapeau `suits_assumed` |

### 5.5 Diagnostics

Chaque diagnostic porte une gravité, une plage de caractères, un code et un message en français produit par le moteur.

| Code | Gravité | Message |
|---|---|---|
| `carte_double` | erreur | « Carte déjà utilisée : {carte} » |
| `carte_invalide` | erreur | « Carte attendue (ex. as, kh) » |
| `suited_manquant` | erreur | « Précise s (assorties) ou o (dépareillées) » |
| `check_impossible` | erreur | « Check impossible : {n} à payer » |
| `rien_a_payer` | erreur | « Rien à payer : tape x pour checker » |
| `relance_trop_petite` | erreur | « La relance doit dépasser {n} » |
| `action_inattendue` | erreur | « Plus aucune action possible ici » |
| `jeton_inconnu` | erreur | « Caractère non reconnu : {c} » |
| `relance_sous_minimum` | avertissement | « Relance sous le minimum ({n}) : acceptée » |
| `ramene_au_tapis` | avertissement | « Montant ramené au tapis ({n}) » |
| `fold_gratuit` | avertissement | « Passe alors que le check était gratuit » |
| `niveau_inconnu` | avertissement | « Niveau {sb}/{bb} absent de la session : utilisé pour cette main » |

Une ligne est **enregistrable** si elle n'a aucune erreur et contient les cartes du héros.

### 5.6 Forme canonique

Positions et entêtes, cartes du héros, puis les actions ; streets séparées par ` / ` ; cartes en majuscule pour le rang et minuscule pour la couleur ; montants en jetons entiers ; actions implicites omises.

Exemple : `basjd450fckh7s2dx350c9sxxjc900cg` → `b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g`.

Propriété : ré-analyser la forme canonique dans le même contexte redonne le même enregistrement.

### 5.7 Mains de référence

**Main A** (3 joueurs, niveau 100/200 ; sièges Héros 6 400, Léa 4 150, Marc 9 800 ; bouton par défaut : Héros). Ligne `basjd450fckh7s2dx350c9sxxjc900cg`, 32 caractères plus `Entrée`.

| Attendu | Valeur |
|---|---|
| Pot avant le flop, la turn, la river | 1 000 ; 1 700 ; 1 700 |
| Pot final | 3 500 |
| Relance du héros | 2,25 bb ; mise au flop 35 % du pot ; mise de Marc à la river 53 % |
| Tapis finaux | Héros 8 200, Léa 4 050, Marc 8 100 |
| `saw_flop_3way` | faux (Léa a passé) |
| Analyse | une entrée par décision du héros, toutes « Pas de référence » (main à 3 joueurs) |

**Main B** (2 joueurs, niveau 200/400 ; Héros 3 600, Marc 8 000 ; bouton par défaut : Héros). Ligne `s k9s a`, 5 caractères utiles plus `Entrée`.

| Attendu | Valeur |
|---|---|
| Complétion | Marc passe (implicite) |
| Tapis finaux | Héros 4 000, Marc 7 600 |
| Nœud | petite blinde première à parler, tapis effectif 9,00 bb |
| EV | tapis +0,558 bb ; passer −0,500 bb |
| Coup recommandé | Tapis ; fréquence d'équilibre 100 % ; EV perdue 0,00 bb |
| Badge | Approché (9 bb est entre 7 et 12) |

## 6. Solveur tapis/passe heads-up

### 6.1 Jeu

- 169 classes de mains par joueur. Indice de classe = `13 × ligne + colonne` sur la grille 13×13, rangs dans l'ordre A K Q J T 9 … 2 : paires sur la diagonale, assorties au-dessus (ligne = rang haut), dépareillées en dessous (colonne = rang haut). Donc AA = 0, AKs = 1, AKo = 13, K9s = 18, 72o = 163, 22 = 168.
- Poids de card removal `W[i][j]` = nombre de paires de combos compatibles entre les classes i et j. Somme = 1 326 × 1 225 = 1 624 350. Contrôles : W[AA][AA] = 6, W[AKs][AKs] = 12, W[AKo][AKo] = 84, W[AA][KK] = 36, W[AA][AKs] = 12, W[AKo][72o] = 144.
- Équité `E[i][j]` = (victoires + égalités/2) / total, tirée de `exact.txt`. Contrôles : E[AA][KK] = 0,8194605 ; E[AKs][22] = 0,4989332 ; E[K9s][AA] = 0,1727304 ; E[72o][AKs] = 0,3089056 ; E[i][i] = 0,5 ; E[i][j] + E[j][i] = 1.
- Paramètres : tapis effectif `S` en bb (minimum des deux tapis de départ, divisé par la grosse blinde), mise de petite blinde `q` en bb (0,5 par défaut).
- Gains de la petite blinde, en bb, par rapport au début de la main :
  - elle passe : `−min(q, S)` ;
  - elle fait tapis, la grosse blinde passe : `+min(1, S)` ;
  - elle fait tapis, la grosse blinde paie : `S × (2 × E[i][j] − 1)`.
- Si `S ≤ 1`, la grosse blinde a déjà tout engagé : elle paie toujours (fréquence forcée à 1).
- Domaine : `q < S ≤ 500`. Hors domaine : erreur typée, pas de calcul.

### 6.2 Algorithme et précision

Regret matching+ sur deux actions par classe et par joueur, mises à jour simultanées, moyenne des stratégies pondérée linéairement par le numéro d'itération. Arrêt quand l'exploitabilité est ≤ 10⁻⁶ bb (contrôle toutes les 100 itérations) ou à 50 000 itérations.

**Exploitabilité** = (gain de meilleure réponse de la SB + gain de meilleure réponse de la BB) / 2, en bb par main.

### 6.3 Sorties

Pour chaque classe : fréquence de tapis (SB), fréquence de call (BB), `ev_jam` (EV du tapis pour cette main de SB contre la stratégie de call d'équilibre), `ev_call` (EV du call pour cette main de BB, conditionnelle au tapis, contre la range de tapis d'équilibre, card removal compris). Plus : `ev_fold_sb = −min(q, S)`, `ev_fold_bb = −min(1, S)`, valeur de la SB, exploitabilité, itérations.

### 6.4 Valeurs de contrôle

Calculées pendant la rédaction avec `q = 0,5`, par un script suivant exactement les conventions ci-dessus (exploitabilité < 10⁻⁷ bb). Tolérances des tests : ±0,3 point sur les pourcentages, ±0,0005 bb sur la valeur, ±0,003 bb sur les EV.

| S (bb) | Valeur SB | Tapis % | Call % |
|---|---|---|---|
| 2 | +0,00955 | 89,47 | 100,00 |
| 5 | +0,05620 | 71,48 | 62,07 |
| 7 | +0,01686 | 66,31 | 48,61 |
| 10 | −0,04537 | 58,28 | 37,38 |
| 15 | −0,12723 | 45,65 | 28,55 |
| 20 | −0,18319 | 40,23 | 21,72 |
| 25 | −0,22929 | 36,35 | 17,35 |

| Contrôle par main | Valeur |
|---|---|
| S = 9 : K9s | tapis 100 %, `ev_jam` = +0,5576 |
| S = 9 : AA | `ev_jam` = +2,9327, `ev_call` = +6,2400 |
| S = 9 : 72o | tapis 0 %, `ev_jam` = −0,9756 |
| S = 10 : K2s en BB | call 100 %, `ev_call` = −0,7949 |
| S = 12 : K2s en BB | call 0 %, `ev_call` = −1,2160 |
| S = 19 puis 20 : K2s en SB | tapis 100 % puis 0 % |
| S = 15 puis 19 : A2o en BB | call 100 % puis 0 % |
| S = 0,8 | tapis 100 %, call 100 %, valeur 0, `ev_jam`(72o) = −0,2467 |

Seuils publiés par HoldemResources (chart « No Ante ») cohérents avec ces valeurs : K2s poussée jusqu'à 19,3 bb, payée jusqu'à 10,7 ; A2o payé jusqu'à 15,8. Les données brutes de HoldemResources ne sont pas versionnées dans le dépôt (conditions de réutilisation non lues).

## 7. Analyse d'une main

Une entrée par décision du héros, dans l'ordre de la main (actions implicites comprises).

### 7.1 Nœuds couverts

| Nœud | Condition | Actions du modèle |
|---|---|---|
| `SbOpen` | 2 joueurs, préflop, héros en SB, première action de la main | tapis, passer |
| `BbVsJam` | 2 joueurs, préflop, héros en BB, la SB a ouvert par un tapis | payer, passer |

Est un « tapis » de la SB : l'action `AllIn`, ou une relance à un montant ≥ au tapis effectif.

### 7.2 Qualité (badge)

| Tapis effectif S | Qualité | Libellé |
|---|---|---|
| S ≤ 7 bb | `Exact` | « ✓ Exact · tapis/passe » |
| 7 < S ≤ 12 bb | `ApproxModel` | « ≈ Approché (modèle tapis/passe) » |
| S > 12 bb, ou nœud non couvert | `NoReference` | « Pas de référence » + raison |

Raisons, mot pour mot :
- « Tapis effectif de {S} bb : au-delà de 12 bb, le modèle tapis/passe ne s'applique plus (arbres complets au jalon 1.2). »
- « Situation préflop hors du modèle tapis/passe (jalon 1.2). »
- « Décision postflop : analyse prévue au jalon 1.3. »
- « Main à 3 joueurs : analyse prévue en V2. »

### 7.3 Résultat d'une décision analysée

- EV et fréquence d'équilibre de chaque action du modèle, pour la classe du héros.
- **Coup recommandé** : l'action d'EV maximale. Si l'écart entre les deux actions est < 0,01 bb : les deux, libellé « TAPIS ou PASSER (indifférent) » avec la fréquence d'équilibre.
- **EV perdue** = EV du meilleur coup − EV du coup joué, si le coup joué est une action du modèle. « Meilleur coup » si elle est ≤ 0,01 bb.
- Coup joué hors modèle (limp ou relance sans tapis de la SB) : EV et coup recommandé affichés, pas d'EV perdue, mention « Ton coup n'existe pas dans le modèle tapis/passe : pas d'EV perdue calculée. »
- Aucun libellé de note (imprécision, erreur, grosse erreur) à ce jalon : le barème arrive au jalon 1.3. Les EV de toutes les actions sont stockées pour pouvoir noter plus tard sans recalcul.

## 8. Données

SQLite en mode WAL, un seul fichier, possédé par le serveur. Migrations sqlx.

| Table | Colonnes |
|---|---|
| `sessions` | `id`, `name`, `created_at`, `players_json`, `hero_index`, `levels_json`, `level_index`, `stacks_json`, `stacks_estimated_json`, `next_button` |
| `hands` | `id`, `session_id`, `seq`, `created_at`, `notation` (ligne tapée), `canonical`, `ctx_json` (contexte de session utilisé), `record_json` (nul si brouillon invalide), `is_draft`, `n_players`, `saw_flop_3way`, `engine_version` |
| `decisions` | `id`, `hand_id` (suppression en cascade), `idx`, `street`, `played`, `node_kind`, `stack_bb`, `quality`, `reason`, `best_json`, `ev_loss_bb`, `actions_json`, `exploitability_bb`, `engine_version` |
| `settings` | `key`, `value` |

`notation` et `ctx_json` sont la source de vérité ; `record_json` et `decisions` se recalculent.

**État de session après l'enregistrement d'une nouvelle main (hors brouillon).**
- Niveau : celui de la main si `n…` a été tapé.
- Tapis : tapis finaux s'ils sont déterminés (drapeaux « estimé » à faux) ; sinon tapis de départ de la main, drapeaux à vrai.
- Bouton suivant : siège après le bouton de la main.

Modifier une main la ré-analyse avec son propre `ctx_json` ; l'état de session n'est recalculé que si c'est la dernière main de la session. Supprimer une main ne touche pas l'état. Un brouillon stocke la ligne telle quelle, même invalide, sans analyse ni effet sur la session.

## 9. API HTTP

JSON, préfixe `/api`. Toutes les routes sauf `/api/health` exigent l'en-tête `Tailscale-User-Login` ; si `ALLOWED_LOGINS` est renseigné, sa valeur doit y figurer. En développement, `AUTH_MODE=dev` désactive le contrôle.

| Route | Effet |
|---|---|
| `GET /api/health` | `200 {"status":"ok","engine_version":…}` |
| `GET /api/sessions` · `POST /api/sessions` | Lister ; créer (`name`, `players`, `hero_index`, `start_stack`, `levels`) |
| `GET /api/sessions/{id}` | Session, contexte d'analyse courant, mains avec résumé, compteur de flops vus à 3 |
| `PATCH /api/sessions/{id}` | `name`, `level_index`, `stacks`, `levels` |
| `POST /api/sessions/{id}/hands` | `{line, draft}` → `201` main + décisions ; `422` + diagnostics si la ligne n'est pas enregistrable (hors brouillon) |
| `GET /api/hands/{id}` · `PUT /api/hands/{id}` · `DELETE /api/hands/{id}` | Lire, modifier (`{line, draft}`), supprimer |
| `GET /api/pushfold?stack_bb=&sb_post=` | Solution complète (169 classes) ; cache mémoire par (S arrondi à 0,01 bb, q) |
| `GET /api/export` | Toutes les sessions, mains et décisions en un JSON |

Le serveur sert aussi le front statique, avec repli sur `index.html` pour les routes de l'application.

Configuration par variables d'environnement : `DATABASE_URL` (défaut `sqlite:///data/app.db`), `BIND` (défaut `0.0.0.0:8080`), `WEB_DIR` (défaut `/app/web`), `AUTH_MODE` (`tailscale` par défaut, ou `dev`), `ALLOWED_LOGINS`.

## 10. Interface

Français, clavier d'abord, pas de framework d'internationalisation. Nombres au format français : virgule décimale, espace fine insécable pour les milliers, signe moins typographique (`−0,50 bb`, `+0,56 bb`, `6 400`).

### 10.1 Sessions (`/`)

Liste des sessions (nom, date, nombre de mains). Formulaire « Nouvelle session », cinq champs aux libellés exacts : « Nom » ; « Joueurs » (2 ou 3 noms séparés par des virgules, dans l'ordre des sièges) ; « Siège du héros » (par défaut le premier joueur) ; « Tapis de départ » ; « Niveaux » (texte `25/50, 50/100, 100/200`). `Entrée` crée la session et ouvre l'écran de saisie.

### 10.2 Saisie (`/s/{id}`)

```
┌ Session « Vendredi chez Marc » ─ Niveau 4 : 100/200 ─ 3 joueurs ─ Flops vus à 3 : 2 / 14 ┐
│ Héros 6 400 (32 bb)  ·  Léa 4 150 (20,8 bb)  ·  Marc 9 800 (49 bb)     tapis ≈ estimés   │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ ❯ b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 █                                    │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ Préflop  Héros (BTN) relance à 450 (2,25 bb) · Léa (SB) passe · Marc (BB) paie           │
│ Flop     K♥ 7♠ 2♦   pot 1 000 (5 bb)    Marc check · Héros mise 350 (35 %) · Marc paie   │
│ Turn     9♠         pot 1 700 (8,5 bb)  check · check                                    │
│ River    J♣         pot 1 700           Marc mise 900 (53 %) · Héros ?                   │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ À toi de parler : [F] passer · [C] payer 900 · [nombre] relancer à… · [A] tapis 5 600    │
│ Entrée : valider et analyser · Ctrl+Entrée : brouillon · ↑ : main précédente · ? : aide  │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Ruban** : nom, niveau, joueurs et tapis (en jetons et en bb), mention « tapis ≈ estimés » si un drapeau est levé, compteur « Flops vus à 3 : n / total ».
- **Ligne** : champ unique, focus permanent. Affichage de la forme canonique en cours ; erreurs soulignées en rouge, avertissements en orange, message sous la ligne.
- **Bandeau de relecture** : une ligne par street, reconstruite à chaque frappe.
- **Bandeau-guide** : ce que l'automate attend (cartes du héros, action de tel joueur avec les actions légales et leurs montants, cartes du board, résultat).
- **Liste des mains** : numéro, forme canonique, puis coup recommandé, EV perdue et badge pour les décisions analysées ; « brouillon » le cas échéant.

| Touche | Effet |
|---|---|
| `Entrée` | Ligne enregistrable : enregistre, analyse, vide la ligne. Ligne vide : ouvre le résultat de la dernière main |
| `Ctrl+Entrée` | Enregistre un brouillon |
| `↑` (ligne vide) | Rappelle la ligne de la main précédente pour la modifier |
| `Ctrl+D` | Recopie la dernière ligne comme nouvelle main |
| `Ctrl+↑` / `Ctrl+↓` | Niveau de blindes suivant / précédent |
| `?` | Aide : tableau des jetons du § 5.2 |
| `Échap` | Vide la ligne |

**Clavier AZERTY** : les touches de la rangée du haut (`event.code` de `Digit0` à `Digit9`), sans Ctrl, Alt ni Méta, insèrent toujours le chiffre, avec ou sans Maj.

### 10.3 Résultat (`/s/{id}/h/{main}`)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ < > Main 7/12 · décision 1/1 · Préflop          niveau 200/400               │
│ Héros (SB) · K♠ 9♠ · tapis effectif 9,0 bb                                   │
│                                                                              │
│   >>  TAPIS                              [≈ Approché (modèle tapis/passe)]   │
│                                                                              │
│ Ton coup : tapis      ✓ Meilleur coup      EV perdue 0,00 bb                 │
│                                                                              │
│                     Tapis        Passer                                      │
│ EV de ta main       +0,56 bb     −0,50 bb                                    │
│ Ta main (K9s)       100 %        0 %                                         │
│ Toute ta range      60 % ████████████░░░░░░░░ 40 %                           │
│                                                                              │
│ ┌ Grille 13×13 : ta range de tapis ──────┐  K9s · tapis 100 %                │
│ │ AA  AKs AQs AJs ATs …                  │  EV tapis +0,56 bb                │
│ │ AKo KK  KQs KJs KTs …                  │  EV passer −0,50 bb               │
│ │ …                                      │  [G] ma range / range adverse     │
│ └────────────────────────────────────────┘                                   │
│ ←/→ décision · ↑/↓ main · Échap saisie                                       │
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Coup recommandé** en grand : « TAPIS », « PASSER », « PAYER », ou « TAPIS ou PASSER (indifférent) ».
- **Badge** : § 7.2 ; au survol de « Exact » et « Approché », l'exploitabilité en bb ; pour « Approché », la phrase « Entre 7 et 12 bb, le jeu complet inclut limp et relance : résultat indicatif. »
- **« Pas de référence »** : la raison à la place du coup recommandé ; la main reste lisible (relecture complète).
- **Grille** : case colorée au prorata de la fréquence. Couleurs constantes : rouge pour tapis, vert pour payer, bleu pour passer. Case du héros encadrée. Survol ou clic d'une case : classe, fréquence, EV des actions. `G` bascule entre la range du héros et celle de l'adversaire au même nœud.
- Navigation : `←`/`→` entre décisions, `↑`/`↓` entre mains, `Échap` retour à la saisie.

## 11. Déploiement et sauvegardes

- **Image** : Dockerfile à trois étapes (front avec Node, serveur avec Rust, exécution sur Debian slim, glibc). Construite hors du VPS (CI ou poste de développement, `linux/amd64`), tirée sur le VPS.
- **Conteneurs** (compose) : `app` limité à 256 Mo et 1 CPU, sans swap, port publié sur `127.0.0.1:8080` uniquement, volume `/data` ; `litestream` limité à 128 Mo et 0,25 CPU, même volume.
- **Accès** : `tailscale serve` en HTTPS vers `127.0.0.1:8080`. Le port 443 est à tester en premier (cohabitation avec le site perso non vérifiée) ; repli sur le port HTTPS 8443. Nom de machine neutre (il devient public dans les journaux de certificats). Jamais Funnel.
- **Sauvegarde** : Litestream en continu vers un stockage objet compatible S3 (identifiants en variables d'environnement) ; export JSON à la demande. Un script de restauration restaure la réplique dans un fichier temporaire, contrôle son intégrité et compare le nombre de mains avec la production.
- **Contrôle d'exposition**, à refaire après chaque changement de configuration : aucun port de l'application hors boucle locale ; toutes les publications Docker préfixées par `127.0.0.1` ; scan de l'IP publique sans résultat ; l'adresse `*.ts.net` ne répond pas hors tailnet ; Funnel inactif.

Trois étapes demandent une action de l'utilisateur : activer le HTTPS du tailnet, créer le compartiment de stockage objet et ses clés, choisir le nom de la machine.

## 12. Tests et critères d'acceptation

| Niveau | Contenu |
|---|---|
| Unitaires `engine` | Classes et poids (§ 6.1), équités (§ 6.1), solveur (§ 6.4), règles, notation, analyse |
| Propriétés (`proptest`) | Conservation des jetons sur des suites d'actions aléatoires légales ; aller-retour de la forme canonique |
| Référence | Mains A et B (§ 5.7), comparées champ par champ |
| Serveur | Authentification, cycle de vie d'une session, enregistrement et modification d'une main, export |
| Front | Formatage français, correspondance des touches, composants ; un test de bout en bout par parcours du § 2 |
| CI | `cargo test`, `cargo clippy -D warnings`, tests du front, types `ts-rs` à jour |

**Le jalon est terminé quand :**

1. La main B, tapée `s k9s a` puis `Entrée`, affiche son résumé en moins d'une seconde, et l'écran de résultat montre « TAPIS », +0,56 bb, −0,50 bb, EV perdue 0,00 bb et le badge « Approché ».
2. La main A, tapée en 32 caractères plus `Entrée`, donne la forme canonique et les tapis finaux du § 5.7.
3. Toutes les valeurs de contrôle du § 6.4 passent dans les tolérances.
4. La CI est verte.
5. L'application est joignable par son adresse `*.ts.net` et le contrôle d'exposition du § 11 passe.
6. Le script de restauration réussit sur le VPS.
7. Le conteneur `app` reste sous 256 Mo après 50 mains saisies.
8. Test chronométré par l'utilisateur sur 20 mains, résultats consignés dans `docs/mesures-saisie.md` : main préflop en 8 frappes et 5 s au plus ; main jusqu'à la river en 35 frappes et 20 s au plus ; moins de 5 % de mains à corriger après validation. Un échec ne bloque pas le jalon mais ouvre une révision de la notation.

## 13. Écarts par rapport au rapport

| Rapport | Ici | Raison |
|---|---|---|
| `Espace` vaut « tous passifs » (§ 6.1.2) | L'espace n'est qu'un séparateur ; un check se tape `x` par joueur | La grammaire du rapport rend l'espace ambigu (séparateur facultatif et action) |
| Trois conteneurs dont `solver-live` (§ 3.4) | Deux : `app` et `litestream` | Le tapis/passe se résout dans le serveur ; `solver-live` arrive avec les solves postflop |
| File de jobs, ouvriers, SSE (§ 3.3) | Absents | Aucun calcul asynchrone à ce jalon |
| Badge à six états (§ 6.3) | Trois : Exact, Approché (modèle), Pas de référence | Les autres états supposent une bibliothèque et des ouvriers |
| Cinq libellés de note (§ 6.2) | EV perdue et « Meilleur coup » seulement | Le barème est au jalon 1.3 (§ 7.1 du rapport) |
| PHH comme format pivot (§ 6.1.1) | Ligne tapée + contexte + enregistrement JSON | L'export PHH sert le test différentiel contre pokerkit, prévu au jalon 1.2 |
| Sauvegarde restic quotidienne en plus (§ 3.4) | Litestream + export JSON | Seconde cible repoussée ; la base fait quelques Mo |
| Compilation avec les instructions Haswell (§ 3.4) | Cible x86-64 par défaut | Sans effet mesurable sur le tapis/passe |
| Repli sur un automate TypeScript (§ 3.2) | Non prévu | À n'écrire que si le module WebAssembly pose problème |

## 14. Décisions prises par défaut

Reprises des recommandations du rapport (§ 9), l'utilisateur n'ayant pas tranché autrement : design de saisie n° 1 (ligne) ; Svelte 5 + SvelteKit 3.
