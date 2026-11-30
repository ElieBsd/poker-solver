# Mission : recherche et cadrage d'un solveur / IA de poker personnel

Tu vas mener une **recherche approfondie et un cadrage technique** (pas de code) pour un outil d'entraînement au poker que je veux construire ensuite. Ton livrable doit permettre à un développeur expérimenté de démarrer l'implémentation sans revenir vers moi, sauf sur les décisions explicitement listées comme « à trancher par l'utilisateur ».

Rédige le rapport **en français**, en Markdown, avec des tableaux quand c'est utile, des **chiffres** (temps de calcul, RAM, disque, précision) et des **sources citées** (liens) pour chaque affirmation non triviale. Quand une info est incertaine ou datée, dis-le.

---

## 1. Pourquoi cet outil

- Outil **strictement personnel, non commercial**, pour **progresser au poker**, surtout en vue de parties entre amis.
- Je joue aussi un peu en ligne, mais l'outil **ne sera jamais utilisé pendant une partie**. C'est un outil d'étude, comme GTO Wizard ou PioSOLVER.
- Je veux l'outil **le plus fort possible** dans le périmètre ci-dessous, en partant de briques existantes plutôt que de tout réécrire, puis en l'adaptant à mon usage.
- Critère de réussite : je l'utilise avec plaisir et il me fait progresser. Il doit être **rapide à utiliser** et **toujours me mener vers le meilleur coup**.

## 2. Format de jeu à couvrir

