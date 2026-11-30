# Bâtir un solveur de poker personnel à zéro euro

*Rapport de recherche et de cadrage technique — NLHE heads-up et 3-handed, tournoi winner-take-all en chipEV, sans antes, 5 à 150 bb. Rédigé le 30 novembre 2026.*

**Conventions de lecture.** Chaque chiffre porte son statut. « Sourcé » : publié par un tiers, avec lien. **[estimation]** : extrapolé par les chercheurs à partir d'un chiffre publié. **[calcul propre]** : obtenu par un petit script écrit pendant la recherche (conservé dans `research_notes/Cadrage solveur poker personnel/scripts_verification/`). **[PROPOSITION]** : choix de conception recommandé, pas un fait. « Non revérifié » : référence classique citée sans réouverture de la page. **Les temps et la RAM par machine sont des extrapolations, jamais des mesures** : le § 4.1 en donne le statut et les benchmarks à lancer. Les fichiers `01` à `09` du dossier de notes contiennent le détail et sont cités ainsi : *(note 04)*.

---

## 1. Résumé exécutif

**Oui, l'outil est faisable à zéro euro pour le heads-up, à un niveau comparable aux solveurs du commerce sur les situations qu'il résout exactement ; à 3 joueurs, il est faisable par couches et sans garantie théorique.** Le prix à payer est du temps de développement : **105 à 166 jours** pour la V1, dont un premier jalon utilisable en 20 à 32 jours (**[estimation]**, § 7).

