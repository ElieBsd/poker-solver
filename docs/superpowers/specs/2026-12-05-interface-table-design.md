# Interface « table » de saisie — spécification

*Date : 5 décembre 2026. Lot front du jalon 1.2, développé après les tâches front 15 et 16 du plan du jalon. Sources : demande de l'utilisateur du 5 décembre 2026 (« Je veux une interface belle, pratique, utilisable intuitivement, facilement, rapidement... Un peu comme les tables qu'on peut retrouver dans les salles en ligne. »), spec 1.1 (`2026-11-30-jalon-1-1-tapis-courts-design.md`, § 5 notation, § 10 interface, § 12 point 8 mesures), spec 1.2 (`2026-12-05-jalon-1-2-preflop-hu-design.md`, § 11). Maquette statique : `docs/maquettes/2026-12-05-table.html` (valeurs de la liste des mains fictives ; tous les autres montants sortent du vrai `parse_line`).*

## 1. Objet

L'écran de saisie (`/s/{id}`) n'a aujourd'hui que du texte : ruban, ligne, relecture, bandeau-guide. Ce lot ajoute **une table de poker dessinée** qui montre la main en cours de saisie, **un sélecteur de cartes** et **des boutons d'action**, à la manière d'une salle en ligne, sans rien retirer au clavier.

**Principe directeur (décidé)** : la ligne reste l'**unique source de vérité**. La table est un rendu du résultat de `parse_line` (module wasm, à chaque frappe) ; le sélecteur et les boutons ne font qu'**ajouter du texte de notation** à la ligne. Clavier et souris disent donc toujours la même chose ; il n'y a pas de second état, pas de changement du moteur, du serveur ni des types `ts-rs`.

### Objectifs

- Voir d'un coup d'œil où en est la main : sièges, tapis, blindes, bouton, mises devant les joueurs, pot, board, qui doit parler.
- Saisir une main entière à la souris (cartes, actions, montants, résultat, validation), ou en mêlant souris et clavier.
- Détecter plus tôt les fautes de saisie : une carte mal tapée, une mise au mauvais joueur se voient sur la table.

### Hors objectifs

- Jouer contre un bot, distribuer des cartes, chronomètre de parole : ce n'est pas une table de jeu.
- Animations de distribution, de jetons qui glissent : aucune animation ne retarde l'affichage (seules des transitions de survol et de focus de 120 ms au plus, coupées par `prefers-reduced-motion`).
- Saisie des entêtes de tapis et de niveau (`m`, `v`, `n`) à la souris : clavier seulement (§ 4.5 pour la position).
- Tablette et téléphone (§ 2.3).

### Anti-objectifs (refusés même s'ils « font salle en ligne »)

- Tout ce qui rend la saisie au clavier plus lente : focus volé à la ligne, fenêtre modale, confirmation, réglette (slider) obligatoire, attente d'une animation.
- Tout conseil sur l'écran de saisie avant validation (garde-fou de la spec 1.1 § 2) : aucun bouton ni montant prédéfini n'est mis en avant, aucune couleur ne suggère une action.

## 2. Disposition de l'écran de saisie (`/s/{id}`)

### 2.1 Bureau (seule cible)

```
┌ ← Sessions ─────────────────────────────────────────────────────────────────────────────────────────┐
│ Session « Vendredi chez Marc »   Niveau 4 : 100/200   3 joueurs   Flops vus à 3 : 2 / 14   (ruban)  │
│ Héros 6 400 (32 bb)   Léa 4 150 (20,8 bb)   Marc 9 800 (49 bb)                                      │
├─────────────────────────────────────────────────────────────────────┬───────────────────────────────┤
│                 ┌ Léa · SB ┐                 ┌ Marc · BB ┐          │ Relecture                     │
│                 │ 3 700    │   ▮▮            │ 8 750     │  ▮▮      │ Préflop  Héros (BTN) relance  │
│                 └ Check ───┘                 └ Mise ─────┘          │   à 450 (2,25 bb) · Léa (SB)  │
│                                         (●) 600                     │   paie · Marc (BB) paie       │
│              ╭───────────────────────────────────────────╮          │ Flop  K♥ 7♠ 2♦ · pot 1 350    │
│              │   Flop    [K♥][7♠][2♦][  ][  ]            │          │   (6,75 bb) · Léa check ·     │
│              │           Pot 1 350 · 6,75 bb             │          │   Marc mise 600 (44 %)        │
│              │           Total 1 950                     │          │                               │
│              ╰───────────────────────────────────────────╯          │                               │
│                       [A♠][J♦]  (D)                                 │                               │
│                     ┌ Héros · BTN ── À parler ┐                     │                               │
│                     │ 5 950 · 29,8 bb         │                     │                               │
│                     └─────────────────────────┘                     │                               │
├─────────────────────────────────────────────────────────────────────┴───────────────────────────────┤
│ ❯ basjd450cckh7s2dx600█                                                                             │
│   b AsJd 450 c c / Kh7s2d x 600                                                   (forme canonique) │
├─────────────────────────────────────────────────────────────────────────────────────────────────────┤
│ À Héros de parler                                                   [⌫ Retirer]  [Valider  Entrée]  │
│ [Passer F] [Payer 600 C] [Tapis 5 950 A]                                                            │
│ Relancer à [Min 1 200] [33 % 1 442] [50 % 1 875] [75 % 2 513] [Pot 3 150] [autre montant] [Relancer]│
│ Entrée : valider et analyser · Ctrl+Entrée : brouillon · ↑ : main précédente · ? : aide             │
└─────────────────────────────────────────────────────────────────────────────────────────────────────┘
  Liste des mains (inchangée, pleine largeur)
```