- **No-Limit Texas Hold'em** uniquement.
- **2 ou 3 joueurs** (heads-up et 3-handed). Extension à plus de joueurs : non prévue pour l'instant.
- **Format tournoi, « le gagnant rafle tout »** : blindes qui montent, pas de recave. Comme le gagnant prend tout, on raisonne en **chipEV** (pas d'ICM).
- **Pas d'antes.**
- Tapis effectifs de **5 bb à 150 bb**. Les tapis courts (moins de 25 bb) sont les plus fréquents, puisque les blindes montent.
- En partie entre amis, les tailles de mise sont irrégulières (montants en jetons). Il faut les convertir en bb et les ramener aux tailles connues du solveur (*action translation*).

## 3. Fonctionnalités voulues

Par ordre de priorité :

1. **Saisie d'une main après coup, puis analyse.** J'entre ma main, les actions de chacun et la taille des mises. Les adversaires ne montrent quasiment jamais leurs cartes : l'analyse se fait donc **contre leurs ranges**. Chaque décision reçoit une **note façon échecs** (bon coup / imprécision / erreur / grosse erreur), l'**EV perdue** en bb par rapport au meilleur coup, et le coup recommandé.
   - ⚠️ **La saisie est critique.** Elle doit être pensée en profondeur et **extrêmement rapide** : une main complète en quelques secondes, au clavier, avec des valeurs par défaut intelligentes, une auto-complétion des actions évidentes et une conversion des jetons en bb selon le niveau de blindes. Étudie l'état de l'art (GTO Wizard, convertisseurs d'historiques, trackers, notations textuelles compactes) et **propose 2 ou 3 designs de saisie concrets**, avec un exemple de saisie d'une main entière pour chacun.
2. **Bilan d'une session ou de plusieurs** : fuites récurrentes, situations où je perds le plus d'EV, tendances (« tu sur-paies les rivers », « tu ne défends pas assez ta BB »…).
3. **Exploration libre** : j'entre n'importe quelle situation (ranges, tapis, board, historique des actions), entièrement modifiable, avec des presets.
4. **Mode entraîneur / quiz** : « que joues-tu ici ? », puis correction avec la note et l'EV.
5. **Jeu contre un bot** : un bot GTO, plus, de façon secondaire, des bots « profils d'amis ». Retour optionnel après chaque main.
6. **Profils d'adversaires (secondaire, usage rare)** : quelques curseurs simples (paie trop / se couche trop, bluffe trop / pas assez, agressif / passif), éventuellement affinés à partir des mains saisies, pour obtenir la meilleure réponse exploitante en plus de la référence GTO. L'outil doit **rester avant tout généraliste**.

### Affichage des résultats (décision déjà prise, à affiner)
- Le **coup recommandé en gros**, en premier.
- En dessous : le mélange GTO (fréquence de chaque action) et l'**EV de chaque action**, ainsi que la grille 13×13 des ranges.
- Un **panneau dépliable d'explications** en langage clair (« pourquoi ce coup »). Évalue comment les générer : règles et templates fondés sur des métriques (avantage de range, avantage de nuts, equity, SPR…), ou LLM (local ou API). Donne les coûts et la fiabilité de chaque option.
- **Réponse instantanée puis affinage** : l'outil affiche tout de suite la meilleure réponse disponible (bibliothèque pré-calculée ou situation proche) avec un badge « approché », puis affine en arrière-plan et passe à « exact ». L'utilisateur ne doit **jamais attendre** pour avoir un coup à jouer.
- Interface **en français**.

## 4. Contraintes

- **Budget : zéro, idéalement.** Les **free tiers et les essais gratuits** (même temporaires, même ceux qui demandent une carte bancaire) sont acceptables pour faire les gros pré-calculs. Explore-les sérieusement (voir § 6, question 7).
- **Usage personnel non commercial** : les moteurs sous **AGPL** sont utilisables. Vérifie quand même chaque licence.
- **Aucune** lecture d'écran, aucun overlay, aucune connexion à un client de poker, **aucun import d'historiques de sites en ligne**.
- **Rien d'installé sur la machine où je joue en ligne** : l'application tourne sur un serveur et je la consulte dans un navigateur.
- Le mobile **n'est pas une priorité** (consultation occasionnelle possible, sans plus).

### Matériel disponible (specs vérifiées)
| Machine | Specs | Disponibilité |
|---|---|---|
| **MacBook Pro M2** | 8 cœurs (4P + 4E), **8 Go de RAM** unifiée, ~28 Go de disque libre | Souvent allumé, peut calculer la nuit |
| **PC fixe** | 16 Go de RAM, **RTX 2080** (8 Go VRAM) | Allumé ponctuellement |
| **VPS OVH (entrée de gamme)** | 2 vCPU Intel Haswell, **3,7 Go de RAM** (~2,3 Go libres, partagés avec un site perso et un conteneur Docker), ~25 Go de disque libre, Ubuntu 26.04, Docker, Tailscale | 24/7 |

Tous ces appareils sont sur un **réseau Tailscale privé**. L'application doit être accessible **uniquement via Tailscale**, sans exposition publique.

## 5. Architecture de départ (hypothèses à challenger)

Ce sont des propositions. Confirme-les ou remplace-les en justifiant.

- **App web hébergée sur le VPS**, accessible via Tailscale : interface, stockage des mains saisies, **bibliothèque de solutions pré-calculées**, bot, quiz, et petits solves en direct (river, tapis courts) si la RAM le permet.
- **Ouvriers de calcul** : le Mac, le PC, et un serveur gratuit à fort volume de RAM (ex. Oracle Cloud Always Free, ARM 4 cœurs / 24 Go). Ils produisent la bibliothèque hors ligne et traitent à la demande les spots lourds quand ils sont disponibles, via une file de jobs.
- **Moteur en Rust**, en partant de `b-inary/postflop-solver` (DCFR, développement suspendu depuis fin 2023, mais cœur solide) pour le postflop heads-up. **Préflop et 3-handed à écrire** (MCCFR + abstraction ?), car aucune brique open source mature ne semble les couvrir.
- **Python** pour les pipelines de pré-calcul et l'orchestration. **TypeScript** pour l'interface.

## 6. Questions de recherche (le cœur du travail)

1. **État de l'art algorithmique.** CFR, CFR+, DCFR, PCFR+ / variantes récentes, MCCFR, Deep CFR, ReBeL, Student of Games, l'approche de Pluribus (blueprint + recherche à profondeur limitée), et les publications 2024–2026. Lesquels conviennent à **HU** et lesquels à **3 joueurs** (où l'équilibre de Nash n'a pas les mêmes garanties) ? Qu'est-ce que ça implique concrètement pour la qualité des conseils à 3 ?
2. **Inventaire des briques existantes.** postflop-solver, TexasSolver, opensolver, noambrown/poker_solver, OpenSpiel, PokerRL, RLCard, évaluateurs de mains rapides, et tout projet pertinent récent. Pour chacun : langage, licence, état de maintenance, performances, RAM, ce qu'il couvre (préflop/postflop, HU/3-way) et sa réutilisabilité. **Recommande une base** et dis ce qu'il faut écrire soi-même.
3. **Tapis courts et préflop.** Équilibres push/fold et jam/fold HU et 3-handed (littérature, ex. travaux de Ganzfried & Sandholm sur le jam/fold à 3 joueurs), arbres préflop complets entre 5 et 150 bb, discrétisation des profondeurs de tapis (et pour le 3-handed, des **combinaisons** de tapis), interpolation entre points. Taille de la grille, temps de calcul, stockage.
4. **Postflop heads-up.** Isomorphismes de flops (1 755 flops stratégiquement distincts), choix d'un sous-ensemble représentatif, mapping d'un flop quelconque vers le plus proche, tailles de mise retenues, précision visée (exploitabilité en % du pot). Temps et RAM par solve sur un **M2 8 Go**, et sur le VPS pour les petits spots.
5. **Postflop à 3 joueurs : le point dur.** Est-ce faisable sur 8 Go ? Sur 24 Go ? Quelles approches (abstraction agressive, blueprint + search, approximations, réduction à du HU quand un joueur se couche) ? Qualité attendue et temps de réponse.
6. **Plan de pré-calcul chiffré.** Que pré-calculer exactement, et combien d'heures CPU/GPU au total ? Quelle taille sur disque, avec quelle compression et quel format de stockage ? Comment faire tenir la bibliothèque sur le VPS (25 Go de disque libre, RAM limitée) et servir les requêtes vite ?
7. **Puissance de calcul gratuite.** Oracle Cloud Always Free, Kaggle, Google Colab, crédits d'essai (GCP, Azure, AWS, Kamatera 30 jours…), offres étudiantes (GitHub Student Developer Pack, Azure for Students… je suis étudiant), utilisation de la **RTX 2080** (y a-t-il des implémentations GPU de CFR utiles ?). Pour chaque option : capacité réelle, durée, conditions (carte bancaire, risque de facturation automatique, limites de session) et respect des CGU. Propose un **plan de calcul concret** qui reste à 0 €.
8. **Analyse des mains sans voir les cartes adverses.** Comment calculer proprement l'EV perdue et la note d'une décision contre des ranges ? Comment estimer les ranges adverses à partir des actions ? Comment agréger tout ça en bilan de session et en détection de fuites ?
9. **Bot et profils.** Faire jouer le bot vite à partir de la bibliothèque, avec des niveaux de difficulté. Générer des bots « profils » (node locking, stratégies biaisées) et calculer la meilleure réponse exploitante.
10. **Saisie ultra-rapide** : voir § 3.1. Propose 2 ou 3 designs détaillés avec exemples.
11. **Explications en langage clair** : voir § 3, affichage.
12. **Validation et tests.** Comment vérifier que les solutions sont correctes (exploitabilité, comparaison avec des charts publiés ou des outils de référence, cas tests) ?
13. **Stack et déploiement.** Bindings Rust ↔ Python (PyO3 ?), backend, framework front, base de données, file de jobs vers des ouvriers intermittents, Docker sur le VPS, service via Tailscale, sauvegardes.

## 7. Livrable attendu

Un rapport Markdown structuré ainsi :

1. **Résumé exécutif** (une page) : faisabilité, approche recommandée, niveau de force réaliste, principaux risques.
2. **État de l'art** (algorithmes + briques existantes, avec un tableau comparatif).
3. **Architecture recommandée**, avec un schéma (Mermaid ou ASCII) et le rôle de chaque machine.
4. **Compromis chiffrés** : précision, temps de calcul, RAM, disque, par type de spot (préflop, postflop HU court/profond, postflop 3-way).
5. **Plan de pré-calcul et de ressources gratuites.**
6. **Designs UX** : saisie (2-3 options), écran de résultat, panneau d'explications, bilan de session, quiz.
7. **Roadmap V1 / V2 / V3**, avec le contenu de chaque version, l'effort estimé et les dépendances. La V1 doit être **utile rapidement** (par exemple préflop complet + postflop HU + saisie + analyse).
8. **Risques et inconnues**, avec des pistes pour les réduire.
9. **Décisions à trancher par l'utilisateur** : une liste courte, chaque fois avec ta recommandation.
10. **Sources.**

### Où écrire le rapport
Écris le rapport dans `rapport-recherche-solveur-poker.md`, dans le dossier courant. Mets-le à jour au fur et à mesure (pas seulement à la fin), pour qu'un rapport partiel existe si la session est interrompue. Tu peux utiliser des sous-agents pour paralléliser les recherches.

## 8. Hors périmètre

- Écrire du code (uniquement la recherche et le cadrage).
- Toute fonction d'assistance en temps réel, de lecture d'écran, d'intégration avec un client de poker ou d'import d'historiques en ligne.
- Toute technique visant à masquer ou camoufler l'outil.
- Tout usage commercial.
- Les variantes autres que le NLHE, et plus de 3 joueurs (mentionne seulement l'impact futur sur l'architecture).