**Approche recommandée.** Le VPS sert et ne calcule presque pas : un serveur Rust, une bibliothèque de fichiers et un petit solveur plafonné à ~900 Mo, accessibles par Tailscale seulement (§ 3.1). Des ouvriers intermittents (MacBook M2, PC en CPU, Oracle Always Free, VM Spot de l'essai GCP) tirent leurs jobs d'une file et produisent la bibliothèque ; celle de la V1 se calcule sans compte d'essai (§ 3.3, § 5.1). Le moteur postflop heads-up est `b-inary/postflop-solver`, copié à un commit fixe ; le préflop, le 3 joueurs, le format de bibliothèque et la couche produit sont à écrire (§ 2.3). La bibliothèque ne garde que le préflop et la couche flop ; turns et rivers se re-résolvent à la demande, d'où une réponse immédiate « approchée », puis « exacte » (§ 3.5, § 5.2). La saisie est une ligne de texte : 33 frappes pour une main complète (§ 6.1).

**Niveau de force réaliste.** Trois zones se distinguent.

- **Exact.** Le jam/fold heads-up, résolu au tapis exact en 0,45 s à 10 bb en numpy **[calcul propre]** (§ 4.2). Le postflop heads-up, à 0,3 % du pot pour la couche flop, 0,2 % au turn et 0,1 % à la river **[PROPOSITION]**, précision des outils commerciaux, dans l'arbre de mises retenu (§ 4.3). Les rivers et turns à 3, avec un écart à l'équilibre mesuré par joueur (§ 4.4).
- **Approché, et affiché comme tel.** Les arbres préflop complets, en MCCFR avec abstraction ; les flops hors bibliothèque, les profondeurs interpolées et les mises traduites, dont l'erreur n'a jamais été mesurée ; le préflop à 3 avec relances ; le flop profond à 3, à ~2 % du pot visés (§ 4.2 à § 4.5).
- **Hors de portée.** Les réseaux de valeurs de type DeepStack ou ReBeL (§ 2.1), les flops à 3 exacts en pot limpé profond (§ 4.4), et toute garantie d'inexploitabilité à 3 joueurs.

En heads-up, l'équilibre garantit une EV plancher et l'exploitabilité se mesure. À 3 joueurs, ces garanties tombent : la qualité se mesure après coup, joueur par joueur, et l'outil l'affiche en permanence (§ 2.2). Dès qu'un joueur se couche, le sous-jeu redevient un heads-up exact.

**Principaux risques.** Le temps de calcul des arbres préflop complets n'est publié nulle part, alors qu'il conditionne la bibliothèque. Aucun solve n'a tourné sur les machines du projet : les temps sont extrapolés d'un seul benchmark public, à ×2 près au mieux (§ 4.1). Le quota de vCPU de l'essai GCP, le barème de notes et les temps de saisie restent à vérifier. Chacun se réduit par un test court (§ 8).

**Hypothèses du brief remplacées.** Oracle Always Free n'offre plus que 2 OCPU / 12 Go depuis le 15 juin 2026 ; Python sort de la production au profit de Rust ; la RTX 2080 n'entre pas dans l'architecture, hors un essai borné de GTOpen ; « quelques secondes » de saisie ne tiennent qu'au préflop (3–5 s, contre 12–20 s jusqu'à la river, prédictions de modèle) (§ 3.2, § 5.5, § 6.1.7).

**Où trouver la réponse aux 13 questions de recherche.**

| Question du brief (§ 6) | Sections |
|---|---|
| 1. État de l'art algorithmique, HU contre 3 joueurs | § 2.1, § 2.2 |
| 2. Briques existantes, base recommandée | § 2.3 |
| 3. Tapis courts et préflop | § 4.2 ; calcul et stockage au § 5.1 |
| 4. Postflop heads-up | § 4.3 |
| 5. Postflop à 3 joueurs | § 4.4 |
| 6. Plan de pré-calcul chiffré | § 5.1, § 5.2 |
| 7. Puissance de calcul gratuite, RTX 2080 | § 5.3, § 5.4, § 5.5 |
| 8. Analyse sans voir les cartes adverses, bilan | § 3.6, § 6.5 |
| 9. Bot et profils | § 3.7, § 6.7 |
| 10. Saisie ultra-rapide | § 6.1 |
| 11. Explications en langage clair | § 6.4 |
| 12. Validation et tests | § 3.8 ; runs de référence au § 4.1 |
| 13. Stack et déploiement | § 3.2, § 3.3, § 3.4 |

Deux réponses restent partielles, faute de donnée publiée : le temps des arbres préflop complets (questions 3 et 6) et l'erreur du mapping de flop (question 4).

---

## 2. État de l'art : algorithmes et briques existantes

### 2.1 Algorithmes : DCFR pour tout ce qui tient en mémoire, MCCFR abstrait pour le reste

Le paysage se résume à une règle pratique. **Un arbre qui tient en RAM avec des ranges explicites (river, turn, flop HU à tailles raisonnables) se résout en CFR vectoriel avec Discounted CFR**, qui donne en prime une exploitabilité mesurable exactement. **Un arbre trop grand (préflop complet avec postflop, multi-streets à 3 joueurs) se traite en MCCFR à échantillonnage externe, pondération linéaire et abstraction de cartes**, comme Pluribus et HRC. Le gain de mémoire vient de l'abstraction (buckets), pas de l'échantillonnage, et MCCFR ne fournit pas l'exploitabilité gratuitement : il faut une passe de meilleure réponse séparée, dans le jeu abstrait. C'est une raison de garder DCFR partout où c'est possible, pour afficher un badge de précision fiable *(note 01, § 2)*.

| Algorithme | Résultat publié sur le poker | Usage dans ce projet | Source |
|---|---|---|---|
| CFR / CFR+ | CFR+ a résolu le HU Limit à 0,986 mbb/main ; faible quand certaines actions sont de grosses erreurs | Référence de test sur jeux jouets | [arXiv 1407.5042](https://arxiv.org/pdf/1407.5042) |
| **DCFR (α=1,5 ; β=0 ; γ=2)** | « matches or outperforms CFR+ across the board » sur des sous-jeux HUNL, typiquement d'un facteur 2 à 3 | **Défaut pour tout le postflop HU, les rivers et turns à 3** | [arXiv 1809.04040](https://ar5iv.labs.arxiv.org/html/1809.04040) |
| DCFR façon `postflop-solver` | γ = 3 et remise à zéro de la stratégie cumulée aux puissances de 4 ; option 16 bits | Déjà en place dans la brique retenue | [README](https://github.com/b-inary/postflop-solver#implementation-details) |
| PCFR+ / PDCFR+ | Les auteurs de PCFR+ concluent « on poker games DCFR is the fastest » ; PDCFR+ ≈ CFR+ sur sous-jeux HUNL | Écartés (mémoire en plus, aucun gain poker) | [arXiv 2007.14358](https://ar5iv.labs.arxiv.org/html/2007.14358), [arXiv 2404.13891](https://arxiv.org/html/2404.13891v1) |
| DCFR+, DDCFR, HS-DCFR(30) | Variantes de pondération ; HS-DCFR bat DDCFR sur 4 fins de partie HUNL, sans intervalle de confiance | Test A/B optionnel : quelques lignes, même mémoire | [arXiv 2404.13891](https://arxiv.org/html/2404.13891v1), [ICLR 2024](https://proceedings.iclr.cc/paper_files/paper/2024/hash/a89331e2ecbbd9d9618bc94717a91155-Abstract-Conference.html), [arXiv 2404.09097v2](https://arxiv.org/html/2404.09097v2) |
| **MCCFR external sampling + pondération linéaire** | Blueprint de Pluribus : 12 400 heures-cœur, < 512 Go, sans GPU ; un discounting de type LCFR améliore MCCFR, pas les astuces de CFR+ | **Préflop complet HU et 3-handed, flops profonds à 3** | [CMU News](https://www.cmu.edu/news/stories/archives/2019/july/cmu-facebook-ai-beats-poker-pros.html), [arXiv 1809.04040](https://ar5iv.labs.arxiv.org/html/1809.04040) |
| Abstraction de cartes (k-means + EMD, imperfect recall, « potential-aware ») | Standard de DeepStack, Libratus, Pluribus ; HRC l'expose de 64 à 16 384 buckets | Uniquement là où l'arbre ne tient pas (préflop à postflop abstrait, flop profond à 3) | [AAAI 2014](https://ojs.aaai.org/index.php/AAAI/article/view/8816), [blog HRC v3](https://www.holdemresources.net/blog/2023-hrc-v3-release/) |
| Résolution à profondeur limitée (Modicum, Pluribus) | Modicum : 4 cœurs, 16 Go, ~700 heures-cœur blueprint compris, bat Slumbot de +11 ± 9 mbb/main | Option V3 pour le flop profond à 3 | [arXiv 1805.08195](https://ar5iv.labs.arxiv.org/html/1805.08195) |
| Réseaux de valeurs généraux (DeepStack, ReBeL, Student of Games) | DeepStack : plus de 175 années-cœur pour le seul réseau turn ; ReBeL : 90 machines DGX-1 | **Hors de portée** d'un M2 ou d'une RTX 2080 | [arXiv 1701.01724](https://ar5iv.labs.arxiv.org/html/1701.01724), [arXiv 2007.13544](https://ar5iv.labs.arxiv.org/html/2007.13544) |
| Deep CFR, NFSP, DREAM | Deep CFR perd contre une abstraction tabulaire moyenne en HU Limit ; une étude ICLR 2026 ne leur trouve pas d'avantage sur PPO | Écartés | [arXiv 1811.00164](https://ar5iv.labs.arxiv.org/html/1811.00164), [arXiv 2502.08938](https://arxiv.org/abs/2502.08938) |
| LLM comme joueur | SpinGPT (Spin & Go à 3) : 78 % d'accord avec le solveur ; les LLM généralistes restent « far below » GTO Wizard AI | Jamais pour choisir le coup ; seulement pour reformuler des explications (§ 6.4) | [arXiv 2509.22387](https://arxiv.org/pdf/2509.22387), [arXiv 2603.23660](https://arxiv.org/abs/2603.23660) |

Les éditeurs commerciaux documentent peu leurs algorithmes. Seul GTO Wizard décrit son architecture : solveur classique plus réseaux de neurones aux frontières de street, **river résolue exactement sans réseau à 0,1 %**, et depuis avril 2025 un équilibre à réponse quantale (QRE) plutôt qu'un Nash, parce que les nœuds rarement atteints d'un solveur Nash sont mal convergés ([Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/), [QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/)). Cette dernière observation compte pour un outil qui note des mains d'amis jouant des lignes inhabituelles : il faut re-résoudre le sous-arbre réellement atteint plutôt que lire une fréquence dans un nœud à faible probabilité d'atteinte (§ 3.6).

**Mises hors arbre (action translation).** Le mapping pseudo-harmonique de Ganzfried et Sandholm ramène une mise réelle x, comprise entre deux tailles connues A < B (en fraction du pot), vers A avec la probabilité f(x) = (B − x)(1 + A) / ((B − A)(1 + x)) ([IJCAI 2013](https://ijcai.org/proceedings/2013/29), formule restituée dans [arXiv 1510.08578](https://arxiv.org/pdf/1510.08578)). Exemple sourcé : une mise de 0,2 pot entre un check (A = 0) et 0,25 pot est traitée comme un check une fois sur six. **[PROPOSITION]** L'outil ne traduit que pour les bibliothèques pré-calculées (préflop, flops) ; pour toute street résolue à la demande, il insère la taille réelle dans l'arbre et re-résout, comme le font DeepStack, Libratus et Pluribus.

### 2.2 Heads-up contre 3 joueurs : ce qui est perdu, ce qui tient

En heads-up à somme nulle, un regret moyen qui tend vers zéro fait de la stratégie moyenne un équilibre de Nash approché, et ce Nash garantit une EV plancher. **À 3 joueurs, trois garanties tombent**, qu'il ne faut pas confondre *(note 01, § 5)* :

| Perte | Ce que cela veut dire | Source |
|---|---|---|
| Convergence | CFR ne garantit plus d'atteindre un Nash : « we lose all theoretical guarantees » | [Abou Risk & Szafron, AAMAS 2010](https://webdocs.cs.ualberta.ca/~duane/publications/abstracts/2010aamas.shtml) |
| Sélection | Les équilibres sont multiples et non interchangeables ; au Kuhn à 3 joueurs, un joueur peut déplacer de l'EV entre les deux autres sans changer la sienne | [GTO Wizard, Quirks of Nash Equilibrium in Multiway](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/) |
| Sécurité | « it is possible to lose even when playing an exact Nash equilibrium strategy » | [Meta AI, Pluribus](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/) |

Le format winner-take-all en chipEV rend bien la main à somme nulle à 3, mais cela ne restaure aucune de ces garanties *(inférence des notes)*. Ce qui tient est empirique : CFR atteint ε ≤ 0,017 en Leduc à 3 joueurs ([arXiv 2310.11518](https://arxiv.org/html/2310.11518v3)), des agents CFR ont gagné les épreuves à 3 joueurs de la Computer Poker Competition ([arXiv 1305.0034](https://arxiv.org/abs/1305.0034)), et Pluribus a battu des professionnels d'environ 5 bb/100 ([Meta AI](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/)). GTO Wizard conclut pour le NLHE réel que les transferts d'EV « propres » du Kuhn sont « practically nonexistent » et que l'équilibre reste « a strong baseline » ([Quirks](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/)).

Deux conséquences concrètes structurent tout le projet. D'abord, **dès qu'un joueur se couche, le sous-jeu restant est un jeu à 2 joueurs à somme nulle** : toutes les garanties HU reviennent, conditionnellement aux ranges d'entrée *(inférence des notes)*. Ensuite, **la qualité à 3 se mesure a posteriori** par le gain de meilleure réponse unilatérale de chaque joueur (ε par siège, soit le NashConv, la « Nash distance » de GTO Wizard ou l'« Exploit% » de HRC) : si tous les ε sont petits, le profil est un ε-Nash certifié, sans garantie préalable. GTO Wizard publie moins de 0,1 % du pot sur les rivers à 3 et 0,20 % de perte moyenne sur les turns ([3-way Benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)) ; il déclare en revanche « intractable » le calcul de la Nash distance préflop multiway ([Custom Multiway Solving](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/)).

**[PROPOSITION] Grille de fiabilité à afficher dans l'outil** *(note 01, § 6)* :

| Situation à 3 joueurs | Ce que le solveur certifie | Fiabilité du conseil |
|---|---|---|
| Préflop jam/fold à 3 (tapis ≤ ~12 bb, seuils du § 4.2) | ε exact par joueur, dans le jeu restreint au jam/fold | Élevée jusqu'à ~7 bb, réponse « approchée » de 7 à ~12 bb (reste la non-unicité) |
| Préflop à 3 avec relances et calls (arbres complets, jusqu'à 150 bb) | ε dans l'abstraction postflop seulement | Moyenne |
| Pot redevenu HU après un fold | Exploitabilité HU exacte | Élevée, conditionnelle aux ranges |
| River à 3 | ε exact | Bonne |
| Turn à 3 | ε exact si l'arbre tient en RAM | Moyenne |
| Flop à 3 | ε dans l'abstraction seulement (ou exact à SPR faible) | Faible à moyenne |

Pour la notation des coups, cela impose : des seuils plus larges à 3 qu'en HU, aucune « erreur » en dessous de max(ε mesuré, bruit d'échantillonnage), une note fondée d'abord sur l'EV perdue, la fréquence n'intervenant que comme garde-fou (ordre des règles au § 3.6.5), des graines fixées pour que la même situation redonne le même conseil, et un badge permanent « Équilibre approché à 3 joueurs — pas de garantie d'inexploitabilité ». Contre des amis qui ne jouent pas l'équilibre, la réponse exploitante à un profil estimé est à 3 joueurs *mieux fondée* que la référence « GTO », car elle ne dépend d'aucune garantie de Nash.

**Seuils d'exploitabilité.** PioSOLVER définit l'exploitabilité comme la moyenne des gains de meilleure réponse des deux joueurs, en % du pot, sans recommander de seuil ([docs PioSOLVER](https://piosolver.com/docs/viewer/numbers_in_piosolver/)). GTO Wizard résout ses solutions pré-calculées à 0,3 % du pot ou mieux et re-résout la river à 0,1 % ([Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/)). La fourchette « 0,3–0,5 % » du brief n'est appuyée que par une source secondaire ([Deuces Cracked](https://www.deucescracked.com/poker/strategy/solver-fundamentals)). **[PROPOSITION]** ≤ 0,5 % pour l'affichage « approché », ≤ 0,3 % pour la bibliothèque flop, ≤ 0,1–0,2 % pour les turns et rivers re-résolus.

### 2.3 Briques existantes : un cœur HU solide, rien de mûr pour le préflop ni pour le 3-handed

Les performances ci-dessous sont celles publiées par les auteurs ou par des tiers, non des mesures du projet (statut des chiffres : § 4.1). Métadonnées GitHub relevées le 30 novembre 2026 *(note 02)*.

| Projet | Langage, licence | État | Couvre | Réutilisabilité pour ce projet |
|---|---|---|---|---|
| [b-inary/postflop-solver](https://github.com/b-inary/postflop-solver) | Rust, AGPL-3.0-or-later | Figé depuis le 01/10/2023 ([issue #46](https://github.com/b-inary/postflop-solver/issues/46)), aucun fork dominant | Postflop HU exact ; rake, donk bets, node locking, sauvegarde zstd avec troncature de la river, 16 bits, Apple silicon, WASM | **Base retenue**, embarquée à un commit fixe |
| [bupticybee/TexasSolver](https://github.com/bupticybee/TexasSolver) | C++, AGPL-3.0 (l'auteur réclame une licence commerciale pour intégrer le code) | Un seul correctif de code depuis février 2024 (normalisation des nœuds de hasard, novembre 2026) | Postflop HU exact, export JSON | Oracle indépendant de validation, pas une base |
| [MatthewPDingle/GTOpen](https://github.com/MatthewPDingle/GTOpen) | Rust, Apache-2.0 | Créé en juin 2026, plusieurs versions par jour, chiffres auto-déclarés | Postflop HU exact (DCFR, CFR+, PCFR+), node locking, rapports agrégés, CUDA ; préflop 2–9 joueurs **par modèle** (169 classes, flops non joués) ; postflop à 3 en bêta | Essai borné : oracle de validation et source d'idées (§ 5.5) |
| [noambrown/poker_solver](https://github.com/noambrown/poker_solver) | Python + C++, MIT | Un seul push (janvier 2026) | Rivers HU seulement | Lecture, tests |
| [JoakimMich/opensolver](https://github.com/JoakimMich/opensolver) | Rust, **aucune licence** | Actif en 2026 | Postflop HU, protocole UPI | Inutilisable (pas de droit de réutilisation) |
| [ucsandman/postflop](https://github.com/ucsandman/postflop) | Rust, MIT | Créé en septembre 2026 | Postflop HU exact, node locking, WASM | Second oracle possible |
| [krukah/robopoker](https://github.com/krukah/robopoker) | Rust, MIT | Actif | Chaîne Pluribus complète (abstraction EMD, blueprint MCCFR, re-solve, PHH) ; **−13,1 ± 14,0 bb/100 contre Slumbot** au mieux, 6 tests de cohérence sur 40 échoués | Source d'idées pour le MCCFR abstrait ; montre le plafond d'un blueprint |
| [ericgjackson/slumbot2019](https://github.com/ericgjackson/slumbot2019) | C++, MIT | Figé (2023) | CFR+ et MCCFR abstraits, « supports multiplayer » (non vérifié dans le code) | Lecture |
| [OpenSpiel](https://github.com/google-deepmind/open_spiel/blob/master/docs/games.md) | C++/Python, Apache-2.0 | Actif | Kuhn, Leduc, Hold'em 2–10 joueurs en environnement | Références de test (valeurs de jeux jouets), pas de production |
| [PokerRL](https://github.com/EricSteinberger/PokerRL), [RLCard](https://github.com/datamllab/rlcard) | Python, MIT | Figés (2023, 2024) | Deep CFR, NFSP ; CFR sur Leduc seulement | Aucune |
| [b-inary/holdem-hand-evaluator](https://github.com/b-inary/holdem-hand-evaluator) | Rust, MIT | Figé (2022) | Évaluateur 5–7 cartes, ~1,2 milliard d'évaluations/s en séquentiel (Ryzen 9 5950X), tables de 212 Ko | **Évaluateur retenu** |
| [elliottneilclark/rs-poker](https://github.com/elliottneilclark/rs-poker) | Rust, Apache-2.0 | Actif | Équité Monte-Carlo, ICM, simulation, export Open Hand History | Utilitaires |
| [uoftcprg/pokerkit](https://github.com/uoftcprg/pokerkit) et [PHH](https://github.com/uoftcprg/phh-std) | Python, MIT | Actifs | Moteur de règles, format d'historique PHH | Oracle de règles hors production ; **PHH comme format pivot** |

**Performances publiées de la base.** Sur le preset « 3betpotFAST » de PioSOLVER (Ryzen 7 3700X, 6 threads), Desktop Postflop atteint 0,3 % d'exploitabilité en **24,9 s avec 1,27 Go en 32 bits, ou 24,7 s avec 679 Mo en 16 bits** ; PioSOLVER met 28,2 s, GTO+ 31,4 s, TexasSolver 149 s pour 2,84 Go. À 0,1 %, les fréquences et EV coïncident avec PioSOLVER et GTO+ (bet 55,2 % / 55,19 % / 55,2 %) ([README de wasm-postflop](https://github.com/b-inary/wasm-postflop#comparison)). Un benchmark tiers indépendant confirme l'ordre de grandeur et l'écart avec TexasSolver ([kfg021](https://github.com/kfg021/Postflop-Poker-Solver#performance)). Le mode 16 bits divise la mémoire par ~1,9 sans coût de temps en natif : c'est le réglage par défaut. **Aucun chiffre publié ne concerne un M2, un Ampere d'Oracle, le VPS Haswell ni une RTX 2080.**

**Recommandation de base.** Garder `postflop-solver` comme moteur HU postflop, **copié dans le dépôt à un commit fixe** : c'est le seul moteur libre dont l'exactitude a été comparée publiquement à deux solveurs commerciaux. Risques de maintenance connus : dépendance à `bincode 2.0.0-rc.3`, allocateur `custom-alloc` réservé à Rust nightly, API sans version stable ; écrire son propre format de stockage évite la dépendance à `bincode`. GTOpen ne peut pas être la base unique : il a cinq mois et demi, et son auteur écrit lui-même « Preflop is a model, not a solve through the river » et « multiway ranges are the least reliable » ([README](https://github.com/MatthewPDingle/GTOpen#accuracy-and-limits)).

**Ce qu'il faut écrire soi-même** *(note 02, Q3)* :

| # | Composant | Pourquoi aucune brique ne suffit |
|---|---|---|
| 1 | Solveur push/fold et jam/fold chipEV, HU et 3-handed | Petit ; plusieurs dépôts montrent la méthode, aucun n'est une dépendance sérieuse |
| 2 | Solveur préflop HU 5–150 bb (limp, min-raise, 3-bet, 4-bet, tapis) avec valeur de continuation postflop | Aucune brique libre ne couple préflop et postflop exact |
| 3 | Tout le 3-handed : arbre préflop à trois tapis, side pots, postflop à 3 | `postflop-solver` est structurellement à deux joueurs |
| 4 | Canonicalisation des 1 755 flops, sous-ensembles, mapping vers le flop le plus proche | `postflop-solver` ne gère que l'isomorphisme turn/river interne |
| 5 | Format de bibliothèque (quantification, troncature, index) et **re-résolution turn/river à la demande** depuis les ranges stockées | La troncature existe, mais l'arbre rechargé n'a plus l'information river |
| 6 | Couche produit : saisie, action translation, EV perdue, notes, bilans, quiz, bot, explications, file de jobs | Spécifique au projet |
| 7 | Banc de validation | Spécifique au projet |

La note 02 listait aussi des bindings PyO3 ; ce rapport ne les retient pas (§ 3.2).

**Licence AGPL sur un réseau privé.** L'article 13 de l'AGPL oblige à offrir le code source aux utilisateurs qui interagissent à distance avec une version *modifiée* ; l'article 2 autorise sans condition l'exécution et la modification d'une copie privée ([texte de l'AGPL-3.0](https://www.gnu.org/licenses/agpl-3.0.txt)). Pour un utilisateur unique sur son tailnet, il n'y a donc aucune obligation pratique. Si des amis utilisent l'application, il faut leur proposer le code source de la version qui tourne (un lien vers une archive suffit). L'AGPL ne distingue pas usage commercial et non commercial. Ceci est une lecture du texte, pas un avis juridique. Du code Apache-2.0 ou MIT peut être combiné au moteur AGPL, l'ensemble restant sous AGPL.

**Outils de référence gratuits pour valider** (détail au § 3.8) : [WASM Postflop](https://wasm-postflop.pages.dev/) (même moteur, test de non-régression), versions gratuites limitées au turn et à la river de [MonkerSolver](https://monkerware.com/solver.html), [Simple Postflop](https://simplepoker.com/en/Solutions/Simple_Postflop) et [Jesolver](https://jeskola.net/jesolver_beta/), tables push/fold HU gratuites de [HoldemResources](https://www.holdemresources.net/), et essai gratuit sans moyen de paiement de [HRC](https://www.holdemresources.net/hrc/pricing). Aucune offre gratuite vérifiée ne couvre le préflop HU profond ni le postflop à 3.

## 3. Architecture recommandée : un petit serveur, des ouvriers intermittents, une bibliothèque

### 3.1 Vue d'ensemble

**Le VPS sert, il ne calcule presque pas.** Un seul binaire serveur y possède la base, la bibliothèque de solutions et la file de jobs ; un conteneur voisin, plafonné à ~900 Mo, résout à la demande les petits spots ; tout le reste est tiré par des ouvriers qui exécutent le même binaire `worker` et peuvent disparaître à tout moment sans rien casser. Aucun composant n'écoute sur une interface publique *(note 09, § 2, 6 et 7)*.

```mermaid
flowchart LR
  NAV["Navigateur<br/>(Mac, PC, mobile occasionnel)"]
  subgraph TAILNET["Réseau Tailscale privé : aucun port public"]
    subgraph VPS["VPS OVH, 24/7 : 2 vCPU Haswell, 3,7 Go"]
      SERVE["tailscale serve<br/>HTTPS *.ts.net + en-têtes d'identité"]
      APP["Conteneur app : serveur axum<br/>API, front statique, SSE, file de jobs"]
      DB[("SQLite WAL<br/>mains, décisions, jobs")]
      LIB[("Bibliothèque<br/>fichiers adressés par contenu, mmap")]
      LIVE["Conteneur solver-live<br/>worker, tag live, 900 Mo max"]
      LS["Litestream"]
    end
    M2["Ouvrier MacBook M2<br/>≈ 5 Gio, la nuit sur secteur"]
    PC["Ouvrier PC fixe (CPU)<br/>≈ 12 Go, ponctuel"]
    ORA["Ouvrier Oracle Always Free<br/>2 OCPU / 12 Go, 24/7, lent"]
    GCP["VM Spot GCP temporaire<br/>p. ex. 8 vCPU / 32 Go, 90 jours"]
  end
  S3[("Stockage objet<br/>réplique de la base")]
  NAV -->|"HTTPS 443"| SERVE
  SERVE -->|"127.0.0.1:8080"| APP
  APP --- DB
  APP --- LIB
  LIVE -->|"revendique, résout, téléverse"| APP
  M2 -->|"long-polling HTTPS"| SERVE
  PC -->|"long-polling HTTPS"| SERVE
  ORA -->|"long-polling HTTPS"| SERVE
  GCP -->|"long-polling HTTPS"| SERVE
  APP -.->|"SSE : progression, solution prête"| NAV
  DB --- LS
  LS --> S3
```

| Machine | Rôle | RAM pour le solveur | Disponibilité | Ce qu'elle ne doit pas faire |
|---|---|---|---|---|
| **VPS OVH** | Serveur, base, bibliothèque (couche flop), bot et quiz par lecture ; solveur à la demande : jam/fold au tapis exact, rivers, turns courts | **≤ 900 Mo** ; conteneurs plafonnés à ~1,15–1,4 Go au total | 24/7 | Compiler, pré-calculer, résoudre un flop hors SPR très faible (§ 4.3), stocker une couche turn (§ 5.2) |
| **MacBook M2** | Probablement l'ouvrier le plus rapide pour les jobs moyens ; machine de référence des benchmarks | **≈ 5 Gio** | La nuit, sur secteur | Jobs longs sur batterie, jobs de plus de ~5 Gio |
| **PC fixe** | Ouvrier **CPU** pour les jobs lourds | **≈ 12 Go** | Ponctuelle, allumage manuel | Être attendu par un job interactif ; mobiliser la RTX 2080 (hors essai borné de GTOpen, § 5.5) |
| **Oracle Always Free** | Petit ouvrier permanent : jobs ≤ ~10 Go, raffinement quand Mac et PC sont éteints | **≈ 10 Go** (2 OCPU / 12 Go, environ cinq fois plus lent que le M2 : § 4.1) | 24/7, obtention de capacité aléatoire | Gros jobs ; passer en Pay As You Go |
| **VM Spot GCP (essai)** | Gros du pré-calcul, jobs de plus de ~10 Go | **≈ 28 Go** (32 Go nominaux pour 8 vCPU, § 4.1) | 300 $ / 90 jours, préemptible, quota de vCPU **non confirmé** | Survivre à l'essai ; détenir la seule copie d'un résultat |

**Trois régimes de calcul en découlent.** *Instantané, sur le VPS* : lecture de la bibliothèque (préflop, couche flop), jam/fold résolu au tapis exact (0,04–0,45 s par profondeur en numpy **[calcul propre]**, § 4.2 et *note 03, § 1*), rivers et turns courts. *En tâche de fond, sur un ouvrier* : turns profonds, flops hors bibliothèque, spots à 3 joueurs qui tiennent en mémoire. *Hors ligne* : la campagne de bibliothèque (§ 5.4). La répartition par type de spot est au § 4.5 ; toutes les capacités par machine sont des extrapolations (§ 4.1).

### 3.2 Hypothèses du brief confirmées ou remplacées

| Hypothèse (§ 5 du brief) | Verdict | Justification | Remplacement ou précision |
|---|---|---|---|
| App web sur le VPS via Tailscale (interface, mains, bibliothèque, bot, quiz, petits solves) | **Confirmée, précisée** | « Conteneur publié sur la boucle locale + `tailscale serve` » est le patron que Tailscale documente ([guide](https://tailscale.com/docs/solutions/host-private-server-docker)) | Trois conteneurs à limite mémoire dure ; solves en direct isolés ; seule la couche flop va sur le disque du VPS, sous un plafond de 20 Go (§ 5.2) |
| Ouvriers : Mac, PC, serveur gratuit ARM 4 cœurs / 24 Go | **Remplacée en partie** | Oracle Always Free est passé à **2 OCPU / 12 Go le 15 juin 2026** ([InfoQ](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/), [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)) | Oracle rétrogradé en petit ouvrier permanent ; VM Spot de l'essai GCP pour le volume ; PC en CPU seulement |
| Moteur Rust sur `b-inary/postflop-solver` | **Confirmée** | Seul moteur libre comparé publiquement à deux solveurs commerciaux (§ 2.3) | Copie embarquée à un commit fixe, format de stockage maison |
| Préflop et 3-handed à écrire (MCCFR + abstraction) | **Confirmée, nuancée** | Aucune brique mûre (§ 2.3), mais MCCFR n'est pas nécessaire partout | Jam/fold : petit solveur exact ; rivers et turns à 3 : DCFR exact ; MCCFR abstrait réservé au préflop complet et aux flops profonds à 3 (§ 2.1, § 4.2, § 4.4) |
| Python pour les pipelines et l'orchestration | **Remplacée** | L'orchestration fait quelques centaines de lignes et vit mieux dans le serveur qui possède la base | Rust sur tout le chemin critique ; Python en outillage hors production, relié par fichiers et JSON |
| TypeScript pour l'interface | **Confirmée** | Interface dense et privée, sans besoin de rendu serveur | SPA statique servie par le serveur Rust : aucun processus Node sur le VPS |

**Stack retenue [PROPOSITION], versions relevées fin novembre 2026** *(note 09, § 1 à 5)* :

| Couche | Choix et version | Raison ou réserve |
|---|---|---|
| Moteur et ouvriers | Rust stable **1.100.0** (via source secondaire : [Phoronix](https://phoronix.com/news/Rust-1.100-Released)) ; workspace Cargo à trois crates : `engine` (fork de `postflop_solver` 0.1.0 et code maison), `worker` (binaire : mode file de jobs et mode hors ligne sur spécification JSON), `server` | Un binaire par cible ; nightly seulement pour `custom-alloc` ou le WASM multithread |
| Rust ↔ Python | **Aucun binding en V1.** PyO3 **0.30.0** et maturin **1.16.0** (lue sur un miroir, à confirmer) sont mûrs ([PyO3](https://pyo3.rs/main/changelog), [miroir PyPI](https://simple-repository.app.cern.ch/project/maturin)). Hors production : Python ≥ 3.11, **pokerkit 0.7.8**, OpenSpiel ([PyPI](https://pypi.org/project/pokerkit/)) | PyO3 imposerait une wheel par plateforme (macOS arm64, Linux x86_64, Linux aarch64) ; à n'ajouter que pour manipuler de gros tableaux en notebook |
| Backend | **axum 0.8.9**, tokio, **sqlx 0.9.0**, SSE ([axum](https://docs.rs/crate/axum/latest), [sqlx](https://github.com/launchbadge/sqlx/discussions/4271)) | Lie `engine` sans FFI ; FastAPI imposerait PyO3, Bun un module natif ; gRPC écarté (un seul client) |
| Front | **Svelte 5 (≥ 5.57.1) + SvelteKit 3** en génération statique, Vite 8, TypeScript 6 ([Netlify](https://www.netlify.com/changelog/2026-10-01-sveltekit-3/)) ; grille 13×13 en DOM et grille CSS, canvas pour les vues à 1 326 combos ; pas de framework d'internationalisation | SvelteKit 3 n'est stable que depuis le 1er octobre 2026 : figer les versions. Alternative sûre : React 19 + Vite 8. Solid 2.0, stable depuis novembre 2026, est trop récent ([AlternativeTo](https://alternativeto.net/news/2026/11/solid-2-0-reaches-stable-after-five-years-rebuilding-async-into-its-reactive-core/)) |
| Partage de types | **ts-rs 12.0.1** : types TypeScript générés depuis les structures Rust de l'API pendant les tests, différence vide vérifiée en CI ([ts-rs](https://docs.rs/crate/ts-rs/latest)) | Les entiers 64 bits deviennent `bigint` par défaut : forcer `number` pour jetons et identifiants |
| Base et conteneurs | SQLite en mode WAL + **Litestream 0.5.18** ([releases](https://github.com/benbjohnson/litestream/releases)) ; Docker **≥ 28.0.0**, exigé par le guide Tailscale | Version de Docker livrée avec Ubuntu 26.04 non vérifiée |

**Solveur WASM dans le navigateur : option V2, désactivée par défaut, à faire trancher (§ 9).** `wasm-postflop` en démontre la faisabilité, en multithread et « about 2x slower » que le natif selon son auteur ([README](https://github.com/b-inary/wasm-postflop)). Le prix : un build supplémentaire en Rust nightly ([wasm-bindgen-rayon](https://github.com/RReverser/wasm-bindgen-rayon)), des en-têtes d'isolation cross-origin ([web.dev](https://web.dev/articles/webassembly-threads)) et un plafond de 4 Go, Memory64 étant absent de Safari ([caniuse](https://caniuse.com/wf-wasm-memory64)). Le gain : l'appareil qui affiche l'application résout rivers et turns sans RAM serveur ni ouvrier en ligne. Mais un solve y occupe tous les cœurs, ce qui touche à la contrainte « rien sur la machine où je joue » : le réglage reste par appareil.

**Moteur de règles côté navigateur [PROPOSITION].** Les règles du jeu et l'analyseur de la notation de saisie (§ 6.1) sont écrits une seule fois en Rust dans la bibliothèque `engine`, puis compilés en un petit module WebAssembly mono-thread (chaîne Rust stable, sans SharedArrayBuffer ni en-têtes d'isolation, distinct du solveur WASM optionnel de la V2 ci-dessus) qui valide chaque frappe dans le navigateur ; le serveur revalide la main à l'enregistrement. Solution de repli si ce build gêne : un automate TypeScript, testé en différentiel contre le Rust (même banc que l'étage 5 du § 3.8).

### 3.3 Données, stockage et file de jobs

**Base : un fichier SQLite en mode WAL, possédé par le seul serveur** *(note 09, § 5)*. PostgreSQL ajouterait un démon pour quelques écritures par minute ; DuckDB ne sert qu'à la demande, depuis le poste de développement. Une seule connexion écrit, et les revendications de jobs passent par des transactions immédiates.

| Table | Contenu | Remarque |
|---|---|---|
| `sessions`, `hands` | Session, blindes et tapis en jetons, sièges, cartes, board, actions, **notation d'origine** | Source de vérité, irremplaçable |
| `decisions` | Nœud, action jouée, meilleure action, EV perdue, note et son statut (provisoire ou définitive, § 3.6.5), solution utilisée, qualité (approché ou exact), distance d'approximation, version du moteur | Cache recalculable quand le moteur ou la bibliothèque évoluent |
| `solutions` | Clé, type, version du moteur, configuration d'arbre, chemin, taille, SHA-256, **exploitabilité en % du pot**, itérations, durée, ouvrier | Un fichier par ligne |
| `jobs` | Clé, type, priorité, spécification, RAM minimale, tags requis, état, tentatives, détenteur et échéance du bail, dernier heartbeat, progression, résultat, erreur | |
| `workers`, `profiles`, `quiz_attempts`, `settings`, `approx_audit` | Ouvriers (jeton, capacités, dernière activité), profils d'adversaires, réponses de quiz, réglages, paires approché/exact (§ 3.5) | |

**Les solutions sont des fichiers immuables nommés par leur SHA-256** ; la base ne garde que chemin, hash et métadonnées. SQLite mesure que les BLOB de plus de 100 Ko se lisent plus vite depuis un fichier séparé (mesures anciennes, [sqlite.org](https://www.sqlite.org/intern-v-extern-blob.html)) ; seuls les charts préflop de quelques Ko peuvent rester en base. Le format de **service** (index et blocs zstd décompressables nœud par nœud, ouverts en `mmap` en lecture seule) est distinct du format de **calcul** : la sauvegarde native de `postflop-solver` recharge un jeu complet en RAM ([file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)), ce qui ne convient pas au VPS (§ 5.2).

**Clé de cache et d'idempotence [PROPOSITION]** : SHA-256 du JSON canonique de (version du moteur ‖ configuration d'arbre ‖ ranges ‖ board canonique sous isomorphisme de couleurs ‖ tapis et pot). La version du moteur agrège hash git, features Cargo et mode de compression (32 ou 16 bits).

**File de jobs : une table et une API HTTP tirée par les ouvriers**, soit ~200–300 lignes **[estimation]** et aucun service supplémentaire *(note 09, § 6)* :

| Mécanisme | Règle [PROPOSITION] |
|---|---|
| Revendication | Long-polling (≤ 30 s) où l'ouvrier déclare RAM, threads, architecture, tags et version du moteur ; le serveur lui attribue le job compatible le plus prioritaire, puis le plus ancien |
| Bail et heartbeat | Bail de **120 s**, prolongé toutes les **30 s** par un heartbeat qui porte la progression (itération, exploitabilité). Mac endormi ou VM Spot préemptée : le bail expire, le job redevient disponible ; échec visible après **5 tentatives** |
| Résultat | Téléversement en flux avec son SHA-256 ; fichier temporaire, vérification du hash, renommage atomique, insertion dans `solutions`. Rejouer la requête est sans effet |
| Priorités et préemption | **0** interactif, **1** raffinement d'une session, **2** bibliothèque. Si un job 0 attend depuis plus de 10 s, l'ouvrier capable occupé en priorité 2 reçoit « cède » à son prochain heartbeat |
| Capacités | RAM déclarée : M2 5 000 Mo, PC ~12 000, **Oracle ~10 000** (la note 09 écrivait ~20 000, avant la réduction de l'offre), VPS ≤ 900 ; tags `live` et `night-only` ; le Mac ne réclame la priorité 2 que la nuit et sur secteur |
| Reprise | Postflop HU : un flop = un job, redémarrage à zéro accepté (les exemples de `postflop-solver` ne montrent pas de reprise d'un solve rechargé). MCCFR maison : checkpoint périodique dès la conception (regrets, stratégie cumulée, itération, graine) |
| Reproductibilité | Refus d'un ouvrier dont la version du moteur diffère ; comparaison par exploitabilité et EV à la racine, pas octet par octet (déterminisme multithread non vérifié) |
| Sécurité, disque | Jeton porteur par ouvrier en plus du tailnet ; refus des téléversements sous un seuil d'espace libre (p. ex. 3 Go), puis purge des solutions à la demande non épinglées |

Options écartées : *Redis avec RQ, Celery ou BullMQ* : un broker résident de plus, et le téléversement reste à écrire. *NATS JetStream* : un serveur pour quelques jobs par heure. *Temporal* : cluster multi-services. *Hatchet* : moteur et PostgreSQL, 2 Go conseillés par un guide tiers, soit tout le budget du VPS ([guide tiers](https://railway.com/deploy/hatchet-lite)). *pgmq, River, Graphile Worker* : imposent PostgreSQL. *Dossier partagé et rsync* : ni bail, ni priorité, ni préemption.

### 3.4 Déploiement

**Tailscale seul suffit, sans proxy inverse ni mots de passe.** Le démon Tailscale de l'hôte reste l'unique point d'entrée : le conteneur `app` publie son port sur `127.0.0.1` uniquement et `tailscale serve` fournit le HTTPS du nom `*.ts.net` puis relaie vers ce port ([guide Tailscale](https://tailscale.com/docs/solutions/host-private-server-docker)). Serve ajoute l'en-tête d'identité `Tailscale-User-Login`, que le serveur exige sur les routes du navigateur ; ces en-têtes n'étant pas renseignés pour les appareils tagués, les routes des ouvriers s'authentifient par jeton ([Tailscale Serve](https://tailscale.com/kb/1312/serve)). **[PROPOSITION]** Les *grants* n'autorisent que les membres et le tag des ouvriers vers le port 443 du tag du serveur, aucun accès entrant vers les ouvriers, et jamais Funnel.

| Piège | Fait | Parade |
|---|---|---|
| Docker contourne UFW | Un port publié écoute par défaut sur toutes les interfaces, et les règles de Docker passent avant celles d'UFW ([ports](https://docs.docker.com/engine/network/port-publishing/), [pare-feu](https://docs.docker.com/engine/network/packet-filtering-firewalls/)) | Toute publication préfixée par `127.0.0.1` |
| Nom de machine public | Les noms apparaissent dans les journaux Certificate Transparency dès que le HTTPS du tailnet est activé ([Tailscale](https://tailscale.com/kb/1153/enabling-https)) | Nom neutre pour le VPS |
| Port 443 et site perso | **Non vérifié** : cohabitation de Serve avec un serveur web qui écoute déjà sur 443 | À tester en premier ; repli sur un autre port HTTPS |
| Wake-on-LAN, veille | Le paquet magique est de couche 2, Tailscale de couche 3 : il faut un relais allumé sur le réseau local ([Tailscale](https://tailscale.com/blog/wake-on-lan-tailscale-upsnap)) ; `caffeinate` empêche la veille du Mac mais ne le réveille pas ([ss64](https://ss64.com/mac/caffeinate.html)) | Accepter l'intermittence ; comportement capot fermé à tester |
| Nœuds éphémères | Le plan gratuit semble compter 1 000 minutes par mois de ressources éphémères, lecture à confirmer ([tarifs](https://tailscale.com/pricing)) | VM cloud en nœud tagué persistant |

**Trois conteneurs, chacun avec une limite mémoire dure et sans swap [PROPOSITION]**, pour qu'un dépassement tue le solveur et jamais le site perso ([Docker](https://docs.docker.com/engine/containers/resource_constraints/)) :

| Conteneur | Rôle | Mémoire | CPU |
|---|---|---|---|
| `app` | API, front, SSE, file de jobs, lecture `mmap` de la bibliothèque | 256 Mo | 1,0 |
| `solver-live` | Binaire `worker` avec le tag `live` | 768 Mo à 1 Go (cible ~900 Mo) | 1,5 |
| `litestream` | Réplication continue de la base | 128 Mo | 0,25 |
| **Total** | | **≈ 1,15–1,4 Go** ; au moins 0,9 Go restent au site perso et au cache disque | |

Ces plafonds sont des garde-fous, pas des mesures. Avant chaque job, `solver-live` construit l'arbre, lit l'estimation de mémoire que le moteur fournit avant toute allocation ([PostFlopGame](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)) et renvoie le job vers la file distante au-delà d'environ 70 % de sa limite.

**Rien ne se compile sur le VPS.** L'image (glibc, deux étapes) se construit en CI ou par cross-compilation, avec le jeu d'instructions Haswell une fois vérifié que le vCPU expose AVX2, FMA et BMI2 ; glibc évite la contention de l'allocateur musl, mesurée à un facteur 7 par un article ([engineered.at](https://engineered.at/articles/default-musl-allocator-considered-harmful-to-performance)). Chaque ouvrier compile en natif sur sa machine. La CI ne porte que les tests et l'image : gratuite sur dépôt public, sinon 12 USD de crédit mensuel, soit ~2 000 minutes Linux x64 à 0,006 USD ; les runners macOS, dix fois plus chers, sont à éviter ([GitHub](https://docs.github.com/en/billing/concepts/product-billing/github-actions)).

**Sauvegardes : deux classes de données** *(note 09, § 9)* :

| Donnée | Valeur | Stratégie [PROPOSITION] |
|---|---|---|
| Base (mains, décisions, profils) | Irremplaçable, quelques Mo | Litestream en continu vers un stockage objet gratuit (R2 ou B2, 10 Go selon des sources tierces : [comparatif](https://merginit.com/blog/17062026-free-object-storage-comparison), [B2](https://upstash.com/blog/backblaze-b2-pricing-explained-2026)) ; instantané quotidien chiffré par restic vers une seconde cible ; export JSON depuis l'interface |
| Bibliothèque | Reproductible, mais des jours de calcul | Miroir hors VPS (PC, ou les 20 Gio d'Object Storage gratuits d'Oracle, [Oracle](https://docs.oracle.com/en-us/iaas/Content/FreeTier/resourceref.htm)) et manifeste (clé, hash, taille, version du moteur) sauvegardé avec la base |

Un test de restauration mensuel et scripté est indispensable : restaurer la réplique, contrôler son intégrité, comparer le nombre de mains avec la production, vérifier 20 fichiers du miroir par leur hash. Litestream a déjà rompu son format entre 0.3 et 0.5 ([Fly.io](https://fly.io/blog/litestream-v050-is-here/)) : figer la version et retester après chaque mise à jour.

**Vérifier l'absence d'exposition publique après chaque changement de configuration** : aucun port de l'application à l'écoute hors de la boucle locale ; toutes les publications Docker préfixées par `127.0.0.1` ; un scan de l'IP publique depuis un téléphone en 4G, Tailscale coupé, ne trouve rien ; l'adresse `*.ts.net` ne répond pas hors tailnet ; Funnel est inactif.

### 3.5 Réponse instantanée puis affinage

**Le serveur répond toujours tout de suite, puis améliore sa réponse sans qu'on le lui redemande [PROPOSITION]** *(note 09, § 2)* :

1. **Recherche exacte.** Le spot saisi est canonisé et haché ; si la clé existe dans `solutions` sous le seuil d'exploitabilité, la réponse part avec le badge « exact ».
2. **Situation proche.** Sinon, le serveur lit la solution la plus proche (flop représentatif, profondeur voisine, taille de mise traduite, § 2.1) et répond « approché », avec la clé utilisée et la distance au spot réel. Si la réponse vient d'un flop voisin, le coup recommandé et les EV sont indicatifs et la note reste provisoire (§ 3.6.5).
3. **Job de raffinement.** Dans le même appel, il crée ou retrouve, par la clé idempotente, un job de priorité 0. `solver-live` le prend si l'estimation de mémoire passe ; sinon il part vers les ouvriers.
4. **Événements SSE.** Un flux unique par onglet (hors HTTP/2, un navigateur n'ouvre que 6 connexions par domaine, [MDN](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events)) porte la progression puis l'événement « solution prête » ; l'interface recharge le spot et le badge passe à « exact ».
5. **Aucun ouvrier en ligne.** Le job attend, et le badge l'annonce : « Approché · en attente d'un ouvrier » (état 3 du § 6.3). L'utilisateur garde un coup à jouer ; la note définitive viendra plus tard.

Le badge « exact » n'est délivré que si l'exploitabilité stockée passe sous le seuil du type de spot (0,3 % du pot pour la couche flop, 0,1–0,2 % pour les turns et rivers re-résolus : § 2.2) ; à 3 joueurs, il désigne un ε mesuré par joueur sous 0,5–1 % du pot (§ 4.4), pas une garantie.

**Le badge « approché » se calibre par la mesure [PROPOSITION]** *(note 09, § 15)*. Sur **300 à 1 000 situations** tirées selon l'usage réel, on compare la réponse de la bibliothèque (A) à une résolution exacte du spot réel (E), et l'on calcule, dans E, l'EV perdue en suivant A, l'accord sur le meilleur coup et l'écart de note. On rapporte médiane, P90, P99 et maximum par famille de spot et par distance au point de grille, en isolant chaque source d'erreur : flop représentatif, profondeur interpolée, taille traduite, ranges d'entrée approchées, quantification, abstraction à 3 joueurs.

Trois règles en découlent. Le badge porte un ordre de grandeur (« approché, ±0,05 bb typique » est un exemple de libellé, pas une mesure). **Le P90 de l'erreur doit rester sous la moitié du seuil d'EV qui sépare deux notes** ; au-delà, l'interface affiche « Approximation grossière » (état 4 du § 6.3) et n'attribue pas de note définitive ; une réponse lue sur un flop voisin n'en reçoit jamais avant sa re-résolution exacte, quelle que soit la calibration (§ 3.6.5). Enfin, chaque raffinement réellement effectué alimente `approx_audit` : la calibration s'améliore avec l'usage et guide la densité de la grille (§ 5.1). Deux limites : E a lui-même une exploitabilité non nulle, et il n'existe à 3 joueurs aucune référence exacte calculable pour les gros spots. Le rendu du badge est au § 6.3.

### 3.6 Analyse des mains sans voir les cartes adverses

#### 3.6.1 La grandeur notée : l'EV contrefactuelle de chaque action

**Une décision se note sur une seule grandeur : l'EV de chaque action pour la main exacte du héros, contre la range adverse qui atteint le nœud, avec continuation d'équilibre** *(note 07, § A2)*. Au nœud public n, pour la main h :

- range adverse par Bayes sur la ligne : `r_V(n)[c] ∝ w₀(c) · Π_k σ_V(a_k | c, n_k)`, produit sur les actions adverses observées, combos incompatibles avec h et le board retirés ;
- EV d'une action : `Q(n,h,a) = Σ_c r_V(n)[c | h] · E[gain | a, continuation]` ;
- perte : `ΔEV = max_a Q(n,h,a) − Q(n,h,a_joué)` en bb, et `δ = ΔEV / P`, où P est le pot au moment de la décision, mise à payer incluse.

`postflop-solver` expose déjà ces objets : `expected_values_detail` (EV par action et par main), `strategy` et `normalized_weights` (range atteignant le nœud) ([doc API](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)). **[PROPOSITION]** La **note GTO** prend pour σ_V l'équilibre de la bibliothèque : c'est la note officielle. La note exploitante prend le profil de l'adversaire (§ 3.7) et reste secondaire. Le résultat réel s'affiche pour mémoire et ne note jamais.

**Chaque décision se juge depuis la position atteinte, comme aux échecs.** Q dépend des probabilités d'atteinte de l'adversaire et du hasard, pas de celles du héros : elle reste définie pour une main qui « ne devrait pas être là », si le solveur la garde dans sa liste. **[PROPOSITION]** Donner un poids plancher de **0,5–1 %** à toute main dans les ranges d'entrée postflop (la fiabilité des EV d'une main de poids nul n'est pas testée) et lever un drapeau « main hors range ici » quand son poids GTO au nœud passe sous 1 %.

**Une action mixée n'est jamais une erreur sur un coup isolé** : à l'équilibre, les actions du support ont la même EV. Les erreurs de fréquence ne se mesurent qu'en agrégat (§ 3.6.7).

#### 3.6.2 Estimer les ranges adverses

**La range par défaut est celle de l'équilibre, mise à jour par Bayes ; les trois autres niveaux ne servent qu'à la note exploitante** *(note 07, § A4)*.

| Niveau | Méthode | Limite |
|---|---|---|
| 1. Équilibre + Bayes | `normalized_weights` le long de la ligne | indéfinie sur une ligne de fréquence nulle |
| 2. Correction « population » | biais publiés : sur une mise river de 90–110 % du pot, les réguliers en ligne ont **22 %** de mains faibles contre **33 %** en GTO ([Upswing](https://upswingpoker.com/3-cash-game-exploits-regs-backed-by-data/)) | signe du biais seulement ; aucune base publique sur le home game |
| 3. Profil paramétrique | 3–4 curseurs transformant la stratégie GTO (§ 3.7.3) | non validé empiriquement |
| 4. Mise à jour bayésienne | prior fort, déplacé lentement par les mains saisies (§ 3.7.5) | tendances grossières seulement |

#### 3.6.3 Lignes de fréquence nulle

**Le cas dur est l'action adverse que l'équilibre ne joue jamais (limp, donk bet, min-click), très fréquente entre amis.** Sous Nash, cette ligne n'a pas de range et le solveur cesse d'améliorer le nœud ([GTO Wizard, QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/)). L'état de l'art répond par l'équilibre à réponse quantale (même source), la re-résolution depuis l'état réel ([DeepStack](https://arxiv.org/abs/1701.01724), [Libratus](https://arxiv.org/abs/1705.02955)) ou par un statut « Non-existing GTO spot » ([Analyzer GTO Wizard](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/)). **[PROPOSITION]** Appliquer dans l'ordre :

1. **Prévenir** : inclure les actions « récréatives » dans les arbres de la bibliothèque (limp SB/BTN, petit donk, min-raise).
2. **Lisser** : `σ̃ = (1 − ε)·σ* + ε·u`, u étant un prior simple (softmax sur les EV), pour que toute ligne ait une range.
3. **Re-résoudre depuis le nœud réel** avec la range lissée (river, turn, tapis courts).
4. **Se replier** : nœud voisin avec badge « approché », ou statut « pas de référence GTO » avec la seule note contre profil. Jamais de note « exacte » sur une telle ligne.

#### 3.6.4 Mises hors arbre

**En analyse, la traduction doit être déterministe et continue : mélanger les deux nœuds voisins, puis re-résoudre dès que c'est bon marché** *(note 07, § A3)*. Le poids est celui du mapping pseudo-harmonique du § 2.1, `f = (B − x)(1 + A) / ((B − A)(1 + x))`, de seuil déterministe `x* = (A + B + 2AB) / (A + B + 2)` ([Ganzfried & Sandholm](https://www.ijcai.org/Proceedings/13/Papers/028.pdf)). Sa version aléatoire est la moins exploitable (même source) et sert au bot ; une note, elle, ne peut pas changer d'un affichage à l'autre. **[PROPOSITION]** Calculer la décision dans les nœuds A et B, puis `EV(a) = f·EV_A(a) + (1 − f)·EV_B(a)`, de même pour σ et pour la range adverse. L'erreur de ce mélange n'est mesurée nulle part : il faut la mesurer contre des re-résolutions exactes.

| Situation | Traitement **[PROPOSITION]** |
|---|---|
| River | toujours re-résolue au pot et aux tapis exacts, comme l'Analyzer de GTO Wizard ([aide](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/)) |
| Turn | re-résolu si le budget d'affinage le permet (§ 3.5) |
| Préflop à tapis courts, HU ou à 3 (≤ ~15 bb) | re-résolution du sous-arbre de réponse avec la taille exacte ; dans le domaine jam/fold (HU : ≤ ~12 bb, § 4.2), solve au tapis exact |
| Flop, préflop profond | mélange f / 1 − f, badge « approché », affinage asynchrone |

Conventions : un limp est une action distincte, jamais une taille ; un min-click se traduit entre le call (A = 0) et le plus petit raise de l'arbre ; un overbet, entre la plus grande taille et le tapis ; un all-in court garde son montant réel.

**Le vrai danger est le décalage de pot.** Claudico a foldé A4s avec une cote suffisante parce qu'un raise traduit vers le bas lui faisait croire à ~7 000 jetons investis au lieu de ~10 000 ([Ganzfried](https://arxiv.org/abs/1510.08578)). **[PROPOSITION]** Exprimer toute taille ultérieure en fraction du pot réel et re-résoudre si le SPR réel s'écarte de plus de **~15–20 %** de celui de l'arbre. L'erreur de traduction n'est pas bornée par l'exploitabilité du solve : elle entre dans le plancher de bruit ε.

#### 3.6.5 Barème de notes façon échecs

**Aucun éditeur ne publie de barème d'EV réutilisable : il faut le sien, normalisé par le pot** *(note 07, § A1)*.

| Outil | Ce qui est publié |
|---|---|
| GTO Wizard | classes par fréquence : Best (action la plus fréquente), Correct, Inaccuracy (< **3,5 %** de fréquence, sans perte « significative »), Wrong (jamais jouée), Blunder (jamais jouée et perte « significative ») ; aucun seuil d'EV, formule du GTOW Score non publiée ([aide](https://help.gtowizard.com/measure-performance/)) |
| PokerSnowie | blunder au-delà de **2,0 bb** perdus, seuil réglable ([manuel](https://pokersnowie.com/help/options.html)) |
| Échecs | lichess : 5 / 10 / 15 points de probabilité de gain ([code](https://github.com/lichess-org/lila/blob/master/modules/tree/src/main/Advice.scala)) ; chess.com : 0,05 / 0,10 / 0,20 point attendu ([support](https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-and-etc)) |

**[PROPOSITION] Barème v0, non testé, à calibrer sur un échantillon de mains.** f est la fréquence GTO de l'action jouée pour cette main, ε le plancher de bruit du nœud. **La note se fonde d'abord sur l'EV perdue ; la fréquence n'intervient que comme garde-fou**, pour désigner le « meilleur coup » parmi des actions d'EV égale et pour ne pas pénaliser une action qui fait partie du mélange d'équilibre. Les règles se testent dans l'ordre du tableau et la première vérifiée l'emporte : aucune classe n'en recouvre une autre.

| Rang | Classe | Condition, testée dans cet ordre |
|---|---|---|
| 1 | **Meilleur coup** | ΔEV ≤ ε, et f maximale parmi les actions à ΔEV ≤ ε (s'il n'y en a qu'une, c'est l'action d'EV maximale) |
| 2 | **Bon coup** | ΔEV ≤ ε (autre action d'EV égale, au bruit près) ; ou f ≥ **5 %** (garde-fou : action du mélange d'équilibre, dont l'écart d'EV mesuré relève du bruit) |
| 3 | **Grosse erreur** | δ ≥ **10 %** du pot, ou ΔEV ≥ **2 bb** |
| 4 | **Erreur** | δ ≥ **2,5 %** du pot et ΔEV ≥ 0,05 bb |
| 5 | **Imprécision** | tous les autres cas : ΔEV > ε et f < 5 %, avec δ < 2,5 % du pot ou ΔEV < 0,05 bb |

Trois garde-fous traitent le bruit : (i) sous **0,05 bb** perdus, jamais pire qu'« imprécision » (micro-pots limpés), ce que porte le rang 4 (au rang 3, la perte dépasse toujours ce plancher, un pot valant au moins 1,5 bb) ; (ii) `ε = max(2 × exploitabilité cible du solve en bb ; 0,01 bb)`, stocké avec chaque solution ; (iii) ε doublé et badge affiché si la solution est approchée (taille traduite, tapis interpolé, flop voisin).

**Une réponse lue sur un flop voisin ne donne jamais de note définitive.** Elle fournit tout de suite un coup recommandé et des EV indicatives sous le badge « approché » ; la note calculée avec ε doublé s'affiche comme provisoire et n'entre dans aucune statistique du bilan de session (§ 3.6.7) tant que la re-résolution exacte du flop réel n'est pas arrivée. Une taille traduite ou un tapis interpolé gardent le board réel ; un flop voisin change les cartes elles-mêmes, et l'erreur de ce mapping n'a jamais été mesurée (§ 4.3).

Les seuils valent environ la moitié de ceux de chess.com, car une main contient plusieurs décisions aux écarts d'EV plus faibles ; ils restent au-dessus de la précision de solve (0,1–0,3 % du pot chez [GTO Wizard](https://blog.gtowizard.com/how-solvers-work/)).

**Deux indicateurs restent séparés.** Le principal est l'EV perdue, en bb et en bb/100. Un score pédagogique par décision, `score = 100 · exp(−δ / δ₀)` avec δ₀ ≈ 7 % du pot, donne ~70 à δ = 2,5 % et ~24 à 10 %. L'outil note d'abord le type d'action (fold, check-call, bet-raise), puis la taille en sous-note.

#### 3.6.6 Ajustements à 3 joueurs

**À 3, la note se libelle « contre la stratégie de référence » et son plancher de bruit s'élargit d'un facteur 2 à 3** **[PROPOSITION]**. Q se calcule avec le produit des ranges des deux adversaires, mais le profil stocké n'a pas les garanties d'un équilibre à deux joueurs (§ 2.2). Dès qu'un joueur a foldé, l'outil note dans le sous-jeu HU, avec les ranges issues du préflop à 3.

#### 3.6.7 Bilan de session et détection de fuites

**Une fuite se classe par EV totale perdue (fréquence de la situation × sévérité moyenne), pas par la pire main** *(note 07, § B1)*. GTO Wizard a annoncé ce principe pour un « Leak Finder » ([HH Analyzer 2.0](https://blog.gtowizard.com/redefining-precision-introducing-hh-analyzer-2-0-and-much-more/)), dont la sortie n'est pas confirmée. **[PROPOSITION]** L'unité est la décision du héros, étiquetée par classe : street × position × type de pot × rôle × spot × tranche de tapis (5–10, 10–15, 15–25, 25–50, 50–100, 100–150 bb). Chaque classe porte n, la ΔEV totale et moyenne, le taux d'erreurs et la direction dominante de l'erreur ; le classement s'exprime en bb/100. Une décision dont la note est encore provisoire (§ 3.6.5) reste hors de tous ces agrégats jusqu'à sa re-résolution exacte.

**Un écart de fréquence se teste contre la fréquence GTO des mains réellement reçues, pas contre celle de la range.** Pour l'action a sur les décisions i d'une classe : `k = Σ_i 1[action jouée = a]`, `E = Σ_i p_i` avec `p_i = σ*(a | h_i, n_i)`, `V = Σ_i p_i(1 − p_i)` ([loi de Poisson-binomiale](https://en.wikipedia.org/wiki/Poisson_binomial_distribution)), `z = (k − E) / √V`. L'outil affiche « 9 folds observés, 5,2 attendus en GTO avec tes mains ».

| Niveau de preuve **[PROPOSITION]** | Condition |
|---|---|
| Aucun : liste des mains, sans phrase | en dessous des seuils |
| Piste | n ≥ 8 et \|z\| ≥ 1,5 |
| Probable | n ≥ 20 et \|z\| ≥ 2 |
| Établi | n ≥ 50 et significatif après correction de [Benjamini–Hochberg](https://en.wikipedia.org/wiki/False_discovery_rate) sur toutes les classes testées |

**La ΔEV est bien moins bruitée que les gains** : elle est déterministe à cartes données, d'où un bilan utile dès **100–300 mains** **[estimation]**, avec un intervalle par bootstrap sur les mains.

**Le biais de sélection des mains saisies se traite par un champ obligatoire et une repondération.** Les mains « marquantes » sur-représentent gros pots et rivers. **[PROPOSITION]** (i) Un champ `mode_saisie` distingue *session complète* et *main marquante* ; fréquences et bb/100 ne se calculent que sur les blocs complets et sur les mains du bot et du quiz, qui n'ont pas ce biais. (ii) Les mains marquantes n'alimentent que la ΔEV moyenne par décision dans la classe. (iii) Coût standardisé : `bb/100 estimé = Σ_classes (occurrences de la classe pour 100 mains en GTO contre GTO, tirées de la bibliothèque) × (ΔEV moyenne observée dans la classe)`. (iv) Un drapeau « exploit assumé » retire une déviation volontaire du classement.

Chaque décision stocke l'EV de toutes ses actions, pour pouvoir changer de barème sans re-résoudre (schéma au § 3.3 et *note 07, § B2*). L'écran du bilan est décrit au § 6.5.

### 3.7 Bots et profils d'adversaires

#### 3.7.1 Faire jouer le bot depuis la bibliothèque

**Le bot GTO est une lecture de table : il tire son action dans la stratégie mixte stockée pour sa main** *(note 07, § C1)*, en moins de 50 ms hors re-résolution **[estimation]**. **[PROPOSITION]** La boucle : (1) identifier le nœud (tranche de tapis, ligne, classe d'isomorphisme du board) ; (2) traduire une mise humaine hors arbre par le mapping pseudo-harmonique **aléatoire**, un seul tirage par action, mémorisé pour la main ; (3) tirer l'action dans σ* ; (4) convertir la taille en fraction du pot réel ; (5) mettre à jour les deux ranges par Bayes ; (6) re-résoudre le sous-jeu au turn, à la river ou si le SPR dérive de plus de 15–20 %.

**La traduction reste structurellement exploitable.** La meilleure réponse locale (LBR) exploite Slumbot 2016 de **4 020 ± 115 mBB/main**, plus de quatre fois le coût de tout folder ([Lisý & Bowling](https://arxiv.org/abs/1612.07547)). Pour un outil d'étude c'est acceptable si les arbres contiennent les tailles « home game » et si le débriefing, qui réutilise le pipeline du § 3.6, signale chaque traduction (« le bot a approximé ta mise de 37 % du pot par 33 % »).

#### 3.7.2 Échelle de difficulté

**Aucun éditeur ne documente comment il affaiblit ses bots.** Advanced Poker Training annonce quatre niveaux sans méthode ([blog APT](https://www.pokertraining.com/poker/blog/gto-style-mtt-bots-arrive-at-apt/)) ; les niveaux Standard / Grouped / Simple de GTO Wizard simplifient la tâche du joueur, pas l'adversaire ([aide Trainer](https://help.gtowizard.com/how-to-use-the-trainer/)), et sont à reprendre pour le quiz (§ 6.6).

| Niveau **[PROPOSITION]** | Construction |
|---|---|
| GTO | tirage exact dans σ* |
| GTO simplifié | purification (action la plus fréquente, ou seuillage à 10–15 %), 1–2 tailles par nœud |
| Régulier imparfait | réponse quantale `σ ∝ (σ* + ε₀) · exp((Q − Q_max) / (τP))`, τ faible |
| Récréatif | profil « fish » et τ plus élevé |
| Profil d'ami | paramètres θ du joueur (§ 3.7.3) |

Le bruit uniforme (« joue au hasard x % du temps ») est à éviter : il fait folder les nuts, alors que la pondération par perte d'EV garde un bot crédible.

#### 3.7.3 Bots « profils d'amis »

**Recommandation pour la première livraison des profils (V2 de la roadmap, § 7.2) : fabriquer le profil en transformant toute la stratégie adverse de la bibliothèque, sans re-solve** *(note 07, § A4 et C2)*. Le node locking classique ne convient pas à une fuite globale : il verrouille un nœud, et le solveur « will course-correct before and after nodes » ([GTO Wizard](https://blog.gtowizard.com/how-solvers-work/)). GTO Wizard modélise ses profils par des incitations virtuelles en % du pot sur tout l'arbre ; son « Fish » vaut **+4 % à call et −6 % à check** ([Profiles Explained](https://blog.gtowizard.com/profiles_explained_modeling_exploitable_opponents/)). **[PROPOSITION]** Reprendre cette unité dans une transformation des tables :

`σ̃(a | c) ∝ (σ*(a | c) + ε₀) · exp(b_t(a) / τ) · exp((Q(c,a) − max_a′ Q(c,a′)) / (τ · P))`

| Curseur | Paramètre |
|---|---|
| Paie trop / se couche trop | `b_call − b_fold` |
| Agressif / passif | `b_bet − b_check` |
| Bluffe trop / pas assez | `b_bluff`, sur les seules mains de mise d'equity < 50 % contre la range de call |
| Imprévisible | τ (0,02–0,10) |

Avec b = 0 et ε₀ → 0 (ε₀ ≈ 0,01 par défaut), on retrouve σ*. Chaque curseur étant monotone, une dichotomie le cale sur une fréquence cible (« fold face au c-bet = 35 % »). Pour un profil cohérent sur plusieurs streets, Q se recalcule de la river vers le flop en une passe d'arbre. Cette famille n'est pas validée empiriquement. La variante par re-solve, qui verrouille tous les nœuds du joueur avec `lock_current_strategy` ([doc API](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)), coûte un solve par spot et par profil, et son comportement à grand nombre de verrous n'est pas documenté : option V3, non chiffrée.

#### 3.7.4 Meilleure réponse exploitante

**Contre une stratégie adverse entièrement fixée, la meilleure réponse est une passe d'arbre**, en temps linéaire dans sa taille ([Johanson & Bowling](https://proceedings.mlr.press/v5/johanson09a.html)) : c'est la routine du calcul d'exploitabilité. **[PROPOSITION]** L'outil calcule trois réponses :

| Réponse | Définition |
|---|---|
| X | action GTO de la bibliothèque |
| Y_max | `argmax_a Q^profil(n,h,a)`, continuation exploitante |
| Y_rob | réponse robuste : l'adversaire joue `p·σ̃ + (1 − p)·σ′`, σ′ libre, `p = P_max · min(n, 10) / 10`, P_max ≈ 0,5–0,8 ; variante sans solve : exploiter la street courante, continuation GTO |

**La meilleure réponse pure est fragile** : « a brittle computation, and can perform poorly when the model is wrong » ([Johanson et al.](https://poker.cs.ualberta.ca/publications/NIPS07-rnash.pdf)). L'outil fournit donc quatre données à l'écran (§ 6.7) : l'action GTO, l'action contre le profil et son gain, le **coût si le profil est faux** (la ΔEV GTO de Y, déjà en bibliothèque) et la confiance. Exemple : « GTO : check (mix 70/30). Contre Paul (paie trop) : mise 75 % (+0,4 bb). Si le profil est faux : −0,15 bb. Confiance : faible (12 mains). » **[PROPOSITION]** Y ne s'affiche que si `gain > max(0,1 bb ; 2 × coût si faux × (1 − confiance))`. La recommandation principale reste GTO : l'outil est généraliste, les profils sont secondaires.

#### 3.7.5 Ce que quelques dizaines de mains permettent d'estimer

**Quelques dizaines de mains classent un ami sur deux axes grossiers (large/serré, passif/agressif), pas sur ses fréquences river.** Intervalles de Wilson à 95 % (calcul des chercheurs, sans script conservé ; [formule](https://en.wikipedia.org/wiki/Binomial_proportion_confidence_interval)) :

| Observations d'un même type de décision | Fréquence observée | Intervalle |
|---|---|---|
| 20 | 60 % | [39 % ; 78 %] |
| 50 | 62 % | [48 % ; 74 %] |
| 100 | 62 % | [52 % ; 71 %] |

Détecter un écart de 14 points demande ~100 occurrences du même type de décision ; or 40–50 mains de HU donnent ~20–25 décisions préflop par position, ~10 occasions de c-bet et 2–5 rivers face à une mise **[estimation]**. **[PROPOSITION]** Les profils sont donc des priors nommés, réglables à la main, que les données ne déplacent que lentement : prior équivalent à 5–20 pseudo-observations (DBBR utilise N_prior = 5, [Ganzfried & Sandholm](https://www.cs.cmu.edu/~sandholm/opponentModeling.aamas11.pdf)), et estimation des seuls 3–4 curseurs θ par maximum a posteriori sur `L(θ) = Π_obs Σ_c r(c) · σ̃_θ(a_obs | c)`.

#### 3.7.6 Évaluer la force du bot

**Les deux bancs publics sont inadaptés : Slumbot et le GTO Wizard Benchmark jouent en heads-up à 200 bb remis à zéro à chaque main** ([Slumbot](https://www.slumbot.com/sample_api.py), [arXiv 2603.23660](https://arxiv.org/abs/2603.23660)). Aucun banc n'existe pour les tapis courts ni pour le 3-handed : ils servent au mieux de test de fumée du code de jeu. **[PROPOSITION]** L'évaluation est interne *(note 07, § C3)* :

1. exploitabilité exacte de chaque sous-jeu résolu, stockée (c'est aussi ε) ;
2. LBR contre le bot complet, avec des tailles hors arbre, en comparant « traduction seule » et « traduction + re-résolution turn/river » ;
3. cohérence en auto-jeu : l'EV moyenne par position retrouve les valeurs racine de la bibliothèque ;
4. matchs contre l'humain ou contre les bots profils avec AIVAT, qui réduit le nombre de mains nécessaires « by more than a factor of 10 » ([Burch et al.](https://arxiv.org/abs/1612.06915)) ;
5. bots profils : vérifier par simulation que la meilleure réponse gagne l'EV annoncée, et mesurer ce qu'elle perd contre le bot GTO.

À 3 joueurs, seuls les contrôles 3 et 4 et les tests de bon sens du § 3.8 s'appliquent.

### 3.8 Validation et tests

**La correction se prouve par étages, du plus exact au plus empirique** : chaque étage ne s'appuie que sur ceux du dessous, et seuls les premiers peuvent bloquer un commit *(note 09, § 11 à 14)*.

| Étage | Ce qu'on teste | Référence | Critère d'acceptation |
|---|---|---|---|
| 1. Évaluateur | Énumération exhaustive des mains de 5 et de 7 cartes | **2 598 960** et **133 784 560** mains, décomptes par catégorie ([Wikipedia](https://en.wikipedia.org/wiki/Poker_probability)) | Égalité exacte ; invariance par permutation des couleurs |
| 2. Équité | AA contre KK préflop, couleurs précisées | **81,2555 % / 81,9461 % / 82,6366 %** selon 0, 1 ou 2 couleurs communes **[calcul propre]**, à reconfirmer par un second outil ; le « 81,9 % » usuel n'est que leur moyenne | Comptes entiers exacts, sans tolérance |
| 3. Jeux jouets | Le noyau CFR maison résout Kuhn et Leduc par simple changement de définition du jeu | Kuhn : **−1/18** ([Wikipedia](https://en.wikipedia.org/wiki/Kuhn_poker)) ; Leduc : **−0,085606** ([Lanctot et al.](https://arxiv.org/pdf/1711.00832)) | Valeur à ± 10⁻³, exploitabilité < 10⁻³ au Kuhn |
| 4. Rivers analytiques | Range polarisée contre bluff-catchers, mise b pour un pot de 1 | Bluffs/values = b/(1+b), défense 1/(1+b) (formules redérivées par les chercheurs, sans URL) | Tolérance liée à l'exploitabilité atteinte ; b ∈ {0,33 ; 0,5 ; 1 ; 2} |
| 5. Oracle de règles | Machine à états, parseur de saisie, pots annexes | Tests de propriétés ; test différentiel contre **pokerkit 0.7.8** ([PyPI](https://pypi.org/project/pokerkit/)) | 10³ mains pré-générées en CI, 10⁵ la nuit ; conservation des jetons, aller-retour de la notation |
| 6. Postflop HU | ~20 spots figés, résolus aussi par un moteur indépendant | **TexasSolver**, export JSON ([README](https://github.com/bupticybee/TexasSolver)) | Écart d'EV à la racine ≤ somme des deux exploitabilités ; même résultat après permutation des couleurs |
| 7. Préflop court | Module jam/fold HU, toutes profondeurs | Données brutes HoldemResources, 1 à 200 bb par pas de 0,05 bb ([HoldemResources](https://www.holdemresources.net/hune)) | Écarts tolérés seulement sur les mains proches de l'indifférence, mesurés en EV |
| 8. Trois joueurs | Jam/fold à 3, puis rivers et turns à 3 | Une seule cible publiée : la main isolée à 7,5/7,5/7,5 bb de Ganzfried et Sandholm ([AAMAS 2008](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)) | ε par joueur, pas de seuil établi dans la littérature |
| 9. Bout en bout | ~30 mains saisies : nœuds reconnus, EV, EV perdue, note ; bot en auto-jeu | Fichiers de référence relus à chaque changement | Gain moyen par siège ≈ 0 en donnes dupliquées ; performances à ± 10 % sur le Mac |

**Le préflop court a déjà ses cibles chiffrées, détaillées au § 4.2** : le chart « No Ante » de HoldemResources, que le petit solveur jam/fold écrit pendant la recherche reproduit sur les mains contrôlées **[calcul propre]** *(note 03, § 1)*, et les six fréquences de la « main isolée » de Ganzfried et Sandholm à 7,5 / 7,5 / 7,5 bb pour le jam/fold à 3 *(note 03, § 2)*. Pour les arbres HU avec limp et relance, seuls existent des ordres de grandeur : à 10 bb, la SB joue ~88 % de ses mains et ne fait tapis qu'avec ~22 % ([GTO Wizard](https://blog.gtowizard.com/isolating_limpers_in_short_stack_hu/)).

**On compare des EV et des exploitabilités, pas des fréquences main par main.** En jeu à deux joueurs à somme nulle, tous les équilibres ont la même valeur mais pas la même stratégie ([théorème du minimax](https://en.wikipedia.org/wiki/Minimax_theorem), non revérifié) : une main indifférente peut être mixée différemment par deux solveurs corrects. L'ordre de preuve est donc : EV à la racine par joueur ; **exploitabilité croisée** (importer la stratégie de TexasSolver dans notre arbre et calculer notre meilleure réponse contre elle, ce qui valide à la fois sa solution et notre calcul) ; EV par main ; fréquences agrégées aux premiers nœuds, avec une tolérance calibrée en comparant d'abord deux exécutions de notre propre solveur ; fréquences par main seulement pour repérer les erreurs grossières. Préalable : lire dans le code la convention exacte du calcul d'exploitabilité de `postflop-solver`, que la documentation ne précise pas, en gardant en tête que le NashConv d'OpenSpiel vaut deux fois l'exploitabilité ([Rudolph et al.](https://arxiv.org/html/2502.08938v3)).

**À 3 joueurs, on mesure un niveau de confiance, on ne valide pas un équilibre.** Trois mesures remplacent la garantie : le gain de meilleure réponse de chaque joueur contre les deux autres figés (ε₁, ε₂, ε₃), la dispersion des EV entre graines (un spot instable reçoit un badge de confiance réduit), et la cohérence avec un solve HU exact dès qu'un joueur s'est couché. Le noyau passe d'abord le Kuhn à 3 joueurs, dont une famille d'équilibres est prouvée ([Szafron et al.](https://poker.cs.ualberta.ca/publications/AAMAS13-3pkuhn.pdf)) : ε par joueur proche de 0 est le critère bloquant ; l'utilité de −1/48 du joueur 2, lue sur Wikipedia dans un rendu dégradé, reste un indice, d'autres équilibres étant possibles.

| Référence gratuite | Usage | Limite |
|---|---|---|
| TexasSolver (AGPL, local) | Automatisé, postflop HU | Benchmark de l'auteur sur un seul spot ; définition de son exploitabilité à lire dans le code |
| Données brutes HoldemResources | Automatisé, jam/fold HU | Conditions de réutilisation non lues : garder les données hors dépôt dans le doute |
| [WASM Postflop](https://wasm-postflop.pages.dev/), GTOpen | Non-régression ; second oracle (§ 5.5) | Le premier partage le moteur de la base ; le second est jeune et auto-déclaré |
| MonkerSolver, Simple Postflop, Jesolver (versions gratuites) | Contrôles manuels | Limitées au turn et à la river (§ 2.3) |
| Essai gratuit de HRC | Grille de cas à 3 joueurs en chipEV, exportée à la main | 14 jours selon une source tierce, non rejouable : à planifier ([PokerStrategy](https://www.pokerstrategy.com/poker-software-tools/holdem-resources-calculator/)) |
| GTO Wizard gratuit | Contrôles manuels à l'unité | ~1 spot postflop par jour selon des sites tiers, non confirmé ([PokerNews](https://www.pokernews.com/poker-tools/gto-wizard/plans-and-pricing.htm)) |

Les outils commerciaux ne servent qu'à des vérifications manuelles, sans extraction automatisée ni réutilisation de leurs solutions. Aucune référence gratuite ne couvre le préflop HU profond ni le postflop à 3 joueurs.

**Critères d'acceptation [PROPOSITION].** La V1 sort quand les étages 1 à 4 sont entièrement verts en CI à chaque commit, que les étages 5 à 7, qui valident le contenu même de la V1 (oracle de règles, postflop HU contre TexasSolver, jam/fold HU contre HoldemResources), le sont en exécution nocturne, et que toute solution servie avec le badge « exact » porte une exploitabilité stockée sous son seuil : **≤ 0,3 % du pot** pour la bibliothèque flop, **≤ 0,1–0,2 %** pour les turns et rivers re-résolus (§ 2.2). Un panier fixe de 10 spots garde les courbes de convergence : toute régression fait échouer le test. Limite à afficher : cette exploitabilité vaut **dans l'arbre abstrait**, à tailles de mise fixées ; l'erreur face aux tailles réelles relève de la calibration du § 3.5.

**Les tests longs passent par la file de jobs.** Les étages rapides (moins de 2 minutes) tournent à chaque commit ; jeux jouets longs, validation croisée, auto-jeu et différentiel complet tournent la nuit sur un ouvrier, sous un type de job dédié, avec résultats dans la page « État ».

### 3.9 Extensions futures

**L'ossature survivrait à un changement de variante ou de nombre de joueurs, pas le moteur** (extension hors périmètre, simple note). La file de jobs, le stockage adressé par contenu, la clé de cache (qui porte la version du moteur et la configuration d'arbre) et le format PHH, dont l'analyseur pokerkit couvre de nombreuses variantes ([PyPI](https://pypi.org/project/pokerkit/)), ne dépendent ni de la variante ni du nombre de joueurs.

- **Quatre joueurs ou plus.** Le noyau MCCFR abstrait écrit pour 3 joueurs se généralise s'il est paramétré par le nombre de sièges dès l'origine ; ce qui ne passe pas à l'échelle, c'est tout le calcul exact (arbres à ranges explicites) et la grille de tapis, qui devient une grille de n-uplets. Il faudrait un blueprint avec recherche à profondeur limitée, soit un autre ordre de grandeur de calcul (Pluribus : 12 400 heures-cœur, § 2.1).
- **Autres variantes.** `postflop-solver`, l'évaluateur, les 169 classes de mains, l'isomorphisme des flops et la grille 13×13 sont propres au Hold'em : une autre variante remplace le crate `engine` et les vues de ranges, pas le serveur ni les ouvriers.

**[PROPOSITION]** Séparer dès la V1 la définition du jeu du noyau CFR (ce que l'étage 3 des tests impose déjà) et écrire « siège » plutôt que « héros et adversaire » dans les schémas.

---

## 4. Compromis chiffrés : précision, temps, RAM et disque par type de spot

### 4.1 Statut des chiffres et benchmarks de référence

**Aucun solve n'a tourné sur les machines du projet : tous les temps et toutes les RAM « par machine » de ce rapport sont des extrapolations.** `postflop-solver` a été cloné et lu, ni compilé ni exécuté. Seuls de petits scripts Python ont réellement tourné pendant la recherche (jam/fold HU, comptage de nœuds) ; ils sont conservés dans `scripts_verification/` et leurs résultats portent l'étiquette **[calcul propre]**.

| Famille | Origine des temps | Origine des tailles | Incertitude |
|---|---|---|---|
| Postflop HU | **Un seul benchmark public** : Desktop Postflop, Ryzen 7 3700X, 6 threads, 0,3 % du pot en 24,9 s pour 1,27 Go (32 bits) ou 24,7 s pour 679 Mo (16 bits) ([README de wasm-postflop](https://github.com/b-inary/wasm-postflop#comparison)). Constante dérivée : **t_ref ≈ 40 s par Gio 16 bits à 0,3 %** **[estimation]** ; ×0,8 pour 0,5 %, ×1,8 pour 0,1 % | Ré-implémentation des règles d'arbre et de la formule mémoire du moteur (`treecount.py`), validée sur un seul exemple : 11,83 Mo modélisés contre 11,50 Mo annoncés ([file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)) | Temps à ×2 près au mieux ; 1,5 à 2 fois plus d'itérations possibles sur arbre profond ; ranges par ligne préflop supposées |
| Préflop jam/fold | CFR+ en numpy **[calcul propre]** (`pf.py`) | Exactes | Faible |
| Préflop en arbre complet | **Aucun temps publié** (HRC, MonkerSolver, Simple Preflop, PioSOLVER) | Nombres de nœuds non mesurés | Inconnue principale du projet |
| Postflop à 3 | Deux projets personnels de 2026, auto-déclarés, sans licence ([PokerTrainer PR #9](https://github.com/poshakpathak/PokerTrainer/pull/9), [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)) | Énumération d'arbres maison (`tree3.py`), qui encadre ces deux mesures | ×2 à ×3 sur la RAM, ×3 sur les temps |

**Facteurs de vitesse et RAM utilisable par machine.** La section 5 réutilise ce tableau tel quel : le temps d'un solve vaut t_ref multiplié par le facteur. Tout est **[estimation]** ; Geekbench n'est qu'un indicateur, le CFR étant surtout limité par la bande passante mémoire *(note 04, § 4 ; note 06)*.

| Machine | Facteur de temps (× t_ref) | RAM utilisable par le solveur | Base du facteur |
|---|---|---|---|
| Ryzen 7 3700X, 6 threads | 1 | — | Référence |
| MacBook M2 (4P + 4E) | **0,7** (÷1,4 ; plage ÷1 à ÷1,9) | **≈ 5 Gio** | Geekbench 6 multi ≈ 10 100 contre ≈ 8 400–8 700 ([nanoreview](https://nanoreview.net/en/cpu-compare/apple-m2-vs-amd-ryzen-7-3700x), [cpu-monkey](https://www.cpu-monkey.com/en/compare_cpu-amd_ryzen_7_3700x-vs-apple_m2)) |
| PC fixe 16 Go | **0,8 à 1,5** | **≈ 12 Go** | Supposé : CPU non précisé dans le brief |
| VPS OVH 2 vCPU Haswell | **3 à 6** | **≈ 0,9 Go par job**, un solve à la fois | Aucun score trouvé ; charge partagée avec le site |
| Oracle Always Free 2 OCPU / 12 Go | **≈ 3,5** (plage 2,4 à 4,6) | **≈ 10 Go** | Refait pour ce rapport : ×1,5 (plage 1,2–2,2) dans la note 04 pour 4 OCPU ([VPSBenchmarks](https://vpsbenchmarks.com/yabs/oracle_cloud-4c-23gb-aa67ad)), doublé ; recoupé par la note 06 (un cœur Neoverse-N1 ≈ 0,3–0,45 cœur P de M2, [Geekbench Altra](https://browser.geekbench.com/v6/cpu/18441706)) |
| VM Spot GCP t2d-standard-8 (8 vCPU / 32 Go) | **≈ 1,1** (plage 0,8 à 1,6) | **≈ 28 Go** | Dérivé pour ce rapport, absent des notes : 8 cœurs physiques à ≈ 1 130–1 185 en Geekbench 6 mono ([EPYC 7763 KVM](https://browser.geekbench.com/v6/cpu/15667944)) contre 6 threads à ≈ 1 640, en supposant les T2D de cette génération (non vérifié) ; quota de vCPU de l'essai non confirmé ([Google quotas](https://docs.cloud.google.com/docs/quotas/overview)) |

**L'Oracle à 2 OCPU est environ cinq fois plus lent que le M2, du même ordre que le VPS** : son intérêt est d'être allumé 24 h/24 avec 10 Go, pas son débit. **Le M2 reste l'ouvrier le plus rapide pour tout ce qui tient sous 5 Gio.**

**[PROPOSITION] Runs de référence à lancer avant toute campagne** (2 à 3 jours de travail hors R4 et R5) :

| # | Machines | Spot | Ce qu'on mesure |
|---|---|---|---|
| R1 | Les cinq | Un même flop HU qui tient partout : 1 taille par street, SPR 2, 1 000 combos par joueur (0,42 Gio, t_ref 17 s d'après le modèle) | Temps pour 0,5 / 0,3 / 0,1 %, itérations, pic de RAM réel contre `memory_usage()`, 16 contre 32 bits, 4 contre 8 threads sur le M2 ; remplace les facteurs ci-dessus |
| R2 | M2, PC, VM GCP | 10 solves du § 4.3, dont un pot limpé à 12 bb sur flop rainbow (5,6 Gio) et un pot limpé à 150 bb | Linéarité temps/mémoire, pression mémoire et étranglement thermique du M2 sur plusieurs heures, taux zstd de la couche flop, taux de préemption Spot |
| R3 | VPS | Re-résolutions turn (2 tailles, SPR 5 et 10) et river, site en charge, plafond de 900 Mo | Latence de bout en bout, coût fixe de préparation |
| R4 | M2 | Prototype d'arbre préflop HU complet à 20 bb (MCCFR + buckets) | RAM et temps jusqu'à stabilité des ranges : seule façon de chiffrer le § 4.2 |
| R5 | M2, VPS | Prototype de river à 3 joueurs (1 à 2 jours selon la note 05) | Calibre tout le tableau du § 4.4 |

### 4.2 Préflop et tapis courts

**Le jam/fold HU est un problème clos : un jeu 169 × 169, exact, calculable à la demande au tapis exact sur le VPS.** Avec la table d'équités exactes de G. Irving (114 Ko en float32, [exact.txt](https://raw.githubusercontent.com/girving/poker/master/exact.txt)) et des poids de card removal, un CFR+ en numpy mono-thread atteint 3,4e-4 bb d'exploitabilité en 0,04 s et moins de 1e-5 bb en 0,45 s à 10 bb **[calcul propre]** ; quelques millisecondes sont attendues en Rust **[estimation]**. Il reproduit le chart « No Ante » de [HoldemResources](https://www.holdemresources.net/hune) sur les mains vérifiées (K2s poussée à 19 bb, pas à 20 ; seuil publié 19,3) et donne 58,3 % de push et 37,4 % de call à 10 bb **[calcul propre]**. Les données brutes de HoldemResources (1 à 200 bb par pas de 0,05 bb) sont la cible de validation HU.

**En heads-up, le jam/fold ne suffit plus au-delà de 7 à 10 bb.** Il est prouvé quasi optimal jusqu'à 6,67 bb effectifs : aucun joueur ne gagne plus de 0,014 de probabilité de victoire en en déviant (Miltersen & Sørensen, cités par [Ganzfried & Sandholm, AAMAS 2008](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)). La valeur de la SB en jam/fold s'annule vers **7,8 bb**, puis tombe à −0,045 bb/main à 10 bb, −0,127 à 15 bb et −0,229 à 25 bb **[calcul propre]** ; ce sont des minorants de la perte si la SB a une valeur positive dans le jeu complet (hypothèse usuelle, non sourcée). À 10 bb, la solution sans ante de GTO Wizard joue ~88 % des mains à la SB mais ne fait tapis qu'avec ~22 % ([GTO Wizard](https://blog.gtowizard.com/isolating_limpers_in_short_stack_hu/)). **[PROPOSITION]** En HU, jam/fold exact comme réponse définitive jusqu'à **~7 bb** de tapis effectif, comme réponse immédiate « approchée » de 7 à **~12 bb**, comme simple sous-arbre au-delà ; ces deux seuils font foi dans tout le rapport. La perte réelle à 10–25 bb n'est publiée nulle part : l'arbre complet la mesurera.

**À 3 joueurs, le chipEV réduit le problème de Ganzfried & Sandholm à des jeux indépendants d'une main.** Leur tournoi (blindes 300/600, paiements 50/30/20) exige une itération sur 946 états de tapis ; leur colonne « main isolée » correspond exactement au format du projet. **Cible de validation** à 7,5 / 7,5 / 7,5 bb : BTN tapis 35,5 % ; SB 23,4 % après tapis, 63,3 % après fold ; BB 30,8 % après tapis-fold, 46,6 % après fold-tapis, 19,7 % après tapis-tapis ([AAMAS 2008, Table 2](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)). Jusqu'à 10 bb, le solveur préflop multiway gratuit de GTO Wizard sert de second oracle manuel ([GTO Wizard](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)). Aucun seuil de validité du jam/fold n'est prouvé ni publié à 3 joueurs : **[PROPOSITION]** le rapport y reprend les bornes du HU (définitif jusqu'à ~7 bb, « approché » jusqu'à ~12 bb), à réviser quand les premiers arbres complets à 3 mesureront la perte ; au-delà, le tapis direct n'est plus qu'une action du bouton parmi d'autres, gardée jusqu'à ~15 bb (tableau ci-dessous).

**Le chipEV est cohérent en winner-take-all, avec quatre réserves à afficher.** Avec un seul prix, l'équité ICM vaut la part de jetons ([Wikipedia, ICM](https://en.wikipedia.org/wiki/Independent_Chip_Model)) : elle est linéaire, donc maximiser l'ICM d'une main revient à maximiser le chipEV *(inférence, note 03, § 2)*. Réserves : (1) les blindes à poser à la main suivante pèsent quand un tapis vaut 2–3 bb ou moins (chez G&S, l'ICM attribue 28,85 $ à une BB très courte contre 25,86 $ à l'équilibre, avec paiements 50/30/20) ; (2) l'écart de niveau est ignoré ; (3) à 3, l'équilibre n'est ni unique ni sûr (§ 2.2) ; (4) la convergence n'est pas garantie, d'où le calcul systématique du gain de déviation de chaque joueur, exact ici sur 1 014 ensembles d'information par triplet. Aucune source ne chiffre l'écart entre chipEV et probabilité de victoire à 3 en winner-take-all.

**Arbres complets : limp, min-raise et tapis dès 7 bb, 3-bet non all-in au-dessus de ~20 bb.** **[PROPOSITION]**, à valider par expérimentation *(note 03, § 3)* :

| Profondeur | Actions |
|---|---|
| HU ≤ 7 bb | fold / tapis (limp SB en option) |
| HU 7–15 bb | SB : fold, limp, 2x, tapis ; BB sur limp : check, iso 2,5–3 bb, tapis ; pas de 3-bet non all-in |
| HU 15–30 bb | idem, plus 3-bet ~3x au-dessus de ~20 bb ; 4-bet = tapis |
| HU 30–150 bb | open 2–2,5x (+ limp), 3-bet 3,5–4x, 4-bet 2,2–2,5x, 5-bet tapis |
| À 3 joueurs | BTN : fold, 2–2,3x, tapis (≤ ~15 bb) ; SB sur fold comme en HU ; squeeze = tapis sous ~25 bb |

Une « grosse » taille d'open (3–4x) s'ajoute à partir de 15 bb, uniquement pour encadrer les relances irrégulières des parties entre amis.

**Grilles : 46 profondeurs en HU ; à 3, une grille cible de 210 triplets, précédée d'un premier lot de 51.** **[PROPOSITION]** En HU : pas de 1 bb de 5 à 25 bb (21 points), de 2,5 bb jusqu'à 50 (10), de 5 bb jusqu'à 100 (10), de 10 bb jusqu'à 150 (5). Le précédent commercial est du même ordre : 45 profondeurs pour 1–72 bb en HU SNG, 28 profondeurs plus 187, puis plus de 600 configurations asymétriques en Spins ([GTO Wizard, Status](https://blog.gtowizard.com/status-and-info-about-our-solutions/), [New Spins solutions](https://blog.gtowizard.com/new-spins-solutions-study-plans-and-ev-comparison/)). À 3, les jetons du plus gros tapis au-delà du deuxième ne peuvent pas être misés : en plafonnant le maximum, N valeurs par joueur donnent **(3N² − N)/2** triplets au lieu de N³ *(inférence, exacte en chipEV)*. Six valeurs font **51 triplets** ; douze valeurs de 5 à 150 bb, **210 triplets** ; 18 valeurs, 477 ; les 21 valeurs d'un pas de 1 bb de 5 à 25 bb, 651. Ces nombres s'articulent ainsi dans tout le rapport : **51 triplets** forment le premier lot d'arbres complets, lancé après la mesure d'un triplet (V2, § 5.1) ; **210 triplets** sont la grille cible (V3), sur laquelle portent les coûts et le stockage chiffrés ici ; **651** n'est que la borne haute d'une densification ultérieure sous 25 bb, ni planifiée ni chiffrée. Le jam/fold à 3 n'a pas de grille : il est résolu au tapis exact.

**Interpolation : interpoler les EV, pas les fréquences.** Aucune littérature n'a été trouvée ; les outils servent le point de grille ou re-résolvent au tapis exact. Le jam/fold n'a pas de classement fixe des mains et présente des intervalles de push non connexes (63s chez [HoldemResources](https://www.holdemresources.net/hune)). **[PROPOSITION]** Stocker l'EV de chaque action, interpoler linéairement entre les deux profondeurs encadrantes, recalculer le coup recommandé, signaler les « mains seuil », ne jamais interpoler à travers un changement de structure d'arbre. À 3 : interpolation barycentrique sur les triplets voisins, sinon plus proche voisin en log des tapis, en privilégiant le plus petit. L'erreur se mesure en jouant la stratégie d'une profondeur contre la meilleure réponse à la profondeur voisine.

**Valeurs de continuation postflop : équité exacte pour les branches à tapis, MCCFR avec postflop en buckets pour le reste.** L'équité seule surévalue les limps et les calls dès qu'un flop est vu ; le défaut de HRC Pro est de 1024 / 256 / 256 buckets au flop, au turn et à la river ([HRC](https://www.holdemresources.net/docs/tree-config/)). Un sous-ensemble de flops résolus en détail coûte de l'ordre de 64 Go pour 60–70 flops chez PioSOLVER, dont les développeurs jugent 2–3 bb/100 de précision préflop suffisants (via extrait de recherche, [2+2](https://forumserver.twoplustwo.com/15/poker-theory-amp-gto/piosolver-preflop-solving-1809016/)). Un réseau de valeurs est hors budget.

| Objet (coût unitaire) | RAM de calcul | Temps | Disque |
|---|---|---|---|
| Jam/fold HU, une profondeur | < 1 Mo | 0,04–0,45 s en numpy **[calcul propre]** | 338 octets |
| Table d'équités à 3 par classes (une fois) | — | 1–2 jours de CPU avec symétries, ou Monte-Carlo **[estimation]** ; un mois sur 16 processeurs chez G&S | ~43 Mo **[estimation]** |
| Jam/fold à 3, un triplet | Mo | Secondes à dizaines de secondes **[estimation]** | 1 à 5 Ko |
| Arbre HU complet, une profondeur | ~100 Mo jusqu'à 25–30 bb ; 1–5 Go à 100–150 bb avec 2 tailles **[estimation]** | **Non sourcé** ; borne haute indicative : 700 heures-cœur pour le blueprint HU de Modicum ([arXiv 1805.08195](https://arxiv.org/abs/1805.08195)) | 30 à 120 Ko |
| Arbre à 3 complet, un triplet | 0,3 à 5 Go selon tailles et buckets **[estimation]** | **30 à 1 000 heures-cœur** **[estimation]**, règles de trois fragiles sur Pluribus et Modicum | ~228 Ko |

Le stockage est négligeable : moins de 5 Mo pour 46 profondeurs HU, ~50 Mo pour 210 triplets **[estimation]**. Les notes plaçaient les arbres profonds « sur la VM 24 Go » : avec 12 Go, les arbres HU de 1–5 Go passent sur le PC ou l'Oracle, les arbres à 3 les plus lourds sur le PC ou une VM Spot, et c'est le temps, pas la RAM, qui limite.

### 4.3 Postflop heads-up

**Il y a 22 100 flops bruts et 1 755 flops stratégiquement distincts** ([PioSOLVER, Flop Subsets](https://piosolver.com/blog/2015-11-05-flop-subsets/)), chaque classe pesant 4, 12 ou 24 flops bruts. `postflop-solver` fusionne en plus, sans perte, les turns et rivers isomorphes : −30 % de runouts en moyenne ; un flop rainbow coûte ~1,4 fois la moyenne, un monotone 0,4 fois **[estimation]**.

**Les sous-ensembles publiés (25 / 49 / 75 / 95 / 184 flops) reproduisent des agrégats préflop ; ce ne sont pas des « plus proches voisins ».** Le 184 « performs really well », mais l'article ne donne aucune erreur chiffrée, et les listes pondérées sont livrées avec l'installation de PioSOLVER, dont l'accès sans licence n'a pas été vérifié *(note 03, § 4)*. Elles ont été optimisées pour du 6-max à 100 bb. **Aucune mesure publique de l'erreur d'un mapping vers le flop le plus proche n'existe.** **[PROPOSITION]** Mapping en trois niveaux : identifiant canonique exact ; sinon plus proche voisin à classe de couleurs et d'appariement imposée ; au mieux, distance EMD entre distributions d'équité des deux ranges. Le mapping reste un palliatif d'attente : il donne tout de suite un coup recommandé et des EV indicatives sous le badge « approché », jamais une note définitive (note provisoire, hors bilan jusqu'à la re-résolution exacte : § 3.6.5). Il faut résoudre 20 à 30 flops hors sous-ensemble pour mesurer son erreur, et viser à terme les 1 755 flops sous 25 bb (§ 5.1).

**Tailles de mise : arbres maigres au flop et au turn, riches à la river.** Une taille unique perd le plus souvent moins de 0,01 bb au flop (pire cas 0,02 bb) et ~0,30 % du pot à la river contre huit tailles ([Do Multiple Sizes Matter?](https://blog.gtowizard.com/do-multiple-sizes-matter/), [Dynamic Sizing Benchmarks](https://blog.gtowizard.com/dynamic-sizing-benchmarks/)). Ces mesures viennent du cash game à 100 bb ; rien n'a été trouvé pour le HU à tapis courts. **[PROPOSITION]**, non validée par mesure d'EV :

| SPR au flop | Flop | Turn | River | Raises | Sigle |
|---|---|---|---|---|---|
| ≤ 2,5 | 33 %, 66 %, tapis | 50 %, tapis | 50 %, tapis | tapis | T3 |
| 2,5–6 | 33 %, 75 % | 50 %, 100 % | 50 %, 100 %, tapis | 3x + tapis | T2 |
| 6–13 | 33 %, 75 % | 75 % | 50 %, 125 % | 3x | T1.5 (PC, VM Spot) ou T1 (M2) |
| > 13 | 33 % | 66–75 % | 75 % | 3x | T1 |

Les re-résolutions turn et river prennent un arbre plus riche et la taille réellement jouée.

**Précision visée : 0,3 % du pot pour la couche flop, 0,2 % pour le turn re-résolu, 0,1 % pour la river** **[PROPOSITION]** (§ 2.2). Passer de 0,3 % à 0,1 % coûte ×1,8 en temps ; 0,5 % en économise ~20 %. À tapis courts, 0,3 % d'un pot de 4 bb vaut 0,012 bb : le plancher de bruit du barème (§ 3.6.5) vaut le double, soit 0,024 bb, et aucune décision ne doit être notée « imprécision » en dessous.

**RAM et temps par solve de flop complet** (16 bits, flop moyen, 1 000 combos par joueur, linéaire en nombre de combos ; **[estimation]**, note 04, § 4) :

| SPR | T1 : RAM / t_ref | T2 : RAM / t_ref | T3 : RAM / t_ref | Machine capable |
|---|---|---|---|---|
| 1 | 0,17 Gio / 7 s | 0,35 Gio / 14 s | 0,35 Gio / 14 s | Toutes ; VPS en 45–90 s |
| 2 | 0,42 Gio / 17 s | 1,1 Gio / 43 s | 1,7 Gio / 67 s | M2 |
| 3,5 | 1,05 Gio / 42 s | 2,9 Gio / 115 s | 5,9 Gio / 235 s | M2 (T1, T2) ; PC ou Oracle (T3) |
| 5 | 1,6 Gio / 65 s | 4,3 Gio / 170 s | 11,8 Gio / 8 min | M2 à la limite en T2 ; T3 : VM Spot |
| 10 | 2,6 Gio / 105 s | 9,4 Gio / 6 min | 31 Gio | M2 (T1) ; T2 : PC sur flop moyen, VM Spot sur rainbow (13 Gio) ; T3 : aucune |
| 20 | 3,7 Gio / 145 s | 17 Gio / 12 min | 93 Gio | M2 (T1, sauf rainbow) ; T2 : VM Spot seulement |
| 50 | 6,4 Gio / 4 min | 33 Gio | 333 Gio | T1 : PC ou Oracle ; T2, T3 : aucune |

**Sur le M2 : 1 taille jusqu'à SPR ~20, 2 tailles jusqu'à SPR ~5, 3 tailles jusqu'à SPR ~3 ; un flop à tapis court y prend 10 s à 2 min.** La note 04 envoyait les arbres de 9 à 17 Gio « sur Oracle » : avec 10 Go utilisables, ils vont sur la VM Spot, le PC ne prenant que les flops moyens sous ~12 Go. Recoupement : PioSOLVER annonce 5,9 Go pour un arbre HU à 25 bb et 2 tailles partout, là où le modèle donne 3,2 à 9,3 Gio selon la ligne ([PioSOLVER, Technical details](https://piosolver.com/docs/technical_details/)).

**Tapis courts ne veut pas dire petits arbres.** Le SPR au flop vaut (S − 1)/2 en pot limpé et (S − 2)/4 en pot min-raisé payé ; au-delà de 40 bb, l'open passe à 2,5x et la formule devient (S − 2,5)/5 ; le pot 3-bet suppose un 3-bet à 8–10 bb, soit un pot de 16–20 bb *(calcul, note 04, § 7 et 8)* :

| Tapis | Pot limpé | Open payé (2x, puis 2,5x) | Pot 3-bet payé |
|---|---|---|---|
| 10 bb | 4,5 | 2,0 | — |
| 20 bb | **9,5** | 4,5 | 0,75 (cas limite, hors bibliothèque : § 5.1) |
| 50 bb | 24,5 | 9,5 (open 2,5x) | 2,0 |
| 150 bb | 74,5 | 29,5 (open 2,5x) | 7,0 |

D'où trois régimes de coût (RAM sur flop moyen, rainbow entre parenthèses ; t_ref à 0,3 % ; **[estimation]** avec ranges supposées, note 04, § 8) :

| Régime | Exemples | RAM | t_ref | Machine |
|---|---|---|---|---|
| Court, pot relancé (≤ 25 bb) | Min-raise payé de 8 à 25 bb, T3 puis T2 | 0,9–3,2 Gio (1,2–4,5) | 35–128 s | M2 |
| Court, pot limpé | 8–12 bb en T2 ; 15–20 bb en T1 | 2,4–4,0 Gio (3,4–5,6) ; 1,7–2,1 Gio (2,4–2,9) | 97–162 s ; 68–82 s | M2, sauf rainbow à 12 bb : PC |
| Profond (50–150 bb) | Limpé en T1 ; min-raisé en T1 ; 3-bet en T3 ou T2 | 4,4–7,6 Gio (6,2–10,6) ; 1,7–4,1 Gio (2,3–5,7) ; 0,5–1,2 Gio | 177–304 s ; 67–163 s ; 19–46 s | Limpés : PC ou Oracle, VM Spot pour le rainbow à 150 bb ; le reste : M2 |

**Sur le VPS en direct : les rivers, les turns, presque aucun flop.** Une river se résout en bien moins d'une seconde (0,03 à 1,2 Mo) ; un turn à 2 tailles jusqu'à SPR ~10 en 1 à 15 s (7 à 65 Mo), à 3 tailles en 15 à 50 s ; un flop seulement à SPR ≤ ~1,5 **[estimation]**. Sur le M2, un turn à 2 tailles prend moins de 2 s. PioSOLVER 3.12 procède de même : 100 à 200 itérations suffisent souvent pour une river ([PioSOLVER 3.12](https://piosolver.com/blog/2026-10-28-piosolver-3.12/)).

**Disque : ne garder que la couche flop.** Une sauvegarde complète pèse 78 Mo à 4,6 Go par flop et une sauvegarde sans rivers 4,9 à 66 Mo (format natif 16 bits, 1 000 combos par joueur, avant zstd) **[estimation]** ; la couche flop seule, stratégie et EV, pèse de l'ordre de cent kilo-octets. Sa taille par fichier, les totaux par palier et le scénario haut sont posés au § 5.2, qui fait foi.

### 4.4 Postflop à 3 joueurs

**Le postflop à 3 est faisable par couches, pas comme solveur général, et la plupart des mains n'en ont pas besoin.** Dès qu'un joueur se couche, le reste est un jeu à deux joueurs que `postflop-solver` résout exactement, conditionnellement aux ranges d'entrée (§ 2.2). Un joueur à tapis préflop face à deux joueurs encore en jetons donne un arbre de taille HU : c'est le premier jalon à coder. Pour les vrais spots à 3, l'arbre à une taille de mise fait 7 fois (SPR 2–3) à 23 fois (SPR 20) l'arbre HU, et la river porte 98–99 % de la mémoire **[estimation]** ; GTO Wizard annonce « at least 8x » ([3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)).

Le tableau refait l'affectation des notes avec **10 Go utilisables sur Oracle** et 28 Go sur la VM Spot. Hypothèses : 1 mise et 1 raise par street, cible 0,5–1 % du pot, stockage 16 bits à écrire (le double en 32 bits), ranges « étroites » (≈ 400 combos par joueur) ou « 100 % » (pot limpé). Tout est **[estimation]** à ×2–3 près ; les temps sont extrapolés de [PokerTrainer](https://github.com/poshakpathak/PokerTrainer/pull/9) (~2 M de nœuds, 3,8 Go, 7 s par itération sur 4 cœurs, 0,74 % du pot en ~7 min) *(note 05, § 1 et § 6)*.

| Spot à 3 | Approche | RAM (étroites / 100 %) | Temps | Où ça tient désormais |
|---|---|---|---|---|
| River | Exacte | < 2 Mio | < 2 s (M2, PC) ; 2–20 s (VPS) | Partout, à la demande |
| Turn, SPR ≤ 3 | Exacte | 10–80 Mio | 10–60 s (M2, PC) ; 1–5 min (VPS) | Partout |
| Turn, SPR 10 | Exacte | ~300 Mio | 1–4 min (M2, PC) ; 5–20 min (VPS) | Partout ; job de fond sur le VPS |
| Flop, SPR ≤ 1 | Exacte | 0,1–0,5 Gio | 0,5–3 min | M2, PC, Oracle |
| Flop, SPR 2–3 | Exacte | 1,0 / 3,0 Gio | 2–15 min (M2, PC) ; 10–60 min (Oracle) | M2, PC, Oracle |
| Flop, SPR 5 | Exacte | 4,9 / 14,3 Gio | 15–40 min (PC) | Étroites : PC, Oracle (lent) ; 100 % : **VM Spot seulement** |
| Flop, SPR 10 | Exacte | 6,1 / 17,8 Gio | 15–40 min (PC) | Étroites : PC ; Oracle non fiable (structures et tampons : +20–50 %) ; 100 % : VM Spot sans marge |
| Flop, SPR 13 (≈ 100 bb) | Exacte | 9,3 / 27,1 Gio | 30–90 min (ordre de grandeur des notes, 4 cœurs Arm) | Étroites : **VM Spot** (les notes disaient « Oracle 24 Go ») ; 100 % : **nulle part** |
| Flop, SPR 20 (≈ 150 bb) | Exacte | 22,4 / 65,3 Gio | — | **Nulle part** de façon fiable |
| Flop profond | MCCFR + buckets | 2,6 à 8,0 Go, mesure d'un tiers ([HoldemTools](https://github.com/rebrag/HoldemTools/pull/87)) | 2–4 h sur 4–8 cœurs ; 6–12 h sur Oracle | 2,6 Go : M2 ; 8 Go : PC, VM Spot |

**Qualité attendue : bonne en river et turn, honnêtement « approchée » au flop profond.** En exact, le gain de meilleure réponse de chaque joueur se mesure en une passe : viser moins de 0,5–1 % du pot. GTO Wizard publie moins de 0,1 % sur les rivers à 3 et 0,20 % de perte moyenne sur les turns, sans benchmark de flop ([3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)). En MCCFR avec buckets, la seule mesure disponible donne 6–9 % du pot à 5 min, ~2,4 % à 30 min et 1,6–1,8 % à 60 min sur 16 threads, dont 0,4 à 2,2 % dus à la seule abstraction ([HoldemTools](https://github.com/rebrag/HoldemTools/pull/87)) : c'est une bibliothèque hors ligne à badge « approché » (§ 6.3), réservée à la V3. Une petite exploitabilité ne restaure ni l'unicité ni la sécurité de l'équilibre (§ 2.2).

**Temps de réponse : seuls rivers et turns sont servables à la demande.** Les flops à 3 relèvent d'un job de fond (SPR ≤ 3) ou de la bibliothèque. L'erreur d'un flop approché se propage aux ranges du turn, pas à sa résolution locale ; aucune mesure publiée ne la chiffre.

**Ce qu'il ne faut pas faire.** Ne pas approximer le pot à 3 par des duels HU deux à deux : dans l'exemple de GTO Wizard, le joueur du milieu passe de fold 10 % / call 73 % / raise 17 % en HU à 31 % / 39 % / 30 % à 3 ([Monkey in the Middle](https://blog.gtowizard.com/monkey-in-the-middle-3-way-pot-heuristics/)). Ne pas croire que « tapis courts » borne le SPR : un pot limpé à 3 vaut (S − 1)/3, soit **SPR 8 à 25 bb**, contre 3,8 en pot min-raisé *(calcul, note 05, § 1)*. Ne pas entraîner de réseau de valeurs ni compter sur la RTX 2080.

**La fréquence des vrais flops à 3 est inconnue.** Aucune statistique publiée n'a été trouvée. L'estimation des notes, **0,8 à 3,6 % des mains à 18–25 bb** **[estimation]**, multiplie une fréquence d'open BTN sourcée (32–40 %, [GTO Preflop](https://gtopreflop.com/posts/best-spin-and-go-tools), [GTO Gecko](https://gtogecko.com/blog/spin-and-go-strategy)) par deux fréquences supposées (flat SB, overcall BB). En partie entre amis, où l'on limpe, elle sera sans doute plusieurs fois supérieure. **[PROPOSITION]** Un compteur « flop vu à 3 » sur les mains saisies décide de la priorité du flop à 3 dans la roadmap.

### 4.5 Récapitulatif par type de spot et par machine

Sauf mention, approche et précision sont des **[PROPOSITION]** ; RAM, temps, disque et machine sont des **[estimation]** (§ 4.1). Les temps valent pour la machine citée ; ailleurs, appliquer les facteurs du § 4.1. Pour le postflop HU, la colonne « disque » est la taille d'un fichier de couche flop au format de service, fixée au § 5.2.

| Type de spot | Approche | Précision visée | RAM | Temps par solve | Disque par solution | Machine capable |
|---|---|---|---|---|---|---|
| Préflop push/fold HU | CFR+ exact 169 × 169, au tapis exact | < 1e-4 bb | < 1 Mo | 0,04–0,45 s en numpy **[calcul propre]** | 338 octets | Toutes, VPS en direct |
| Préflop push/fold à 3 | Idem sur 6 × 169 décisions, gain de déviation par joueur | ε par joueur affiché | Mo, plus table de ~43 Mo | Secondes à dizaines de secondes | 1–5 Ko | Toutes ; table d'équités sur M2 ou PC |
| Préflop arbre complet HU | MCCFR + buckets, équité exacte sur les branches à tapis | 2–3 bb/100 | 0,1 à 5 Go | **Inconnu** (R4) | 30–120 Ko | M2 jusqu'à ~50 bb ; PC ou Oracle au-delà |
| Préflop arbre complet à 3 | Idem, 210 triplets | ε dans l'abstraction seulement | 0,3 à 5 Go | 30 à 1 000 heures-cœur par triplet | ~228 Ko | PC, VM Spot |
| Postflop HU court, pot relancé (≤ 25 bb) | DCFR exact, T2 ou T3, couche flop stockée | 0,3 % du pot | 0,9–4,5 Gio | 25 s à 1,5 min (M2) | 65–180 Ko (§ 5.2) | M2 |
| HU pot limpé à tapis court (SPR 3,5–9,5) | DCFR exact, T2 jusqu'à 12 bb, T1 au-delà | 0,3 % | 1,7–5,6 Gio | 50 s à 2 min (M2) | 65–180 Ko (§ 5.2) | M2 ; PC pour les flops rainbow à 12 bb |
| HU profond (50–150 bb) | DCFR exact, 1 taille hors pots 3-bet | 0,3 % (0,5 % toléré) | 0,5–10,6 Gio | 20 s à 5 min (t_ref) | 65–180 Ko (§ 5.2) | M2 sous 5 Gio ; PC, Oracle ; VM Spot au-dessus de 10 Go |
| Turn puis river HU re-résolus | DCFR exact, arbre riche, taille réelle | 0,2 % puis 0,1 % | 7–65 Mo à 2 tailles ; < 2 Mo | 1–15 s ; < 1 s (VPS) | Cache seulement | Toutes, VPS en direct |
| River à 3 | DCFR vectoriel exact | < 0,5 % par joueur | < 2 Mio | < 2 s (M2) ; 2–20 s (VPS) | Cache | Toutes |
| Turn à 3 | Idem | < 0,5–1 % | 10–300 Mio | 10 s à 4 min (M2) ; 1–20 min (VPS) | Cache | Toutes |
| Flop à 3, SPR ≤ 3 | Idem, 1 taille | < 1 % | 0,1–3 Gio | 0,5–15 min (M2, PC) | À définir | M2, PC, Oracle |
| Flop à 3, SPR 5–13 | Idem | < 1 % | 4,9–27 Gio | 15–90 min | À définir | PC (ranges étroites, SPR ≤ 10) ; VM Spot ; pots limpés profonds : aucune |
| Flop à 3 profond | MCCFR + buckets, hors ligne | ~2 % du pot, badge « approché » | 2,6–8 Go (mesure d'un tiers) | 2–4 h sur 4–8 cœurs | À définir | M2 (réglage léger), PC, VM Spot |

---

## 5. Plan de pré-calcul et de ressources gratuites

### 5.1 Quoi pré-calculer

**Un seul poste pèse lourd de façon certaine : la couche flop heads-up. Un seul peut faire exploser le budget : les arbres préflop complets à 3 joueurs.** Le jam/fold se résout à la demande au tapis exact (§ 4.2) ; turns et rivers se re-résolvent à la demande (§ 4.3). Sauf mention, tout ce qui suit est **[estimation]** ; une « heure de référence » est une heure de Ryzen 7 3700X à 6 threads, connue à ×2 près (§ 4.1).

| Couche | Périmètre | Résolutions | Calcul | Disque |
|---|---|---|---|---|
| Préflop HU, jam/fold | Rien d'obligatoire ; table 1–25 bb par pas de 0,1 bb en option | 241 | < 2 min en numpy | 81 Ko |
| Préflop HU, arbres complets | 46 profondeurs, MCCFR + buckets | 46 | **Inconnu** avant le run R4 | < 5 Mo |
| Préflop à 3, jam/fold | Table d'équités à 3 par classes, une fois ; triplets au tapis exact | 1 table | 1–2 jours de CPU | ~43 Mo |
| Préflop à 3, arbres complets | Grille cible de 210 triplets ; premier lot de 51 (§ 4.2) | 210 (dont 51 d'abord) | 30 à 1 000 heures-cœur chacun : **6 300 à 210 000 heures-cœur** (premier lot : 1 530 à 51 000) | ~50 Mo |
| **Couche flop HU** | Lignes préflop × profondeurs × flops ; arbre entier résolu à 0,3 %, couche flop seule gardée | 1 900 à 75 465 | **41 à 1 698 h de référence** | 0,13 à 5,0 Go bruts (scénario haut au § 5.2) |
| Couche turn HU | Sous-produit des mêmes solves | — | Aucun en plus | 7,7 à 307 Go bruts |
| Flops à 3 exacts, petit SPR | 100 flops × 5 configurations de tapis, ~15 min chacun | 500 | ≈ 125 h de M2 ou de PC | À définir |
| Flops à 3 profonds, MCCFR | 100 flops × 3 configurations, 2–4 h chacun sur 4–8 cœurs | 300 | 600 à 1 200 h de machine | À définir |

*(note 03, § 5 et 9 ; note 04, § 8 ; note 05, § 4)*

**La couche flop HU croise 43 scénarios et un sous-ensemble de flops.** Quatre lignes (limp/check ; min-raise payé ; limp, relance à 3,5 bb, call dès 12 bb ; pot 3-bet payé dès 25 bb) sur 13 profondeurs (6, 8, 10, 12, 15, 20, 25, 30, 40, 50, 75, 100, 150 bb), soit 13 + 13 + 10 + 7 = 43 scénarios, avec l'arbre T3, T2 ou T1 selon le SPR (§ 4.3). Ce décompte de la note 04 garde à 6 bb un pot limpé et un pot min-raisé payé (SPR 2,5 et 1), alors que l'arbre préflop du § 4.2 n'y joue que fold ou tapis, limp en option : **[PROPOSITION]** ces deux petits scénarios, non chiffrés au § 4.3, ne servent qu'à noter les mains d'amis qui jouent ainsi, avec des ranges d'entrée lissées (§ 3.6.3), et se retirent sans changer les ordres de grandeur. Le pot 3-bet commence à 25 bb, première profondeur de la grille au-dessus du seuil de ~20 bb où le 3-bet non all-in entre dans l'arbre (§ 4.2) ; à 20 bb, cas limite (SPR 0,75), le flop se résout à la demande (§ 4.3). Les tailles de ranges sont supposées, et temps comme mémoire leur sont proportionnels. **Le préflop HU doit être figé avant la campagne** : chaque solve dépend de ses ranges *(note 04, § 11)*.

**Durées refaites par machine.** Durée = heures de référence × facteur du § 4.1. Crédit GCP = heures de VM × 0,0584 $, prix Spot d'une t2d-standard-8 relevé le 29 novembre 2026 ([gcloud-compute.com](https://gcloud-compute.com/t2d-standard-8.html)), hors disques et préemptions.

| Palier | Solves | Référence | M2 seul, nuits de 8 h (× 0,7) | Oracle seul, 24 h/24 (× 3,5) | PC seul, allumé (× 0,8–1,5) | 1 VM Spot, 24 h/24 (× 1,1) |
|---|---|---|---|---|---|---|
| Minimal : 6 profondeurs, 95 flops | 20 × 95 = 1 900 | 41 h | 29 h, **4 nuits** | 144 h, 6 j | 33–62 h | 45 h, 2 j, 3 $ |
| Standard : 13 profondeurs, 184 flops | 43 × 184 = 7 912 | 178 h | 125 h, **16 nuits** | 623 h, 26 j | 142–267 h | 196 h, 8 j, 11 $ |
| Tapis courts : ≤ 25 bb, 1 755 flops | 19 × 1 755 = 33 345 | 654 h | 458 h, 57 nuits | 2 289 h, 95 j | 523–981 h | 719 h, **30 j, 42 $** |
| Complet : 13 profondeurs, 1 755 flops | 43 × 1 755 = 75 465 | 1 698 h | 1 189 h, 149 nuits | 5 943 h, 248 j | 1 358–2 547 h | 1 868 h, **78 j, 109 $** |

La note 04 comptait 62, 267, 981 et 2 546 h pour un Oracle à 4 OCPU : à 2 OCPU, c'est 2,3 fois plus. **Le débit combiné tombe de 27 à 18,3 heures de référence par jour** : M2 la nuit 8 / 0,7 = 11,4 ; Oracle 24 / 3,5 = 6,9. Une VM Spot ajoute 24 / 1,1 = 21,8.

| Parc (heures de référence par jour) | Minimal | Standard | Tapis courts | Complet |
|---|---|---|---|---|
| M2 la nuit + Oracle (18,3) | 2 j | 10 j | 36 j | 93 j |
| + 1 VM Spot (40,1) | 1 j | 4 j | 16 j | 42 j |
| + 2 VM Spot (61,9) | — | 3 j | 11 j | 27 j |

La note 04 annonçait 2, 7, 24 et 63 jours. Le PC, non compté, apporte 32 à 60 heures de référence par week-end de 48 h. Ces durées supposent un Mac actif chaque nuit et ignorent le routage par RAM. Les six profondeurs du palier minimal font partie des treize du standard, mais rien n'établit que ses 95 flops soient inclus dans les 184 : selon le recouvrement, les deux paliers enchaînés coûtent de 178 à 219 h de référence, soit **16 à 20 nuits de M2** au total.

**Routage par RAM en heads-up** (16 bits ; *note 04, § 8*) :

| Besoin | Scénarios | Machine |
|---|---|---|
| ≤ 5 Gio | Tous les tapis ≤ 25 bb, sauf le pot limpé à 12 bb sur flop rainbow (5,6 Gio) ; le pot limpé à 10 bb y est à la limite (4,9 Gio) | **M2** |
| 5 Gio à 10 Go | Les 6 scénarios sur 43 qui dépassent 5 Gio sur flop rainbow : pot limpé à 12 bb (5,6 Gio), pots limpés à 50, 75 et 100 bb (6,2 à 7,6 Gio) et à 150 bb sur flop moyen (7,6 Gio), pot min-raisé à 150 bb (5,7 Gio) | **PC** ; Oracle possible, cinq fois plus lent que le M2 |
| > 10 Go | Pot limpé à 150 bb sur flop rainbow (10,6 Gio) ; variante T1.5 en profondeur (15 scénarios sur 43 au-dessus de 5 Gio, 326 h de référence au palier standard) | **VM Spot GCP** (V2) ; PC sans marge ; en V1, arbre plus maigre ou report |
| Nulle part | Trois tailles dès SPR 10 (31 Gio), deux tailles à SPR 50 (33 Gio) | Hors bibliothèque (§ 4.3) |

**À 3 joueurs, les affectations des notes changent.** Les 500 flops exacts à SPR 2–3 tiennent sur le M2 (1,0 à 3,0 Gio) : 16 nuits, contre ≈ 625 h sur l'Oracle à 2 OCPU, environ cinq fois plus lent (§ 4.1). À SPR 5–10, il faut le PC (ranges étroites) ou la VM Spot (pots limpés) ; à SPR 13 en pot limpé (27,1 Gio) et à SPR 20, rien ne tient. Les 300 flops profonds coûtent 600 à 1 200 h de VM Spot (35 à 70 $) ou 1 800 à 3 600 h d'Oracle : 75 à 150 jours, là où la note 05 écrivait « 1–2 mois ».

**Palier recommandé par version [PROPOSITION].**

| Version | Bibliothèque | Calcul | Machines |
|---|---|---|---|
| **V1** | Préflop HU ; couche flop **minimale**, puis scénarios du palier **standard** qui tiennent sur le M2 (≤ 5 Gio) ou sur le PC (≤ ~12 Go) ; aucune couche turn | 41 puis 178 h de référence au plus | M2 la nuit (16 à 20 nuits) ; un à deux week-ends de PC au-dessus de 5 Gio ; **aucun compte d'essai** |
| **V2** | **Tapis courts complets** (1 755 flops jusqu'à 25 bb) ; jam/fold à 3 ; premier lot de 51 arbres préflop à 3 ; flops à 3 exacts à petit SPR | 654 h de référence + 125 h de M2 | **Essai GCP**, M2, Oracle |
| **V3** | Palier complet si l'erreur de mapping mesurée en profondeur le justifie ; grille cible de 210 triplets ; quelques textures de flops à 3 profonds | ≈ 935 h de référence restantes, plus le 3 joueurs | Reliquat de crédit, régime permanent |

**La V1 reste faisable sans compte d'essai.** Le palier minimal et la plupart des scénarios du standard tiennent sur le M2 ; ceux de 5 Gio à ~10 Go partent sur le PC (≈ 12 Go utilisables, sans marge au-delà), soit au pire 6 × 184 = 1 104 solves et ≈ 60 h de référence **[estimation]**, pour 32 à 60 h par week-end. Les quelques solves au-delà de ~10 Go (pot limpé à 150 bb sur flop rainbow, 10,6 Gio) sont soit résolus avec un arbre plus maigre, soit reportés à la VM Spot de la V2 : dans l'intervalle, ces spots n'ont qu'une réponse approchée, lue à la profondeur voisine.

Le palier « tapis courts » passe avant le complet parce qu'une réponse lue sur un flop voisin ne donne qu'un coup recommandé et une note provisoire, exclue du bilan jusqu'à la re-résolution exacte (§ 3.6.5) : avec 184 flops, la plupart des flops saisis attendent un ouvrier ; avec 1 755, toute décision au flop jusqu'à 25 bb se lit sur le VPS. Standard et tapis courts réunis font ≈ 37 800 solves et ≈ 760 h de référence, une fois déduits les 19 × 184 = 3 496 solves communs aux deux paliers (≈ 69 h) ; la ligne « tapis courts » du tableau des durées (654 h, 30 jours, 42 $) compte ce palier seul, sans cette déduction.

**Les arbres préflop à 3 sont la variable d'ajustement.** À 30 heures-cœur par triplet, 210 triplets coûtent 33 jours d'une VM à 8 cœurs ; à 1 000, cinq fois le crédit GCP entier. **[PROPOSITION]** Mesurer un triplet avant tout engagement, puis commencer par 6 valeurs de tapis, soit un premier lot de 51 triplets par la formule du § 4.2 (1 530 à 51 000 heures-cœur) ; la grille cible de 210 triplets ne vient qu'en V3, et la densification à 651 triplets sous 25 bb reste hors plan.

### 5.2 Format, compression et service depuis le VPS

**On stocke la couche flop, on jette le reste.** L'ouvrier résout l'arbre entier, extrait stratégie et EV par action aux nœuds du flop, téléverse ce seul fichier et libère la mémoire ; une sauvegarde complète pèserait 78 Mo à 4,6 Go par flop (§ 4.3). `postflop-solver` sait tronquer une sauvegarde à une street ([file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs)), et PioSOLVER 3.12 re-résout turn ou river à l'ouverture d'une sauvegarde tronquée ([PioSOLVER 3.12](https://piosolver.com/blog/2026-10-28-piosolver-3.12/)). Le parcours d'une main en découle : flop lu en bibliothèque ; turn re-résolu avec les ranges issues de la stratégie flop ; river re-résolue avec les ranges de ce solve turn, gardé en cache. La construction du sous-jeu depuis un nœud de la couche flop reste à écrire *(note 04, § 3)*.

**Format de service [PROPOSITION]**, distinct du format de calcul (§ 3.3) *(note 04, § 5 et 9 ; note 09, § 2)* :

| Élément | Choix |
|---|---|
| Unité | Un fichier immuable par (ligne préflop, profondeur, flop canonique), nommé par son SHA-256 et référencé dans `solutions` |
| En-tête | Version de bibliothèque, arbre de mises, exploitabilité atteinte, **hash des ranges préflop**, permutation de couleurs |
| Index | Ligne d'action (`x`, `b33`, `b33-r`…) → décalage du bloc |
| Bloc par nœud | Mains de poids non nul, ordre canonique des 1 326 combos ; stratégie en **u8** (pas de 1/255, erreur ≤ 0,4 point de fréquence), dernière action omise ; **EV par action en i16**, un facteur d'échelle par nœud |
| Compression | zstd par bloc |

Ce format coûte 3 octets par couple main-action, soit **65 à 180 Ko bruts par fichier** **[estimation]** pour 22 000 à 60 000 couples (les lignes à ranges étroites descendent vers 30 Ko) ; cette fourchette fait foi dans tout le rapport, et les totaux par palier ci-dessous reviennent à 66–81 Ko par solve en moyenne. Les deux autres fourchettes de la note 04 décrivent un autre objet, la sauvegarde native tronquée au flop, à 4 octets par couple : 40 à 220 Ko avec les ranges supposées par scénario, 0,09 à 0,36 Mo pour 1 000 combos par joueur selon l'arbre, de T1 à T3 *(note 04, § 3, 8 et 9)*. Les EV ne se suppriment pas : la note d'un coup exige l'EV de chaque action, et la recalculer demande l'arbre complet. Le taux de zstd sur ces blocs n'est mesuré nulle part : le ratio de 2,9 au niveau 1, avec ≈ 1 550 Mo/s en décompression, vaut pour le corpus Silesia ([Zstandard](https://meta.github.io/zstd/)). **Le run R2, puis les 100 premiers solves de la campagne, le mesurent avant de figer le budget disque.**

**La couche flop tient sur le VPS jusqu'au palier « tapis courts » ; au palier complet, elle n'y tient que sous réserve de mesure ; aucune couche turn n'y est stockée** (tailles **[estimation]**, *note 04, § 8*).

| Palier | Couche flop (brut) | Couche flop, scénario haut (180 Ko par fichier) | Couche turn (stratégie seule, brut) | Sur les 25 Go du VPS |
|---|---|---|---|---|
| Minimal | 0,13 Go | 0,34 Go | 7,7 Go | Flop : oui ; turn : possible sans EV, non retenue |
| Standard | 0,53 Go | 1,4 Go | 32 Go | Flop : oui |
| Tapis courts | 2,7 Go | 6,0 Go | 143 Go | Flop : oui |
| Complet | 5,0 Go | 13,6 Go | 307 Go | Flop : à confirmer par la mesure |

**Scénario haut [estimation].** Si chaque fichier atteignait la borne de 180 Ko, le palier complet pèserait 13,6 Go, encore sous le plafond de 20 Go ; à la borne native de 0,36 Mo par flop, il atteindrait 27 Go et ne tiendrait plus sur les 25 Go du VPS. L'affirmation « la couche flop du palier complet tient sur le VPS » est donc conditionnelle : elle se confirme, ou non, par la taille réelle des fichiers et le taux zstd mesurés sur les 100 premiers solves, et le plafond de bibliothèque ci-dessous borne le disque dans tous les cas.

Avec les EV, la couche turn triple (23 Go au palier minimal). **[PROPOSITION]** Ne stocker aucune couche turn : le VPS re-résout un turn à deux tailles en 1 à 15 s jusqu'à SPR ~10 (§ 4.3). Budget visé : **5 à 10 Go de bibliothèque, plafond à 20 Go**, le garde-fou du § 3.3 refusant tout téléversement sous 3 Go libres. Le préflop (moins de 5 Mo en HU, ~50 Mo à 3) tient en mémoire.

**RAM et latence.** Le conteneur `app` (256 Mo) ouvre les fichiers en `mmap` en lecture seule : les pages lues appartiennent au cache du noyau, récupérable sous pression, et un bloc décompressé pèse moins de 1 Mo. Latence visée : **quelques millisecondes à cache chaud, quelques dizaines à cache froid** **[estimation]** ; le comportement du cache de pages sous limite de cgroup reste à vérifier en charge *(note 09, § 2)*.

**Ce qui ne tient pas sur le VPS n'est pas conservé.** Les sauvegardes complètes meurent sur l'ouvrier. Le miroir de la bibliothèque (§ 3.4) vit sur le PC ou dans les 20 Gio d'Object Storage gratuits d'Oracle, jamais en copie unique chez un fournisseur d'essai. Cloudflare R2 (10 Go, sortie gratuite, [R2](https://developers.cloudflare.com/r2/pricing)) sert de boîte aux lettres aux ouvriers sans accès au tailnet.

### 5.3 Inventaire du calcul gratuit

**Oracle a divisé son offre par deux en 2026 ; l'essai GCP est devenu la première source conforme et sans risque.** État au 30 novembre 2026 ; les conversions en heures sont des calculs des chercheurs *(note 06, questions 1 à 3)*. Un vCPU x86 est un hyperthread (≈ 0,5–0,65 cœur physique) ; un OCPU Arm d'Oracle et un vCPU T2D sont des cœurs physiques.

| Option | Capacité réelle | Durée | Carte | Facturation automatique | Limites | Conditions d'utilisation | Verdict |
|---|---|---|---|---|---|---|---|
| **Essai GCP**, VM Spot | 300 $ : jusqu'à ~41 000 vCPU-h en t2d-standard-8 (32 Go) ; 17 280 si le quota est de 8 vCPU ; ni GPU ni hausse de quota ([Google](https://docs.cloud.google.com/free/docs/free-cloud-features)) | 90 jours | Oui | **Non** : le compte d'essai se ferme seul | Préemption ; quota de vCPU **non confirmé** ([quotas](https://docs.cloud.google.com/docs/quotas/overview)) | Conforme ; seul le minage est nommément interdit | **Source principale** |
| **Oracle Always Free** | 2 OCPU / 12 Go, 1 500 OCPU-h par mois, 200 Go de disque ([Oracle](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)) ; essai de 300 $ sur 30 jours en prime, non chiffrable | Permanent | Oui, physique ([Oracle](https://www.oracle.com/cloud/free/)) | Non tant que le compte reste gratuit | Capacité aléatoire ; instance reprise si CPU, réseau et mémoire restent sous 20 % pendant 7 jours | Conforme | **Petit ouvrier permanent** |
| **Azure for Students** | 100 $, soit ~2 000 vCPU-h à ~0,05 $ (prix non revérifié) ; le compte gratuit classique ajoute 200 $ sur 30 jours, avec carte ([conditions](https://azure.microsoft.com/en-us/offers/ms-azr-0044p/)) | 12 mois, renouvelable | **Non** | Non : abonnement désactivé ([Azure](https://azure.microsoft.com/en-us/free/students)) | Quotas figés, familles de VM bloquées ([communauté](https://techcommunity.microsoft.com/discussions/microsoft-learn-for-educators/sku-quota-and-policy-restrictions-on-azure-for-students-and-free-subscriptions/4525160)) | Conforme | **Complément sans risque** |
| AWS, Free plan | 100 à 200 $ ; types éligibles plafonnés à 2 vCPU / 8 Go ([AWS](https://aws.amazon.com/free/), [EC2](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/ec2-free-tier-usage.html)) | 6 mois | Oui | Non : fermeture automatique | 8 Go | Conforme | Réserve, petits jobs |
| **Modal** | 30 $ par mois : ≈ 95 h d'un job à 4 cœurs physiques et 16 Gio ([Modal](https://modal.com/pricing)) | Permanent | Non confirmé | Dépassement facturé si une carte est enregistrée *(inférence)* | 250 conteneurs | **Conforme** : le lot est le produit | Rafales mensuelles |
| Kaggle | 4 vCPU ; 16 ou ~30 Go selon les sources ([Packt](https://packtpub.com/en-at/product/the-kaggle-book-9781801817479/chapter/working-and-learning-with-kaggle-notebooks-4/section/working-and-learning-with-kaggle-notebooks-4), [Medium](https://medium.com/@fareedkhandev/kaggles-new-29gb-ram-gpus-the-power-you-need-absolutely-free-b458c3c501ba)) | Permanent | Non | Non | Sessions de 12 h, relance manuelle | **Zone grise** : clause non retrouvée | Après lecture des conditions seulement |
| GitHub Student Developer Pack | Azure 100 $ (le même crédit), Heroku 13 $ par mois, DigitalOcean absent ([Pack](https://education.github.com/pack?tag=Cloud)) ; Codespaces 180 heures-cœur par mois ([GitHub](https://docs.github.com/en/billing/concepts/product-billing/github-codespaces)) | Études | Non | Non sans moyen de paiement | — | Codespaces : développement et tests du dépôt seulement | Développement, benchmarks |
| Kamatera, DigitalOcean, Linode | 100 $ sur 30 jours ([hostscore](https://hostscore.net/review/kamatera-free-vps-trial/)) ; 200 $ ou 5 $ selon les sources ([Findstack](https://findstack.com/resources/digitalocean-free-credit)) ; 100 $ sur 60 jours ([Akamai](https://www.akamai.com/lp/free-credit-100)) | 30–60 jours | Oui ou contradictoire | **Carte débitée** au-delà du crédit | — | Conforme | Réserve ; tout détruire à J−3 |
| **OVHcloud Public Cloud** | 200 € | 1 mois | Oui | **Oui, bascule automatique** ([OVHcloud](https://www.ovhcloud.com/fr/public-cloud/free-trial/)) | Éligibilité d'un client existant non vérifiée | Conforme | **Exclu** |
| **GitHub Actions** | 4 cœurs / 16 Go, 6 h par job, gratuit sur dépôt public ([runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), [limites](https://docs.github.com/en/actions/reference/limits)) | Permanent | Non | Non | 20 jobs simultanés | **Non conforme** hors « production, testing, deployment, or publication » du dépôt ([conditions](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features)) | **Exclu** comme ferme ; CI et builds seulement |
| **Colab gratuit** | Non publiée | — | Non | Non | 12 h au plus | **Non conforme** : « running distributed computing workers », SSH et « chess training » interdits ([FAQ](https://research.google.com/colaboratory/faq.html)) | **Exclu** |

**Trois pièges de facturation.** OVHcloud bascule seul en payant une fois le crédit consommé. Oracle en Pay As You Go facture tout dépassement, et le maintien de 4 OCPU gratuits sur ces comptes n'est pas confirmé ([InfoQ](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/)) : rester en compte gratuit, quitte à subir « out of host capacity ». Partout, une VM arrêtée continue de facturer disques, adresses IP et instantanés : il faut **supprimer**, pas arrêter.

**Sont exclus pour non-respect des conditions d'utilisation** : GitHub Actions et Colab gratuit comme ouvriers, les comptes multiples (« one account per person » chez Azure for Students), les réinscriptions en série, les scripts qui simulent une activité interactive. Sont indisponibles : Hugging Face Spaces (payant, [HF](https://huggingface.co/docs/hub/spaces-overview)), SageMaker Studio Lab (fermé aux nouveaux inscrits, [AWS](https://docs.aws.amazon.com/sagemaker/latest/dg/studio-lab-availability-change.html)), GENCI et Grid'5000 (recherche publiée, [GENCI](https://genci.fr/sites/default/files/brique/fichier/09-2023/Modalitesdacces_1.pdf), [Grid'5000](https://grid5000.fr/w/Grid5000:UsagePolicy)). Chez Oracle, le risque est surtout opérationnel : des suspensions sans motif sont rapportées (témoignages non vérifiés, [forum Oracle](https://forums.oracle.com/ords/apexds/post/always-free-tier-account-suspended-without-clear-reason-3380)).

### 5.4 Plan de calcul concret à 0 €

**Le besoin heads-up tient dans l'offre gratuite ; le préflop à 3 n'y tient que dans sa fourchette basse.** Offre sur 90 jours et besoin **[estimation]** :

| Offre | Calcul | Heures de référence |
|---|---|---|
| M2, 8 h par nuit | 720 h / 0,7 | ≈ 1 030 (jobs ≤ 5 Gio) |
| Oracle 2 OCPU, 24 h/24 | 2 160 h / 3,5 | ≈ 620 (jobs ≤ 10 Go) |
| 1 VM Spot GCP, 24 h/24 | 2 160 h / 1,1 ; 126 $ de crédit ; 17 280 vCPU-h | ≈ 1 960 |
| Crédit GCP entier | 300 $ / 0,0584 $ = 5 137 h de VM ; suppose un quota d'au moins ~19 vCPU | ≈ 4 670 |

| Besoin | Heures de référence | En VM Spot |
|---|---|---|
| Couche flop HU, standard + tapis courts | ≈ 760 | ≈ 6 700 vCPU-h, 49 $ |
| Couche flop HU, palier complet | 1 698 | ≈ 14 900 vCPU-h, 109 $ |
| Arbres préflop HU | Inconnu (R4) | — |
| Arbres préflop à 3, 210 triplets | — | 6 300 à 210 000 heures-cœur |
| Flops à 3 profonds, 300 solves | — | 4 800 à 9 600 vCPU-h, 35 à 70 $ |

La note 06 estime le total gratuit à **20 000–80 000 vCPU-h sur trois mois** (centre 35 000–45 000), puis **3 000–5 000 vCPU-h par mois**. Après les essais, M2 et Oracle fournissent à eux seuls ≈ 550 heures de référence par mois.

**Calendrier [PROPOSITION].** Chaque horloge d'essai démarre à l'inscription : **aucun compte d'essai n'est créé avant que la file contienne plusieurs semaines de jobs validés**, et les essais se consomment l'un après l'autre.

| Phase | Machines | Travail | Garde-fous |
|---|---|---|---|
| **A. Mise au point** | M2, PC, VPS ; Codespaces pour développer ; GitHub Actions pour la CI et les builds | Binaire `worker`, file de jobs ; **runs R1 et R3** (§ 4.1) sur les machines possédées ; prototypes R4 et R5 ; R2 sur le M2 et le PC | Aucun compte d'essai |
| **B. Bibliothèque V1** | M2 la nuit ; PC un à deux week-ends | Ranges préflop HU figées ; palier minimal (4 nuits), puis standard (16 nuits au plus ; 16 à 20 nuits au total, § 5.1) ; 20 à 30 flops hors sous-ensemble pour mesurer l'erreur de mapping | Hash des ranges dans chaque fichier |
| **C. Fond permanent** | Oracle Always Free, Azure for Students, Modal | R1 sur Oracle ; jobs ≤ 10 Go ; raffinement quand Mac et PC dorment | Compte gratuit seulement ; un solveur à 100 % de CPU évite la reprise pour inactivité ; aucune copie unique chez Oracle |
| **D. Essai GCP, 90 jours** | 1 à 2 VM Spot t2d-standard-8, région la moins chère | Jour 1 : lire les quotas `CPUS`, `CPUS_ALL_REGIONS`, `PREEMPTIBLE_CPUS`, vérifier que le Spot se paie avec le crédit, lancer R1 et R2. Puis tapis courts complets (30 jours d'une VM), jobs de plus de 10 Go, profondeur sur 1 755 flops, enfin 3 joueurs selon le crédit restant | Ne jamais activer le compte payant ; alertes de budget à 50 et 90 % ; petits disques ; rappel à J+80 ; **tout supprimer avant J+90** |
| **E. Réserves, puis régime permanent** | AWS Free plan, compte Azure gratuit, Kamatera : un essai à la fois. Ensuite M2, PC, Oracle, Modal, Azure for Students | Compléments ; raffinements, re-solves après un changement du préflop, bibliothèque à 3 | Rappel à J−3 ; détruire les ressources ; plafond de dépense Modal |

**Orchestration.** Un job vaut un solve de 20 s à 5 min de référence (§ 4.3) : une préemption Spot ou un Mac qui s'endort ne perdent qu'un job, que le bail de 120 s remet en file (§ 3.3). Seuls les MCCFR de plus d'une heure portent des checkpoints. Les VM cloud rejoignent le tailnet en nœuds tagués persistants (§ 3.4) ; Kaggle et Modal passeraient par un stockage objet, montage non testé *(note 06, question 6)*.

**Repli payant, à faire trancher (§ 9).** Hors crédit, le Spot GCP coûte ~73 $ pour 10 000 vCPU-h *(calcul de la note 06)* : le palier complet HU reviendrait à ~110 $.

### 5.5 GPU et essai GTOpen

**Le PC est un ouvrier CPU ; la RTX 2080 n'entre pas dans l'architecture.** Aucune implémentation GPU de CFR mûre et intégrable à un pipeline Rust n'a été trouvée *(note 06, question 4)*. Kim (2024) n'accélère que le CFR vanilla, sur RTX 4090, et son plus gros jeu de poker est Leduc, 9 457 nœuds ([arXiv 2408.14778](https://arxiv.org/abs/2408.14778)). GPU-CFR (septembre 2026) est mesuré sur A100, et sa représentation compilée exécutée sur 8 threads CPU bat déjà de 2,2 à 51,1 fois la référence GPU précédente : c'est une piste d'optimisation **CPU** ([arXiv 2609.11923](https://arxiv.org/abs/2609.11923)). TexasSolver GPU est un binaire Windows aux gains auto-déclarés, sans VRAM ni protocole publiés ([page](https://bupticybee.github.io/texassolver_gpu_page)). Enfin, l'essai GCP interdit les GPU.

**Seule exception : un essai borné et optionnel de GTOpen**, solveur Rust sous Apache-2.0 à backend CUDA, créé en juin 2026 (§ 2.3). Son auteur annonce, sur RTX 3090 24 Go (chiffres auto-déclarés du 2026-09-07), un flop de 1,35 M de nœuds résolu à 0,3 % du pot en **6,7 s (bicolore) à 11,1 s (rainbow)**, pour **3,6 à 5,9 Go** de VRAM en mode compressé ; le budget par défaut est la VRAM libre moins 512 Mo, avec repli automatique sur le CPU ([GTOpen, Performance](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#performance)). Ces allocations tiennent sur le papier dans 8 Go. **Rien n'est publié pour une RTX 2080**, aucune évaluation indépendante n'existe, et les chercheurs ne l'ont ni compilé ni exécuté *(note 02, Q1 et Q2)*.

**Protocole [PROPOSITION], 1 à 2 jours, après le run R1.**

1. **Jour 1, matin.** Compiler GTOpen à une version figée sur le PC, avec CUDA ; reproduire l'arbre de référence de l'auteur, bicolore puis rainbow.
2. **Jour 1, après-midi.** Mesurer le temps jusqu'à 0,3 %, le temps par itération, la VRAM allouée et l'absence de repli sur CPU ; résoudre le même arbre avec `postflop-solver` sur le CPU du même PC.
3. **Jour 2.** Rejouer trois à cinq spots figés du § 3.8 dans les deux moteurs, comparer EV à la racine et exploitabilité ; tenter un scénario réel de bibliothèque (pot limpé à 12 bb en T2).

**Critères d'abandon [PROPOSITION].** L'essai s'arrête si la compilation n'aboutit pas en une demi-journée, si l'arbre de référence ne tient pas en VRAM ou retombe sur le CPU, si le gain sur le CPU du même PC reste sous ×2 à exploitabilité égale, ou si l'écart d'EV dépasse la somme des deux exploitabilités. Quel que soit le résultat, le plan de calcul ne change pas : au mieux, GTOpen devient le second oracle de validation du § 3.8 et un backend optionnel du PC, à réexaminer en V3.

---

## 6. Designs UX : saisie, résultat, explications, bilan, quiz

Tous les écrans de cette section sont des **[PROPOSITION]** : aucun n'a été prototypé ni testé. Les valeurs des maquettes sont fictives, sauf celles qui découlent arithmétiquement de la main d'exemple. Interface en français, clavier d'abord ; sur mobile, seule la consultation (résultat, bilan) est visée.

### 6.1 Saisie d'une main

#### 6.1.1 État de l'art : rien à reprendre tel quel

**Aucun outil d'étude vérifié ne propose de saisie manuelle rapide au clavier ; la saisie est à concevoir, pas à emprunter** *(note 08, § A.1–A.4)*.

- **GTO Wizard** ne documente que deux entrées, toutes deux hors périmètre ici : l'envoi de fichiers d'historiques et le collage d'un historique au format d'un site ([aide GTO Wizard](https://help.gtowizard.com/how-to-upload-your-hand-histories/), page non datée ; l'absence d'un éditeur manuel reste à vérifier dans l'application). Son analyseur ignore en outre les mains sans solution, dont le postflop multiway.
- **Applications de notes « live » et convertisseurs** : saisie tactile sur mobile, orientée partage ([TiltFree](https://apps.apple.com/us/app/id6758140114), [Live Solver](https://apps.apple.com/dk/app/live-solver/id6760947103)). Deux précédents utiles : un clavier iOS de sténo poker ([Poker Hand History Keyboard](https://apps.apple.com/us/app/id6450874851)) et un convertisseur de notes brutes ([Pokerscope](https://www.pokernews.com/news/2026/03/record-poker-hands-better-with-pokerscope-50851.htm), article de type sponsorisé) ; ni format ni méthode ne sont documentés.
- **Trackers** (éditeurs de replayer de PokerTracker, Hold'em Manager) : aucune source exploitable trouvée, non couverts.
- **Notations textuelles** : toutes sont trop verbeuses ou illisibles pour la frappe. **PHH** est en revanche le bon format pivot de stockage : ouvert, sous licence MIT, cartes inconnues notées `??`, tapis et blindes libres, analyseur fourni par PokerKit ([arXiv 2312.11753v5](https://arxiv.org/html/2312.11753v5), [phh-std](https://github.com/uoftcprg/phh-std)).

| Notation | Caractères pour la main d'exemple du § 6.1.3 | Verdict |
|---|---:|---|
| Style PokerStars | ~660 | « trop verbeux pour être tapé à la main », selon les auteurs de PHH ([arXiv 2312.11753v5](https://arxiv.org/html/2312.11753v5)) |
| PHH complet | ~319 (dont ~113 pour les actions) | Stockage et export, pas frappe : répète l'acteur et l'opcode |
| Phrase française (design 3) | ~223 | 42 mots |
| ACPC / Pluribus | ~51, sans tapis ni blindes | Acteur implicite, une lettre par action : compact mais illisible ([docs PHH](https://phh.readthedocs.io/en/latest/related.html)) |
| **Ligne de saisie (design 1)** | **32** | Tapis, blindes et joueurs portés par le contexte de session |

Les comptages sont des **[estimation]** (transcriptions des chercheurs, non validées par un analyseur ; Open Hand History, en JSON, n'a pas été compté). Une main jouée jusqu'à la river contient au minimum 4 caractères de cartes privées, 10 de board, 9 à 10 actions et environ 9 chiffres de montants, soit **32–33 caractères [estimation]** : le design 1 est au plancher informationnel. Le format ACPC prouve qu'une chaîne sans nom d'acteur suffit ; son défaut de lisibilité se corrige par un rendu en direct, comme la saisie des coups au clavier de Lichess ([forum Lichess](https://lichess.org/forum/lichess-feedback/keyboard-move-input), source non officielle).

#### 6.1.2 Socle commun : contexte persistant, valeurs par défaut, auto-complétion

**L'utilisateur ne saisit que des mains choisies, après la partie : rien ne peut être suivi automatiquement de façon fiable, tout doit donc être une valeur « collante » corrigeable en une frappe** *(note 08, § A.5)*. Ce socle sert les trois designs.

| Élément | Comportement |
|---|---|
| **Ruban de session** | Créé une fois : nom, joueurs et ordre des sièges, siège du héros, tapis de départ, liste des niveaux de blindes. Persiste d'une main à l'autre. |
| Niveau de blindes | Reste au dernier niveau utilisé (il ne fait que monter). `Ctrl+↑/↓` ou jeton `n200`. Pas de chrono. |
| Position du héros | Par défaut, la suivante dans la rotation ; surcharge en une touche (`b` bouton, `s` petite blinde, `g` grosse blinde), car des mains sont sautées. |
| Tapis | Derniers tapis connus, mis à jour par le résultat de la main précédente ; mention « ≈ estimés » si des mains ont été sautées. Surcharge : `m6400` (mon tapis), `v4150` (adversaire suivant). |
| Jamais tapés | Blindes postées, acteur (le moteur sait qui parle), passage à la street suivante dès que le tour d'enchères est clos, cartes adverses (inconnues, `??` en stockage). |
| **Jetons → bb** | Un nombre nu est un montant en **jetons**, au sens « mise à / relance à » (total sur la street, comme `cbr` de PHH). L'outil divise par la grosse blinde du niveau courant et affiche en direct « relance à 450 = 2,25 bb » ou « 350 = 35 % du pot ». Raccourcis : `a` tapis (montant calculé), `p` pot, `p66` 66 % du pot, `2,5b` 2,5 bb, `1,2k` 1 200. Le rapprochement avec les tailles du solveur relève du § 3.6. |
| Actions évidentes | `Entrée` quand une mise attend réponse : tous les joueurs restants passent. `Espace` : action passive pour tous les joueurs restants (check-check). |
| Formes abrégées | Main `ajo`, `ajs`, `99` ; board `k72r` (arc-en-ciel) ou `k72m` (monochrome). Si la main atteint le flop : mention « couleurs supposées », corrigeable. |
| Validation et édition | Action illégale soulignée en rouge avec message ; relance sous le minimum **acceptée avec avertissement** (partie privée) ; montant supérieur au tapis ramené au tapis ; carte en double refusée. `↑` rappelle la ligne précédente, `Ctrl+D` duplique la main, `Ctrl+Entrée` enregistre un brouillon sans analyse. |
| Clavier AZERTY | Lire la touche physique pour accepter les chiffres de la rangée du haut sans `Maj` ; comportement à tester selon navigateur et disposition ([MDN, KeyboardEvent.code](https://developer.mozilla.org/en-US/docs/Web/API/KeyboardEvent/code)). |
| Garde-fou | L'écran de saisie n'affiche **aucun conseil** : l'analyse ne démarre qu'à la validation, et la main est horodatée. |

#### 6.1.3 Main d'exemple commune

Session « Vendredi chez Marc », 3 joueurs, niveau **100/200**. Héros au bouton, 6 400 jetons (32 bb) ; Léa en petite blinde, 4 150 (20,75 bb) ; Marc en grosse blinde, 9 800 (49 bb). Héros a A♠J♦ et relance à 450 ; Léa passe, Marc paie (pot 1 000). Flop K♥7♠2♦ : Marc check, Héros mise 350, Marc paie (pot 1 700). Turn 9♠ : check, check. River J♣ : Marc mise 900, Héros paie (pot 3 500). Marc jette ses cartes sans les montrer ; Héros gagne.

Main courte commune : heads-up, niveau 200/400, Héros en petite blinde avec 3 600 (9 bb) et K♠9♠ ; il fait tapis, Marc passe.

#### 6.1.4 Design 1 : la ligne de saisie

**Un seul champ texte, lu caractère par caractère par un automate adossé au moteur de règles** *(note 08, § A.7)*. Cet automate et les règles sont le code Rust de la bibliothèque `engine`, compilé en un petit module WebAssembly mono-thread qui valide chaque frappe dans le navigateur ; le serveur revalide la main à l'enregistrement, et le repli est un automate TypeScript testé en différentiel contre le Rust (§ 3.2). Les espaces sont facultatifs, sauf entre un montant et un jeton qui commence par un chiffre.

```
main      = { entête } héros { action } { street } [ abattage ]
entête    = "b" | "s" | "g" | "m" montant | "v" montant | "n" montant
héros     = carte carte | rang rang [ "s" | "o" ]
street    = board { action }
board     = carte carte carte | carte | rang rang rang ( "r" | "m" )
action    = "f" passer | "x" check | "c" payer | "a" tapis | taille | " " tous passifs
taille    = montant (jetons) | nombre "b" (bb) | "p" [ pourcentage ]
montant   = nombre [ "k" ]
abattage  = [ "v" carte carte ] [ "g" gagné | "p" perdu | "e" égalité ]
carte     = rang couleur ;  rang = a k q j t 9 … 2 ;  couleur = s h d c
```

L'état lève les ambiguïtés : `a` est un as quand une carte est attendue et un tapis quand une action l'est ; `c` est trèfle après un rang et « payer » sinon ; `b`, `s`, `g` ne sont des positions qu'en tête de ligne.

| # | Frappes | Lecture | Ce que l'outil complète seul |
|---|---|---|---|
| 1 | `b` | Héros au bouton | Léa en SB (100) et Marc en BB (200) : blindes postées, tapis repris du ruban |
| 2–5 | `asjd` | A♠ J♦ | — |
| 6–8 | `450` | Héros relance à 450 | Acteur ; « = 2,25 bb » |
| 9 | `f` | Léa passe | Acteur ; la lettre clôt le nombre |
| 10 | `c` | Marc paie | Complément de 250, pot 1 000 (5 bb), passage au flop |
| 11–16 | `kh7s2d` | Flop K♥ 7♠ 2♦ | Ordre de parole postflop |
| 17 | `x` | Marc check | Acteur |
| 18–20 | `350` | Héros mise 350 | « = 35 % du pot » |
| 21 | `c` | Marc paie | Pot 1 700, passage à la turn |
| 22–23 | `9s` | Turn 9♠ | — |
| 24–25 | `xx` | Check, check (ou `Espace`) | Passage à la river |
| 26–27 | `jc` | River J♣ | — |
| 28–30 | `900` | Marc mise 900 | « = 53 % du pot » |
| 31 | `c` | Héros paie | Pot 3 500, abattage, cartes de Marc inconnues |
| 32 | `g` | Héros gagne | Tapis mis à jour : Héros 8 200, Marc 8 100, Léa 4 050 |
| 33 | `Entrée` | Validation | Enregistrement, lancement de l'analyse |

Ligne tapée : `basjd450fckh7s2dx350c9sxxjc900cg`, affichée `b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g`. **33 frappes** (31 si la position par défaut est bonne et le résultat omis). Main courte : `s k9s a Entrée`, **6 frappes**, `Entrée` valant « Marc passe ».

Avantages : le plus rapide ; une main est une ligne de texte, copiable, modifiable et rejouable dans les tests ; un seul composant. Inconvénients : une quinzaine de symboles à apprendre, et un montant mal tapé passe inaperçu si l'on ne regarde pas le rendu. Effort : **3–5 jours [estimation]**, rendu compris.

#### 6.1.5 Design 2 : l'assistant « rejouer la main »

**Une invite par décision, qui liste les seules actions légales et des tailles préréglées** (préflop `1` = 2×, `2` = 2,5×, `3` = 3× ; postflop `1` = 33 %, `2` = 50 %, `3` = 75 %, `4` = pot) ; un montant libre reste possible, validé par `Entrée` *(note 08, § A.8)*. Pour lever l'ambiguïté entre préréglage et montant, un chiffre seul suivi d'`Entrée` choisit le préréglage, et tout nombre d'au moins deux chiffres est un montant en jetons : « 350 » se lit comme 350 jetons, pas comme le préréglage `3`.

| Étape | Invite | Frappes | Cumul |
|---|---|---|---:|
| Nouvelle main, position | « Ta position ? [B]outon · [S] petite blinde · [G] grosse blinde » | `N` `B` | 2 |
| Cartes | « Tes cartes ? » (avance après 2 cartes) | `asjd` | 6 |
| Héros | « [F] passer · [C] payer 200 · [1] 400 · [2] 500 · [3] 600 · [A] tapis · ou montant » | `450` `Entrée` | 10 |
| Léa, Marc | « Léa : [F] passer · [C] payer 350 de plus · relance… » | `F` `C` | 12 |
| Flop | « Flop ? » (avance après 3 cartes) | `kh7s2d` | 18 |
| Marc, Héros, Marc | « [X] check · [1] 330 · [2] 500 · [3] 750 · [4] 1 000 · ou montant » | `X` `350` `Entrée` `C` | 24 |
| Turn | « Turn ? », puis deux invites | `9s` `X` `X` | 28 |
| River | « River ? », mise de Marc, réponse | `jc` `900` `Entrée` `C` | 35 |
| Abattage | « Cartes de Marc ? (Entrée = inconnues) », « Résultat ? [G]agné · [P]erdu » | `Entrée` `G` | 37 |
| Fin | « Enregistrer et analyser ? » | `Entrée` | **38** |

L'outil complète les mêmes éléments que le design 1, plus la liste des actions légales et les montants préréglés. Main courte : `N S k9s A F Entrée`, **8 frappes**. Avantages : rien à apprendre, action illégale impossible. Inconvénients : 15 à 20 % de frappes en plus, correction d'une erreur ancienne lourde, pas de représentation textuelle, préréglages peu utiles quand les mises sont irrégulières. Effort : **5–8 jours [estimation]**.

#### 6.1.6 Design 3 : phrase libre en français, structurée par un LLM

**L'utilisateur écrit en français courant, un LLM convertit, le moteur de règles valide, l'utilisateur confirme** *(note 08, § A.9)*. Saisie : « bouton as de pique valet de carreau, j'ouvre 450, petite blinde passe, Marc paie. Flop roi sept deux rainbow, check, je mise 350, il paie. Turn 9 de pique, check check. River valet de trèfle, il mise 900, je paie, je gagne. » (223 caractères). L'outil produit la ligne du design 1, affiche la main reconstruite et attend `Entrée`.

Trois garde-fous sont obligatoires : sortie contrainte par schéma, rejet de toute main illégale, confirmation visuelle systématique. Le meilleur modèle du GTO Wizard Benchmark lit mal sa propre main dans environ 2 % des cas ([arXiv 2603.23660](https://arxiv.org/html/2603.23660)). Coût : environ **0,19 $ pour 1 000 mains [estimation]** sur Claude Haiku 5.5 (~600 tokens d'entrée, ~250 de sortie). La dictée est écartée en V1 : la reconnaissance vocale des navigateurs n'est pas supportée par Firefox, passe par le cloud dans Chrome ([caniuse](https://caniuse.com/speech-recognition), [MDN](https://developer.mozilla.org/docs/Web/API/SpeechRecognition)), et rien n'a été trouvé sur son taux d'erreur avec le vocabulaire du poker en français.

#### 6.1.7 Comparaison, recommandation et réalisme des « quelques secondes »

**Les temps ci-dessous sont des prédictions du Keystroke-Level Model, pas des mesures** : ils valent pour un utilisateur entraîné et sans erreur, avec 0,20 s par frappe (dactylo qualifié) ou 0,28 s (valeur recommandée pour la plupart des utilisateurs) et 1,35 s par préparation mentale ([Kieras](https://www.cs.umd.edu/~golbeck/INST631/KSM.pdf)).

| Critère | Design 1 : ligne | Design 2 : assistant | Design 3 : phrase + LLM |
|---|---|---|---|
| Frappes, main complète | **33** | 38 | 223 caractères |
| Temps prédit, expert | **≈ 12 s** | ≈ 13 s | ≈ 45 s |
| Temps prédit, utilisateur moyen | **≈ 17 s** (≈ 25 s en apprentissage) | ≈ 19 s | ≈ 62 s |
| Jam/fold à tapis court | **6 frappes, 2,6–4,4 s** | 8 frappes, 3–5 s | non chiffré |
| Apprentissage | ~15 symboles | aucun | aucun |
| Erreur typique | Montant mal tapé non relu | Retour en arrière laborieux | Carte confondue, sortie non déterministe |
| Dépendances | aucune | aucune | API, réseau, données envoyées à un tiers |
| Effort [estimation] | 3–5 jours | 5–8 jours | faible, plus un jeu d'essai de phrases |

**Recommandation : le design 1 comme moteur unique, habillé des aides du design 2.** Un bandeau-guide sous la ligne affiche les actions légales et un bandeau de relecture reconstruit la main en direct : le débutant suit le bandeau, l'habitué tape sans regarder, et c'est le même automate. Le design 3 n'entre qu'en V2, cantonné à la conversion de notes en vrac.

```
┌ Session « Vendredi chez Marc » ─ Niveau 4 : 100/200 ─ 3 joueurs ──────── [Ctrl+↑] niveau ┐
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

**« Une main complète en quelques secondes » n'est tenable qu'au préflop.** Un jam/fold ou une main préflop se saisit en **3–5 s** ; une main jouée jusqu'à la river demande honnêtement **12–20 s**, parce que la notation est déjà au plancher informationnel. Cibles à vérifier par un test chronométré sur 20 mains : main préflop en 8 frappes et 5 s au plus ; main jusqu'à la river en 35 frappes et 20 s au plus ; moins de 5 % de mains à corriger après validation.

### 6.2 Écran de résultat

**Quatre principes : le coup recommandé se lit en moins d'une seconde, le verdict sur le coup joué vient juste dessous, tout le reste est en divulgation progressive au clavier, l'état approché ou exact reste visible** *(note 08, § B.6)*. Le schéma reprend les métriques par main de GTO Wizard (stratégie, poids, EV, equity, bloqueurs) et la revue de partie des échecs ([Study Mode](https://help.gtowizard.com/study-mode/), [Chess.com](https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-and-etc)).

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ < > Main 7/12 · décision 4/4 · River     K♥ 7♠ 2♦  9♠  J♣      pot 1 700 (8,5 bb)    │
│ Marc (BB) mise 900 (53 %) → à toi, bouton, A♠ J♦, tapis 5 600 (28 bb)                │
│                                                                                      │
│   >>  PAYER                                            [✓ Exact · 0,1 % du pot]      │
│                                                                                      │
│ Ton coup : payer      ✓ Meilleur coup      EV perdue 0,00 bb                         │
│                                                                                      │
│                     Payer        Passer       Relancer                               │
│ EV de ta main       +1,32 bb     0,00 bb      −2,10 bb                               │
│ Ta main (A♠J♦)      100 %        0 %          0 %                                    │
│ Toute ta range      58 % ████████████░░░░░░░░ 40 % ▒ 2 %                             │
│                                                                                      │
│ ┌ Grille 13×13 : ta range ici ───────────┐  AJo · poids 0,9 · payer 100 %            │
│ │ AA  AKs AQs AJs ATs …                  │  equity 34 % · bloqueur : valet           │
│ │ AKo KK  KQs KJs KTs …                  │  [G] ma range / range adverse             │
│ │ AQo KQo QQ  QJs QTs …                  │  [V] couleur = EV                         │
│ │ …                                      │  [K] classes de mains                     │
│ └────────────────────────────────────────┘                                           │
│ ▸ Pourquoi ce coup ? (Espace)                                                        │
│ ←/→ décision · ↑/↓ main · E erreur suivante · Q rejouer en quiz                      │
└──────────────────────────────────────────────────────────────────────────────────────┘
```

- **Coup recommandé** : l'action d'EV maximale pour la main exacte du héros. Si les deux meilleures actions sont séparées par moins que le plancher de bruit ε du § 3.6.5 (deux fois l'exploitabilité cible du solve, au moins 0,01 bb), l'écran affiche « PAYER ou PASSER (indifférent) » avec la fréquence du mélange, pas un faux absolu.
- **Note de la décision** : cinq libellés, « Meilleur coup », « Bon coup », « Imprécision », « Erreur », « Grosse erreur », avec l'EV perdue en bb (en % du pot au survol). La note se fonde d'abord sur l'EV perdue, en % du pot ; la fréquence n'intervient que comme garde-fou, pour désigner le « meilleur coup » parmi des actions d'EV égale et pour ne pas pénaliser une action du mélange d'équilibre, et reste sinon une information secondaire (« coup joué 4 % du temps »). Barème (2,5 % et 10 % du pot, 2 bb), ordre des règles et planchers de bruit : § 3.6.5, sans seuil redéfini ici.
- **Mélange et EV** : deux lignes distinctes, la main du héros et la range entière. À l'équilibre, une main qui mélange a la même EV sur chaque action de son mélange *(note 07, § A1)* ; l'écran ne doit donc jamais montrer un mélange accompagné d'un écart d'EV net. Code couleur constant dans toute l'application : rouge pour miser ou relancer (plus foncé pour les grosses tailles), vert pour check ou payer, bleu pour passer.
- **Grille 13×13** : chaque case empile les couleurs d'action au prorata des fréquences, la case du héros est encadrée ; `G` bascule vers la range estimée de l'adversaire, `V` colore par EV, `K` filtre par classes de mains (top paire, tirage, air).
- **Drapeaux** : « main hors range ici » quand le poids de la main au nœud est inférieur à 1 % ; « couleurs supposées » ; écart de taille quand la réponse vient de la bibliothèque (« mise de 37 % traitée comme 33 % »).
- **Chargement** : la grille et les EV peuvent apparaître en grisé, jamais le coup recommandé. La maquette montre l'état final : sur une river, l'état approché ne dure qu'un instant (§ 6.3).

### 6.3 Badge approché / exact

**Le badge a six états, pas deux, et il gouverne aussi la note** *(notes 08 § B.6, 09 § 15, 07 § A2)*. Le mécanisme serveur (réponse immédiate, tâche d'affinage, événement de fin) est décrit au § 3.5 ; GTO Wizard fournit le précédent : solution pré-calculée la plus proche jusqu'à la turn, river recalculée avec les tapis et mises exacts ([Analyze Mode](https://help.gtowizard.com/analyze-mode-guide/)).

| État | Libellé | Quand | Détail au survol | Note |
|---|---|---|---|---|
| 1 | ✓ **Exact** | Spot réel résolu sous le seuil d'exploitabilité | Précision atteinte, machine, durée | Définitive |
| 2 | ≈ **Approché · affinage en cours** | Réponse de bibliothèque ou de spot voisin, tâche lancée | « Tapis 30 bb au lieu de 32 ; mise 50 % au lieu de 53 % ; flop le plus proche » | Affichée, plancher de bruit doublé ; **provisoire** et hors bilan si la réponse vient d'un flop voisin |
| 3 | ≈ **Approché · en attente d'un ouvrier** | Aucun ouvrier en ligne | Dernière connexion de chaque machine ; position dans la file | Idem ; la main reste en file |
| 4 | ≈ **Approximation grossière** | Écart au spot réel au-delà du seuil calibré | Écarts listés | **Provisoire** et hors bilan jusqu'à l'exact |
| 5 | ≈ **Approché (méthode simplifiée)** | Spot non affinable, par exemple flop profond à 3 joueurs en MCCFR abstrait | Méthode et précision estimée | Seuils élargis |
| 6 | **Pas de référence GTO** | Ligne adverse de fréquence nulle sans re-résolution possible | Raison | Aucune note GTO ; note contre le profil seulement |

- **Progression** : afficher l'exploitabilité atteinte (2 % → 1 % → 0,5 % → 0,3 %), pas un pourcentage d'avancement inventé. Le moteur ne publie les EV par action qu'à la fin du calcul, sauf modification *(note 04, § 10)*.
- **Flop voisin** : une réponse lue sur un flop voisin donne tout de suite le coup recommandé et des EV indicatives, mais pas de note définitive (§ 3.6.5). La note s'affiche avec la mention « provisoire » et n'entre dans aucune statistique du bilan (§ 6.5) tant que la re-résolution exacte du flop réel n'est pas arrivée ; elle devient alors définitive, à l'état 1.
- **Changement de coup** : si l'affinage modifie le coup recommandé, un bandeau le dit (« Affiné : le coup recommandé passe de Payer à Passer, écart 0,04 bb, décision serrée »). Aucun remplacement silencieux.
- **Sans ouvrier** : l'utilisateur garde un coup à jouer. En heads-up, le VPS résout seul les rivers en moins d'une seconde et les turns à deux tailles jusqu'à SPR ~10 en 1 à 15 s (15 à 50 s à trois tailles) ; les flops, hors SPR ≤ ~1,5, restent à l'état 3 jusqu'au retour d'une machine (**[estimation]**, § 4.3 ; statut des chiffres au § 4.1).
- **Libellé chiffré** : dès que la calibration du § 3.5 (table `approx_audit`) fournit des distributions d'erreur, l'état 2 devient « approché (±0,05 bb typique) », libellé d'exemple et non mesure. Règle de cohérence, posée au § 3.5 : l'erreur d'approximation au 90ᵉ centile doit rester sous la moitié du seuil d'EV qui sépare deux notes ; au-delà, c'est l'état 4.
- **À 3 joueurs** : mention permanente « Équilibre approché à 3 joueurs — pas de garantie d'inexploitabilité », y compris à l'état 1, note libellée « contre la stratégie de référence », seuils élargis (§ 2.2 et § 3.6). Un pot redevenu heads-up après un fold reprend le badge ordinaire, avec la mention « ranges issues du préflop à 3 ». Un spot dont les EV varient entre graines reçoit la mention « instable ».

### 6.4 Panneau d'explications

**Un LLM ne doit jamais choisir le coup ni inventer la justification : il peut au mieux reformuler des faits calculés par le solveur.** Le meilleur LLM généraliste perd **16 ± 3,0 bb/100** contre GTO Wizard AI et raisonne main par main, pas en ranges ([arXiv 2603.23660](https://arxiv.org/html/2603.23660)). Le remède mesuré est un moteur de contexte déterministe suivi d'un validateur de sortie, qui réduit les pertes de 49 à 61 % ([PokerSkill, arXiv 2605.30094](https://arxiv.org/html/2605.30094v1)). Aucune étude ne mesure la fidélité des explications elles-mêmes.

| Approche | Coût | Latence | Fiabilité factuelle | Verdict |
|---|---|---|---|---|
| **Templates + métriques** | 0 € | < 10 ms hors calcul des métriques | Maximale : chaque phrase est déclenchée par une condition sur un chiffre calculé ; style répétitif | **Socle V1** |
| **LLM par API, verbalisateur** (faits fournis, validateur, repli) | ≈ 0,10–0,60 $ pour 1 000 explications ; 0 € en free tier | ~1–3 s (ordre de grandeur, non mesuré) | Bonne avec validateur ; résidu à mesurer sur 100 fiches relues | **Option V2** |
| LLM par API, raisonneur (sans faits) | identique ou plus | 2–30 s | Insuffisante, et d'autant plus trompeuse que la langue est bonne | **Exclu** |
| LLM local sur le M2 (modèle ~4B) | 0 € | ≈ 6,5–11 s pour 200 tokens | Plus faible ; qualité du français non évaluée | Écarté en interactif : 4,2–4,6 Go de RAM pris au solveur |
| LLM local sur le PC (modèle 7–8B) | 0 € | ≈ 3,5 s (débit non vérifié) | idem | Écarté : PC allumé ponctuellement, GPU hors architecture |

Sur le VPS, un LLM local est impossible faute de mémoire.

Les coûts sont des **[estimation]** pour 400 tokens d'entrée et 200 de sortie aux prix du 30 novembre 2026 : **0,14 $ pour 1 000 explications** sur Claude Haiku 5.5 à 0,10 / 0,50 $ par million de tokens ([tarifs Claude](https://platform.claude.com/docs/en/about-claude/pricing)), **0,12 $** sur Gemini 2.5 Flash-Lite à 0,10 / 0,40 $ ([tarifs Gemini](https://aistudio.google.com/docs/pricing)) ; compter 0,28–0,34 $ si la sortie triple (tokens de réflexion facturés). À quelques dizaines de décisions par session, le poste reste sous 1 $ par an. Des niveaux gratuits existent, mais leurs quotas changent souvent ([comparatif OpenRouter](https://openrouter.ai/blog/tutorials/free-llm-apis-compared/)) et celui de Google réutilise les contenus pour améliorer ses produits ([tarifs Gemini](https://aistudio.google.com/docs/pricing)). Les débits locaux sont peu sûrs : 18,2 à 30,4 tokens/s sur M2 8 Go d'après des mesures communautaires ([oMLX](https://omlx.ai/benchmarks/r2k5f267)), ~58 tokens/s sur RTX 2080 d'après un agrégateur à la méthode inconnue ([llmrun.dev](https://llmrun.dev/gpu/rtx-2080?models-page=13)).

**Architecture recommandée : fiche de faits, sélection de raisons, templates, reformulation optionnelle** *(note 08, § C.7)*.

1. **Fiche de faits** calculée pour chaque décision : cotes du pot, fréquence minimale de défense, SPR, EV et fréquence de chaque action, avantage de range (equity moyenne des deux ranges), avantage de nuts, classe de main, texture du board, bloqueurs, réalisation d'equity, position, qualité de la solution. Leur coût exact dans le moteur reste à confirmer.
2. **Sélection** : une table de règles ordonnées retient 2 à 4 raisons dominantes. Les seuils de déclenchement n'ont pas de convention publiée : à calibrer sur des solutions réelles.
3. **Templates** : une phrase par raison, avec variantes, en trois temps : constat chiffré, conséquence stratégique, ta main en particulier. Entre 4 et 8 familles couvrent l'essentiel : ouverture ou tapis préflop, défense de blinde, c-bet, face à un c-bet, mise river, attrape-bluff river, check-back.
4. **Option V2**, derrière un bouton « Reformuler / poser une question » : un petit modèle reçoit la fiche et les raisons, avec la consigne de n'ajouter ni fait, ni chiffre, ni carte. Un validateur vérifie que chaque nombre et chaque carte du texte figurent dans la fiche ; en cas d'échec, repli sur le template. Une question de suivi (« et avec KQ ? ») déclenche un nouveau calcul de faits, jamais une réponse de tête. Cache applicatif par hachage de la fiche ; aucun prénom n'est envoyé.
5. **Honnêteté** : l'état du badge ouvre l'explication (« Réponse approchée… », « Décision serrée… », « Spot à trois joueurs : moins fiable qu'en tête-à-tête »), et le texte se régénère quand la fiche change.

Exemple généré par le template « attrape-bluff river » sur la main d'exemple (les cotes découlent de la main ; l'EV et les bloqueurs sont fictifs) :

> « Marc mise 900 dans un pot de 1 700 (53 %) : tu dois payer 900 pour gagner 2 600, il te suffit donc d'avoir raison 26 % du temps. Face à cette taille, tu dois défendre au moins 65 % de ta range pour que ses bluffs ne soient pas rentables d'office. A♠J♦ bat tous ses bluffs, et ton valet retire une partie de ses mains de value (deux paires avec un valet). Payer rapporte 1,3 bb de plus que passer : le solveur paie toujours avec cette main. »

### 6.5 Bilan de session

**Le bilan classe les fuites par EV totale perdue, n'écrit une phrase que si la preuve suffit, et sépare les sessions saisies en entier des mains marquantes** (méthode au § 3.6 ; *note 07, § B1*). La revue d'une main est une frise des décisions du héros :

```
Main 7 · A♠J♦ au bouton · 100/200                                   EV perdue : 0,10 bb
 Préflop ✓ relance 450     Flop ?! mise 350          Turn ✓ check     River ✓ payer
          Meilleur coup         Imprécision −0,10 bb
```

```
┌ Bilan · 6 sessions · 212 mains (148 en sessions complètes, 64 marquantes) · 547 décisions┐
│ EV perdue totale 84,0 bb  ·  par main 0,40 bb  ·  par erreur 1,5 bb                      │
│ 388 meilleurs coups · 103 bons coups · 31 imprécisions · 17 erreurs · 8 grosses erreurs  │
│                                                                                          │
│ Tes fuites principales                               EV perdue  décisions  preuve        │
│ 1. Tu ne défends pas assez ta grosse blinde           −21,4 bb     41      probable      │
│    face au bouton : 27 folds, 18,3 attendus avec tes mains                               │
│ 2. Tu paies trop à la river face aux grosses mises    −17,8 bb     12      piste         │
│    (≥ 75 % du pot) : 8 calls, 4,6 attendus                                               │
│ 3. Tu ne pousses pas assez à moins de 12 bb            −9,6 bb     15      piste         │
│    en petite blinde : 6 tapis, 9,9 attendus                                              │
│                                           [Entrée] voir les mains · [Q] s'entraîner      │
│ Par street : Préflop −38,2 · Flop −11,5 · Turn −7,9 · River −26,4                        │
│ Par profondeur : < 15 bb −19,3 · 15–50 bb −41,2 · > 50 bb −23,5                          │
│ Mains triées par EV perdue ▾ : #131 −6,1 · #48 −4,3 · #9 −3,8 · …                        │
│ ! Fréquences calculées sur les 148 mains de sessions complètes uniquement                │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Chaque fuite** est une règle nommée (catégorie de spot et sens de l'écart) avec son EV perdue cumulée, son nombre de décisions, le compte « observé contre attendu avec tes mains » et un lien vers les mains.
- **Niveaux de preuve affichés** : « piste », « probable », « établi » (seuils au § 3.6). En dessous du premier niveau, l'écran ne formule aucune tendance et ne montre que la liste des mains.
- **Biais de sélection** : le ruban de session porte un champ obligatoire, session complète ou mains marquantes. Les fréquences ne se calculent que sur les sessions complètes, les parties contre le bot et les quiz ; les mains marquantes n'alimentent que l'EV perdue par catégorie. Un mode « saisie éclair préflop » permet de consigner toutes les mains d'une orbite.
- **Notes provisoires** : une décision notée sur un flop voisin ou sur une approximation grossière (§ 6.3) reste hors de tous les agrégats jusqu'à sa re-résolution exacte ; le bilan indique combien de décisions attendent.
- **Agrégats et filtres** repris de GTO Wizard : EV perdue totale, par main, par erreur ; tri par date, type de pot, position ; vue multi-sessions par défaut, puisque les volumes d'une soirée sont faibles ([Measure Performance](https://help.gtowizard.com/measure-performance/)).
- **Actions** : `Entrée` ouvre les mains d'une fuite, `Q` lance un quiz ciblé, `M` marque une décision « exploit assumé » pour l'exclure du classement.

### 6.6 Mode quiz

**Le quiz réutilise l'écran de résultat réduit et les touches de la saisie ; il puise d'abord dans les erreurs de l'utilisateur** *(note 08, § B.8)*.

```
┌ Quiz · Défense de grosse blinde · question 4/20 ─────────── dé : 37 ── chrono 12 s ───┐
│ 3 joueurs · 100/200 · tu es en grosse blinde avec Q♥7♣, tapis 22 bb                   │
│ Le bouton relance à 450 (2,25 bb), la petite blinde passe.                            │
│                                                                                       │
│   [F] Passer        [C] Payer        [R] Relancer        [A] Tapis                    │
├───────────────────────────────────────────────────────────────────────────────────────┤
│ ✗ Erreur · tu as passé · le solveur paie (100 %) · EV perdue 0,30 bb                  │
│ ▸ Pourquoi ? (Espace)      [Entrée] suivante      [G] voir la grille                  │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

- **Sources de questions**, par priorité : mes erreurs, spots voisins de mes fuites, presets (push/fold heads-up par profondeur, défense de grosse blinde, c-bet sur flops types), décisions serrées.
- **Niveaux**, repris du Trainer de GTO Wizard ([How To Use the Trainer](https://help.gtowizard.com/how-to-use-the-trainer/)) : « Simple » (type d'action seul, défaut), « Tailles groupées », « Taille exacte ». Chrono optionnel de 15 s.
- **Stratégies mixtes** : dé de 1 à 100 optionnel. Avec le dé, une seule action est la meilleure ; sans le dé, toute action du mélange au-dessus d'un seuil de fréquence est acceptée.
- **Fin de série** : part de meilleurs et bons coups, EV perdue moyenne par question, bouton « Refaire les erreurs ». La répétition espacée (J+1, J+3, J+7) est une idée simple à ajouter, sans précédent trouvé dans un outil de poker.

### 6.7 Exploration libre et jeu contre le bot

**L'exploration libre est l'écran de résultat sans « ton coup », où chaque paramètre devient modifiable.** Un bandeau de configuration porte le nombre de joueurs, les tapis en bb, les positions, le board et la ligne d'actions, saisie avec la grammaire du design 1 sans cartes privées : la ligne de saisie sert d'adresse de nœud. La grille 13×13 devient éditable pour chaque joueur (sélection de cases, poids au clavier, collage d'une range en texte). Trois vues suivent le découpage de GTO Wizard : stratégie, ranges côte à côte, répartition par classes de mains ([Study Mode](https://help.gtowizard.com/study-mode/), [Breakdown Tab](https://help.gtowizard.com/breakdown-tab/)). Les presets couvrent les cas courants : push/fold par profondeur, pot relancé, pot limpé, pot 3-bet, à 2 et à 3 joueurs. Un spot hors bibliothèque affiche d'abord la réponse du spot voisin, puis part en file avec le badge du § 6.3.

**Le jeu contre le bot reprend les touches de la saisie (`F`, `C`, `X`, `A`, montant) sur une table schématique.** Le bot répond par simple lecture de la bibliothèque, avec un délai artificiel court et constant, sans lien avec la force de sa main. Les réglages tiennent en trois choix : niveau (GTO, GTO simplifié, régulier imparfait, récréatif, profil d'ami ; construction au § 3.7), profondeur de départ et structure de blindes, retour après la main (jamais, après une erreur seulement, toujours).

Le retour après une main est la frise du § 6.5 : les décisions du héros sont notées, celles du bot ne le sont pas, et le débriefing signale toute approximation (« le bot a traité ta mise de 37 % du pot comme 33 % »). Les mains jouées contre le bot alimentent le bilan sans biais de sélection.

**Face à un profil, la référence GTO reste le coup principal ; la réponse exploitante s'affiche en seconde ligne, avec son gain et son risque** *(note 07, § C2)* :

> GTO : **check** (mix 70/30). Contre *Paul (paie trop)* : **mise 75 %** (+0,4 bb). Si le profil est faux : −0,15 bb. Confiance : faible (12 mains observées).

La seconde ligne n'apparaît que si le gain dépasse un seuil (règle au § 3.7). L'écran de profil se limite à trois curseurs (paie trop / se couche trop, bluffe trop / pas assez, agressif / passif) plus « imprévisible », et affiche le nombre d'observations derrière chaque réglage.

| Touche | Effet, identique sur tous les écrans où la touche existe |
|---|---|
| `F` `C` `X` `A`, nombre | Passer, payer, check, tapis, montant (saisie, quiz, bot) |
| `←/→`, `↑/↓` | Décision précédente ou suivante ; main précédente ou suivante |
| `Espace` | Déplier « Pourquoi ce coup ? » |
| `G` `V` `K` | Grille : ma range ou range adverse, couleur par EV, classes de mains |
| `E`, `Q`, `M` | Erreur suivante ; rejouer en quiz ; marquer « exploit assumé » |
| `N`, `?` | Nouvelle main ; aide |

---

## 7. Roadmap V1 / V2 / V3

**La V1 se découpe en quatre jalons, et le premier rend l'outil utilisable sans attendre la bibliothèque.** Tous les efforts ci-dessous sont des **[estimation]** en jours-développeur, simplement additionnés ; les traductions en semaines supposent un développeur seul à mi-temps, soit 2,5 jours-développeur par semaine (hypothèse de ce rapport, à ajuster). Les durées de calcul renvoient au § 5 et restent des extrapolations (§ 4.1).

**Cinq composants n'ont aucun chiffrage dans les notes de recherche.** Leur fourchette, marquée ◆ dans les tableaux, est une **[estimation] du rédacteur du rapport, absente des notes** : elle est indicative, plus fragile que les autres, et à réviser dès le premier prototype.

| Composant ◆ | Contenu | Effort ◆ (jours) | Jalon |
|---|---|---|---|
| Moteur de règles et side pots | Machine à états à 2 et 3 sièges, tours d'enchères, tapis inégaux et pots annexes, module WebAssembly de validation de la saisie (§ 3.2) | 5–8 | 1.1 |
| Intégration de `postflop-solver` | Copie à un commit fixe dans `engine`, arbre construit depuis une spécification JSON, estimation de mémoire avant allocation, mode 16 bits, extraction des EV et des ranges (§ 2.3, § 3.3) | 3–5 | 1.2 |
| Abstraction en buckets | Regroupement des mains postflop pour les valeurs de continuation des arbres préflop (§ 2.1, § 4.2) | 8–12 | 1.2 |
| Canonicalisation et mapping des flops | Identifiant canonique des 1 755 flops, sous-ensembles pondérés, mapping à trois niveaux (§ 4.3) | 4–7 | 1.3 |
| Arbres préflop complets à 3 | Arbre à trois tapis, équité à 3 sur les branches à tapis, MCCFR à trois sièges avec checkpoints, gain de déviation par joueur (§ 4.2) | 10–20 | 2.5 |

| Version | Lots chiffrés d'après les notes | Avec les cinq composants ◆ | À mi-temps, avec ◆ |
|---|---|---|---|
| V1 | **85–134 jours** | **105–166 jours** | 42–66 semaines, dont 8–13 pour le premier jalon |
| V2 | **47–76 jours**, plus 10–16 d'options | **57–96 jours**, plus 10–16 d'options | 23–38 semaines, plus 4–6 |
| V3 | **28–45 jours** | **28–45 jours** | 11–18 semaines |

### 7.1 V1 : préflop complet et postflop heads-up, de la saisie au bilan

| Jalon | Contenu (jours) | Effort | Dépend de | Calcul associé |
|---|---|---|---|---|
| **1.1 Tapis courts** : premier jalon utilisable | Serveur, SQLite, Docker, Tailscale, sauvegardes (5–8) ; jam/fold HU au tapis exact (2–3) ; ligne de saisie et bandeaux (3–5) ; écran de résultat, grille, badge (5–8) ; moteur de règles et side pots ◆ (5–8) | **15–24**, soit **20–32** avec ◆ | Test du port 443 (§ 3.4) | Aucun : le VPS résout à la demande (§ 4.2) |
| 1.2 Préflop HU complet | File de jobs, `worker`, page « État » (4–6) ; runs R1–R3 (2–3) ; arbres HU 5–150 bb en MCCFR + buckets (15–25) ; tests des étages 1 à 5, commencés en 1.1 (6–10) ; intégration de `postflop-solver` ◆ (3–5) ; abstraction en buckets ◆ (8–12) | 27–44, soit 38–61 avec ◆ | 1.1 ; prototype R4 | R1 à R4 (§ 4.1) ; 46 profondeurs, durée **inconnue** |
| 1.3 Postflop HU analysé | Format de service et clé de cache (5–8) ; générateur de campagne (3–5) ; re-résolution turn/river depuis la couche flop (4–6) ; approché → exact, SSE, `solver-live` (3–5) ; notation d'une décision (5–8) ; mises hors arbre (4–6) ; références TexasSolver et HoldemResources (3–5) ; canonicalisation et mapping des flops ◆ (4–7) | 27–43, soit 31–50 avec ◆ | 1.2 : ranges préflop figées (§ 5.1) | Couche flop minimale (41 h de référence, 4 nuits de M2), puis scénarios du palier standard qui tiennent sur le M2 ou le PC (178 h au plus) : 16 à 20 nuits de M2 au total, un à deux week-ends de PC au-dessus de 5 Gio ; solves de plus de ~10 Go en arbre plus maigre ou reportés à la V2 ; 20 à 30 flops hors sous-ensemble ; **aucun compte d'essai** (§ 5.1) |
| 1.4 Bilan et explications | Calcul du bilan (5–7) ; revue de main et écran du bilan (4–6) ; fiche de faits et templates (4–6) ; calibration du badge (3–4) | 16–23 | 1.3 ; mains réellement saisies | Résolutions exactes de la calibration (300 à 1 000 situations, § 3.5) |

**Le jalon 1.1 livre déjà un outil d'étude pour les tapis les plus fréquents.** On y saisit une main préflop en 6 frappes (§ 6.1.7), et l'écran affiche le coup recommandé, l'EV de chaque action, l'EV perdue et la grille 13×13 : en heads-up, réponse définitive jusqu'à ~7 bb, « approchée » de 7 à ~12 bb (§ 4.2). La note complète (barème, plancher de bruit) arrive en 1.3. Les mains à 3 joueurs se saisissent et se stockent dès la V1, avec le compteur « flop vu à 3 » (§ 4.4) ; leur analyse attend la V2.

**Ordre imposé : le préflop HU avant la bibliothèque de flops.** Chaque solve de flop dépend des ranges préflop (§ 5.1) : lancer le prototype R4 dès le jalon 1.1 lève tôt la principale inconnue du projet. Si R4 montre des arbres trop lents, le jam/fold reste la réponse immédiate et le jalon 1.3 glisse, pas le 1.1.

**Critère de sortie de la V1.** Celui du § 3.8 : étages 1 à 4 verts en CI à chaque commit ; étages 5 à 7 verts en exécution nocturne (oracle de règles, postflop HU contre TexasSolver, jam/fold HU contre HoldemResources) ; toute solution « exact » sous son seuil (≤ 0,3 % du pot pour la couche flop, ≤ 0,1–0,2 % pour turns et rivers) ; panier de 10 spots sans régression. **[PROPOSITION]** S'y ajoutent les cibles de saisie du § 6.1.7 (20 mains chronométrées) et une session réelle saisie, analysée puis résumée en bilan.

### 7.2 V2 : entraînement, bot, profils et premiers pas à 3 joueurs

| Lot | Contenu (jours) | Effort | Dépend de | Calcul associé |
|---|---|---|---|---|
| 2.1 Quiz et exploration | Quiz (3–4) ; exploration libre (4–6) | 7–10 | 1.3 | — |
| 2.2 Bot GTO | Lecture de bibliothèque, traduction aléatoire, niveaux (6–10) ; écran de jeu (3–5) | 9–15 | 1.3 | — |
| 2.3 Profils | Curseurs et meilleure réponse en une passe (6–10) | 6–10 | 2.2 ; EV par action stockées | — |
| 2.4 Volume HU | Scripts GCP : VM Spot, alertes, suppression (2–3) | 2–3 | Décision du § 9 ; file pleine | Essai GCP : tapis courts complets, 654 h de référence, 30 jours d'une VM Spot, 42 $ de crédit (palier compté seul, § 5.1) ; solves de plus de ~10 Go reportés de la V1 |
| 2.5 Préflop à 3 | Table d'équités à 3 et jam/fold à 3 (5–8) ; tests à 3 (3–5) ; arbres préflop complets à 3 ◆ (10–20) | 8–13, soit 18–33 avec ◆ | Noyau CFR de 1.2, écrit par « sièges » (§ 3.9) | Table : 1–2 jours de CPU ; un triplet mesuré, puis 51 triplets à 30–1 000 heures-cœur chacun |
| 2.6 Postflop à 3 | Tapis préflop face à deux joueurs, river et turn à 3 avec side pots (10–15) ; puis flop exact à petit SPR (5–10) | 15–25 | 2.5 ; run R5 | 500 flops, ≈ 125 h de M2 |
| Options | Solveur WASM (5–8) ; conversion de notes par LLM (2–3) ; reformulation par LLM (2–3) ; essai GTOpen (1–2) | 10–16 | Décisions du § 9 | — |

Les lots 2.1 à 2.4 ne dépendent que de la V1 et se font dans l'ordre voulu ; 2.5 précède 2.6, qui a besoin des ranges d'entrée à 3. Le lot 2.5 lance le premier lot de **51 triplets** après la mesure d'un seul ; la grille cible de **210 triplets** attend la V3, et la densification à 651 triplets reste hors plan (§ 4.2, § 5.1). Les profils d'adversaires arrivent en V2, par transformation des tables de la bibliothèque (§ 3.7.3) : la demande les dit secondaires.

**Critère de sortie de la V2.** Étage 8 du § 3.8 (cible à 7,5 / 7,5 / 7,5 bb reproduite, ε par joueur affiché) ; auto-jeu du bot cohérent avec les valeurs racine (§ 3.7.6) ; P90 de l'erreur du badge sous la moitié de l'écart entre deux notes (§ 3.5) ; toutes les ressources GCP supprimées avant J+90.

### 7.3 V3 : flop profond à 3 joueurs et exploitation robuste

| Lot | Contenu (jours) | Effort | Dépend de | Calcul associé |
|---|---|---|---|---|
| 3.1 Flop à 3 profond | MCCFR + buckets hors ligne, badge « méthode simplifiée » (20–30) | 20–30 | 2.6 ; compteur « flop vu à 3 » | 300 solves, 600–1 200 h de machine : 35–70 $ de VM Spot ou 75–150 jours d'Oracle |
| 3.2 Exploitation et mesure | Réponse robuste, estimation bayésienne des curseurs, LBR, AIVAT (8–15) | 8–15 | 2.2, 2.3 | — |
| 3.3 Bibliothèque étendue | Palier complet si l'erreur de mapping mesurée le justifie ; 210 triplets | Calcul seul | Mesures de la V1 et de la V2 | ≈ 935 h de référence ; 6 300 à 210 000 heures-cœur pour les triplets |

Restent sans chiffrage : les profils par re-solve verrouillé (§ 3.7.3), GTOpen comme backend du PC (§ 5.5) et la résolution à profondeur limitée (§ 2.1). **Critère de sortie de la V3** : ε par joueur mesuré dans l'abstraction et affiché ; simulation confirmant que la réponse exploitante gagne l'EV annoncée (§ 3.7.6).

### 7.4 Dépendances

```mermaid
flowchart LR
  A["1.1 Tapis courts"] --> B["1.2 Préflop HU complet"]
  B --> C["1.3 Postflop HU analysé"]
  C --> D["1.4 Bilan, explications"]
  C --> E["2.1 Quiz, exploration"]
  C --> F["2.2 Bot GTO"]
  F --> G["2.3 Profils"]
  C --> H["2.4 Essai GCP"]
  B --> I["2.5 Préflop à 3"]
  I --> J["2.6 River, turn, flop court à 3"]
  J --> K["3.1 Flop à 3 profond"]
  G --> L["3.2 Réponse robuste"]
  H --> M["3.3 Palier complet, 210 triplets"]
  I --> M
```

---

## 8. Risques et inconnues

**Les dangers du projet sont des inconnues de mesure plus que des impossibilités : presque tous se réduisent par un test court, à faire avant d'engager du calcul ou du développement.** Le tableau les classe par gravité décroissante. Les six premiers peuvent déplacer la roadmap ou fausser les notes ; les suivants coûtent du temps ou du confort.

| # | Risque ou inconnue | Pourquoi c'est sérieux | Piste de réduction | Traité au |
|---|---|---|---|---|
| 1 | **Temps des arbres préflop complets inconnu** | Aucun temps publié en HU ; à 3, 30 à 1 000 heures-cœur par triplet **[estimation]**. Or le préflop HU conditionne toute la bibliothèque de flops | Prototype R4 dès le début ; mesurer un triplet, commencer à 51 ; jam/fold exact en réponse immédiate | § 4.1, § 4.2, § 5.1 |
| 2 | **Tous les temps et RAM par machine sont extrapolés** | Un seul benchmark public en postflop HU, à ×2 près au mieux ; à 3, ×2 à ×3 sur la RAM et ×3 sur les temps ; CPU du PC non précisé | Runs R1 à R3 avant toute campagne, R5 avant le postflop à 3 | § 4.1 |
| 3 | **Erreurs d'approximation jamais mesurées** : flop le plus proche, profondeur interpolée, mise traduite | Aucune mesure publique ; une note fausse affichée avec assurance ruine la confiance dans l'outil | 20 à 30 flops hors sous-ensemble ; calibration sur 300 à 1 000 situations ; `approx_audit` ; note provisoire et hors bilan sur un flop voisin ou une approximation grossière, jusqu'à la re-résolution exacte | § 3.5, § 3.6.4, § 3.6.5, § 4.2, § 4.3 |
| 4 | **Trois joueurs sans garantie** | Convergence, sélection et sécurité de l'équilibre tombent ; une seule cible de validation publiée ; fréquence des vrais flops à 3 inconnue | ε par siège, graines fixées, badge permanent, seuils élargis, HU exact dès qu'un joueur se couche ; compteur « flop vu à 3 » | § 2.2, § 3.8, § 4.4 |
| 5 | **Quota de vCPU de l'essai GCP non confirmé** | Le plan de volume (tapis courts complets en 30 jours d'une VM) en dépend ; l'horloge de 90 jours démarre à l'inscription | File pleine avant l'ouverture ; quotas lus au jour 1 ; repli sur le M2 (57 nuits), Oracle, Azure for Students | § 5.3, § 5.4 |
| 6 | **Charge de développement** | 105 à 166 jours **[estimation]** pour la seule V1, dont 20 à 32 pour des composants que les notes ne chiffrent pas ; un développeur seul | Jalon 1.1 utilisable seul ; options repoussées en V2 ; fourchettes révisées au premier prototype | § 7 |
| 7 | **Facturation cloud involontaire** | OVHcloud bascule seul en payant ; Oracle en Pay As You Go facture tout dépassement ; une VM arrêtée facture encore ses disques | Comptes gratuits seulement ; alertes à 50 et 90 % ; supprimer, pas arrêter ; un essai à la fois | § 5.3, § 5.4 |
| 8 | **Moteur de base figé depuis le 1er octobre 2023** | `bincode` en version candidate, allocateur réservé à Rust nightly ; reprise d'un solve non démontrée ; convention d'exploitabilité non documentée | Copie à un commit fixe, format maison, lecture du code, exploitabilité croisée avec TexasSolver | § 2.3, § 3.3, § 3.8 |
| 9 | **Barème de notes et seuils de preuve non testés** | Un barème mal réglé produit de fausses erreurs et de fausses fuites | EV de toutes les actions stockées pour rebarémer sans re-résoudre ; seuils réglables | § 3.6.5, § 3.6.7 |
| 10 | **Temps de saisie non mesurés** | La saisie est critique ; 12–20 s jusqu'à la river sont des prédictions de modèle ; AZERTY non testé | Test chronométré sur 20 mains dès le jalon 1.1 | § 6.1.7 |
| 11 | **Lignes de fréquence nulle** (limp, donk bet, min-click) | Très fréquentes entre amis ; sous Nash, elles n'ont pas de range | Actions « récréatives » dans les arbres, lissage, re-résolution, statut « pas de référence GTO » | § 3.6.3 |
| 12 | **Bibliothèque périmée si le préflop change** | Chaque solve de flop dépend des ranges préflop | Préflop HU figé avant la campagne ; hash des ranges dans chaque fichier | § 5.1, § 5.2 |
| 13 | **Marges du VPS non mesurées** | Plafonds mémoire sans mesure ; port 443 partagé avec le site perso non vérifié ; taille des fichiers et taux de zstd jamais mesurés : la couche flop du palier complet pèse 5,0 Go dans l'estimation centrale, 13,6 Go au scénario haut | Port 443 testé en premier ; limites dures ; run R3 ; taille et taux zstd mesurés sur les 100 premiers solves ; plafond de bibliothèque de 20 Go | § 3.4, § 5.2 |
| 14 | **Ouvriers intermittents** | Sans machine en ligne, un flop hors bibliothèque reste « en attente » ; capacité Oracle aléatoire, suspensions rapportées | Palier « tapis courts » lisible sur le VPS ; baux et remise en file ; jamais de copie unique | § 3.3, § 5.3, § 6.3 |
| 15 | **Briques jeunes ou non validées** | SvelteKit 3 stable depuis octobre 2026 ; GTOpen auto-déclaré ; listes de flops de PioSOLVER peut-être inaccessibles sans licence ; profils par curseurs non validés | Versions figées, repli sur React ; critères d'abandon de l'essai GTOpen | § 3.2, § 3.7.3, § 4.3, § 5.5 |

**Trois inconnues resteront ouvertes quoi qu'on mesure.** Aucune source ne chiffre l'écart entre chipEV et probabilité de victoire à 3 en winner-take-all (§ 4.2). L'exploitabilité affichée vaut dans l'arbre abstrait, à tailles de mise fixées (§ 3.8). Une petite exploitabilité à 3 joueurs ne restaure ni l'unicité ni la sécurité de l'équilibre (§ 4.4) : l'outil doit le dire à l'écran.

**Ordre de traitement [PROPOSITION].** D'abord les tests presque gratuits : port 443, run R1, test de saisie. Ensuite R4, qui chiffre le risque n° 1. Enfin, avant toute ouverture de compte d'essai, R2 et la mesure de l'erreur de mapping, qui fixent le palier de bibliothèque à viser.

---

## 9. Décisions à trancher par l'utilisateur

**Douze décisions relèvent de l'utilisateur : elles engagent sa carte bancaire, ses données, son temps de saisie ou le périmètre de l'outil.** Le développeur tranche le reste. Les deux premières se décident avant le jalon 1.1, les autres au moment du lot concerné (§ 7).

| # | Décision | Options | Recommandation | Si l'on ne tranche pas |
|---|---|---|---|---|
| 1 | **Design de saisie** (§ 6.1) | Ligne de saisie ; assistant pas à pas ; phrase libre par LLM | Ligne de saisie, habillée du bandeau-guide | Défaut : ligne de saisie, premier écran construit |
| 2 | **Svelte ou React** (§ 3.2) | Svelte 5 + SvelteKit 3, versions figées ; React 19 + Vite 8 | Svelte, sauf habitude de React | Défaut : Svelte |
| 3 | **Seuils du barème** (§ 3.6.5) | 2,5 % et 10 % du pot, 2 bb, garde-fou de fréquence à 5 % ; autres valeurs | Les adopter en v0, réglables, puis calibrer | Sans effet durable : l'EV de chaque action est stockée |
| 4 | **Sessions complètes ou mains marquantes seulement** (§ 3.6.7, § 6.5) | Mains marquantes seules ; sessions complètes en plus | Saisir aussi des sessions complètes, avec la saisie éclair préflop | Aucune statistique de fréquence : le bilan se réduit à l'EV perdue par catégorie |
| 5 | **Palier de bibliothèque et précision** (§ 5.1) | Minimal, standard, tapis courts, complet ; 0,3 % ou 0,5 % du pot | V1 : minimal puis standard, sans compte d'essai ; V2 : tapis courts complets ; 0,3 % | Au palier standard, la plupart des flops saisis attendent un ouvrier, avec une note provisoire |
| 6 | **Ouvrir l'essai GCP**, carte bancaire requise (§ 5.4) | Oui ; non | Oui, mais seulement quand la file contient plusieurs semaines de jobs validés | Tapis courts complets en 57 nuits de M2 au lieu de 30 jours d'une VM ; au-delà de ~10 Go, arbre plus maigre ou PC sans marge |
| 7 | **Repli payant** si le gratuit ne suffit pas (§ 5.4) | 0 € strict ; ~110 $ pour le palier complet HU | Non par défaut ; à revoir après la mesure de l'erreur de mapping | Défaut : 0 €, palier complet hors plan |
| 8 | **Périmètre à 3 joueurs** (§ 4.2, § 4.4, § 5.1) | 51, 210 ou 651 triplets ; flop profond en V2 ou en V3 | 51 triplets après mesure d'un seul, puis 210 ; flop profond en V3, selon le compteur « flop vu à 3 » | Risque d'engager 6 300 à 210 000 heures-cœur **[estimation]** à l'aveugle |
| 9 | **LLM par API** : conversion de notes, reformulation (§ 6.1.6, § 6.4) | Désactivé ; activé : des données partent chez un tiers | Désactivé par défaut, option V2 ; templates en V1 | Défaut : désactivé |
| 10 | **Solveur WASM dans le navigateur** (§ 3.2) | Désactivé ; activé par appareil | Désactivé, option V2 ; jamais sur la machine où l'on joue en ligne | Défaut : désactivé, le VPS résout rivers et turns |
| 11 | **Accès d'amis à l'application** (§ 2.3) | Usage solo ; amis invités sur le tailnet | Solo d'abord ; si des amis l'utilisent, leur offrir le code source de la version qui tourne, comme l'exige l'AGPL ; dépôt privé | Usage solo : aucune obligation pratique |
| 12 | **Essai GTOpen sur la RTX 2080** (§ 5.5) | 1 à 2 jours après le run R1 ; ne rien faire | Facultatif : seulement si le PC est disponible, avec les critères d'abandon | Le plan de calcul ne change pas |

**Deux décisions ont un calendrier.** L'horloge de l'essai GCP (90 jours) démarre à l'inscription, d'où la condition de file pleine. L'essai gratuit de HRC, utile à la validation à 3 joueurs, n'est pas rejouable (§ 3.8) : il se planifie au début du lot 2.5.

---

## 10. Sources

Chaque source est listée une fois, sous la première section qui la cite ; le lien figure aussi en ligne à l'endroit de l'affirmation. Les neuf notes de recherche (`research_notes/Cadrage solveur poker personnel/01_…` à `09_…`) donnent pour chaque source la citation exacte, la date de consultation (30 novembre 2026) et son statut (page ouverte, « non revérifié », « via extrait de recherche »). Les scripts de vérification et de dimensionnement sont dans `scripts_verification/` du même dossier. Total : 205 sources distinctes.

### Sources citées d'abord en section 2 — État de l'art

- [arXiv 1407.5042](https://arxiv.org/pdf/1407.5042) — arxiv.org/pdf/1407.5042
- [arXiv 1809.04040](https://ar5iv.labs.arxiv.org/html/1809.04040) — ar5iv.labs.arxiv.org/html/1809.04040
- [README](https://github.com/b-inary/postflop-solver#implementation-details) — github.com/b-inary/postflop-solver
- [arXiv 2007.14358](https://ar5iv.labs.arxiv.org/html/2007.14358) — ar5iv.labs.arxiv.org/html/2007.14358
- [arXiv 2404.13891](https://arxiv.org/html/2404.13891v1) — arxiv.org/html/2404.13891v1
- [ICLR 2024](https://proceedings.iclr.cc/paper_files/paper/2024/hash/a89331e2ecbbd9d9618bc94717a91155-Abstract-Conference.html) — proceedings.iclr.cc/paper_files/paper
- [arXiv 2404.09097v2](https://arxiv.org/html/2404.09097v2) — arxiv.org/html/2404.09097v2
- [CMU News](https://www.cmu.edu/news/stories/archives/2019/july/cmu-facebook-ai-beats-poker-pros.html) — cmu.edu/news/stories
- [AAAI 2014](https://ojs.aaai.org/index.php/AAAI/article/view/8816) — ojs.aaai.org/index.php/AAAI
- [blog HRC v3](https://www.holdemresources.net/blog/2023-hrc-v3-release/) — holdemresources.net/blog/2023-hrc-v3-release
- [arXiv 1805.08195](https://ar5iv.labs.arxiv.org/html/1805.08195) — ar5iv.labs.arxiv.org/html/1805.08195
- [arXiv 1701.01724](https://ar5iv.labs.arxiv.org/html/1701.01724) — ar5iv.labs.arxiv.org/html/1701.01724
- [arXiv 2007.13544](https://ar5iv.labs.arxiv.org/html/2007.13544) — ar5iv.labs.arxiv.org/html/2007.13544
- [arXiv 1811.00164](https://ar5iv.labs.arxiv.org/html/1811.00164) — ar5iv.labs.arxiv.org/html/1811.00164
- [arXiv 2502.08938](https://arxiv.org/abs/2502.08938) — arxiv.org/abs/2502.08938
- [arXiv 2509.22387](https://arxiv.org/pdf/2509.22387) — arxiv.org/pdf/2509.22387
- [arXiv 2603.23660](https://arxiv.org/abs/2603.23660) — arxiv.org/abs/2603.23660
- [Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/) — blog.gtowizard.com/gto-wizard-ai-benchmarks
- [QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/) — blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto
- [IJCAI 2013](https://ijcai.org/proceedings/2013/29) — ijcai.org/proceedings/2013
- [arXiv 1510.08578](https://arxiv.org/pdf/1510.08578) — arxiv.org/pdf/1510.08578
- [Abou Risk & Szafron, AAMAS 2010](https://webdocs.cs.ualberta.ca/~duane/publications/abstracts/2010aamas.shtml) — webdocs.cs.ualberta.ca/~duane/publications
- [GTO Wizard, Quirks of Nash Equilibrium in Multiway](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/) — blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway
- [Meta AI, Pluribus](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/) — ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker
- [arXiv 2310.11518](https://arxiv.org/html/2310.11518v3) — arxiv.org/html/2310.11518v3
- [arXiv 1305.0034](https://arxiv.org/abs/1305.0034) — arxiv.org/abs/1305.0034
- [3-way Benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/) — blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks
- [Custom Multiway Solving](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/) — blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving
- [docs PioSOLVER](https://piosolver.com/docs/viewer/numbers_in_piosolver/) — piosolver.com/docs/viewer
- [Deuces Cracked](https://www.deucescracked.com/poker/strategy/solver-fundamentals) — deucescracked.com/poker/strategy
- [b-inary/postflop-solver](https://github.com/b-inary/postflop-solver) — github.com/b-inary/postflop-solver
- [issue #46](https://github.com/b-inary/postflop-solver/issues/46) — github.com/b-inary/postflop-solver
- [bupticybee/TexasSolver](https://github.com/bupticybee/TexasSolver) — github.com/bupticybee/TexasSolver
- [MatthewPDingle/GTOpen](https://github.com/MatthewPDingle/GTOpen) — github.com/MatthewPDingle/GTOpen
- [noambrown/poker_solver](https://github.com/noambrown/poker_solver) — github.com/noambrown/poker_solver
- [JoakimMich/opensolver](https://github.com/JoakimMich/opensolver) — github.com/JoakimMich/opensolver
- [ucsandman/postflop](https://github.com/ucsandman/postflop) — github.com/ucsandman/postflop
- [krukah/robopoker](https://github.com/krukah/robopoker) — github.com/krukah/robopoker
- [ericgjackson/slumbot2019](https://github.com/ericgjackson/slumbot2019) — github.com/ericgjackson/slumbot2019
- [OpenSpiel](https://github.com/google-deepmind/open_spiel/blob/master/docs/games.md) — github.com/google-deepmind/open_spiel
- [PokerRL](https://github.com/EricSteinberger/PokerRL) — github.com/EricSteinberger/PokerRL
- [RLCard](https://github.com/datamllab/rlcard) — github.com/datamllab/rlcard
- [b-inary/holdem-hand-evaluator](https://github.com/b-inary/holdem-hand-evaluator) — github.com/b-inary/holdem-hand-evaluator
- [elliottneilclark/rs-poker](https://github.com/elliottneilclark/rs-poker) — github.com/elliottneilclark/rs-poker
- [uoftcprg/pokerkit](https://github.com/uoftcprg/pokerkit) — github.com/uoftcprg/pokerkit
- [PHH](https://github.com/uoftcprg/phh-std) — github.com/uoftcprg/phh-std
- [README de wasm-postflop](https://github.com/b-inary/wasm-postflop#comparison) — github.com/b-inary/wasm-postflop
- [kfg021](https://github.com/kfg021/Postflop-Poker-Solver#performance) — github.com/kfg021/Postflop-Poker-Solver
- [README](https://github.com/MatthewPDingle/GTOpen#accuracy-and-limits) — github.com/MatthewPDingle/GTOpen
- [texte de l'AGPL-3.0](https://www.gnu.org/licenses/agpl-3.0.txt) — gnu.org/licenses/agpl-3.0.txt
- [WASM Postflop](https://wasm-postflop.pages.dev/) — wasm-postflop.pages.dev
- [MonkerSolver](https://monkerware.com/solver.html) — monkerware.com/solver.html
- [Simple Postflop](https://simplepoker.com/en/Solutions/Simple_Postflop) — simplepoker.com/en/Solutions
- [Jesolver](https://jeskola.net/jesolver_beta/) — jeskola.net/jesolver_beta
- [HoldemResources](https://www.holdemresources.net/) — holdemresources.net
- [HRC](https://www.holdemresources.net/hrc/pricing) — holdemresources.net/hrc/pricing

### Sources citées d'abord en section 3 — Architecture, analyse, bots, validation

- [guide](https://tailscale.com/docs/solutions/host-private-server-docker) — tailscale.com/docs/solutions
- [InfoQ](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/) — infoq.com/news/2026
- [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm) — docs.oracle.com/en-us/iaas
- [Phoronix](https://phoronix.com/news/Rust-1.100-Released) — phoronix.com/news/Rust-1.100-Released
- [PyO3](https://pyo3.rs/main/changelog) — pyo3.rs/main/changelog
- [miroir PyPI](https://simple-repository.app.cern.ch/project/maturin) — simple-repository.app.cern.ch/project/maturin
- [PyPI](https://pypi.org/project/pokerkit/) — pypi.org/project/pokerkit
- [axum](https://docs.rs/crate/axum/latest) — docs.rs/crate/axum
- [sqlx](https://github.com/launchbadge/sqlx/discussions/4271) — github.com/launchbadge/sqlx
- [Netlify](https://www.netlify.com/changelog/2026-10-01-sveltekit-3/) — netlify.com/changelog/2026-10-01-sveltekit-3
- [AlternativeTo](https://alternativeto.net/news/2026/11/solid-2-0-reaches-stable-after-five-years-rebuilding-async-into-its-reactive-core/) — alternativeto.net/news/2026
- [ts-rs](https://docs.rs/crate/ts-rs/latest) — docs.rs/crate/ts-rs
- [releases](https://github.com/benbjohnson/litestream/releases) — github.com/benbjohnson/litestream
- [README](https://github.com/b-inary/wasm-postflop) — github.com/b-inary/wasm-postflop
- [wasm-bindgen-rayon](https://github.com/RReverser/wasm-bindgen-rayon) — github.com/RReverser/wasm-bindgen-rayon
- [web.dev](https://web.dev/articles/webassembly-threads) — web.dev/articles/webassembly-threads
- [caniuse](https://caniuse.com/wf-wasm-memory64) — caniuse.com/wf-wasm-memory64
- [sqlite.org](https://www.sqlite.org/intern-v-extern-blob.html) — sqlite.org/intern-v-extern-blob.html
- [file_io.rs](https://github.com/b-inary/postflop-solver/blob/main/examples/file_io.rs) — github.com/b-inary/postflop-solver
- [guide tiers](https://railway.com/deploy/hatchet-lite) — railway.com/deploy/hatchet-lite
- [Tailscale Serve](https://tailscale.com/kb/1312/serve) — tailscale.com/kb/1312
- [ports](https://docs.docker.com/engine/network/port-publishing/) — docs.docker.com/engine/network
- [pare-feu](https://docs.docker.com/engine/network/packet-filtering-firewalls/) — docs.docker.com/engine/network
- [Tailscale](https://tailscale.com/kb/1153/enabling-https) — tailscale.com/kb/1153
- [Tailscale](https://tailscale.com/blog/wake-on-lan-tailscale-upsnap) — tailscale.com/blog/wake-on-lan-tailscale-upsnap
- [ss64](https://ss64.com/mac/caffeinate.html) — ss64.com/mac/caffeinate.html
- [tarifs](https://tailscale.com/pricing) — tailscale.com/pricing
- [Docker](https://docs.docker.com/engine/containers/resource_constraints/) — docs.docker.com/engine/containers
- [PostFlopGame](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html) — b-inary.github.io/postflop_solver/postflop_solver
- [engineered.at](https://engineered.at/articles/default-musl-allocator-considered-harmful-to-performance) — engineered.at/articles/default-musl-allocator-considered-harmful-to-performance
- [GitHub](https://docs.github.com/en/billing/concepts/product-billing/github-actions) — docs.github.com/en/billing
- [comparatif](https://merginit.com/blog/17062026-free-object-storage-comparison) — merginit.com/blog/17062026-free-object-storage-comparison
- [B2](https://upstash.com/blog/backblaze-b2-pricing-explained-2026) — upstash.com/blog/backblaze-b2-pricing-explained-2026
- [Oracle](https://docs.oracle.com/en-us/iaas/Content/FreeTier/resourceref.htm) — docs.oracle.com/en-us/iaas
- [Fly.io](https://fly.io/blog/litestream-v050-is-here/) — fly.io/blog/litestream-v050-is-here
- [MDN](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events) — developer.mozilla.org/en-US/docs
- [Upswing](https://upswingpoker.com/3-cash-game-exploits-regs-backed-by-data/) — upswingpoker.com/3-cash-game-exploits-regs-backed-by-data
- [DeepStack](https://arxiv.org/abs/1701.01724) — arxiv.org/abs/1701.01724
- [Libratus](https://arxiv.org/abs/1705.02955) — arxiv.org/abs/1705.02955
- [Analyzer GTO Wizard](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/) — help.gtowizard.com/how-to-use-the-hand-history-analyzer
- [Ganzfried & Sandholm](https://www.ijcai.org/Proceedings/13/Papers/028.pdf) — ijcai.org/Proceedings/13
- [Ganzfried](https://arxiv.org/abs/1510.08578) — arxiv.org/abs/1510.08578
- [aide](https://help.gtowizard.com/measure-performance/) — help.gtowizard.com/measure-performance
- [manuel](https://pokersnowie.com/help/options.html) — pokersnowie.com/help/options.html
- [code](https://github.com/lichess-org/lila/blob/master/modules/tree/src/main/Advice.scala) — github.com/lichess-org/lila
- [support](https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-and-etc) — support.chess.com/en/articles
- [GTO Wizard](https://blog.gtowizard.com/how-solvers-work/) — blog.gtowizard.com/how-solvers-work
- [HH Analyzer 2.0](https://blog.gtowizard.com/redefining-precision-introducing-hh-analyzer-2-0-and-much-more/) — blog.gtowizard.com/redefining-precision-introducing-hh-analyzer-2-0-and-much-more
- [loi de Poisson-binomiale](https://en.wikipedia.org/wiki/Poisson_binomial_distribution) — en.wikipedia.org/wiki/Poisson_binomial_distribution
- [Benjamini–Hochberg](https://en.wikipedia.org/wiki/False_discovery_rate) — en.wikipedia.org/wiki/False_discovery_rate
- [Lisý & Bowling](https://arxiv.org/abs/1612.07547) — arxiv.org/abs/1612.07547
- [blog APT](https://www.pokertraining.com/poker/blog/gto-style-mtt-bots-arrive-at-apt/) — pokertraining.com/poker/blog
- [aide Trainer](https://help.gtowizard.com/how-to-use-the-trainer/) — help.gtowizard.com/how-to-use-the-trainer
- [Profiles Explained](https://blog.gtowizard.com/profiles_explained_modeling_exploitable_opponents/) — blog.gtowizard.com/profiles_explained_modeling_exploitable_opponents
- [Johanson & Bowling](https://proceedings.mlr.press/v5/johanson09a.html) — proceedings.mlr.press/v5/johanson09a.html
- [Johanson et al.](https://poker.cs.ualberta.ca/publications/NIPS07-rnash.pdf) — poker.cs.ualberta.ca/publications/NIPS07-rnash.pdf
- [formule](https://en.wikipedia.org/wiki/Binomial_proportion_confidence_interval) — en.wikipedia.org/wiki/Binomial_proportion_confidence_interval
- [Ganzfried & Sandholm](https://www.cs.cmu.edu/~sandholm/opponentModeling.aamas11.pdf) — cs.cmu.edu/~sandholm/opponentModeling.aamas11.pdf
- [Slumbot](https://www.slumbot.com/sample_api.py) — slumbot.com/sample_api.py
- [Burch et al.](https://arxiv.org/abs/1612.06915) — arxiv.org/abs/1612.06915
- [Wikipedia](https://en.wikipedia.org/wiki/Poker_probability) — en.wikipedia.org/wiki/Poker_probability
- [Wikipedia](https://en.wikipedia.org/wiki/Kuhn_poker) — en.wikipedia.org/wiki/Kuhn_poker
- [Lanctot et al.](https://arxiv.org/pdf/1711.00832) — arxiv.org/pdf/1711.00832
- [HoldemResources](https://www.holdemresources.net/hune) — holdemresources.net/hune
- [AAMAS 2008](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf) — aamas.csc.liv.ac.uk/Proceedings/aamas08
- [GTO Wizard](https://blog.gtowizard.com/isolating_limpers_in_short_stack_hu/) — blog.gtowizard.com/isolating_limpers_in_short_stack_hu
- [théorème du minimax](https://en.wikipedia.org/wiki/Minimax_theorem) — en.wikipedia.org/wiki/Minimax_theorem
- [Rudolph et al.](https://arxiv.org/html/2502.08938v3) — arxiv.org/html/2502.08938v3
- [Szafron et al.](https://poker.cs.ualberta.ca/publications/AAMAS13-3pkuhn.pdf) — poker.cs.ualberta.ca/publications/AAMAS13-3pkuhn.pdf
- [PokerStrategy](https://www.pokerstrategy.com/poker-software-tools/holdem-resources-calculator/) — pokerstrategy.com/poker-software-tools/holdem-resources-calculator
- [PokerNews](https://www.pokernews.com/poker-tools/gto-wizard/plans-and-pricing.htm) — pokernews.com/poker-tools/gto-wizard

### Sources citées d'abord en section 4 — Compromis chiffrés

- [PokerTrainer PR #9](https://github.com/poshakpathak/PokerTrainer/pull/9) — github.com/poshakpathak/PokerTrainer
- [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87) — github.com/rebrag/HoldemTools
- [nanoreview](https://nanoreview.net/en/cpu-compare/apple-m2-vs-amd-ryzen-7-3700x) — nanoreview.net/en/cpu-compare
- [cpu-monkey](https://www.cpu-monkey.com/en/compare_cpu-amd_ryzen_7_3700x-vs-apple_m2) — cpu-monkey.com/en/compare_cpu-amd_ryzen_7_3700x-vs-apple_m2
- [VPSBenchmarks](https://vpsbenchmarks.com/yabs/oracle_cloud-4c-23gb-aa67ad) — vpsbenchmarks.com/yabs/oracle_cloud-4c-23gb-aa67ad
- [Geekbench Altra](https://browser.geekbench.com/v6/cpu/18441706) — browser.geekbench.com/v6/cpu
- [EPYC 7763 KVM](https://browser.geekbench.com/v6/cpu/15667944) — browser.geekbench.com/v6/cpu
- [Google quotas](https://docs.cloud.google.com/docs/quotas/overview) — docs.cloud.google.com/docs/quotas
- [exact.txt](https://raw.githubusercontent.com/girving/poker/master/exact.txt) — raw.githubusercontent.com/girving/poker
- [GTO Wizard](https://blog.gtowizard.com/introducing-multiway-preflop-solving/) — blog.gtowizard.com/introducing-multiway-preflop-solving
- [Wikipedia, ICM](https://en.wikipedia.org/wiki/Independent_Chip_Model) — en.wikipedia.org/wiki/Independent_Chip_Model
- [GTO Wizard, Status](https://blog.gtowizard.com/status-and-info-about-our-solutions/) — blog.gtowizard.com/status-and-info-about-our-solutions
- [New Spins solutions](https://blog.gtowizard.com/new-spins-solutions-study-plans-and-ev-comparison/) — blog.gtowizard.com/new-spins-solutions-study-plans-and-ev-comparison
- [HRC](https://www.holdemresources.net/docs/tree-config/) — holdemresources.net/docs/tree-config
- [2+2](https://forumserver.twoplustwo.com/15/poker-theory-amp-gto/piosolver-preflop-solving-1809016/) — forumserver.twoplustwo.com/15/poker-theory-amp-gto
- [arXiv 1805.08195](https://arxiv.org/abs/1805.08195) — arxiv.org/abs/1805.08195
- [PioSOLVER, Flop Subsets](https://piosolver.com/blog/2015-11-05-flop-subsets/) — piosolver.com/blog/2015-11-05-flop-subsets
- [Do Multiple Sizes Matter?](https://blog.gtowizard.com/do-multiple-sizes-matter/) — blog.gtowizard.com/do-multiple-sizes-matter
- [Dynamic Sizing Benchmarks](https://blog.gtowizard.com/dynamic-sizing-benchmarks/) — blog.gtowizard.com/dynamic-sizing-benchmarks
- [PioSOLVER, Technical details](https://piosolver.com/docs/technical_details/) — piosolver.com/docs/technical_details
- [PioSOLVER 3.12](https://piosolver.com/blog/2026-10-28-piosolver-3.12/) — piosolver.com/blog/2026-10-28-piosolver-3.12
- [Monkey in the Middle](https://blog.gtowizard.com/monkey-in-the-middle-3-way-pot-heuristics/) — blog.gtowizard.com/monkey-in-the-middle-3-way-pot-heuristics
- [GTO Preflop](https://gtopreflop.com/posts/best-spin-and-go-tools) — gtopreflop.com/posts/best-spin-and-go-tools
- [GTO Gecko](https://gtogecko.com/blog/spin-and-go-strategy) — gtogecko.com/blog/spin-and-go-strategy

### Sources citées d'abord en section 5 — Pré-calcul et calcul gratuit

- [gcloud-compute.com](https://gcloud-compute.com/t2d-standard-8.html) — gcloud-compute.com/t2d-standard-8.html
- [Zstandard](https://meta.github.io/zstd/) — meta.github.io/zstd
- [R2](https://developers.cloudflare.com/r2/pricing) — developers.cloudflare.com/r2/pricing
- [Google](https://docs.cloud.google.com/free/docs/free-cloud-features) — docs.cloud.google.com/free/docs
- [Oracle](https://www.oracle.com/cloud/free/) — oracle.com/cloud/free
- [conditions](https://azure.microsoft.com/en-us/offers/ms-azr-0044p/) — azure.microsoft.com/en-us/offers
- [Azure](https://azure.microsoft.com/en-us/free/students) — azure.microsoft.com/en-us/free
- [communauté](https://techcommunity.microsoft.com/discussions/microsoft-learn-for-educators/sku-quota-and-policy-restrictions-on-azure-for-students-and-free-subscriptions/4525160) — techcommunity.microsoft.com/discussions/microsoft-learn-for-educators
- [AWS](https://aws.amazon.com/free/) — aws.amazon.com/free
- [EC2](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/ec2-free-tier-usage.html) — docs.aws.amazon.com/AWSEC2/latest
- [Modal](https://modal.com/pricing) — modal.com/pricing
- [Packt](https://packtpub.com/en-at/product/the-kaggle-book-9781801817479/chapter/working-and-learning-with-kaggle-notebooks-4/section/working-and-learning-with-kaggle-notebooks-4) — packtpub.com/en-at/product
- [Medium](https://medium.com/@fareedkhandev/kaggles-new-29gb-ram-gpus-the-power-you-need-absolutely-free-b458c3c501ba) — medium.com/@fareedkhandev/kaggles-new-29gb-ram-gpus-the-power-you-need-absolutely-free-b458c3c501ba
- [Pack](https://education.github.com/pack?tag=Cloud) — education.github.com/pack
- [GitHub](https://docs.github.com/en/billing/concepts/product-billing/github-codespaces) — docs.github.com/en/billing
- [hostscore](https://hostscore.net/review/kamatera-free-vps-trial/) — hostscore.net/review/kamatera-free-vps-trial
- [Findstack](https://findstack.com/resources/digitalocean-free-credit) — findstack.com/resources/digitalocean-free-credit
- [Akamai](https://www.akamai.com/lp/free-credit-100) — akamai.com/lp/free-credit-100
- [OVHcloud](https://www.ovhcloud.com/fr/public-cloud/free-trial/) — ovhcloud.com/fr/public-cloud
- [runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) — docs.github.com/en/actions
- [limites](https://docs.github.com/en/actions/reference/limits) — docs.github.com/en/actions
- [conditions](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features) — docs.github.com/en/site-policy
- [FAQ](https://research.google.com/colaboratory/faq.html) — research.google.com/colaboratory/faq.html
- [HF](https://huggingface.co/docs/hub/spaces-overview) — huggingface.co/docs/hub
- [AWS](https://docs.aws.amazon.com/sagemaker/latest/dg/studio-lab-availability-change.html) — docs.aws.amazon.com/sagemaker/latest
- [GENCI](https://genci.fr/sites/default/files/brique/fichier/09-2023/Modalitesdacces_1.pdf) — genci.fr/sites/default
- [Grid'5000](https://grid5000.fr/w/Grid5000:UsagePolicy) — grid5000.fr/w/Grid5000:UsagePolicy
- [forum Oracle](https://forums.oracle.com/ords/apexds/post/always-free-tier-account-suspended-without-clear-reason-3380) — forums.oracle.com/ords/apexds
- [arXiv 2408.14778](https://arxiv.org/abs/2408.14778) — arxiv.org/abs/2408.14778
- [arXiv 2609.11923](https://arxiv.org/abs/2609.11923) — arxiv.org/abs/2609.11923
- [page](https://bupticybee.github.io/texassolver_gpu_page) — bupticybee.github.io/texassolver_gpu_page
- [GTOpen, Performance](https://github.com/MatthewPDingle/GTOpen/blob/main/docs/technical_reference.md#performance) — github.com/MatthewPDingle/GTOpen

### Sources citées d'abord en section 6 — Designs UX

- [aide GTO Wizard](https://help.gtowizard.com/how-to-upload-your-hand-histories/) — help.gtowizard.com/how-to-upload-your-hand-histories
- [TiltFree](https://apps.apple.com/us/app/id6758140114) — apps.apple.com/us/app
- [Live Solver](https://apps.apple.com/dk/app/live-solver/id6760947103) — apps.apple.com/dk/app
- [Poker Hand History Keyboard](https://apps.apple.com/us/app/id6450874851) — apps.apple.com/us/app
- [Pokerscope](https://www.pokernews.com/news/2026/03/record-poker-hands-better-with-pokerscope-50851.htm) — pokernews.com/news/2026
- [arXiv 2312.11753v5](https://arxiv.org/html/2312.11753v5) — arxiv.org/html/2312.11753v5
- [docs PHH](https://phh.readthedocs.io/en/latest/related.html) — phh.readthedocs.io/en/latest
- [forum Lichess](https://lichess.org/forum/lichess-feedback/keyboard-move-input) — lichess.org/forum/lichess-feedback
- [MDN, KeyboardEvent.code](https://developer.mozilla.org/en-US/docs/Web/API/KeyboardEvent/code) — developer.mozilla.org/en-US/docs
- [arXiv 2603.23660](https://arxiv.org/html/2603.23660) — arxiv.org/html/2603.23660
- [caniuse](https://caniuse.com/speech-recognition) — caniuse.com/speech-recognition
- [MDN](https://developer.mozilla.org/docs/Web/API/SpeechRecognition) — developer.mozilla.org/docs/Web
- [Kieras](https://www.cs.umd.edu/~golbeck/INST631/KSM.pdf) — cs.umd.edu/~golbeck/INST631
- [Study Mode](https://help.gtowizard.com/study-mode/) — help.gtowizard.com/study-mode
- [Analyze Mode](https://help.gtowizard.com/analyze-mode-guide/) — help.gtowizard.com/analyze-mode-guide
- [PokerSkill, arXiv 2605.30094](https://arxiv.org/html/2605.30094v1) — arxiv.org/html/2605.30094v1
- [tarifs Claude](https://platform.claude.com/docs/en/about-claude/pricing) — platform.claude.com/docs/en
- [tarifs Gemini](https://aistudio.google.com/docs/pricing) — aistudio.google.com/docs/pricing
- [comparatif OpenRouter](https://openrouter.ai/blog/tutorials/free-llm-apis-compared/) — openrouter.ai/blog/tutorials
- [oMLX](https://omlx.ai/benchmarks/r2k5f267) — omlx.ai/benchmarks/r2k5f267
- [llmrun.dev](https://llmrun.dev/gpu/rtx-2080?models-page=13) — llmrun.dev/gpu/rtx-2080
- [Breakdown Tab](https://help.gtowizard.com/breakdown-tab/) — help.gtowizard.com/breakdown-tab