De haut en bas :

1. **Ruban** : inchangé (spec 1.1 § 10.2 ; ses textes sont vérifiés par les bouts en bout).
2. **Table** (colonne gauche, environ 850 px de large, hauteur `clamp(280px, 42vh, 410px)`) et **relecture** (colonne droite de 340 px, titre « Relecture ») : le bandeau de relecture actuel, mêmes textes, déplacé dans ce panneau.
3. **Ligne de saisie** : inchangée (champ, forme canonique, messages), pleine largeur, juste sous la table.
4. **Zone de commande** : remplace la première ligne du bandeau-guide. Elle montre **ce que l'automate attend** : le sélecteur de cartes (§ 4) quand des cartes sont attendues, la barre d'actions (§ 5) quand une action l'est, les boutons de résultat à l'abattage. À droite, toujours : « ⌫ Retirer » et « Valider » (§ 5.4). Dessous, la ligne constante `GUIDE_KEYS`, inchangée.
5. **Liste des mains** : inchangée, pleine largeur.
6. **Aide** (`?`) : inchangée, sous la zone de commande.

Rien n'est replié : le sélecteur et la barre d'actions occupent le même emplacement et se remplacent selon `expect` ; un seul des deux est visible à la fois. Objectif : la ligne et les deux premières rangées de la zone de commande visibles sans défilement dans une fenêtre de 1 280 × 800 (la hauteur de la table se réduit avec la fenêtre, voir ci-dessus) ; à 1 440 × 900, tout l'écran jusqu'à la zone de commande incluse tient sans défilement.

### 2.2 Largeurs

Le conteneur `main.wide` passe de 64 rem à **76 rem (1 216 px)** pour `/s/{id}` seulement (1 280 px moins la barre de défilement et les marges) ; l'écran de résultat garde sa largeur. Grille : `grid-template-columns: minmax(0, 1fr) 340px`, écart 24 px.

### 2.3 Décision de l'utilisateur : ordinateur seulement

*Décision de l'utilisateur, 5 décembre 2026 : les mains se saisissent « sur ordinateur ».* L'interface vise le bureau uniquement : **largeur de fenêtre minimale prise en charge 1 280 px**. En dessous, la page garde sa mise en page et défile horizontalement (`min-width` sur le conteneur) ; aucune disposition tablette ou téléphone, aucune règle tactile n'est construite. La souris et le clavier physique sont supposés présents.

## 3. La table

Composant `PokerTable.svelte`, alimenté par une fonction pure `tableView` (`web/src/lib/table.ts`), testée sans DOM.

### 3.1 Source des données

| Situation | Données affichées |
|---|---|
| Ligne sans erreur, cartes du héros saisies | `result.record` de la frappe courante |
| Ligne avec une erreur (`record` vaut alors `null`) | `record` de `parseLine(ctx, ligne[0..d.start])`, `d` = premier diagnostic d'erreur : l'état juste avant le jeton fautif. Une pastille « État avant l'erreur » s'affiche sur le tapis ; le message reste sous la ligne |
| Cartes du héros pas encore saisies (`record` nul) | Contexte de session : joueurs, `ctx.stacks`, bouton `ctx.default_button`, blindes du niveau courant posées (plafonnées au tapis). Les cartes en cours de saisie (§ 3.4) sont montrées |

