# UX : saisie ultra-rapide des mains, écrans de résultat / bilan / quiz, explications en langage clair

> Notes de recherche arrêtées au **30 novembre 2026**. Convention : les sections « Cited Findings » ne contiennent que du **constaté et sourcé** ; tout ce qui est **proposition de design** ou calcul de notre part est dans « Inferences » et étiqueté **[PROPOSITION]** ou **[CALCUL]**. Les informations que je n'ai pas pu vérifier dans cette session sont dans « Gaps » (parfois avec un rappel « de mémoire, non vérifié »).
> Contraintes respectées dans toutes les propositions : outil d'étude uniquement, aucune fonction utilisable pendant une partie, aucun import d'historiques de sites, aucune lecture d'écran.

---

## A. Saisie manuelle ultra-rapide d'une main (clavier d'abord) — état de l'art et designs proposés

### Takeaway

Aucun outil d'étude grand public vérifié ne propose une vraie saisie manuelle rapide : GTO Wizard n'accepte que des historiques de sites (fichier ou collage), et les formats textuels existants (PHH, PokerStars, OHH) sont 4 à 20 fois plus verbeux que nécessaire. Nous recommandons une **« ligne de saisie » compacte pilotée par une machine à états** (acteur implicite, blindes auto, street auto, montants en jetons convertis en bb), doublée d'un **bandeau-guide et d'un replayer en direct** : ~33 frappes pour une main 3-handed jouée jusqu'à la river (≈ 12–17 s), 5–6 frappes pour un push/fold (≈ 3–4 s) ; la saisie en langage naturel/dictée par LLM n'est qu'un complément optionnel (« brouillon »).

### Cited Findings

**A.1 — Comment les outils existants prennent une main**