- **Actions implicites ignorées** : `parse_line` complète la fin de ligne (tous ceux qui doivent répondre à une mise passent, `implicit: true`). La table montre l'état **avant** ces complétions : une action implicite n'est jamais dessinée.
- La position affichée avant les cartes du héros est celle du contexte : une lettre d'entête `b`/`s`/`g` tapée ne se reflète qu'une fois les deux cartes saisies (l'automate ne rend pas de `record` avant). Comportement accepté.
- Aucun appel au serveur : tout vient du module wasm déjà chargé.

### 3.2 Sièges

- **Placement** : héros en bas au centre ; les autres dans le sens des aiguilles d'une montre à partir du héros (le siège qui suit le héros en haut à gauche, le suivant en haut à droite). À 2 joueurs : héros en bas, adversaire en haut au centre.
- **Plaque de siège** : nom ; position (`BTN`, `SB`, `BB` ; à 2 joueurs `SB` et `BB`, comme `positionLabel`) ; tapis restant en jetons (gros) et en bb (petit, une décimale : « 5 950 · 29,8 bb »). Tapis restant = tapis de départ − jetons engagés depuis le début de la main.
- **Héros** : plaque à bordure d'accent (`--accent`), cartes face visible.
- **Adversaires** : deux dos de carte tant qu'ils sont dans le coup ; cartes face visible si montrées à l'abattage (`villain_cards`).
- **Joueur qui doit parler** (`expect.Action.seat`) : anneau ambré et mention « À parler ». Une seule plaque l'a à la fois ; aucune quand l'automate attend des cartes ou le résultat.
- **Dernière action de la street** sous la plaque : « Passe », « Check », « Paie », « Mise », « Relance », « Tapis ». Effacée au changement de street.
- **Joueur couché** : plaque à 45 % d'opacité, plus de cartes, mention « Passe » conservée jusqu'à la fin de la main.
- **Tapis** : tapis restant nul → pastille rouge « Tapis » à la place du tapis restant.
- **Bouton** : jeton blanc « D » à côté de la plaque du bouton (à 2 joueurs, la petite blinde).

### 3.3 Mises et pots

- **Mises devant les joueurs** : total engagé sur la street courante (`to` de sa dernière action non implicite ; au préflop, la blinde tant qu'il n'a pas agi). Pile de 1 à 3 jetons dessinés plus le montant en jetons ; pas de bb (place). La teinte des jetons est décorative (ordre de grandeur), sans aucun sens.
- **Pot central** : « Pot {n} · {bb} » = jetons ramassés aux streets précédentes (`pot_before` de la street courante ; caché au préflop, où il vaut les blindes déjà montrées en mises). Dessous, petit : « Total {n} » = pot + mises de la street.
- **Mise non payée** : à la clôture d'une street, la part d'une mise que personne n'a payée revient au joueur (tapis restant recrédité) ; le pot central de la street suivante est `pot_before`, déjà juste.
- **Pots annexes** : calculés à partir des contributions totales et des joueurs encore dans le coup, par paliers de tapis. Affichés seulement s'il y en a plus d'un : « Pot principal 12 450 · Pot annexe 4 500 » (exemple : `b asjd a c c`, Héros 6 400, Léa 4 150, Marc 9 800).

### 3.4 Board et cartes en cours

- Board au centre : 5 emplacements ; les cartes connues face visible, les suivantes en creux. L'étiquette de street (« Préflop », « Flop », « Turn », « River », `STREET_LABEL`) est au-dessus.
- **Cartes en cours** : un flop en cours de saisie n'est pas dans `record` (cartes « en attente » du moteur). `expect = Board { street: Flop, missing }` donne leur nombre (`3 − missing`) ; elles sont lues à la fin du texte de la ligne (fonction pure `pendingCards`) et dessinées à leur place, bordure pointillée. De même la première carte du héros quand `expect = HeroCards` et que la ligne finit par une carte.
- **Couleurs supposées** (`suits_assumed`) : une classe du héros (`k9s`) ou un flop abrégé (`k72r`, `k72m`) produit des cartes aux couleurs choisies par le moteur. Les cartes concernées (repérées dans `canonical` : jeton du héros de la forme `K9s`/`99`, segment de flop de la forme `K72r`/`K72m`) sont dessinées avec un liseré pointillé et l'infobulle « Couleur supposée ».

### 3.5 États par street et fin de main

| `expect` | Table |
|---|---|
| `HeroCards` | Sièges et blindes ; cartes du héros en creux (ou la première, en cours) |
| `Action` | Siège à parler marqué ; mises de la street devant les joueurs |
| `Board` | Aucun siège marqué ; emplacements manquants du board en surbrillance douce |
| `Outcome` | Cartes montrées face visible ; mention « Abattage » au centre |
| `Done` | Mention « Main terminée » au centre ; résultat du héros (« Gagné », « Perdu », « Égalité ») sous sa plaque s'il a été tapé ; tapis finaux si `final_stacks` est connu |

### 3.6 Accessibilité de la table

La table est décorative pour un lecteur d'écran (`aria-hidden="true"`) : le panneau « Relecture » (`aria-live="polite"`, déjà en place) en est l'équivalent textuel complet. Contrastes : textes clairs sur feutre ≥ 4,5:1, montants des mises sur pastille sombre.

## 4. Sélecteur de cartes

Composant `CardPicker.svelte`.

### 4.1 Disposition

Quatre rangées, une par couleur, dans l'ordre ♠ ♥ ♦ ♣ ; treize cartes par rangée, de l'as au deux : `A K Q J T 9 8 7 6 5 4 3 2` (mêmes lettres que la notation, la relecture et la grille 13×13). Chaque rangée commence par le symbole de couleur. Cartes de 40 × 52 px, écart 4 px : environ 620 × 230 px. Au-dessus, le titre = texte du bandeau-guide actuel (`guideText`) : « Tes cartes ? (ex. asjd, ajo, 99) », « Flop ? (3 cartes) », « Turn ? (1 carte) », « River ? (1 carte) ».

### 4.2 États d'une carte

| État | Rendu | Clic |
|---|---|---|
| Disponible | Face blanche, symbole et rang colorés | Ajoute la carte (§ 4.3) |
| Utilisée | Grisée à 30 %, barrée d'un trait fin ; infobulle « Déjà utilisée » ; `aria-disabled="true"` | Rien |
| En cours (sélectionnée) | Relevée de 4 px, bordure d'accent | Si c'est la dernière carte de la ligne : la retire (comme « ⌫ Retirer ») ; sinon rien |
| Supposée (§ 3.4) | Liseré pointillé | Comme « Disponible » : une carte exacte qui contredit une couleur supposée la fait réaffecter par le moteur |

**Cartes utilisées** = cartes du héros (hors supposées), board, cartes montrées, plus les cartes en cours.

### 4.3 Ce qu'insère un clic

Le texte est **toujours ajouté en fin de ligne** (l'attente `expect` décrit la fin de ligne), le curseur est placé en fin, le champ défile jusqu'au bout. Carte écrite comme dans la forme canonique : rang en majuscule, couleur en minuscule (`Kh`). Séparateurs (fonction pure `appendToken`) :

| Étape | Insertion | Exemple de ligne obtenue |
|---|---|---|
| 1re carte du héros | rien avant si la ligne est vide ou finit par un séparateur, sinon une espace | `As` ; `b As` |
| 2e carte du héros | collée | `b AsJd` |
| 1re carte d'un board | ` / ` | `b AsJd 450 c c / Kh` |
| Cartes suivantes du flop | collées | `… / Kh7s2d` |
| Cartes montrées à l'abattage | ` v ` puis la 1re carte, la 2e collée | `… c v QhQd` |

Après le 2e clic sur le héros, ou le 3e sur le flop, l'automate passe à l'attente suivante et la zone de commande change d'elle-même.

### 4.4 Quand il est visible

| `expect` | Zone de commande |
|---|---|
| `HeroCards` | Sélecteur, avec le choix de position (§ 4.5) |
| `Board` | Sélecteur |
| `Outcome` | Boutons « Gagné G », « Perdu P », « Égalité E » (insèrent `g`, `p`, `e`) et, dessous, le sélecteur titré « Cartes montrées (facultatif) » |
| `Action` | Barre d'actions (§ 5) ; pas de sélecteur |
| `Done` | « Main terminée » et les seuls boutons « ⌫ Retirer » et « Valider » |

**Classes et flops abrégés** (`k9s`, `ajo`, `99`, `k72r`) : clavier seulement. Le sélecteur n'écrit que des cartes exactes ; s'il est utilisé après une classe tapée, il fonctionne normalement (les cartes supposées restent cliquables, § 4.2).

### 4.5 Position du héros

À l'étape `HeroCards`, tant qu'aucune carte du héros n'est tapée, un sélecteur à trois segments « BTN · SB · BB » (deux à 2 joueurs : « SB · BB ») précède les cartes. Le segment actif est la position que donnera la ligne (entête tapé, sinon bouton par défaut de la session). Un clic écrit ou remplace la lettre d'entête `b`, `s` ou `g` **en tête de ligne** (seule insertion qui n'est pas en fin de ligne). Les entêtes `m`, `v`, `n` restent au clavier.

### 4.6 Clavier

Le sélecteur est une grille (`role="grid"`, rangées étiquetées « Piques », « Cœurs », « Carreaux », « Trèfles ») à focus itinérant : `Tab` depuis la ligne y entre, les flèches déplacent, `Entrée` ou `Espace` choisit, `Échap` rend le focus à la ligne. Chaque carte a un nom accessible : « As de pique », « Roi de cœur », « Dame de carreau », « Valet de trèfle », « Dix de pique », « Neuf… » jusqu'à « Deux ». La couleur n'est jamais le seul repère : chaque carte porte son symbole, chaque rangée aussi.

## 5. Barre d'actions

Composant `ActionBar.svelte`, construit à partir de `expect.Action` (`seat`, `legal`, `pot`). Elle sert à **n'importe quel siège** (le joueur qui doit parler), pas seulement au héros.

### 5.1 Boutons

Titre : « À {nom} de parler » (début de `guideText`, inchangé). Première rangée : « Passer » ou « Check », « Payer », « Tapis » ; seconde rangée : le groupe « Relancer à » (« Miser » quand rien n'est à payer). Chaque bouton montre la touche équivalente en petit, à droite.

| Condition (`legal`) | Bouton | Insère |
|---|---|---|
| `legal.fold` | « Passer » `F` | `f` |
| `legal.check` | « Check » `X` | `x` |
| `call !== null` | « Payer {call} » `C` (montant à ajouter, comme le guide) | `c` |
| `max_raise_to !== null` | Groupe « Relancer à » (« Miser » si `call === null`) : montants prédéfinis, champ, bouton « Relancer » (« Miser ») | le montant en jetons |
| `max_raise_to !== null` | « Tapis {max_raise_to} » `A` | `a` |

Toutes les insertions se font en fin de ligne, précédées d'une espace si la ligne ne finit pas déjà par un séparateur (`appendToken`) : un montant n'est jamais collé à un autre nombre ni à `p`.

### 5.2 Montants prédéfinis

| Situation | Boutons (dans l'ordre) |
|---|---|
| Préflop, personne n'a relancé (mise courante = grosse blinde) | « Min », « 2 bb », « 2,5 bb », « 3 bb », « 3,5 bb » |
| Préflop face à une relance | « Min », « ×2,5 », « ×3 », « ×3,5 » (multiples de la mise courante, arrondis au jeton) |
| Flop, turn, river | « Min », « 33 % », « 50 % », « 75 % », « Pot » |

- Chaque bouton affiche aussi le montant total en jetons qu'il insérera : « 50 % · 1 875 ».
- **Montant calculé par le moteur** : pour éviter un second calcul en TypeScript, chaque montant est lu en analysant `ligne + " " + jeton` (`2,5b`, `p50`, `p`, ou le montant entier pour « Min » et les multiples) et en prenant le `to` de la dernière action non implicite du `record`. Même arrondi que le clavier, par construction.
- Un clic **insère directement** le montant en jetons entiers (`1875`), pas le jeton `p50` : la ligne se lit comme la forme canonique.
- « Min » = `legal.min_raise_to`. Un montant inférieur à `min_raise_to` ou supérieur ou égal à `max_raise_to` n'est pas proposé (« Tapis » couvre le haut) ; deux boutons au même montant n'en font qu'un (le premier).
- Aucun bouton n'est présélectionné ni coloré différemment (§ 1, anti-objectifs).

Exemple vérifié avec `parse_line` (main A modifiée, ligne `basjd450cckh7s2dx600`, Héros face à 600, pot 1 950) : « Passer », « Payer 600 », « Min · 1 200 », « 33 % · 1 442 », « 50 % · 1 875 », « 75 % · 2 513 », « Pot · 3 150 », « Tapis 5 950 ».

### 5.3 Champ « autre montant »

Champ texte court, texte indicatif « autre montant ». Il accepte toute `taille` de la notation (`1250`, `1,2k`, `6b`, `p40`) et affiche dessous l'aperçu calculé comme au § 5.2 : « = 1 250 · 6,25 bb · 25 % du pot » (pourcentage au sens de la relecture). Les diagnostics de l'aperçu s'affichent tels quels (« La relance doit dépasser 600 », « Relance sous le minimum (1 200) : acceptée », « Montant ramené au tapis (5 950) ») ; une erreur désactive le bouton. `Entrée` dans le champ ou le bouton « Relancer » insère le montant résolu en jetons et rend le focus à la ligne ; `Échap` le rend sans rien insérer. La règle AZERTY (rangée du haut = chiffres) s'y applique aussi (`digitFromKey`).

### 5.4 « ⌫ Retirer » et « Valider »

- **« ⌫ Retirer »** retire le dernier jeton de la ligne (fonction pure `dropLastToken(ctx, ligne)`), puis les séparateurs finaux : une carte (`[2-9tjqka][shdc]` en fin de ligne, si l'analyse de la ligne sans ces deux caractères attend des cartes — ce qui distingue `5c` carte de `5` suivi de « payer ») ; sinon un montant (`p` suivi de chiffres, ou chiffres avec virgule et suffixe `k`/`b`) ; sinon un caractère. `Retour arrière` dans la ligne reste caractère par caractère, inchangé.
- **« Valider »** (touche rappelée : « Entrée ») fait exactement ce que fait `Entrée` dans la ligne (même fonction `save`, même premier `Entrée` qui révèle un diagnostic masqué) ; désactivé quand la ligne est vide.

### 5.5 Focus et vitesse (exigences)

- Les boutons du sélecteur et de la barre **ne prennent pas le focus** au clic : `mousedown` empêché (`preventDefault`), le curseur reste dans la ligne, la frappe continue sans clic de retour.
- Le gestionnaire `svelte:window onclick` de la page (focus permanent) ignore les clics dans un élément marqué `data-keeps-focus` (le champ « autre montant »), sinon il lui volerait le focus.
- Aucune insertion souris ne déclenche d'enregistrement : seul « Valider » ou `Entrée` enregistre.
- `HandLine` garde la main sur le champ : elle expose, comme `focus` aujourd'hui, des méthodes `append(texte)`, `setHead(lettre)`, `dropLast()` et `save()` que la zone de commande appelle ; elles écrivent `input.value`, placent le curseur puis mettent à jour la valeur liée (piège AZERTY de `pieges.md`).
- Coût par frappe : une analyse de la ligne (déjà faite aujourd'hui, partagée par la ligne, la table, la relecture et la zone de commande : la page analyse une fois et passe le résultat), plus une analyse du préfixe en cas d'erreur, plus au plus 6 aperçus de montants quand une action est attendue (mémoïsés par ligne). Cible : moins de 16 ms de la frappe à l'affichage, mesurée au § 8.3.

## 6. Écran de résultat (`/s/{id}/h/{main}`)

**Décision : oui, en version compacte, et dernière tâche du lot (sacrifiable).** En tête de l'article, sous la ligne d'entête « Main 7/12 · décision 2/2 · Préflop », une table compacte en lecture seule (hauteur 180 px, même composant avec `compact` et `readonly`) montre la **situation juste avant la décision affichée** : board connu à cette street, mises devant les joueurs, pot, cartes du héros, dos de carte pour les adversaires (même s'ils ont montré à l'abattage), le héros marqué « À parler ».

- Décision `k` (`decisions[k]`, l'index de `←`/`→`) = `k`-ième action du héros dans `record`, **actions implicites comprises** (ordre de `engine::analysis`) ; la table est coupée juste avant cette action.
- Aucun texte de la spec 1.2 § 11.1 ne change ; aucun bouton, aucun sélecteur sur cet écran ; les touches existantes (`←`/`→`, `↑`/`↓`, `G`, `Échap`) restent les seules.
- Tâche à faire après la tâche 15 du plan du jalon (écran de résultat généralisé), pour ne pas toucher le même fichier en parallèle.

## 7. Style visuel

Thème sombre seulement (l'application entière est en `color-scheme: dark`) ; pas de thème clair à ce lot.

| Élément | Choix |
|---|---|
| Fond de page, panneaux | Variables existantes (`--bg` #14161a, `--panel` #1c1f25, `--border` #2d323b) |
| Feutre | Ovale, dégradé radial vert sapin `#1e7a55` → `#14583d` → `#0d3b29`, grain léger en `radial-gradient` répété (pas d'image) ; liseré intérieur `rgba(255,255,255,.06)` |
| Rebord | Graphite `#22252b` → `#15171b`, ombre portée douce ; pas de bois ni de logo |
| Cartes | Face `#f7f5ef`, coins 6 px, ombre 0 1px 2px ; rang en haut à gauche (gras), grand symbole au centre ; dos bleu nuit `#1f2d4d` à motif de losanges en CSS. Tout en HTML/CSS (ou SVG en ligne), aucune image de tiers |
| Couleurs des cartes | **Jeu à 4 couleurs** : ♠ graphite `#1d2430`, ♥ rouge `#d0393e`, ♦ bleu `#2a6fd1`, ♣ vert `#1f8a4c` (♥ et ♦ se distinguent d'un coup d'œil ; le symbole reste toujours présent) |
| Plaques de siège | Fond `#111317` à 92 %, coins 10 px ; héros : bordure `--accent` ; à parler : anneau ambré `#e8b84a` |
| Jetons | Disques CSS à bord tireté blanc, 3 teintes décoratives ; montant sur pastille sombre |
| Bouton « D » | Disque blanc cassé, lettre noire |
| Boutons d'action | Style des boutons de l'application, plus grands (hauteur 40 px), neutres (aucune couleur d'action : le bleu/vert/rouge des grilles reste réservé au résultat) ; touche en petit `kbd` grisé |
| Typographie | `--sans` (police système) ; chiffres `font-variant-numeric: tabular-nums` ; ligne en `--mono` inchangée |
| Nombres | Format français partout (`fmtChips`, `fmtBb` : virgule décimale, U+202F pour les milliers et avant `%`, U+2212 pour le moins) |

Originalité : allure générique de salle en ligne (ovale, sièges autour, jetons, bouton), sans reprendre la charte, les couleurs ni les dessins d'un site précis.

## 8. Tests

### 8.1 Vitest (fonctions pures, `table.test.ts`, `line.test.ts`, `presets.test.ts`)

Contexte de la main A (spec 1.1 § 5.7 : 100/200 ; Héros 6 400, Léa 4 150, Marc 9 800 ; bouton Héros) :

| Ligne | Attendu de `tableView` |
|---|---|
| `` (vide) | Sièges BTN Héros, SB Léa, BB Marc ; mises 100 et 200 ; aucun pot central ; total 300 ; personne « À parler » |
| `basjd450cckh7s2dx600` | Héros à parler, tapis 5 950 ; Léa 3 700, « Check » ; Marc 8 750, mise 600, « Mise » ; pot 1 350, total 1 950 ; board Kh 7s 2d ; **personne couché** (complétions implicites ignorées) |
| `basjd450cckh7s2dx600 x` (erreur) | Même état que la ligne précédente, drapeau « État avant l'erreur » |
| `basjd450cckh7s` | Flop en cours : Kh et 7s en attente, 3e carte du flop en creux ; aucun siège « À parler » |
| `b ajo 450 c c / K72r` | Cartes du héros et flop marqués supposés |
| `b asjd a c c` | Héros et Léa « Tapis » ; pot principal 12 450, pot annexe 4 500 |

`appendToken` : les exemples du § 4.3 et un montant après un montant (`450` puis `1500` → `450 1500`). `dropLastToken` : `… / Kh7s2d` → `… / Kh7s` ; `… x 600` → `… x` ; `… p50` → `…` ; `basjd450cckh7s2dx600 1875c` (`5c` n'y est pas une carte : `…187` attend une action) → `basjd450cckh7s2dx600 1875`. Montants prédéfinis : les trois situations du § 5.2 ; sur `basjd450cckh7s2dx600` exactement « Min · 1 200 », « 33 % · 1 442 », « 50 % · 1 875 », « 75 % · 2 513 », « Pot · 3 150 ».

### 8.2 Composants et page (Testing Library)

- `PokerTable` : noms, tapis, mises, « D » au bon siège, « À parler » sur un seul siège.
- `CardPicker` : 52 cartes ; utilisées `aria-disabled` ; clic sur As puis Jd à l'étape `HeroCards` → ligne `AsJd` ; nom accessible « As de pique ».
- `ActionBar` : clic « Payer 600 » ajoute ` c` ; « Passer » absent quand le check est gratuit ; aucun bouton marqué différemment des autres.
- Page : la ligne garde le focus après un clic sur une carte et sur un bouton (`document.activeElement`) ; saisie mêlée : taper `basjd450cc`, cliquer Kh, 7s, 2d → ligne `basjd450cc / Kh7s2d`, forme canonique `b AsJd 450 c c / Kh7s2d`.

### 8.3 Playwright (`web/e2e/`)

1. **Main entièrement à la souris** (session de la main A) : As, Jd, « 2,5 bb · 500 », « Passer » (Léa), « Payer 300 » (Marc), Kh, 7s, 2d, « Check », « 50 % · 550 », « Payer 550 », 9s, « Check », « Check », Jc, « 75 % · 1 650 » (Marc), « Payer 1 650 », « Gagné », « Valider ». Attendu dans la liste : `b AsJd 500 f c / Kh7s2d x 550 c / 9s x x / Jc 1650 c g` (vérifié avec `parse_line`). Aucun appui clavier dans ce test.
2. **Saisie mêlée** (main A) : taper `basjd450fc` ; cliquer Kh, 7s, 2d ; taper `x350c` ; cliquer 9s ; taper `xx` ; cliquer Jc ; taper `900` dans « autre montant » puis `Entrée` (mise de Marc) ; cliquer « Payer 900 », « Gagné » ; `Entrée` dans la ligne → `b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g`, tapis finaux de la spec 1.1 § 5.7.
3. **Non-régression clavier** : les tests existants (mains A et B, élimination) passent **sans modification** ; l'annotation « Entrée → résumé (ms) » reste sous 1 s.
4. **Coût par frappe** : sur la ligne de la main A tapée caractère par caractère, mesure (`performance.now()` entre `keydown` et le rendu suivant, `requestAnimationFrame`) consignée en annotation ; cible moins de 16 ms au 95e centile.

### 8.4 Contrôle manuel

L'utilisateur refait la recette chronométrée (`docs/mesures-saisie.md`) sur le nouvel écran, **au clavier**, mêmes cibles (préflop : 8 frappes, 5 s ; river : 35 frappes, 20 s). Une colonne « souris » facultative mesure la même main à la souris, pour information. Une régression au clavier bloque le lot.

## 9. Découpage proposé

| # | Tâche | Dépend de | Contenu |
|---|---|---|---|
| T1 | Logique pure | — | `web/src/lib/table.ts` (`tableView`, pots annexes, `pendingCards`, cartes utilisées et supposées), `line.ts` (`appendToken`, `dropLastToken`), `presets.ts` (montants prédéfinis, aperçu par `parseLine`) ; tests du § 8.1 |
| T2 | Table et disposition | T1 | `PokerTable.svelte` (+ `PlayingCard.svelte`, jetons) ; page `/s/{id}` en deux colonnes, largeur 76 rem, panneau « Relecture » ; analyse faite une fois par la page et passée à `HandLine` (la ligne garde son comportement) ; tests de composant |
| T3 | Zone de commande | T1, T2 | `CardPicker.svelte`, `ActionBar.svelte`, `CommandZone.svelte` (remplace la 1re ligne de `GuideBand`), « ⌫ Retirer », « Valider », position du héros, focus (§ 5.5) ; tests de composant et de page |
| T4 | Bouts en bout, mesure, documentation | T3 | Tests du § 8.3, colonne « souris » de `docs/mesures-saisie.md`, `etat.md`, `decisions.md`, `architecture.md`, `pieges.md` |
| T5 | Table compacte du résultat (facultative) | T2, tâche 15 du jalon | § 6 |

Laissé au constructeur : découpage exact des composants, dessin SVG ou CSS des symboles, valeurs fines d'espacement, nom des fonctions (en anglais).

### 9.1 Décisions prises sans l'utilisateur (relecture de constructeur, 2026-12-05)

- **Tour qui vient de se fermer** (par exemple `basjd450cc` puis `kh7s` en cours, ou une ligne qui attend les cartes du flop) : les mises sont ramassées dans le pot central. Le pot affiché est la somme de toutes les contributions et aucune mise n'est posée devant les sièges. T1 l'affirme par un test explicite.
- **Ordre** : T1 commence une fois la tâche 15 du jalon intégrée. T2 et T3 relisent la page `/s/{id}` et les types générés (`web/src/lib/types/`) juste avant de commencer, car les tâches 15 et 16 du jalon touchent ces fichiers.

## 10. Points ouverts pour l'utilisateur

1. **Jeu à 4 couleurs** (♦ bleu, ♣ vert) par défaut, sans réglage. Préfères-tu le jeu classique à 2 couleurs, ou un réglage pour choisir ?
2. **Montants prédéfinis** (§ 5.2 : 2 / 2,5 / 3 / 3,5 bb à l'ouverture ; ×2,5 / ×3 / ×3,5 face à une relance ; 33 / 50 / 75 % / pot après le flop) : correspondent-ils aux tailles jouées à ta table ? (Même question ouverte que la spec 1.2 § 16, point 1.)
3. **Table compacte sur l'écran de résultat** (§ 6, T5) : la veux-tu, ou l'écran de résultat reste-t-il tel quel ?