- GTO Wizard Analyzer : les seules entrées documentées sont (a) l'upload de fichiers/dossiers d'historiques, (b) l'onglet « Single Hand » où l'on **colle un historique au format d'un site**. Sites listés : 888, Chico, CoinPoker, GG Poker, Ignition, iPoker, PartyPoker, PokerBros, PokerMaster, PokerStars, PPPoker, Unibet, WePoker, Winamax, WPN. La page ne décrit **aucun « hand builder » / formulaire de saisie manuelle**. — [GTO Wizard Help, « How to Upload Your Hand Histories »](https://help.gtowizard.com/how-to-upload-your-hand-histories/) (page sans date de mise à jour, copyright 2023 : info potentiellement datée)
- Le même Analyzer **ignore les mains sans solution (ex. postflop multiway)**, choisit automatiquement la profondeur de tapis et les tailles de mise pré-résolues **les plus proches** du préflop à la turn, et **recalcule la river avec les tapis et mises exacts**. — [GTO Wizard Help, upload](https://help.gtowizard.com/how-to-upload-your-hand-histories/) ; [GTO Wizard Help, « Analyze Mode »](https://help.gtowizard.com/analyze-mode-guide/)
- Les mains analysées sont rangées dans un tableau « pour trouver rapidement ses plus grosses erreurs », avec l'**EV loss de chaque action visible d'un coup d'œil** ; l'Analyzer 2.0 (déc. 2024) a ajouté stats avancées, filtres personnalisables et rapports sauvegardés. — [GTO Wizard Help, Analyze Mode](https://help.gtowizard.com/analyze-mode-guide/) ; [PokerNews, déc. 2024](https://www.pokernews.com/news/promotions/2024/12/gto-wizard-unveils-upgraded-hand-history-analyzer-47632.htm)
- Applications de prise de notes « live » (saisie manuelle tactile, sur mobile) : TiltFree annonce l'enregistrement de « chaque main — cartes, board, positions, tailles de mise et action à chaque street » — [App Store, TiltFree](https://apps.apple.com/us/app/id6758140114) ; Poker Memo exporte une main en image partageable — [App Store, Poker Memo](https://apps.apple.com/app/id6772399693) ; Live Solver « enregistre les mains live à la table et les exporte pour analyse par solveur » — [App Store, Live Solver](https://apps.apple.com/dk/app/live-solver/id6760947103) ; Holdem Hand History propose un replay animé et un lien web de partage — [iClarified](https://www.iclarified.com/5935/holdem-hand-history) ; Pokerbase repose sur une saisie manuelle (board, positions, actions) faute d'import automatique — [VIP-Grinders (revue, source secondaire)](https://www.vip-grinders.com/?p=142221).
- Un précédent de **sténo dédiée** : « Poker Hand History Keyboard » est un clavier iOS spécialisé (touches poker, option LIMP par appui long sur CALL) pour écrire une main NLHE dans n'importe quelle app de notes ; 1,99 $, v1.6 du 04/03/2024, 4 avis seulement. La fiche ne documente ni la disposition ni le format de sortie. — [App Store, Poker Hand History Keyboard](https://apps.apple.com/us/app/id6450874851)
- Un précédent de **conversion de notes brutes** : Pokerscope (iOS/Android/desktop) met en avant un « hand note converter » qui « transforme des notes brutes en mains propres et structurées instantanément », plus un replayer avec analyse ; l'article (de type sponsorisé) ne donne ni méthode, ni temps de saisie, ni prix. — [PokerNews, mars 2026](https://www.pokernews.com/news/2026/03/record-poker-hands-better-with-pokerscope-50851.htm)
- EdgeCore (coach vocal « Brian », lancement annoncé le 29 juin 2026 en bêta fermée de 250 joueurs) : l'entrée des mains se fait par **glisser-déposer d'historiques de sites** ; la voix sert à discuter, pas à saisir. — [PokerNews, EdgeCore](https://www.pokernews.com/poker-tools/edge-core/)

**A.2 — Notations textuelles compactes existantes**

- **PHH (Poker Hand History, Juho Kim, Univ. of Toronto)** : format clé/valeur (TOML) ; grammaire d'action « Acteur Action [Arguments] [# commentaire] », acteur = `d` (dealer) ou `pN` (joueur n° N, indexé à 1). Table des actions : `d db <cartes>` (board), `d dh pN <cartes>` (cartes privatives), `pN cbr <montant>` (*complete / bet / raise **to***), `pN cc` (check ou call), `pN f` (fold), `pN sm [cartes]` (show/muck), `pN sd` (stand pat/discard), `pN pb` (bring-in). — [arXiv 2312.11753v5](https://arxiv.org/html/2312.11753v5)
- PHH : cartes en 2 caractères concaténés sans séparateur (`7h6c4c`) ; **carte inconnue = `??`** ; pour le NLHE les champs requis sont `antes`, `blinds_or_straddles`, `min_bet`, `starting_stacks`, `actions` (+ `variant`). Jeu de données fourni : 10 088 mains, 11 variantes. — [arXiv 2312.11753v5](https://arxiv.org/html/2312.11753v5)
- Le papier PHH juge le format **PokerStars « trop verbeux pour être tapé à la main par un humain »**, trop spécifique au site, peu documenté (ex. de ligne : « PhilIvey: raises $16000.00 to $23000.00 »). — [arXiv 2312.11753v5](https://arxiv.org/html/2312.11753v5) ; [PHH docs, « Related »](https://phh.readthedocs.io/en/latest/related.html)
- **Format Pluribus (famille ACPC)**, exemple cité verbatim : `STATE:7:fr225fffc/cr475c/cr1225c/cc:5hJc|Jd9h|6s5c|Ah7h|2s2d|3hTs/3sJh2h/Tc/Ks`. Critiques listées : l'acteur n'est pas indiqué (difficile à lire pour un humain), NLHE uniquement, tapis fixes identiques de 100 bb, 6 joueurs, aucune métadonnée. — [PHH docs, « Related »](https://phh.readthedocs.io/en/latest/related.html)
- PokerKit sait lire/écrire PHH, lire le protocole ACPC (`HandHistory.from_acpc_protocol()`), et écrire ACPC (`to_acpc_protocol`) et Pluribus (`to_pluribus_protocol`). La spec PHH est sous licence MIT. — [PokerKit docs, notation](https://pokerkit.readthedocs.io/en/latest/notation.html) ; [uoftcprg/phh-std](https://github.com/uoftcprg/phh-std)
- Exemple de ligne d'état ACPC observée dans un fil de la liste computer-poker : `MATCHSTATE:0:0::5d5c|` (position : n° de main : enchères : cartes). — [Google Groups computer-poker](https://groups.google.com/g/computer-poker/c/bEXkR2cxNFc)
- **Open Hand History (OHH)** : spec ouverte et versionnée « que tout site ou réseau est libre d'utiliser », pensée pour les mains **en ligne** ; chaque main est un objet **JSON** autonome, fichiers texte `.ohh`, objets séparés par une ligne vide. Une bibliothèque TypeScript tierce cible la version 1.4.6. — [hh-specs.handhistory.org](https://hh-specs.handhistory.org/) ; [handhistory.org, Storage Format](https://handhistory-org.gitbook.io/storage-format) ; [homanp/ohh (index tiers)](https://awesome.ecosyste.ms/projects/github.com%2Fhomanp%2Fohh)
- PioSOLVER expose une interface texte (UPI) avec `show_node nodeID`, `add_line` / `remove_line`, `show_range OOP|IP [nodeID]` ; la doc publique date du 11 oct. 2015 (PioSOLVER 1.6). — [UPI documentation (PDF)](https://cdn.shopify.com/s/files/1/0769/9693/files/UPI-documentation_a376d6ff-e8ef-4b92-992e-5ea129b0fe7d.pdf)

**A.3 — Inspirations hors poker et saisie vocale**

- Lichess a une option « Input moves with keyboard » (préférences de jeu, désactivée par défaut) : une zone de saisie sous l'échiquier, `Entrée` pour y placer le curseur, puis un coup en **SAN (`Nc3`), UCI (`b1c3`) ou ICCF (`2133`)**. Informations issues de fils de forum (non officielles, datées). — [Forum Lichess, « keyboard move input »](https://lichess.org/forum/lichess-feedback/keyboard-move-input)
- Keystroke-Level Model (Card, Moran & Newell, 1980/1983) : prédit le temps d'un **expert sans erreur** comme somme d'opérateurs. K (frappe) = 0,20 s pour un dactylo moyen qualifié ; Kieras donne une plage 0,12–1,2 s et recommande **0,28 s** pour la plupart des utilisateurs ; M (préparation mentale) = **1,35 s**. — [Kieras, « Using the Keystroke-Level Model »](https://www.cs.umd.edu/~golbeck/INST631/KSM.pdf) ; [Wikipedia, GOMS](https://en.wikipedia.org/wiki/GOMS) ; [Wikipedia, KLM](https://www.wikipedia.com/wiki/KLM-GOMS)
- Web Speech API (`SpeechRecognition`) : support **partiel** dans Chrome (depuis la v25) et Safari, **non supporté dans Firefox** (données caniuse) ; la reconnaissance par défaut de Chrome passe par le cloud et ne fonctionne pas hors ligne ; un mode **on-device** (`processLocally`, `install()`, `available()`) est marqué expérimental (annoncé pour Chrome 139, 2025) ; Mozilla a publié en sept. 2026 une « intent to prototype and ship » d'une implémentation on-device. Aucune source ne confirme la disponibilité **fr-FR on-device**. — [caniuse](https://caniuse.com/speech-recognition) ; [MDN SpeechRecognition](https://developer.mozilla.org/docs/Web/API/SpeechRecognition) ; [blink-dev, Intent to Ship](https://groups.google.com/a/chromium.org/g/blink-dev/c/VNOok2dbmHM) ; [mozilla dev-platform](https://groups.google.com/a/mozilla.org/g/dev-platform/c/6f4l8P9hO6o) ; [Microsoft Edge docs](https://learn.microsoft.com/en-us/microsoft-edge/web-platform/speech-recognition-api)
- Fiabilité des LLM pour **lire** une main : dans le GTO Wizard Benchmark (mars 2026), le meilleur modèle se trompe sur sa propre main dans ~2 % des cas (suited ↔ offsuit notamment), erreur présente chez tous les LLM testés, surtout préflop, et qui se propage ; PokerSkill (mai 2026) rapporte un cas où Claude Opus 4.6 « hallucine des cartes entièrement différentes ». — [arXiv 2603.23660](https://arxiv.org/html/2603.23660) ; [arXiv 2605.30094](https://arxiv.org/html/2605.30094v1)

### Inferences

**A.4 — Lecture de l'état de l'art**

- Le besoin « main live tapée après coup, tapis irréguliers, 3 joueurs, cartes adverses inconnues » n'est servi par aucun outil d'étude vérifié : GTO Wizard suppose un historique de site (interdit ici) et écarte le multiway postflop ; les apps « live » sont tactiles/mobiles et orientées partage, pas analyse solveur rapide au clavier. La saisie est donc bien un **différenciateur à concevoir**, pas une brique à reprendre.
- PHH est le meilleur **format pivot de stockage/export** (ouvert, MIT, `??` pour les cartes inconnues, tapis et blindes libres, parseur PokerKit), mais pas un format de frappe : il répète l'acteur (`p3`), l'opcode (`cbr`), les guillemets et l'en-tête. **[PROPOSITION]** stocker chaque main en interne dans un modèle équivalent PHH (export `.phh` gratuit, tests croisés avec PokerKit), et ne faire de la « ligne de saisie » qu'une *vue de frappe*.
- **[CALCUL] Verbosité comparée pour la même main** (la main d'exemple de A.6 ; transcriptions faites par nous, non validées par un parseur ; comptage par script) :

| Notation | Caractères | Remarque |
|---|---:|---|
| Style PokerStars (illustratif) | ~660 | 132 mots ; illisible à la frappe |
| PHH complet (en-tête + actions) | ~319 | dont ~113 pour la seule liste d'actions |
| Phrase française naturelle (Design 3) | ~223 | 42 mots |
| Sténo « Twitter » anglaise | ~125 | « BTN AsJd opens 450, SB folds, BB calls. Flop Kh7s2d: x, bet 350, call… » |
| Style ACPC/Pluribus (`STATE:0:r450fc/cr800c/cc/r1700c:||AsJd/Kh7s2d/9s/Jc`) | ~51 | sans tapis ni blindes (fixés hors ligne) ; montants cumulés |
| **Ligne de saisie proposée (Design 1)** | **32** | tapis/blindes/joueurs portés par le ruban de session |

- **[CALCUL] Plancher informationnel** : une main jouée jusqu'à la river contient au minimum 2 cartes héros (4 car.), 5 cartes de board (10 car.), ~9–10 actions (≥ 1 car. chacune) et ~3 montants de 3 chiffres (9 car.), soit ≈ 32–33 caractères. Le Design 1 est donc **quasiment au plancher** ; les seuls gains restants sont les raccourcis de board (rangs seuls) et d'unité de mise. « Quelques secondes » est réaliste pour le préflop (3–5 s) ; pour une main complète, l'ordre de grandeur honnête est **12–20 s**.
- Le modèle ACPC (acteur implicite, lettres d'action d'un caractère, séparateur de street) prouve qu'une chaîne **sans espace et sans nom d'acteur** suffit à décrire une main ; son défaut (illisible) se corrige par un **rendu en direct** (replayer) plutôt qu'en alourdissant la frappe.
- La leçon de la saisie SAN de Lichess : un petit langage que les joueurs connaissent déjà (ici `AsJd`, `x`, `c`, `f`, montants) + validation par le moteur de règles = pas de menu, pas de souris.

**A.5 — [PROPOSITION] Valeurs par défaut et auto-complétion (communes aux 3 designs)**

Constat structurant : l'utilisateur ne saisit **que les mains intéressantes**, après la partie, depuis sa mémoire ou des notes papier. Donc la rotation du bouton, le chrono des blindes et le suivi exact des tapis **ne peuvent pas être déduits automatiquement** de façon fiable ; il faut des valeurs « collantes » corrigeables en une frappe, pas des automatismes rigides.

| Élément | Comportement proposé |
|---|---|
| **Ruban de session** | Créé une fois : nom, joueurs et ordre des sièges, siège du héros, tapis de départ, structure de blindes (liste de niveaux). Persiste d'une main à l'autre. |
| Niveau de blindes | **Collant** : reste au dernier niveau utilisé (les mains sont saisies dans l'ordre chronologique, le niveau ne fait que monter). `Ctrl+↑/↓` ou jeton `n200`. Pas de chrono automatique (inutile hors direct). |
| Position du héros | Par défaut = position suivante dans la rotation (BTN → BB → SB → BTN à 3), **surchargée en 1 touche** (`b`/`s`/`g`) car des mains sont sautées. |
| Tapis | Par défaut = derniers tapis connus mis à jour par le résultat de la main précédente ; badge « ≈ » si des mains ont été sautées. Surcharge `m6400` (mon tapis), `v4150` (adversaire suivant). Tolérance assumée : le solveur discrétise de toute façon les profondeurs. |
| Blindes | Postées automatiquement, jamais tapées. Pas d'antes. |
| Acteur | Jamais tapé : le moteur sait à qui c'est de parler (HU : SB/BTN parle en premier préflop, BB en premier postflop ; 3-handed : BTN, SB, BB préflop ; SB, BB, BTN postflop). |
| Passage de street | Automatique dès que le tour d'enchères est clos : la frappe suivante est interprétée comme carte(s) de board. |
| Montants | Nombre nu = **jetons**, sémantique « mise à / relance **à** » (total sur la street, comme `cbr` de PHH). Conversion affichée en direct : « relance à 450 = 2,25 bb », « mise 350 = 35 % du pot ». Raccourcis : `a` = tapis (montant calculé), `p` = pot, `p66` = 66 % du pot, `2,5b` = 2,5 bb, `1,2k` = 1 200. |
| Fin de main | `Entrée` alors qu'une mise attend réponse = **tous les joueurs restants passent** (cas le plus fréquent). `Espace` = action passive pour tous les joueurs restants (check-through). |
| Cartes adverses | Inconnues par défaut (`??` en stockage). `v` + cartes à l'abattage si elles ont été montrées (cas des tapis payés). |
| Résultat | Facultatif (`g` gagné / `p` perdu / `e` égalité) : il ne sert qu'au suivi des tapis, pas à l'analyse (faite contre des ranges). |
| Cartes du héros | Forme exacte `asjd` ou abrégée `ajo` / `ajs` / `99`. Si la main va au flop avec une forme abrégée : couleurs supposées « neutres » + badge « couleurs supposées », corrigeable. |
| Board | Forme exacte `kh7s2d`. Forme tolérante rangs + motif (`k72r` rainbow, `k72m` monochrome) avec badge « couleurs supposées ». |
| Validation en direct | Action illégale (check face à une mise) → jeton souligné en rouge, non bloquant tant que la ligne n'est pas validée. Relance sous le minimum → **avertissement mais acceptée** (partie privée). Montant > tapis → ramené au tapis avec mention. Carte en double → erreur. |
| Clavier AZERTY | Les chiffres de la rangée du haut demandent `Maj` sur AZERTY. Lire la **touche physique** (`KeyboardEvent.code` = `Digit1`…`Digit0`) pour accepter les chiffres sans `Maj` dans le champ de saisie ; les caractères `& é " ' ( - è _ ç à` ne sont pas utilisés par la grammaire, donc pas de conflit. Pavé numérique accepté. (Référence à vérifier à l'implémentation : [MDN KeyboardEvent.code](https://developer.mozilla.org/en-US/docs/Web/API/KeyboardEvent/code).) |
| Édition | `Retour arrière` = efface le dernier caractère et re-parse ; `Ctrl+Z` annule ; `↑` rappelle la ligne de la main précédente (comme un historique de shell) ; `Ctrl+D` duplique la main courante (« même spot, autre board ») ; clic sur un jeton du replayer = curseur à cet endroit. |
| Brouillon | `Ctrl+Entrée` enregistre une ligne incomplète ou invalide en « à compléter » (aucune analyse lancée). |
| Garde-fou « jamais pendant le jeu » | L'écran de saisie/brouillon **n'affiche aucun conseil** ; l'analyse n'est lancée qu'à la validation et la main est horodatée à la saisie. La notation étant du texte brut, elle peut être griffonnée sur papier pendant la soirée puis recopiée. |

**A.6 — Main d'exemple commune aux trois designs**

Session « Vendredi chez Marc », 3 joueurs, niveau **100/200**, pas d'ante. Sièges dans le sens horaire : Héros (BTN) 6 400 = 32 bb ; Léa (SB) 4 150 = 20,75 bb ; Marc (BB) 9 800 = 49 bb.
Héros a A♠J♦. Préflop : Héros relance à 450 (2,25 bb), Léa passe, Marc paie → pot 1 000. Flop K♥7♠2♦ : Marc check, Héros mise 350 (35 % du pot), Marc paie → pot 1 700. Turn 9♠ : check, check. River J♣ : Marc mise 900 (53 % du pot), Héros paie → pot 3 500. Marc jette ses cartes sans les montrer (cartes inconnues), Héros gagne.
Main courte commune : heads-up, niveau 200/400, Héros SB/BTN 3 600 (9 bb) avec K♠9♠, Marc BB 5 200 (13 bb). Héros fait tapis, Marc passe.

**A.7 — [PROPOSITION] Design 1 : la « ligne de saisie » (langage compact, parsing en direct)**

Un seul champ texte. Chaque frappe alimente une machine à états (le moteur de règles NLHE) qui sait ce qui est attendu : position → cartes du héros → actions préflop → flop → actions → turn → … → abattage. Les espaces sont **facultatifs** (insérés à l'affichage) ; un espace n'est requis que pour séparer un montant d'un jeton qui commence par un chiffre.

Grammaire (esquisse EBNF) :

```
main       = { entete } cartes_heros { action } { street } [ abattage ] ;
entete     = position | "m" montant | "v" montant | "n" montant ;
position   = "b" | "s" | "g" ;              (* bouton | small blind | grosse blinde *)
cartes_heros = carte carte                   (* asjd *)
           | rang rang [ "s" | "o" ] ;       (* ajs, ajo, 99 *)
street     = board { action } ;
board      = carte carte carte | carte       (* flop : 3 cartes ; turn, river : 1 *)
           | rang rang rang ( "r" | "m" ) ;  (* forme tolérante : k72r *)
action     = "f"                             (* passer *)
           | "x"                             (* check *)
           | "c"                             (* payer *)
           | "a"                             (* tapis *)
           | taille                          (* miser / relancer À *)
           | " " ;                           (* tous les joueurs restants : action passive *)
taille     = montant                         (* jetons *)
           | nombre "b"                      (* big blinds : 2,5b *)
           | "p" [ entier ] ;                (* pot, ou % du pot : p66 *)
montant    = nombre [ "k" ] ;                (* 450, 1,2k *)
abattage   = [ "v" cartes ] [ "g" | "p" | "e" ] ;
carte      = rang couleur ;
rang       = "a"|"k"|"q"|"j"|"t"|"9"|…|"2" ;
couleur    = "s"|"h"|"d"|"c" ;
```

Levée des ambiguïtés par l'état : `a` = as quand une carte est attendue, tapis quand une action est attendue ; `c` = trèfle après un rang, payer sinon ; `s`/`b`/`g` ne sont des positions qu'en tête de ligne (une main de héros commence toujours par un rang) ; un montant n'est jamais suivi directement d'une carte de board (une mise appelle une réponse), donc `…350c9s…` se lit sans espace.

**Exemple complet, frappe par frappe (main 3-handed)** :

| # | Frappes | Lecture par le moteur | Affichage en direct |
|---|---|---|---|
| 1 | `b` | position du héros = bouton | Héros (BTN) · Léa (SB) 100 · Marc (BB) 200 |
| 2–5 | `a` `s` `j` `d` | cartes du héros | A♠ J♦ |
| 6–8 | `4` `5` `0` | Héros (1er à parler) relance à 450 | « relance à 450 = 2,25 bb » |
| 9 | `f` | Léa passe (termine aussi le nombre) | Léa passe |
| 10 | `c` | Marc paie → tour clos | pot 1 000 (5 bb) ; flop attendu |
| 11–16 | `k` `h` `7` `s` `2` `d` | flop | K♥ 7♠ 2♦ ; à Marc de parler |
| 17 | `x` | Marc check | |
| 18–20 | `3` `5` `0` | Héros mise 350 | « 350 = 35 % du pot » |
| 21 | `c` | Marc paie → tour clos | pot 1 700 ; turn attendue |
| 22–23 | `9` `s` | turn | 9♠ |
| 24–25 | `x` `x` | check, check (ou `Espace` : 1 frappe) | river attendue |
| 26–27 | `j` `c` | river | J♣ |
| 28–30 | `9` `0` `0` | Marc mise 900 | « 900 = 53 % du pot » |
| 31 | `c` | Héros paie → abattage | pot 3 500 |
| 32 | `g` | Héros gagne (cartes de Marc inconnues) | tapis mis à jour : Héros 8 200, Marc 8 100, Léa 4 050 |
| 33 | `Entrée` | valide, enregistre, lance l'analyse | |

Ligne tapée : `basjd450fckh7s2dx350c9sxxjc900cg` → affichée `b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g`.
**33 frappes** (32 avec `Espace` pour le check-check ; 31 si la position par défaut est bonne et le résultat omis).
**[CALCUL] KLM** : expert (K = 0,20 s, 4 M) ≈ 33 × 0,20 + 4 × 1,35 ≈ **12 s** ; utilisateur moyen (K = 0,28 s, 6 M : un par bloc cartes/préflop/flop/turn/river/résultat) ≈ 9,2 + 8,1 ≈ **17 s** ; phase d'apprentissage (K ≈ 0,5 s) ≈ **25 s**.

**Main courte (HU, tapis/passe)** : `s` `k` `9` `s` `a` `Entrée` → `s K9s a` = **6 frappes** (5 si la position par défaut est bonne). `Entrée` après le tapis implique « Marc passe ». KLM : ≈ **2,6 s** (expert, 1 M) à **4,4 s** (moyen, 2 M).

Autres exemples : HU, héros en BB, l'adversaire ouvre et gagne à la turn : `g qh7c 900 c / 8s5d2c x x / kd x 600 f` (24 frappes + `Entrée`). 3-handed, héros en BB, BTN passe, SB fait tapis, héros paie, l'adversaire montre K♦Q♦ et perd : `g a8o f a c v kdqd g`.

- Avantages : le plus rapide (au plancher informationnel) ; une main = une ligne de texte (copiable, modifiable, diffable, rejouable dans les tests) ; duplication/gabarit triviale ; utilisable sur papier ou dans une app de notes ; un seul composant à développer.
- Inconvénients : syntaxe à apprendre (une quinzaine de symboles) ; erreurs silencieuses possibles si l'on ne regarde pas le rendu (montant mal tapé) ; ambiguïtés chiffres/montants à gérer par l'espace ; collisions de lettres à documenter (`g`, `s`, `a`, `c`, `p` ont deux sens selon l'état).
- Gestion d'erreurs : jeton fautif souligné + message à la position (« Marc ne peut pas checker : il fait face à une mise de 350 ») ; la ligne reste éditable ; `Entrée` refuse une main illégale mais `Ctrl+Entrée` la garde en brouillon.
- Complexité : **faible à moyenne**. Le cœur est le moteur de règles (de toute façon nécessaire à l'analyse) ; le parseur est un automate caractère par caractère (quelques centaines de lignes de TypeScript) + un jeu de tests de lignes → état attendu. Estimation : 3–5 jours avec le rendu.

**A.8 — [PROPOSITION] Design 2 : l'assistant « rejouer la main » (une invite par décision)**

Une table schématique et une invite centrale qui change à chaque étape ; on « rejoue » la main, une touche par action. Chaque invite liste les seules actions légales avec leur touche, et des préréglages de taille adaptés au contexte (préflop : `1` = 2×, `2` = 2,5×, `3` = 3× ; postflop : `1` = 33 %, `2` = 50 %, `3` = 75 %, `4` = pot) ; on peut toujours taper un montant en jetons puis `Entrée`.

| Étape | Invite affichée | Frappes | Cumul |
|---|---|---|---:|
| Nouvelle main | (liste des mains) | `N` | 1 |
| Position | « Ta position ? **[B]** outon · [S] petite blinde · [G] grosse blinde » | `B` | 2 |
| Cartes | « Tes cartes ? » (avance après 2 cartes) | `a` `s` `j` `d` | 6 |
| Héros (BTN) | « [F] passer · [C] payer 200 · [1] 400 · [2] 500 · [3] 600 · [A] tapis · ou montant » | `4` `5` `0` `Entrée` | 10 |
| Léa (SB) | « Léa : [F] passer · [C] payer 350 de plus · relance… » | `F` | 11 |
| Marc (BB) | idem | `C` | 12 |
| Flop | « Flop ? » (avance après 3 cartes) | `k` `h` `7` `s` `2` `d` | 18 |
| Marc | « [X] check · mise… » | `X` | 19 |
| Héros | « [X] check · [1] 330 · [2] 500 · [3] 750 · [4] 1 000 · ou montant » | `3` `5` `0` `Entrée` | 23 |
| Marc | « [F] · [C] payer 350 · relance… » | `C` | 24 |
| Turn | « Turn ? » | `9` `s` | 26 |
| Marc, Héros | | `X` `X` | 28 |
| River | « River ? » | `j` `c` | 30 |
| Marc | | `9` `0` `0` `Entrée` | 34 |
| Héros | | `C` | 35 |
| Abattage | « Cartes de Marc ? (Entrée = inconnues) » puis « Résultat ? [G]agné · [P]erdu » | `Entrée` `G` | 37 |
| Fin | « Enregistrer et analyser ? » | `Entrée` | **38** |

**38 frappes** (35 si un montant se valide à la première touche non numérique). KLM ≈ **13 s** (expert) à **19 s** (moyen). Main courte : `N` `S` `k` `9` `s` `A` `F` `Entrée` = **8 frappes**, ≈ 3–5 s.

- Avantages : aucune syntaxe à apprendre (tout est écrit à l'écran) ; impossible de saisir une action illégale ; préréglages utiles quand les mises sont « rondes » ; se prête à la souris/au tactile en secours.
- Inconvénients : 15 à 20 % de frappes en plus (validations) ; rythme imposé par les invites ; correction d'une erreur ancienne plus lourde (revenir en arrière étape par étape) ; pas de représentation textuelle copiable ; les préréglages servent peu en partie privée où les montants sont irréguliers.
- Complexité : **moyenne** (plus d'états d'interface, gestion du focus, retour arrière) : 5–8 jours.

**A.9 — [PROPOSITION] Design 3 : phrase libre en français (tapée ou dictée), structurée par un LLM, puis confirmée**

L'utilisateur écrit ou dicte : « bouton as de pique valet de carreau, j'ouvre 450, petite blinde passe, Marc paie. Flop roi sept deux rainbow, check, je mise 350, il paie. Turn 9 de pique, check check. River valet de trèfle, il mise 900, je paie, je gagne. » Un LLM renvoie un JSON (ou directement la ligne du Design 1) ; le **moteur de règles valide** ; le replayer affiche la main reconstruite ; l'utilisateur confirme (`Entrée`) ou corrige dans la ligne.

- **[CALCUL] Coût en frappes/temps** : 223 caractères (42 mots). Tapée : 223 × 0,20–0,28 s ≈ **45–62 s** (3 à 4 fois plus lent que le Design 1). Dictée : de l'ordre de 15–20 s de parole (hypothèse ~150 mots/min, non sourcée) + 1–3 s de LLM + relecture ; soit au mieux équivalent au Design 1, avec un risque d'erreur plus élevé.
- **[CALCUL] Coût API** : ~600 tokens d'entrée (consigne + schéma + phrase) et ~250 de sortie. Sur Claude Haiku 5.5 (0,10 $/0,50 $ par million de tokens, cf. section C) : ≈ 0,0002 $ par main, soit **≈ 0,19 $ pour 1 000 mains** (hors tokens de réflexion éventuels) ; gratuit dans les limites d'un free tier.
- Fiabilité : les LLM confondent encore des cartes (~2 % de mains mal lues pour le meilleur modèle du GTO Wizard Benchmark, voir A.3) et la reconnaissance vocale du jargon (« valet de trèfle », « relance », « tapis ») en français n'est pas vérifiée. D'où trois garde-fous obligatoires : sortie contrainte par schéma, validation par le moteur de règles (toute main illégale est rejetée), confirmation visuelle systématique. Sans validation humaine, ne **jamais** enregistrer.
- Contraintes : dépendance réseau (API, et reconnaissance vocale cloud de Chrome), Firefox non supporté pour la voix, données envoyées à un tiers.
- Avantages : zéro apprentissage ; idéal pour **convertir des notes en vrac** (notes de téléphone d'après-partie, plusieurs mains d'un coup) ; tolère l'information incomplète (« je ne sais plus le montant exact, environ 2/3 pot »).
- Inconvénients : plus lent au clavier, non déterministe, coût et latence non nuls, confidentialité.
- Complexité : **faible côté code** (un appel API + le validateur déjà existant) mais demande un jeu d'essai de phrases françaises pour mesurer le taux d'erreur.

**A.10 — [PROPOSITION] Recommandation**

1. **Retenir le Design 1 comme moteur unique**, et lui greffer la valeur du Design 2 sous forme d'**habillage** : un *bandeau-guide* sous la ligne (« À Marc de parler : [X] check · [nombre] mise · [P] pot · [A] tapis 9 000 ») et un *replayer en direct*. Même automate, deux lectures : le débutant suit le bandeau, l'habitué tape sans regarder. Coût marginal faible puisque l'automate connaît déjà les actions légales.
2. **Design 3 en option V2**, cantonné au rôle « brouillon → main » (coller des notes libres, les convertir, confirmer). Pas de dictée en V1.
3. Cibles d'utilisabilité à tester : main préflop ≤ 8 frappes et ≤ 5 s ; main jusqu'à la river ≤ 35 frappes et ≤ 20 s ; taux de mains à corriger après validation < 5 %.

Maquette de l'écran de saisie :

```
┌ Session « Vendredi chez Marc » ─ Niveau 4 : 100/200 ─ 3 joueurs ───────── [Ctrl+↑] niveau ┐
│ Héros 6 400 (32 bb)  ·  Léa 4 150 (20,8 bb)  ·  Marc 9 800 (49 bb)      tapis ≈ estimés │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ ❯ b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 █                                    │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ Préflop  Héros (BTN) relance à 450 (2,25 bb) · Léa (SB) passe · Marc (BB) paie           │
│ Flop     K♥ 7♠ 2♦   pot 1 000 (5 bb)   Marc check · Héros mise 350 (35 %) · Marc paie    │
│ Turn     9♠         pot 1 700 (8,5 bb) check · check                                     │
│ River    J♣         pot 1 700          Marc mise 900 (53 %) · Héros ?                    │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ À toi de parler : [F] passer · [C] payer 900 · [nombre] relancer à… · [A] tapis 5 600    │
│ Entrée : valider et analyser · Ctrl+Entrée : brouillon · ↑ : main précédente · ? : aide  │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### Gaps

- **Pas de saisie manuelle chez GTO Wizard ?** Je n'ai trouvé aucune page officielle décrivant un « hand builder » ; l'absence dans l'aide (page non datée) ne prouve pas l'absence dans l'application de fin 2026. À vérifier dans l'app.
- **Syntaxes non vérifiées dans cette session** (rappels de mémoire, à confirmer avant de les citer) : adresse de nœud PioSOLVER de type `r:0:c:b125:c` (le PDF UPI n'a pas pu être lu en texte) ; encodage des lignes dans les URL GTO Wizard (`R2.5-C-X-B33…`) ; chaînes d'action Slumbot (`b200c/kk/…`) ; spec officielle du protocole ACPC (`MATCHSTATE:pos:main:enchères:cartes`, `r` + montant total) — le site officiel n'a pas été atteint ; la sémantique « montants cumulés sur la main » de l'exemple ACPC/Pluribus du tableau est déduite de l'exemple `cr475c/cr1225c`, non de la spec.
- **OHH** : je n'ai pas pu lire le schéma détaillé (objets `rounds`/`actions`, liste des types d'action), ni confirmer qui maintient la spec (PokerTracker/Hold'em Manager) ; pas de comptage de caractères mesuré.
- **Non couverts faute de source exploitable** : éditeurs de replayer de PokerTracker/Hold'em Manager, DeepSolver, Odin, GTO+, formats de publication Upswing/Run It Once/2+2, sténo des reporters CardPlayer/PokerNews, ShareMyPair, LiveHands, Poker Bankroll Tracker (le listing trouvé n'a pas pu être rattaché de façon sûre à une URL).
- **Lichess** : pages officielles inaccessibles (403) ; le comportement exact (validation automatique dès que le coup est non ambigu) n'est pas confirmé.
- **KLM** : la valeur H (déplacement main clavier ↔ souris, classiquement 0,4 s) n'a pas été revérifiée ; aucune mesure réelle sur la notation proposée — les temps sont des prédictions KLM pour un utilisateur entraîné et sans erreur, à valider par un test chronométré sur 20 mains.
- **Dictée en français** : aucune donnée sur le taux d'erreur de la Web Speech API sur le vocabulaire poker, ni sur la disponibilité fr-FR on-device ; débit de parole non sourcé.
- **AZERTY** : le comportement de `KeyboardEvent.code` selon navigateurs/dispositions (Mac AZERTY notamment) est à tester.

---

## B. Écran de résultat, bilan de session et mode quiz

### Takeaway

Les références (GTO Wizard pour la stratégie, Chess.com/Lichess pour la revue de partie) convergent vers un même schéma : verdict immédiat par décision (étiquette + EV perdue), détail en divulgation progressive (barre de mix, EV par action, matrice 13×13, classes de mains), liste des mains triée par EV perdue, et entraînement ciblé sur ses propres erreurs. Pour l'« approché puis exact », GTO Wizard fournit lui-même un précédent (solutions pré-calculées les plus proches jusqu'à la turn, river recalculée exactement) ; nous proposons de rendre cet état explicite par un badge à trois états et un indicateur « décision serrée ».

### Cited Findings

**B.1 — Présentation de la stratégie (GTO Wizard, mode étude)**

- Onglet Strategy : la matrice de mains affiche les actions et tailles de mise de la main sélectionnée ; le panneau « Summary » liste **stratégie, poids dans la range, EV (en bb), equity (EQ), EQR (réalisation d'equity)** et des scores de « Value/Trash removal » (bloqueurs) ; la matrice peut basculer entre fréquences, **« Strategy + EV »** (stratégie colorée + EV de chaque action) et **« Strategy + EQ »**. — [GTO Wizard Help, Study Mode](https://help.gtowizard.com/study-mode/) (pages d'aide parfois anciennes de plus de 2 ans)
- Onglet Ranges : les ranges des deux joueurs côte à côte, filtres par tranches d'equity et classes de mains, copie des ranges au format Pio/GTO+, graphe d'equity. — [GTO Wizard Help, Study Mode](https://help.gtowizard.com/study-mode/)
- Onglet Breakdown : pour une ou plusieurs actions sélectionnées, part de chaque catégorie de mains dans la range et fréquence d'action par catégorie ; graphiques de type « Manhattan » où chaque combo est trié par equity avec sa stratégie. — [GTO Wizard Help, Breakdown Tab](https://help.gtowizard.com/breakdown-tab/)

**B.2 — Notation des décisions et entraînement (GTO Wizard)**

- Catégories de coups : **Best** = « le coup de plus haute fréquence (ou la meilleure action selon ton RNG) » ; **Correct** = coups joués à une certaine fréquence sans être « best » ; **Inaccuracy** = coups joués **moins de 3,5 % du temps** en GTO mais sans perte d'EV significative ; **Wrong** = coups jamais joués en GTO ; **Blunder** = coups jamais joués **et** qui perdent une EV significative. Le seuil d'EV « significative » n'est pas chiffré. — [GTO Wizard Help, Measure Performance](https://help.gtowizard.com/measure-performance/)
- GTOW Score : chaque coup reçoit une valeur entre −100 % et +100 % (formule non publiée). Statistiques affichées : **EV perdue totale** (en bb, aussi exprimable en % du pot), **EV perdue moyenne par main**, **par erreur**, **écart moyen de fréquence** ; page de stats filtrable par format et date avec répartition par type de pot ; mains jouées triables par EV perdue, date, écart de fréquence ; sessions avec EV perdue et score. — [GTO Wizard Help, Measure Performance](https://help.gtowizard.com/measure-performance/)
- Trainer : trois modes (**Full Hand**, **Street**, **Spot** = « répéter un seul point de décision ») ; configuration du format, de la profondeur, du point de départ, des actions, des positions (alternance possible), des boards/textures ; sélection des mains distribuées, dont un bouton **« Only Close Decisions »** (mains où les actions ont une EV proche). — [GTO Wizard Help, How To Use the Trainer](https://help.gtowizard.com/how-to-use-the-trainer/)
- Trainer : **RNG** = tirage 1–100 affiché par une icône de dé (modes High/Low : l'action la plus agressive va aux tirages hauts/bas) ; quand le RNG est actif, l'action désignée par le tirage est le « best ». **Niveaux de difficulté** : Standard (taille exacte), Grouped (petite/moyenne/grosse/overbet), Simple (miser-relancer / check-call / fold). **Timebank** 7, 15 ou 25 s. Pause après chaque action ou seulement après une erreur ; un « learning mode » ouvre automatiquement le panneau d'info (ranges, stratégie) à la pause. Les actions de basse fréquence sont notées selon leur pourcentage ; « les blunders perdent des points selon leur perte en pourcentage du pot ». — [GTO Wizard Help, How To Use the Trainer](https://help.gtowizard.com/how-to-use-the-trainer/)
- Un outil concurrent (poker.academy) note chaque décision selon l'EV abandonnée **rapportée au pot** et alimente des statistiques de précision et d'EV perdue moyenne. — [poker.academy, guide Practice](https://poker.academy/blog/post/practice-full-hand-training-guide)

**B.3 — Modèle « revue de partie » des échecs**

- Chess.com classe chaque coup selon la perte d'« expected points » (probabilité de gain estimée à partir de l'évaluation moteur **et du classement du joueur** ; 1,00 = toujours gagnant, 0,50 = égal) : Best 0,00 ; Excellent 0,00–0,02 ; Good 0,02–0,05 ; **Inaccuracy 0,05–0,10 ; Mistake 0,10–0,20 ; Blunder 0,20–1,00**. Catégories hors barème : Brilliant (bon sacrifice de pièce), Great (coup critique, seul bon coup), **Miss** (occasion manquée de punir une erreur adverse). — [Chess.com Support](https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-and-etc)
- Lichess : fonction « Learn from your mistakes » (rejouer ses propres erreurs depuis l'analyse) ; selon une réponse du staff rapportée en forum, elle inclut les imprécisions mais **pas toutes** les erreurs ; des utilisateurs décrivent des seuils de perte de chances de gain de **10 % (imprécision), 20 % (erreur), 30 % (gaffe)** — non officiel, d'autres fils donnent des seuils en pions différents. — [Blog Lichess (page non lue : 403, existence confirmée par la recherche)](https://lichess.org/@/lichess/blog/learn-from-your-mistakes/WFvLpiQA) ; [Forum Lichess (non officiel ; fil exact des seuils à confirmer)](https://lichess.org/forum/general-chess-discussion/what-are-the-differences)

**B.4 — Précédent « approché puis exact »**

- GTO Wizard Analyzer : du préflop à la turn, comparaison avec la solution pré-calculée **la plus proche** (profondeur, tailles de mise) ; à la river, **calcul avec les tapis et mises exacts**, ce qui « peut produire des écarts » avec le navigateur de solutions ; certaines mains n'ont qu'une solution partielle (ex. quand le joueur prend une action jamais jouée en GTO). — [GTO Wizard Help, upload](https://help.gtowizard.com/how-to-upload-your-hand-histories/) ; [GTO Wizard Help, Analyze Mode](https://help.gtowizard.com/analyze-mode-guide/)

### Inferences

**B.5 — Enseignements pour notre outil**

- Le découpage GTO Wizard « fréquence d'abord, EV ensuite » (un coup rare mais sans perte d'EV = simple imprécision) convient mal à l'objectif de l'utilisateur (« le meilleur coup », note façon échecs, EV perdue en bb). Mieux vaut **classer d'abord par EV perdue** (en bb et en % du pot, comme poker.academy et la statistique « EV loss » de GTO Wizard) et n'utiliser la fréquence que comme information secondaire (« coup joué 4 % du temps par le solveur »). Les seuils exacts relèvent du chercheur « méthodologie d'analyse ».
- La catégorie **« Miss »** de Chess.com n'a pas d'équivalent en poker GTO mais en a un en mode exploitant (profils d'amis) : « tu n'as pas puni un adversaire qui paie trop ». À réserver à la V2/V3.
- Le « RNG » de GTO Wizard est une bonne réponse UX aux stratégies mixtes en quiz : sans dé, tout coup du mix doit être accepté comme correct ; avec dé, il y a un unique « meilleur » coup.
- Pour un débutant-intermédiaire en partie privée, le niveau « Simple/Grouped » est le bon défaut : choisir **l'action** avant la taille.

**B.6 — [PROPOSITION] Écran de résultat (une décision)**

Principes : (1) le coup recommandé est lisible en moins d'une seconde ; (2) le verdict sur le coup joué est juste en dessous ; (3) tout le reste est en divulgation progressive, pilotable au clavier ; (4) l'état approché/exact est toujours visible mais discret.

```
┌───────────────────────────────────────────────────────────────────────────────────────┐
│ ◀ ▶  Main 7/12 · River · J♣   K♥7♠2♦ 9♠ J♣   pot 1 700 (8,5 bb)                       │
│ Marc (BB) mise 900 (53 %) → à toi, bouton, A♠J♦, tapis 5 600 (28 bb)                   │
│                                                                                       │
│      ▶  PAYER                                         [≈ Approché · affinage 62 %]    │
│                                                                                       │
│  Ton coup : Payer   ✓ Meilleur coup   EV perdue 0,00 bb                               │
│                                                                                       │
│  Mix GTO   Payer 71 % ████████████████████░░░░░░░░ Passer 29 %   Relancer 0 %         │
│  EV (bb)        +1,32                              0,00            −2,10              │
│                                                                                       │
│  ┌ Grille 13×13 : ta range ici (couleur = action, hauteur = poids) ┐  AJo : payer 71 %│
│  │ AA AKs AQs …                                                    │  equity 34 %     │
│  │ AKo KK  KQs …                                                   │  bloqueurs : J   │
│  └─────────────────────────────────────────────────────────────────┘                  │
│  [G] ma range / range adverse   [E] couleur = EV   [C] classes de mains               │
│  ▸ Pourquoi ce coup ?  (Espace)                                                       │
│  ←/→ décision précédente/suivante · ↑/↓ main · Q : rejouer en quiz                    │
└───────────────────────────────────────────────────────────────────────────────────────┘
```
(Valeurs fictives, pour illustrer la mise en page.)

- **Coup recommandé** : l'action de plus haute EV pour la main du héros ; si l'écart d'EV entre les deux meilleures actions est sous un seuil (ex. < 0,05 bb), afficher « PAYER ou PASSER (indifférent) » plutôt qu'un faux absolu, avec la fréquence du mix.
- **Verdict** : icône + libellé + EV perdue en bb (et en % du pot au survol). Libellés français proposés : « Meilleur coup », « Bon coup », « Imprécision », « Erreur », « Grosse erreur ».
- **Barre de mix** : segments colorés par action (code couleur constant dans toute l'app : rouge = mise/relance, plus foncé pour les grosses tailles ; vert = check/call ; bleu = fold), EV de chaque action alignée dessous.
- **Grille 13×13** : chaque case remplie par empilement des couleurs d'action proportionnel aux fréquences ; la case de la main du héros est encadrée ; bascule ma range / range estimée de l'adversaire ; bascule couleur = EV ; survol/flèches = détail d'une main ; filtre par classes de mains (top paire, tirage, air…).
- **Badge d'état** (3 états) : « ≈ Approché » (source : bibliothèque, spot voisin — au survol : « tapis 30 bb au lieu de 32 ; mise 50 % au lieu de 53 % ; flop K72 arc-en-ciel le plus proche ») → « ⟳ Affinage… xx % » → « ✓ Exact » (au survol : précision du calcul). Si l'affinage **change** le coup recommandé : ne pas remplacer silencieusement ; bandeau « Affiné : le coup recommandé passe de Payer à Passer (écart 0,04 bb, décision serrée) ». Si le spot ne peut pas être affiné (ex. 3-way postflop) : badge permanent « ≈ Approché (méthode simplifiée) ».
- **Squelettes** : la grille et les EV par action peuvent apparaître en grisé pendant le chargement, mais le coup recommandé approché doit s'afficher immédiatement (exigence du brief : ne jamais attendre).

**B.7 — [PROPOSITION] Revue d'une main et bilan de session**

Revue d'une main (modèle Chess.com) : une frise des décisions du héros avec pastilles colorées, navigation `←/→`, touche `E` = « erreur suivante », bouton « Rejouer mes erreurs » (transforme chaque erreur de la main en question de quiz).

```
Main 7 · A♠J♦ au bouton · 100/200                           EV perdue : 0,85 bb
 Préflop ✓ relance 450   Flop ?! mise 350   Turn ✓ check   River ✓ payer
          Meilleur coup        Imprécision −0,85 bb
```

Bilan de session :

```
┌ Bilan · « Vendredi chez Marc » · 12 mains · 31 décisions ─────────────────────────────┐
│ EV perdue totale 6,4 bb   ·   par main 0,53 bb   ·   par erreur 1,6 bb                │
│ ✓ 22 meilleurs coups · 5 bons coups · 2 imprécisions · 1 erreur · 1 grosse erreur     │
│                                                                                       │
│ Tes 3 fuites principales                                         EV perdue   mains    │
│ 1. Tu paies trop à la river face à une grosse mise                −2,9 bb     3       │
│ 2. Tu ne défends pas assez ta grosse blinde face au bouton        −1,8 bb     4       │
│ 3. Tu ne pousses pas assez à moins de 12 bb en petite blinde      −1,1 bb     2       │
│                                              [Entrée] voir les mains · [Q] s'entraîner│
│ Par street : Préflop −2,1 · Flop −0,9 · Turn −0,3 · River −3,1                        │
│ Par profondeur : < 15 bb −1,4 · 15–40 bb −3,2 · > 40 bb −1,8                          │
│ Mains triées par EV perdue ▾ : #7 −2,1 · #3 −1,6 · #11 −0,9 · …                       │
│ ⚠ 12 mains : tendances indicatives seulement                                          │
└───────────────────────────────────────────────────────────────────────────────────────┘
```
(Valeurs fictives.)

- Chaque « fuite » est une règle nommée (catégorie de spot × sens de l'écart) avec EV perdue cumulée, nombre de mains et lien vers ces mains ; phrases en français direct (« tu paies trop », « tu ne défends pas assez »).
- Afficher la taille d'échantillon et un avertissement de prudence : en partie privée, les volumes sont faibles (quelques dizaines de mains par soirée) ; proposer une vue **multi-sessions** cumulée.
- Reprendre les quatre agrégats de GTO Wizard (total, par main, par erreur, écart de fréquence) et ses axes de tri/filtre (date, type de pot).
- Chaque fuite propose un entraînement ciblé : `Q` lance un quiz sur des spots de cette catégorie (les mains de l'utilisateur d'abord, puis des spots voisins de la bibliothèque).

**B.8 — [PROPOSITION] Mode quiz (« Que joues-tu ici ? »)**

```
┌ Quiz · Défense de grosse blinde · question 4/20 ──────────────── dé : 37 ── ⏱ 12 s ──┐
│ 3 joueurs · 100/200 · tu es en grosse blinde avec Q♥7♣, tapis 22 bb                   │
│ Le bouton relance à 450 (2,25 bb), la petite blinde passe.                            │
│                                                                                       │
│   [F] Passer        [C] Payer        [R] Relancer        [A] Tapis                    │
└───────────────────────────────────────────────────────────────────────────────────────┘
          ↓ après réponse
│ ✗ Erreur · tu as passé · le solveur paie (100 %) · EV perdue 0,42 bb                  │
│ ▸ Pourquoi ? (Espace)     [Entrée] suivante     [V] voir la grille                    │
```

- Sources de questions : (1) **mes erreurs** (prioritaires), (2) spots voisins de mes fuites, (3) presets (push/fold HU par profondeur, défense de BB, c-bet sur flops types), (4) décisions serrées (équivalent de « Only Close Decisions »).
- Niveaux : « Simple » (action seule, défaut), « Tailles groupées », « Taille exacte » ; chrono optionnel (15 s par défaut, désactivable) ; dé 1–100 optionnel pour les stratégies mixtes (sans dé : toute action du mix au-dessus d'un seuil de fréquence est acceptée).
- Correction immédiate au format de l'écran de résultat réduit (verdict, EV perdue, coup du solveur), explication dépliable, raccourcis clavier à une touche identiques à ceux de la saisie (`F`, `C`, `X`, `A`).
- Fin de série : score (% de meilleurs/bons coups), EV perdue moyenne par question, liste des questions ratées avec « Refaire les erreurs ».
- Répétition espacée (reprogrammer une question ratée à J+1, J+3, J+7) : simple à ajouter, mais je n'ai trouvé aucune source montrant qu'un outil de poker le fait — à présenter comme une idée, pas comme un standard.

### Gaps

- **DeepSolver, Odin, GTOBase, PioViewer, GTO+** : aucune page consultée ; leur mise en page (barre de stratégie, EV, coloration de la grille, graphes d'equity) n'est pas documentée ici.
- GTO Wizard : formule du GTOW Score et seuil d'EV « significative » non publiés ; existence d'un mode « drill de mes erreurs » ou de répétition espacée non confirmée (la page Trainer mentionne seulement la relecture d'une main depuis l'historique) ; les repères « > 85 % bon, 90–95 % régulier solide, > 95 % excellent » apparaissent dans un résultat de recherche attribué à un guide GTO Wizard, sans que j'aie pu identifier la page exacte.
- Raccourcis clavier de GTO Wizard : non trouvés.
- Lichess : seuils officiels de classification non vérifiés (forum uniquement, valeurs contradictoires selon les fils) ; pas de source consultée sur l'indicateur de profondeur du moteur (« profondeur 18 → 30 ») comme précédent d'affinage progressif.
- Aucune étude d'utilisabilité trouvée comparant des présentations de stratégies mixtes pour des joueurs non experts.

---

## C. Explications en langage clair (« Pourquoi ce coup ? »)

### Takeaway

La littérature 2025–2026 est constante : les LLM seuls jouent mal au poker (au mieux −16 bb/100 contre GTO Wizard AI) et se trompent même sur la lecture des cartes, mais ils **expliquent** correctement quand un moteur déterministe leur fournit les faits. Le schéma sûr et gratuit est donc : **templates déterministes alimentés par des métriques calculées par le solveur** (instantané, 0 €, fiable), avec en option une reformulation/dialogue par un petit LLM cantonné à une fiche de faits et contrôlé par un validateur — coût de l'ordre de **0,10 à 0,60 $ pour 1 000 explications** sur les modèles les moins chers, ou 0 € sur un free tier.

### Cited Findings

**C.1 — Ce que font les outils existants**

- Une revue 2026 des « AI poker trainers » note que GTO Wizard présente « GTO Wizard AI » comme un **solveur**, pas un chatbot, et ne trouve pas de coach par modèle de langage sur ses pages ; le tableau public de suggestions de GTO Wizard contient une demande d'assistant expliquant les décisions du solveur en langage clair (statut non vérifié, page inaccessible). — [aitoolsbakery (revue tierce)](https://aitoolsbakery.com/?p=19102) ; [GTO Wizard feedback #716](https://gto-wizard.nolt.io/716)
- EdgeCore (annoncé pour le 29 juin 2026) : coach vocal relié à « un puissant moteur de poker déterministe » (equity exacte, outs, cotes du pot, SPR, range contre range) ; l'éditeur affirme que ce moteur « empêche l'IA d'halluciner ou d'inventer des stratégies » — affirmation du vendeur, sans preuve indépendante ni description du mécanisme. — [PokerNews, EdgeCore](https://www.pokernews.com/poker-tools/edge-core/)
- D'autres produits revendiquent des explications conversationnelles (Poker Coach+ : IA conversationnelle + « insights » de solveur ; Jenova : langage simple et exemples concrets) — déclarations d'éditeurs non vérifiées ; un tutoriel grand public décrit la construction d'un coach avec ChatGPT. — [App Store, Poker Coach+](https://apps.apple.com/us/app/-/id6746586602) ; [Jenova](https://www.jenova.ai/en/resources/ai-poker-coach) ; [PokerListings](https://www.pokerlistings.com/blog/how-to-build-an-ai-poker-coach-with-chatgpt)
- GTO Wizard expose déjà, par main, les métriques qui servent de matière première à une explication : EV, equity, **EQR**, poids dans la range, scores de retrait de value/trash (bloqueurs), répartition par classes de mains et distribution d'equity. — [GTO Wizard Help, Study Mode](https://help.gtowizard.com/study-mode/) ; [GTO Wizard Help, Breakdown Tab](https://help.gtowizard.com/breakdown-tab/)

**C.2 — Fiabilité des LLM en poker**

- **PokerBench** (AAAI 2025 ; 1 000 spots préflop + 10 000 postflop) : « tous les LLM de pointe sous-performent en poker optimal ». Meilleur modèle non entraîné, GPT-4 : 53,55 % d'*exact match* et 65,54 % de précision sur l'action ; Llama-3-70B : 39,16 % / 49,78 % ; ChatGPT 3.5 : 29,96 % / 39,69 %. Llama-3-8B affiné : 78,26 % / 80,64 %, mais il perd quand même contre GPT-4 en jeu réel (22,20 bb/100 pour GPT-4 sur 1 000 mains). — [arXiv 2501.08328](https://arxiv.org/html/2501.08328v2)
- **GTO Wizard Benchmark** (mars 2026 ; HU NLHE 200 bb, 5 000 mains par modèle, sans outil) : meilleur LLM, GPT-5.3 (raisonnement « Extra High ») : **−16 ± 3,0 bb/100** ; Claude Opus 4.6 : −20,4 ± 8,6 ; Gemini 3.1 Pro : −30,8 ; GPT-4 : −136,2 ; à comparer à « toujours passer » : −64,6. — [arXiv 2603.23660](https://arxiv.org/html/2603.23660)
- Même source : le meilleur modèle **se trompe sur sa propre main dans ~2 % des cas** (suited/offsuit), erreur présente chez tous les LLM évalués ; exemples de raisonnements fondés sur des cartes ou un board mal lus (8c7s décrit comme « 86s ») ; les LLM raisonnent **main par main et non en ranges**, avec « nettement moins de mixage stratégique ». Le papier ne mesure pas systématiquement les justifications hallucinées (quelques exemples seulement). — [arXiv 2603.23660](https://arxiv.org/html/2603.23660)
- **PokerSkill** (mai 2026) : nomme le « decision-binding problem » — le modèle sait expliquer les concepts isolément mais échoue à choisir celui qui gouverne la décision. Remède : un **moteur de contexte déterministe** qui étiquette texture du board, classe de main, ligne d'action et SPR, une bibliothèque de règles expertes dont seuls les fragments pertinents sont fournis, et un **validateur** de la sortie JSON (repli dans < 0,1 % des mains). Résultat : pertes réduites de 49–61 % (GPT-5.5 : −57 ± 21 mbb/main contre −132 ± 25 avec l'invite par défaut). La bibliothèque de règles **sans LLM** fait −132 ± 19 mbb/main. Le papier n'évalue pas la fidélité des explications. — [arXiv 2605.30094](https://arxiv.org/html/2605.30094v1)

**C.3 — Prix des API au 30/11/2026 (USD par million de tokens, entrée / sortie)**

- **Anthropic** : Claude Haiku 5.5 **0,10 / 0,50** (invites ≤ 100 000 tokens) ; Haiku 4.5 1 / 5 ; Sonnet 5.5 2 / 10 ; Opus 5.5 4 / 20 ; Fable 5.2 8 / 40. Lecture de cache = 0,1 × le prix d'entrée (0,05 × sur Sonnet/Opus 5.5) ; **Batch API : −50 %** sur l'entrée et la sortie ; le tokenizer des modèles 4.7+ produit ~30 % de tokens en plus pour un même texte ; « les nouveaux utilisateurs reçoivent des crédits gratuits » (montant non précisé). — [Claude Docs, Pricing](https://platform.claude.com/docs/en/about-claude/pricing)
- **Google Gemini** (niveau payant) : Gemini 2.5 Flash-Lite 0,10 / 0,40 ; Gemini 3.1 Flash-Lite 0,25 / 1,50 ; Gemini 3.5 Flash-Lite 0,30 / 2,50 ; Gemini 3.6 et 3.8 Flash 0,75 / 3,75 (**passent à 1,50 / 7,50 le 1er janvier 2027**) ; Gemini 4 Hydrogen 1,50 / 7,50 ; Gemini 4 Carbon/Argon 2 / 10 (4 / 20 au 1er déc. 2026). Batch ≈ −50 %. **Un niveau gratuit existe** pour 2.5 Flash-Lite, 3.1 Flash-Lite, 3.5 Flash-Lite, 3.6/3.8 Flash, 3 Flash Preview et 4 Hydrogen ; le contenu du niveau gratuit **sert à améliorer les produits Google**. — [Google AI Studio, Pricing](https://aistudio.google.com/docs/pricing)
- Limites du niveau gratuit Gemini : la page officielle renvoie à AI Studio pour les valeurs par modèle (limites par projet, remise à zéro quotidienne à minuit, heure du Pacifique) ; un comparatif tiers donne **5–15 requêtes/min et 20–1 500 requêtes/jour** selon le modèle ; un fil de forum rapporte une baisse des quotas gratuits. — [Google AI Studio, Rate limits](https://aistudio.google.com/docs/rate-limits) ; [OpenRouter, comparatif (màj 24/09/2026)](https://openrouter.ai/blog/tutorials/free-llm-apis-compared/) ; [Forum Google AI](https://discuss.ai.google.dev/t/clarification-on-gemini-api-free-tier-quota-reduction-and-paid-tier-stability/112941)
- **OpenAI** : GPT-5 mini 0,25 / 2,00 (cache 0,025 ; batch 0,125 / 1,00) ; GPT-5 nano 0,05 / 0,40 ; un tableau tiers daté du 31/10/2026 donne gpt-5.4-mini 0,75 / 4,50 et gpt-5.4-nano 0,20 / 1,25. La page tarifaire grand public d'OpenAI mentionne des modèles plus récents (GPT-6.1 Sol, GPT-6 Astra, GPT-5.6 Sol/Luna) sans prix API. — [OpenAI, GPT-5 mini](https://developers.openai.com/api/docs/models/gpt-5-mini) ; [developersdigest, GPT-5 nano (tiers)](https://www.developersdigest.tech/models/gpt-5-nano) ; [morphllm (tiers, fiabilité incertaine)](https://morphllm.com/openai-api-pricing) ; [openai.com/api/pricing](https://openai.com/api/pricing/)
- **Free tiers** (comparatif OpenRouter, vérifié sur des sources de mars–avril 2026, « les limites changent souvent ») : OpenRouter modèles `:free` **20 req/min, 50 req/jour (1 000/jour après 10 $ d'achat cumulé)** ; Groq **30 req/min, 1 000 req/jour** ; Mistral (palier « Experiment ») **~1 milliard de tokens/mois, mais opt-in à l'entraînement sur les données** ; Cerebras 30 req/min, ~1 M tokens/jour ; Cloudflare Workers AI ~10 000 « neurons »/jour ; GitHub Models 15 req/min, 150–1 000 req/jour ; NVIDIA NIM ~1 000 req/jour ; aucune carte bancaire requise pour ceux-ci. — [OpenRouter, comparatif](https://openrouter.ai/blog/tutorials/free-llm-apis-compared/) ; [OpenRouter docs, limits](https://openrouter.ai/docs/api/reference/limits.md)
- Groq : chiffres divergents selon les sources (14 400 req/jour dans un blog plus ancien ; 1 000 req/jour, 8 000 tokens/min et 200 000 tokens/jour pour `gpt-oss-120b` dans des sources de sept. 2026) ; Groq précise que les limites réelles sont celles affichées dans la console du compte. — [Groq community](https://community.groq.com/t/what-are-the-rate-limits-for-the-groq-api-for-the-free-and-dev-tier-plans/42) ; [apidog](https://apidog.com/blog/groq-api-free/)

**C.4 — LLM local sur le matériel disponible**

- MacBook M2 8 Go : mesures communautaires (MLX) pour Qwen3.5-4B : **30,4 tokens/s** en génération avec 4 k de contexte (pic mémoire 4,2 Go) et **18,2 tokens/s** avec 8 k de contexte (pic 4,6 Go). Un site d'estimation annonce 52–62 tokens/s pour des modèles 4B en Q4_K_M via Ollama, mais ce sont des **estimations**, pas des mesures. Source unique et communautaire : à re-mesurer sur la machine. — [oMLX benchmarks (fiches communautaires ; correspondance fiche ↔ mesure à confirmer)](https://omlx.ai/benchmarks/r2k5f267) ; [oMLX benchmarks](https://omlx.ai/benchmarks/vyombf3d) ; [llmcheck (estimations)](https://llmcheck.net/models/qwen-3-4b-on-m2/)
- RTX 2080 8 Go : un agrégateur (méthodologie inconnue) indique ~58 tokens/s pour Qwen2.5 7B Instruct Q4_K_M (5,8 Go) et ~59 tokens/s pour Mistral 7B Q4_K_M (6,8 Go) ; aucune mesure llama.cpp vérifiable trouvée pour cette carte (le tableau communautaire de référence est la discussion GitHub citée). — [llmrun.dev](https://llmrun.dev/gpu/rtx-2080?models-page=13) ; [llama.cpp, discussion #15013](https://github.com/ggml-org/llama.cpp/discussions/15013)

### Inferences

**C.5 — [CALCUL] Coût par explication (≈ 400 tokens d'entrée + ≈ 200 tokens de sortie)**

Formule : 400 × prix_entrée/10⁶ + 200 × prix_sortie/10⁶. Colonne « sortie × 3 » = marge si le modèle consomme des tokens de réflexion facturés comme sortie, ou si le tokenizer gonfle le texte français.

| Modèle (prix du 30/11/2026) | Par explication | Pour 1 000 | Pour 1 000 (sortie × 3) |
|---|---:|---:|---:|
| GPT-5 nano (0,05 / 0,40) | 0,00010 $ | **0,10 $** | 0,26 $ |
| Gemini 2.5 Flash-Lite (0,10 / 0,40) | 0,00012 $ | **0,12 $** | 0,28 $ |
| Claude Haiku 5.5 (0,10 / 0,50) | 0,00014 $ | **0,14 $** | 0,34 $ |
| gpt-5.4-nano (0,20 / 1,25) — source tierce | 0,00033 $ | 0,33 $ | 0,83 $ |
| Gemini 3.1 Flash-Lite (0,25 / 1,50) | 0,00040 $ | 0,40 $ | 1,00 $ |
| GPT-5 mini (0,25 / 2,00) | 0,00050 $ | 0,50 $ | 1,30 $ |
| Gemini 3.5 Flash-Lite (0,30 / 2,50) | 0,00062 $ | 0,62 $ | 1,62 $ |
| Gemini 3.8 Flash (0,75 / 3,75 ; × 2 au 01/01/2027) | 0,00105 $ | 1,05 $ (2,10 $ en 2027) | 2,55 $ |
| Claude Haiku 4.5 (1 / 5) | 0,0014 $ | 1,40 $ | 3,40 $ |
| Claude Sonnet 5.5 (2 / 10) | 0,0028 $ | 2,80 $ | 6,80 $ |
| Claude Opus 5.5 (4 / 20) | 0,0056 $ | 5,60 $ | 13,60 $ |

- Usage réaliste : quelques dizaines de décisions par session → même à 1 000 explications par an, le coût est **inférieur à 1 $ par an** sur un petit modèle. La contrainte « budget zéro » est tenue en pratique par un free tier (Gemini Flash-Lite, Groq, OpenRouter `:free` à 50 req/jour) ou par les crédits d'accueil.
- **Mise en cache des invites** : sans intérêt ici — l'invite (~400 tokens) est trop courte pour le cache des fournisseurs (la documentation Claude embarquée dans Claude Code indique un préfixe cacheable minimal de 512 à 4 096 tokens selon le modèle). Le bon levier est un **cache applicatif** : clé = hachage de la fiche de faits → texte généré, stocké avec la solution. Pour pré-générer en masse les explications de la bibliothèque, l'API Batch divise le prix par deux.
- Sur les modèles Claude récents, la réflexion est activée par défaut et facturée comme de la sortie (source : même référence embarquée) ; pour une tâche de reformulation, régler l'effort au plus bas.
- **Confidentialité** : les free tiers Google et Mistral réutilisent les données pour l'entraînement ; ici les données envoyées ne sont que des métriques de poker anonymes (aucun nom de joueur à inclure dans la fiche de faits) — risque faible mais à signaler à l'utilisateur.

**C.6 — Tableau comparatif des approches**

| Approche | Coût | Latence | Fiabilité factuelle | Qualité de langue | Dépendances | Verdict |
|---|---|---|---|---|---|---|
| **1. Templates + métriques** | 0 € | < 10 ms (hors calcul des métriques) | Maximale : chaque phrase est déclenchée par une condition sur un chiffre calculé | Correcte mais répétitive ; limitée aux cas prévus | Aucune | **Socle V1** |
| **2a. LLM API « verbalisateur »** (faits fournis, validateur) | ≈ 0,10–0,60 $ / 1 000 (petits modèles) ; 0 € en free tier | ~1–3 s (ordre de grandeur, non mesuré) | Bonne si validateur ; résidu d'erreurs de formulation | Très bonne en français | Internet, clé API, quotas | **Option V2** (reformulation, questions de suivi) |
| 2b. LLM API « raisonneur » (sans faits solveur) | idem ou plus (gros modèles) | 2–30 s | **Insuffisante** : −16 bb/100 au mieux, ~2 % de cartes mal lues | Très bonne (et donc trompeuse) | Internet | **À exclure** |
| **3a. LLM local M2 8 Go** (modèle ~4B quantifié, MLX/llama.cpp) | 0 € | 200 tokens à 18–31 tokens/s ≈ **6,5–11 s** | Plus faible qu'un modèle API ; validateur indispensable | Français de petits modèles non évalué | Mac allumé ; **4,2–4,6 Go de RAM** en concurrence avec le solveur | Possible la nuit en lot, peu pratique en interactif |
| 3b. LLM local RTX 2080 (7–8B Q4) | 0 € | ≈ 3,5 s à ~58 tokens/s (chiffre non vérifié) | idem | Meilleure qu'en 4B (non évalué) | PC allumé ponctuellement | Lot uniquement |
| 3c. VPS (2 vCPU, 2,3 Go libres) | — | — | — | — | — | Irréaliste (mémoire) |

**C.7 — [PROPOSITION] Architecture recommandée : faits → templates → (option) reformulation contrôlée**

1. **Fiche de faits** (JSON) calculée de façon déterministe pour chaque décision, à partir du nœud résolu et du moteur de règles. Métriques proposées et coût de calcul attendu (estimation de notre part, à valider avec le chercheur « moteur ») :

| Fait | Définition | Coût |
|---|---|---|
| Cotes du pot, MDF, alpha | appel/(pot+mise+appel) ; pot/(pot+mise) ; mise/(pot+mise) | arithmétique |
| SPR, tapis effectif en bb | tapis restant / pot | arithmétique |
| EV de chaque action, écart d'EV, indifférence | sorties directes du solveur ; indifférent si écart < seuil | gratuit |
| Fréquences du mix (main et range entière) | sorties du solveur | gratuit |
| Avantage de range | equity moyenne range héros vs range adverse | quasi gratuit si le solveur fournit l'equity par main ; sinon énumération (river immédiate, flop plus lourd) |
| Avantage de nuts | part de chaque range dans les x % de mains les plus fortes (ex. brelan ou mieux) | tri des combos par force |
| Classe de main et de texture | top paire, tirage, air… ; board sec/coordonné, arc-en-ciel/bicolore/monochrome, apparié, hauteur | règles locales |
| Bloqueurs / débloqueurs | variation du nombre de combos adverses de value/bluff causée par les cartes du héros | comptage sur la range adverse |
| Range polarisée ou condensée | forme de la distribution d'equity de la range qui mise | histogramme |
| Réalisation d'equity (EQR) | EV / (equity × pot) | division |
| Position, initiative | héros en/hors de position, agresseur de la street précédente | moteur de règles |
| Qualité de la solution | « approchée » (écarts de tapis/mise/board) ou « exacte » | métadonnées |

2. **Sélection de raisons** : une table de règles ordonnées choisit 2 à 4 raisons dominantes (ex. « mise fréquente de toute la range » ⇐ avantage de range > 55 % et petite taille majoritaire). C'est l'équivalent du « moteur de contexte déterministe » de PokerSkill, qui résout le problème de l'association concept ↔ décision.
3. **Templates français** : une phrase par raison, avec variantes de formulation pour limiter la répétition ; structure fixe en trois temps : *le constat chiffré → la conséquence stratégique → ta main en particulier*.
4. **Option LLM** : le modèle reçoit uniquement la fiche de faits et les raisons sélectionnées, avec la consigne « reformule en 3–5 phrases ; n'ajoute aucun fait, aucun chiffre, aucune carte ». Un **validateur** vérifie que tout nombre et toute carte du texte figurent dans la fiche (tolérance d'arrondi), qu'aucune action recommandée ne contredit la fiche, et que la longueur est respectée ; en cas d'échec → **repli sur le template**. Le même canal sert aux questions de suivi (« et si j'avais eu KQ ? » → nouveau calcul de faits, jamais une réponse de tête du LLM).
5. **Honnêteté** : si la solution est « approchée » ou si le spot est à 3 joueurs postflop, l'explication le dit en première ligne.

**C.8 — [PROPOSITION] Exemples de templates (français)**

Les accolades sont des champs de la fiche de faits ; les rendus utilisent des **valeurs d'exemple fictives**, sauf les calculs de cotes qui découlent de la main d'exemple.

*Spot 1 — C-bet sur flop sec avec avantage de range*

```
Sur {board} ({texture}), ta range de relanceur garde l'avantage : {eq_heros} % d'equity
contre {eq_adv} % pour celle de {adversaire}, et tu as {ratio_nuts} fois plus de mains très
fortes ({exemples_nuts}). Le solveur mise donc souvent ({freq_mise} % de la range) et petit
({taille} % du pot) : une petite mise suffit à faire payer cher ses mains faibles.
Avec {main} ({classe_main}), {action} rapporte {ev_action} bb contre {ev_alt} bb pour {alt}.
```
Rendu : « Sur K♥7♠2♦ (flop sec, arc-en-ciel), ta range de relanceur garde l'avantage : 56 % d'equity contre 44 % pour celle de Marc, et tu as 3 fois plus de mains très fortes (AK, KK, 77). Le solveur mise donc souvent (78 % de la range) et petit (33 % du pot) : une petite mise suffit à faire payer cher ses mains faibles. Avec A♠J♦ (hauteur as, tirage couleur par la porte de derrière), miser rapporte 2,9 bb contre 2,7 bb pour checker. »

*Spot 2 — Payer une mise river avec un attrape-bluff (bloqueurs)*

```
{adversaire} mise {mise} dans un pot de {pot} ({pct_pot} %) : tu dois payer {mise} pour gagner
{gain}, il te suffit donc d'avoir raison {cote} % du temps. Face à cette taille, tu dois
défendre au moins {mdf} % de ta range pour que ses bluffs ne soient pas rentables d'office.
{main} bat tous ses bluffs et {phrase_bloqueurs}. Payer rapporte {ev_call} bb de plus que
passer{mention_mix}.
```
Rendu : « Marc mise 900 dans un pot de 1 700 (53 %) : tu dois payer 900 pour gagner 2 600, il te suffit donc d'avoir raison 26 % du temps. Face à cette taille, tu dois défendre au moins 65 % de ta range pour que ses bluffs ne soient pas rentables d'office. A♠J♦ bat tous ses bluffs et ton valet retire une partie de ses mains de value (deux paires avec un valet). Payer rapporte 1,3 bb de plus que passer ; le solveur paie 71 % du temps avec cette main. »

*Spot 3 — Tapis à tapis court*

```
Avec {tapis_bb} bb, tu n'as plus la profondeur pour relancer puis passer : le solveur choisit
entre tapis et passer. {main} fait partie des {pct_range} % de mains poussées depuis
{position}. Quand {adversaire} passe ({freq_fold} % du temps) tu ramasses les blindes
({blindes} bb) sans abattage ; quand il paie, tu gardes {eq_payee} % d'equity. Au total, tapis
rapporte {ev_gain} bb de plus que {alt}.
```
Rendu : « Avec 9 bb, tu n'as plus la profondeur pour relancer puis passer : le solveur choisit entre tapis et passer. K♠9♠ fait partie des 62 % de mains poussées depuis la petite blinde. Quand Marc passe (58 % du temps) tu ramasses les blindes (1,5 bb) sans abattage ; quand il paie, tu gardes 41 % d'equity. Au total, tapis rapporte 0,6 bb de plus que passer. »

*Spot 4 — Défense de grosse blinde*

```
{agresseur} relance à {taille_bb} bb : tu paies {a_payer} bb pour un pot final de {pot_final} bb,
il te faut donc environ {cote} % d'equity brute. {main} a {eq} % contre sa range d'ouverture
({largeur_range} % des mains). {phrase_position} : tu ne réaliseras qu'environ {eqr} % de cette
equity, ce qui {conclusion}. Le solveur défend {freq_def} % de ses mains ici
({freq_call} % en payant, {freq_3bet} % en relançant).
```
Rendu : « Le bouton relance à 2,25 bb : tu paies 1,25 bb pour un pot final de 5 bb, il te faut donc environ 25 % d'equity brute. Q♥7♣ a 39 % contre sa range d'ouverture (55 % des mains). Tu joueras hors de position : tu ne réaliseras qu'environ 70 % de cette equity, ce qui reste suffisant. Le solveur défend 68 % de ses mains ici (55 % en payant, 13 % en relançant). »

Phrases d'état à préfixer selon le cas : « Réponse approchée (solution calculée pour 30 bb au lieu de 32 et une mise de 50 % au lieu de 53 %) — affinage en cours. » ; « Décision serrée : les deux actions sont à moins de 0,05 bb l'une de l'autre, le solveur mélange. » ; « Spot à trois joueurs : résultat approché, moins fiable qu'en tête-à-tête. »

**C.9 — Recommandation**

- **V1** : templates seuls (4 à 8 familles de spots couvrent l'essentiel : ouverture/tapis préflop, défense de blinde, c-bet, face à un c-bet, mise river value/bluff, attrape-bluff river, check-back). Coût nul, réponse instantanée, compatible avec « réponse approchée puis exacte » (le texte se régénère quand la fiche de faits change).
- **V2** : bouton « Reformuler / poser une question » branché sur un petit modèle en API (Claude Haiku 5.5 ou Gemini Flash-Lite en free tier), strictement en mode verbalisateur avec validateur et repli sur template ; cache applicatif.
- **Ne pas** utiliser de LLM local sur le M2 en interactif (latence 6–11 s et 4+ Go de RAM pris au solveur) ; envisageable en lot nocturne ou sur le PC, sans bénéfice clair face à un free tier.
- **Ne jamais** laisser un LLM décider du coup ou inventer une justification stratégique.

### Gaps

- **Aucune évaluation publiée de la fidélité** d'explications de poker générées par LLM à partir de faits solveur (les trois papiers mesurent le jeu, pas l'explication) ; le taux d'erreur résiduel du schéma « verbalisateur + validateur » est donc à mesurer soi-même (ex. 100 fiches de faits relues à la main).
- **GTO Wizard** : je n'ai pas pu confirmer si un assistant d'explication en langage naturel a été lancé entre 2024 et fin 2026 (page de suggestions inaccessible, revues tierces seulement). **PokerSnowie, Octopi Poker, GTO Sensei, Poker Copilot, DeepSolver** : aucune source consultée sur leur mode d'explication.
- **Prix OpenAI** : pas de page officielle de prix API lisible pour les modèles les plus récents (GPT-5.6 / GPT-6.x) ; les chiffres GPT-5 mini/nano et 5.4 viennent en partie de sources tierces de septembre–octobre 2026.
- **Limites exactes des free tiers** au 30/11/2026 : Gemini (valeurs par modèle visibles seulement dans AI Studio ; disponibilité et conditions de données pour un utilisateur en France non vérifiées), Groq (sources contradictoires), Mistral et Cloudflare (chiffres d'un comparatif tiers d'avril–septembre 2026). À relever dans les consoles au moment de l'implémentation.
- **LLM locaux** : pas de mesure llama.cpp vérifiable pour M2 8 Go ni pour RTX 2080 ; aucune donnée sur la **qualité du français** des modèles 3–8B quantifiés pour ce type de texte ; latence des API non mesurée (ordre de grandeur indicatif).
- **Coût de calcul des métriques** (avantage de range au flop, bloqueurs, EQR) dans le moteur retenu : non vérifié ici ; je crois (de mémoire, non vérifié) que `b-inary/postflop-solver` expose l'equity et l'EV par main au nœud courant, ce qui rendrait la plupart des faits quasi gratuits — à confirmer par le chercheur « moteur ».
- Seuils de déclenchement des templates (ex. « avantage de range » à partir de quel écart d'equity) : pas de convention publiée trouvée ; à calibrer sur des solutions réelles.
