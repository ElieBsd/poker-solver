# 07 — Analyse a posteriori contre des ranges, bilan de session / détection de fuites, bots GTO et bots « profils » (NLHE HU et 3-handed, chipEV, 5–150 bb)

> Notes de recherche arrêtées au 30 novembre 2026. Périmètre : PROMPT.md § 6 questions 8 et 9 + besoin d'*action translation* du § 2. Usage strictement « outil d'étude » (aucune fonction temps réel).
> Conventions : `ΔEV` = EV perdue en bb ; `δ` = ΔEV / pot au moment de la décision ; « ghostline » = ligne de fréquence 0 % à l'équilibre. Les schémas marqués **[PROPOSITION]** sont les miens (non sourcés), placés dans « Inferences ». Les dates des sources éditeur sont indiquées car ces produits évoluent vite.

---

## A1. Comment les analyseurs existants définissent « EV loss », score GTO et classes de coups ; comparaison avec les échecs ; quel barème adopter ?

### Takeaway
GTO Wizard (GTOW) classe les coups surtout par **fréquence GTO** (Best = action la plus fréquente ; Correct = jouée à une certaine fréquence ; Inaccuracy = < 3,5 % sans perte d'EV significative ; Wrong = jamais jouée ; Blunder = jamais jouée *et* perte d'EV significative) et **ne publie aucun seuil numérique d'EV** ; les échecs (lichess, chess.com) classent par perte de probabilité de gain avec des seuils publics. Pour l'outil, il faut un barème propre, fondé sur ΔEV normalisée par le pot avec un plancher de bruit égal à la précision du solve (0,1–0,5 % du pot).

### Cited Findings

**GTO Wizard — définitions documentées**
- Classes de coups (Trainer / Analyzer) : *Best Move* = « The highest frequency move (or best action according to your RNG) » ; *Correct Move* = coups corrects à une certaine fréquence mais pas le meilleur ; *Inaccuracy* = coups joués moins de 3,5 % du temps en GTO et qui ne perdent pas d'EV significative ; *Wrong Move* = coups non joués en GTO ; *Blunder* = coups jamais joués en GTO et qui perdent une EV significative. Le seul seuil numérique publié est **3,5 % de fréquence** ; « significant EV » n'est pas chiffré. — [GTO Wizard Help, Measure Performance](https://help.gtowizard.com/measure-performance/)
- EV loss = « the expected value you lost during the hand if playing against a GTO solution » ; code couleur de l'Analyzer : jaune = action jouée < 3,5 % du temps, rouge = action « never taken and/or lose EV ». La page précise que les déviations exploitantes volontaires « will show up as an EV loss but may still have been the best move ». — [GTO Wizard Help, Tips & Tricks to Study Analyzed Hands](https://help.gtowizard.com/tips-and-tricks-to-study-analyzed-hands/)
- Unités : EV loss cumulée en bb, EV loss moyenne par main, EV loss moyenne par erreur, et (versions récentes) EV loss en % du pot. Statistique « Average frequency difference » : écart entre la fréquence de l'action la plus fréquente et celle de l'action jouée, moyenné sur les spots (ex. raise 20 % / call 50 % / fold 30 % et on raise → différence 30 %). — [GTO Wizard Help, Measure Performance](https://help.gtowizard.com/measure-performance/)
- GTOW Score : note par coup de −100 % à +100 % ; formule non publiée. Rééchelonnement de 2022 : « We've rescaled it to -100 to 100, with inaccuracies being 0 » ; l'ancienne note 0–100 « didn't punish inaccurate play and rewarded low-risk behaviour » (article du 7 sept. 2022, daté). — [GTO Wizard blog, Train like a Pro](https://blog.gtowizard.com/train-like-a-pro/)
- Barème du Trainer : la meilleure action donne le maximum de points ; les actions de fréquence plus faible marquent selon leur pourcentage ; les blunders perdent des points selon leur perte en % du pot. En mode RNG, la « meilleure action » est celle désignée par le tirage. — [GTO Wizard Help, How To Use the Trainer](https://help.gtowizard.com/how-to-use-the-trainer/)
- Exemple d'ordre de grandeur affiché par l'Analyzer : un fold river erroné « lost 7.65 bb », exprimé aussi comme une erreur de 765 bb/100. — [GTO Wizard Help, How to Use The Hand History Analyzer](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/)
- Fonctionnement de l'Analyzer : comparaison à une solution **pré-résolue du préflop au turn** ; **la river est calculée à partir de l'état exact du board, stacks et tailles compris** ; les tailles de mise sont appariées à **la taille disponible la plus proche**, l'écart étant affiché entre parenthèses (ex. open 2,5 bb apparié à une solution 2,3 bb). Statuts : *Analyzed* / *Non-existing GTO spot* (pots multiway, stacks trop profonds ou trop courts, mauvais format, « lines that should never be played, possibly due to bet sizing discrepancies ») / *Error*. — [GTO Wizard Help, How to Use The Hand History Analyzer](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/)
- Précision des solutions de référence : « We solve to an accuracy of 0.1% to 0.3% of the starting pot depending on the solution type » ; « GTO strategies start to converge at a nash distance below 1% pot » ; « Most pros consider anything worse than 0.5% pot to be unacceptable ». — [GTO Wizard blog, How Solvers Work](https://blog.gtowizard.com/how-solvers-work/)
- Moteur GTO Wizard AI : exploitabilité moyenne au flop passée de 0,209 % à 0,165 % du pot en 18 mois (article du 27 nov. 2024), puis de 0,165 % à 0,12 % avec le passage à QRE (16 avril 2025). — [GTO Wizard blog, HH Analyzer 2.0](https://blog.gtowizard.com/redefining-precision-introducing-hh-analyzer-2-0-and-much-more/) ; [GTO Wizard blog, Introducing QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/)

**Autres outils poker**
- PokerSnowie : l'« error rate » est un score de qualité indépendant du résultat ; pour chaque tour d'enchères il somme le coût en EV des erreurs et divise par le nombre de coups joués. Repères donnés par l'éditeur : ~7 en ring game et ~5 en heads-up pour de très forts joueurs high stakes, souvent > 20 pour des débutants ; 5 000 à 10 000 mains importées pour un error rate stable. — [PokerSnowie, manuel Import and Analyze](https://www.pokersnowie.com/online-manual/import-and-analyze)
- PokerSnowie : un *blunder* est une erreur dont la perte d'EV dépasse un seuil réglable, **2,0 bb par défaut**. — [PokerSnowie, manuel Options](https://pokersnowie.com/help/options.html)
- poker.academy : libellés « Best, correct, inaccuracy, mistake, blunder », la note « comes from how much EV you gave up against the pot » (seuils non publiés ; exemple d'un blunder à 0,19 bb) ; deux indicateurs de synthèse : *accuracy* et EV loss moyenne par décision. — [poker.academy, Practice guide](https://poker.academy/blog/post/practice-full-hand-training-guide)
- QuintAce Hand Review (WPT Global) : pour chaque décision, fréquence recommandée par le solveur et un « EV ranking bucket » de Highest à Lowest EV. — [SoMuchPoker](https://somuchpoker.com/news/quintace-hand-review-wpt-global)

**Échecs — seuils publics**
- lichess, probabilité de gain : `winningChances(cp) = 2 / (1 + exp(−0,00368208 · cp)) − 1` ∈ [−1, +1], et `Win% = 50 + 50 · winningChances`. — [scalachess, eval.scala](https://github.com/lichess-org/scalachess/blob/master/core/src/main/scala/eval.scala)
- lichess, jugements : écart de `winningChances` (échelle [−1, +1]) ≥ 0,1 → *Inaccuracy*, ≥ 0,2 → *Mistake*, ≥ 0,3 → *Blunder* (soit 5 / 10 / 15 points de Win% sur l'échelle 0–100). — [lila, Advice.scala](https://github.com/lichess-org/lila/blob/master/modules/tree/src/main/Advice.scala)
- lichess, précision d'un coup : `Accuracy% = 103,1668 · exp(−0,04354 · ΔWin%) − 3,1669`, plus un bonus d'incertitude de +1 (« due to imperfect analysis »), borné à [0, 100] ; la précision d'une partie est la moyenne entre une moyenne pondérée par la volatilité et une moyenne harmonique. — [lila, AccuracyPercent.scala](https://github.com/lichess-org/lila/blob/master/modules/analyse/src/main/AccuracyPercent.scala)
- chess.com, « Expected Points Model » (0,00 = perdu, 1,00 = gagné, dépend de l'évaluation moteur et du classement du joueur) ; perte d'expected points par classe : Best 0,00 ; Excellent 0,00–0,02 ; Good 0,02–0,05 ; Inaccuracy 0,05–0,10 ; Mistake 0,10–0,20 ; Blunder 0,20–1,00. — [Chess.com Support](https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-and-etc)

### Inferences
- **Erreur d'EV vs erreur de fréquence.** À l'équilibre exact, toutes les actions du support d'une main ont la même EV : choisir une action mixée n'est jamais une erreur sur une décision isolée. C'est pourquoi GTOW mélange deux critères (fréquence pour Best/Correct/Inaccuracy, EV pour Blunder). Les erreurs de fréquence ne sont mesurables qu'**en agrégat** (voir B1), jamais sur un coup.
- **Analogie échecs → poker.** Aux échecs l'enjeu normalisé est le point de la partie ; l'analogue naturel au poker est **le pot** (c'est aussi la normalisation de GTOW « % pot » et de la métrique TPWL citée en A2). Mais une main comporte plusieurs décisions de héros et les écarts d'EV typiques sont bien plus petits en % du pot que les pertes de Win% aux échecs : les seuils chess.com (5 / 10 / 20 %) sont trop larges tels quels.
- **[PROPOSITION] Barème de note « façon échecs » (v0, à calibrer sur un échantillon de mains).** Soit `ΔEV = max_a EV(a) − EV(a_joué)` (bb, pour la main exacte du héros), `P` = pot au moment de la décision (mise adverse à payer incluse), `δ = ΔEV / P`, `f` = fréquence GTO de l'action jouée pour cette main, `ε` = plancher de bruit du nœud.

  | Classe (FR) | Condition proposée |
  |---|---|
  | **Meilleur coup** | action d'EV maximale, ou ΔEV ≤ ε et f maximale |
  | **Bon coup** | ΔEV ≤ ε, ou f ≥ 5 % (GTOW utilise 3,5 %) |
  | **Imprécision** | ΔEV > ε et δ < 2,5 % du pot |
  | **Erreur** | 2,5 % ≤ δ < 10 % du pot |
  | **Grosse erreur** | δ ≥ 10 % du pot, ou ΔEV ≥ 2 bb (seuil par défaut de PokerSnowie) |

  Garde-fous : (i) plancher absolu — si ΔEV < 0,05 bb, jamais pire qu'« imprécision » (évite de sur-noter les micro-pots limpés) ; (ii) `ε = max(2 × exploitabilité cible du solve exprimée en bb, 0,01 bb)`, stocké avec chaque solution ; (iii) si la solution est « approchée » (taille traduite, stack interpolé, flop voisin), doubler ε et afficher le badge. Justification : seuils ≈ moitié de ceux de chess.com (plusieurs décisions par main, écarts d'EV plus faibles), bande « imprécision » démarrant quelques multiples au-dessus de la précision de solve (0,1–0,5 % du pot), et seuil absolu aligné sur le seul seuil en bb publié (PokerSnowie, 2 bb).
- **[PROPOSITION] Deux indicateurs séparés.** (1) KPI principal, additif et interprétable : **EV perdue en bb et en bb/100** ; (2) score pédagogique 0–100 par décision, sur le modèle lichess : `score = 100 · exp(−δ / δ₀)` avec δ₀ ≈ 7 % du pot (δ = 2,5 % → ~70 ; 10 % → ~24), moyenne simple par session. Ne pas reproduire le GTOW Score : sa formule n'est pas publique.
- **Taille vs type d'action.** Noter d'abord le *type* (fold / check-call / bet-raise), puis la *taille* (sous-note distincte), comme les modes Simple / Grouped / Standard de GTOW : en home game les tailles sont irrégulières et une erreur de taille est en général bien moins coûteuse qu'une erreur de type.
- Option « RNG » (comme GTOW) : en mode quiz, tirer un nombre 0–100 et considérer comme « meilleur coup » l'action désignée par le tirage, pour entraîner le mixage ; inutile pour l'analyse de mains réelles.

### Gaps
- Seuils numériques d'EV de GTOW pour « significant EV » / Blunder, et formule exacte du GTOW Score : non publiés dans le help center ni le blog consultés.
- DeepSolver, Odin Poker, GTOBase, Hand2Note, GTO+ : aucune documentation fiable trouvée sur leurs métriques d'analyse de mains (recherches infructueuses) ; non couverts.
- Unité exacte de l'« error rate » PokerSnowie (échelle du nombre) : non confirmée par la source.
- La page lichess « Accuracy » (lichess.org/page/accuracy) renvoyait HTTP 403 ; les formules ci-dessus viennent du code source, branche master au 30/11/2026.

---

## A2. Définition propre de l'EV perdue quand les cartes adverses sont inconnues ; dépendance au chemin ; lignes hors arbre / fréquence 0 ; cas à 3 joueurs

### Takeaway
La bonne grandeur est la **valeur contrefactuelle** de chaque action pour la main exacte du héros, contre la range adverse atteignant le nœud (Bayes sur la ligne d'actions) et avec continuation d'équilibre ; chaque décision se note indépendamment, « à partir de la position atteinte ». Le point dur est la ligne « fantôme » (action adverse de fréquence 0 → range indéfinie, stratégie de Nash arbitraire) : les réponses de l'état de l'art sont QRE/perturbation (GTOW AI depuis avril 2025), re-solve depuis le nœud réel (DeepStack, Libratus, river de l'Analyzer GTOW) ou repli « spot inexistant ».

### Cited Findings
- Calcul de l'EV par action dans un solveur : chaque nœud terminal a une probabilité et une valeur (pot gagné moins investissement), l'EV est la somme pondérée, calculée « for every single hand at every single node ». — [GTO Wizard blog, How Solvers Work](https://blog.gtowizard.com/how-solvers-work/)
- `b-inary/postflop-solver` expose exactement ces grandeurs : `expected_values_detail(player)` (« expected values of each action of each private hand », indexées `action × main`), `strategy()` (probabilité de chaque action par main), `normalized_weights(player)` (nombre effectif de combos de chaque main au nœud courant = range atteignant le nœud), `equity(player)` ; `cache_normalized_weights()` doit être appelé après chaque déplacement dans l'arbre. — [postflop-solver, doc API PostFlopGame](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)
- Ghostlines : GTOW les définit comme des spots à 0 % de fréquence. Sous Nash, le solveur cesse d'améliorer un nœud jugé non pertinent ; si un joueur ne prend jamais une ligne il n'y a pas de range, d'où la question « What's the optimal response against a non-existent range? » ; avertissement affiché : « Selected line is rarely used in GTO, solution may be inaccurate ». — [GTO Wizard blog, Introducing QRE (16 avril 2025)](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/)
- QRE : les joueurs commettent des erreurs « probabilistically based on EV loss » (« the greater the regret, the less likely the mistake ») ; toutes les lignes ont donc une range définie. Sur des rivers, la métrique TPWL passe de ~0,38 % (Nash) à 0,01 % (QRE). Portée : **uniquement les solutions custom GTO Wizard AI** ; les solutions pré-résolues restent en Nash. — [GTO Wizard blog, Introducing QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/)
- Métrique TPWL : *Payoff Weighted Loss* = (EV de la meilleure décision − EV de la stratégie jouée) / pot (ex. (100 − 95)/200 = 0,025), moyenné sur les mains d'un nœud (NPWL) puis sur tous les nœuds, avec poids égal quelles que soient les fréquences. — [GTO Wizard blog, Introducing QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/)
- Re-solve depuis l'état réel : dans DeepStack, « each re-solve … starts from the actual public state and so it always perfectly understands the current situation », ce qui évite la traduction des mises adverses. — [DeepStack, arXiv:1701.01724](https://arxiv.org/abs/1701.01724)
- Libratus : le *nested subgame solving* calcule une réponse spécifique à une action hors abstraction et « dramatically outperform[s] the leading action translation technique ». — [Brown & Sandholm, arXiv:1705.02955](https://arxiv.org/abs/1705.02955)
- L'Analyzer GTOW marque « Non-existing GTO spot » les pots multiway, les stacks hors plage et les lignes « that should never be played ». — [GTO Wizard Help, HH Analyzer](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/)
- Nodelocking 2.0 de GTOW (12 août 2025) : option pour verrouiller les stratégies des nœuds **précédents** afin qu'un changement en aval ne modifie pas l'amont. — [GTO Wizard blog, 3-Way Solving, Nodelocking 2.0](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims/)
- 3 joueurs : GTOW résout des spots postflop 3-way custom (QRE + réseaux de neurones), « Nash Distance » moyenne 0,24 % ± 0,08 % du pot sur des turns (N = 175, mesurée contre des adversaires maximalement exploitants), < 0,10 % sur les rivers ; side pots et stacks mixtes supportés ; ICM et préflop 3-way non supportés à cette date (août 2025). — [GTO Wizard blog, 3-Way Solving](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims/)

### Inferences
- **Définition retenue.** Au nœud public `n`, main du héros `h`, range adverse `r_V(n)[c] ∝ w₀(c) · Π_k σ_V(a_k | c, n_k)` (produit sur les actions adverses de la ligne, combos incompatibles avec `h` et le board retirés), on définit `Q(n,h,a) = Σ_c r_V(n)[c | h] · E[gain | a, continuation]` et `ΔEV = max_a Q − Q(a_joué)`. Trois variantes à distinguer dans l'interface :
  1. **Note GTO (référence)** : `σ_V` et continuation = équilibre de la bibliothèque. C'est exactement `expected_values_detail`.
  2. **Note exploitante** : `σ_V` = modèle de l'adversaire réel (profil, cf. A4/C2), EV calculée par une passe de meilleure réponse.
  3. **Résultat réel** (jetons gagnés) : affiché pour mémoire, jamais utilisé pour noter. L'EV « all-in adjusted » est sans objet puisque les cartes adverses sont inconnues.
- **Dépendance au chemin côté héros.** Les valeurs contrefactuelles sont pondérées par les probabilités d'atteinte de l'adversaire et du hasard, pas par celles du héros : `Q(n,h,a)` reste définie même si `h` ne devrait « jamais » être là, à condition que le solveur garde `h` dans la liste des mains. Recommandation : (i) donner un **poids plancher ε (≈ 0,5–1 %)** à toute main dans les ranges d'entrée postflop pour que son EV existe partout ; (ii) noter chaque décision indépendamment (comme aux échecs : on juge le coup depuis la position atteinte) ; (iii) afficher un drapeau « main hors range ici » quand le poids GTO de `h` au nœud est < 1 %, car la réaction adverse suppose une range du héros où cette main est absente — la note reste valable contre un adversaire qui ne voit pas la déviation.
- **Dépendance au chemin côté adversaire (ghostline).** Très fréquente en home game (limps, donk bets, min-clicks). Hiérarchie de traitement proposée :
  1. *Prévention* : inclure dans les arbres de la bibliothèque les actions « récréatives » (limp SB/BTN, donk small, min-raise) ;
  2. *Range toujours définie* : stratégie adverse lissée `σ̃ = (1−ε)·σ* + ε·u`, avec `u` un prior simple (par ex. softmax sur les EV, cf. A4) — même idée que QRE ;
  3. *Re-solve depuis le nœud réel* avec la range lissée (river et turn, tapis courts) ;
  4. *Repli* : nœud voisin + badge « approché », ou statut « pas de référence GTO » avec uniquement la note contre profil. Ne jamais afficher une note « exacte » sur une ghostline.
- **3-handed.** `Q` se calcule de la même façon avec le produit des ranges des deux adversaires, mais le profil de stratégies de la bibliothèque n'a pas les garanties d'un équilibre à deux joueurs : libeller la note « contre la stratégie de référence », élargir ε (×2 à ×3), et quand un joueur a foldé, noter dans le sous-jeu HU avec les ranges issues du préflop 3-way.

### Gaps
- Comportement exact de l'Analyzer GTOW quand le héros a dévié plus tôt (re-solve avec ranges réelles ? solution partielle ?) : non documenté dans les pages consultées.
- Prise en charge des mains multiway par l'Analyzer GTOW en novembre 2026 : non vérifiée (la page d'aide les liste encore en « Non-existing GTO spot » ; le mode Practice supporte le 3-way depuis sept. 2025 selon [ce billet](https://blog.gtowizard.com/redesigned_analyzer_and_upgraded_gto_reports/)).
- `postflop-solver` renvoie-t-il des EV fiables pour une main de poids initial nul ? À tester ; d'où la recommandation de poids plancher.

---

## A3. Tailles de mise hors arbre (*action translation*) : formule pseudo-harmonique, déterministe vs aléatoire pour l'ANALYSE, re-solve, cas particuliers

### Takeaway
Le mapping pseudo-harmonique `f_{A,B}(x) = (B − x)(1 + A) / ((B − A)(1 + x))` est la référence ; sa version aléatoire est la moins exploitable, mais elle sert au *jeu* (bot). Pour l'*analyse*, il faut du déterministe et du continu : interpoler les deux nœuds voisins avec les poids `f` et `1 − f`, et re-résoudre avec la taille réelle dès que c'est bon marché (river, turn, tapis courts), car le vrai problème est le décalage de taille de pot (« off-tree problem »).

### Cited Findings
- Formule : avec `A ≤ x ≤ B` les tailles de mise **en fractions du pot** (A et B = tailles voisines de l'abstraction), la probabilité de mapper `x` sur `A` est `f_{A,B}(x) = (B − x)(1 + A) / ((B − A)(1 + x))`. C'est l'unique mapping cohérent avec « le joueur 2 paie une mise x avec probabilité 1/(1+x) » (solution du *clairvoyance game*). Médiane / seuil déterministe : `x* = (A + B + 2AB) / (A + B + 2)`. — [Ganzfried & Sandholm, IJCAI 2013](https://www.ijcai.org/Proceedings/13/Papers/028.pdf)
- Exemple chiffré : mise de 100 dans un pot de 500 (x = 0,2) avec A = 0 (check) et B = 0,25 pot → f = 1/6 ≈ 0,167 : on tire un nombre dans [0, 1], au-dessus de 1/6 la mise est interprétée comme 0,25 pot, sinon comme un check. — [Ganzfried, arXiv:1510.08578](https://arxiv.org/abs/1510.08578)
- Versions : *Rand-psHar* joue selon `f` ; *Det-psHar* utilise le seuil `x*`. Tous les mappings déterministes violent l'axiome *Action Robustness* (f saute de 0 à 1 au seuil) et *Boundary Robustness*. — [Ganzfried & Sandholm, IJCAI 2013](https://www.ijcai.org/Proceedings/13/Papers/028.pdf)
- Exploitabilité mesurée : *clairvoyance game* : Rand-psHar = 0 pour toutes les tailles de stack ; Kuhn no-limit : Det-psHar est le pire ; Leduc no-limit (abstraction fold/call/pot/all-in) : exploitabilité moyenne 0,463 pour Rand-psHar contre 0,593 (Det-psHar) et 0,666 (Det-Arith), la plus basse « by a significant margin ». — [Ganzfried & Sandholm, IJCAI 2013](https://www.ijcai.org/Proceedings/13/Papers/028.pdf)
- Robustesse au choix de l'abstraction : avec B = 1, x = 0,25, quand A passe de 0 à 0,1, Rand-psHar passe de 0,6 à 0,733 (variation douce) alors que les mappings géométriques sautent de 0 à ~0,65. — [Ganzfried & Sandholm, IJCAI 2013](https://www.ijcai.org/Proceedings/13/Papers/028.pdf)
- « Off-tree problem » (Brains vs AI 2015) : un raise humain mappé vers une taille plus petite a fait consulter une stratégie calculée pour un pot bien plus petit (le bot croyait avoir investi ~7 000 jetons au lieu de ~10 000 sur 20 000) et folder A4s avec une cote largement suffisante ; ces écarts « can get magnified further as the hand develops ». L'*endgame solving* corrige en donnant au solveur la **taille de pot correcte**. — [Ganzfried, arXiv:1510.08578](https://arxiv.org/abs/1510.08578)
- Libratus : la traduction d'action est « highly exploitable » ; le re-solve du sous-jeu incluant l'action réelle la surpasse nettement et peut s'appliquer de façon imbriquée. — [Brown & Sandholm, arXiv:1705.02955](https://arxiv.org/abs/1705.02955)
- Pratique GTOW : du préflop au turn, taille appariée à la plus proche disponible (écart affiché) ; river recalculée avec stacks et tailles exacts. — [GTO Wizard Help, HH Analyzer](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/)
- `postflop-solver` : les tailles sont fixées à la construction de l'arbre ; `remove_lines` permet de retirer des lignes après construction et avant allocation, et `added_lines()` liste les lignes ajoutées. — [postflop-solver, doc API](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)

### Inferences
- **Jeu (bot) vs analyse.** L'aléatoire sert à ne pas être exploitable par un adversaire qui choisit ses tailles ; en analyse a posteriori il n'y a pas d'adversaire stratégique face au mapping, et une note qui change d'un affichage à l'autre est inacceptable. **[PROPOSITION]** en analyse, calculer la décision dans les deux nœuds voisins A et B et **mélanger** : `EV(a) = f·EV_A(a) + (1−f)·EV_B(a)`, `σ = f·σ_A + (1−f)·σ_B`, range adverse `r = f·r_A + (1−f)·r_B`. C'est l'espérance du mapping aléatoire : déterministe, continu en x, sans saut au seuil. Variante économique : Det-psHar (seuil `x*`) si |x − A| ou |x − B| est faible (< 10–15 % d'écart relatif), avec l'écart affiché comme GTOW.
- **Quand re-résoudre plutôt que traduire.** (i) River : toujours (arbre minuscule, pot et stacks exacts — c'est ce que fait GTOW) ; (ii) turn : si le temps de solve tient dans le budget d'affinage en arrière-plan ; (iii) préflop à tapis courts (< ~15 bb, arbres push/fold ou raise/jam) : re-solve ou table dédiée à la profondeur exacte ; (iv) flop et préflop profond : traduction/interpolation avec badge « approché », puis affinage asynchrone si un ouvrier est disponible. Le modèle « réponse instantanée approchée → exacte » du § 3 du brief correspond à (traduction) → (re-solve).
- **Corriger le pot après traduction.** Exprimer toutes les tailles ultérieures en fractions du **pot réel** (invariance d'échelle) et recalculer le SPR réel ; si le SPR réel s'écarte de plus de ~15–20 % du SPR de l'arbre, basculer sur un re-solve du sous-jeu ou sur le spot de bibliothèque de SPR le plus proche.
- **Jetons → bb.** `bb = jetons / grosse blinde du niveau en cours` ; stocker le niveau (SB, BB) par main ; tapis effectif = min des tapis en jeu (à 3, par paire de joueurs). Arrondir au 0,1 bb pour l'affichage, garder les jetons bruts en base.
- **Cas particuliers (conventions proposées).**
  - *Limp* : action distincte (call de 1 bb), **pas** une taille à traduire ; elle doit exister dans les arbres préflop (SB en HU, BTN/SB à 3).
  - *Min-click / petit raise* : x = montant du raise au-delà du call, en fraction du pot après call ; mapper entre A = 0 (call) et B = plus petit raise de l'arbre avec `f`. Un min-raise est rarement proche de 0 : avec x ≥ `x*` il part vers le raise.
  - *Overbet au-delà de la plus grande taille* : A = plus grande taille, B = all-in (fraction = tapis restant / pot).
  - *All-in court / raise incomplet* : modéliser le montant réel (c'est un all-in, donc un nœud terminal ou quasi terminal), sans traduction ; à 3 joueurs il crée un side pot et, selon la règle usuelle des raises incomplets, ne rouvre pas les relances pour un joueur ayant déjà agi (à valider contre le règlement utilisé entre amis).
  - *Tailles du héros hors arbre* : pour noter la taille, interpoler `EV(x)` entre tailles voisines (même formule de poids) ; en cas de doute, ne noter que le type d'action.
- Exploitabilité résiduelle : l'erreur introduite par la traduction n'est pas bornée par l'exploitabilité du solve ; elle doit être comptée dans le plancher de bruit ε de la note (cf. A1).

### Gaps
- Aucune mesure publiée de l'erreur d'EV induite par l'interpolation proposée (mélange f / 1−f) en NLHE réel : à mesurer soi-même en comparant interpolation et re-solve exact sur un échantillon de rivers/turns.
- Détails du traitement de Pluribus (traduction pseudo-harmonique au premier tour vs recherche temps réel) : PDF de l'article Science inaccessible pendant la recherche ; non vérifié.
- Règle exacte des raises incomplets (référence TDA) : non vérifiée par une source dans cette recherche.

---

## A4. Estimer les ranges adverses à partir des actions : équilibre, population, profils paramétriques, mise à jour bayésienne ; que peut-on apprendre avec quelques dizaines de mains ?

### Takeaway
Quatre niveaux emboîtés : (1) range d'équilibre par Bayes, (2) correction « population » (les joueurs sous-bluffent la river et sur-foldent certaines lignes, chiffres publiés surtout pour des réguliers en ligne), (3) profil paramétrique à 3–4 curseurs transformant la stratégie GTO (GTOW le fait par « incitations » en % du pot), (4) mise à jour bayésienne à prior fort (DBBR : prior de Dirichlet centré sur l'équilibre, N_prior = 5). Avec quelques dizaines de mains par ami, seules des tendances globales grossières sont identifiables ; les fréquences par nœud ne le sont pas.

### Cited Findings

**(1) Équilibre + Bayes**
- La range au nœud courant est fournie par `normalized_weights` (combos effectifs par main), après mise à jour par les stratégies le long de la ligne. — [postflop-solver, doc API](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)

**(2) Tendances de population chiffrées**
- Réguliers en ligne NL500–NL10k, données 2025 (outil LeakBuster ; taille d'échantillon non divulguée), pots single-raised, river HU, pots < 20 bb — part de mains faibles (bluffs) dans la range de mise vs GTO : mise 10–39 % pot : 12 % vs ~18 % ; 40–59 % : 16 % vs 25 % ; 60–89 % : 19 % vs 30 % ; 90–110 % : 22 % vs 33 % ; overbet : 25 % vs ~37 %. — [Upswing Poker, 3 Cash Game Exploits (mis à jour 20 nov. 2026)](https://upswingpoker.com/3-cash-game-exploits-regs-backed-by-data/)
- Même source : sur-fold face au delayed c-bet de +11 points (taille 30 %) et +6 points (66–75 % et 120–150 %) ; sur-fold face aux probes turn de +10 (block), +8 (taille moyenne), +7 points (overbet). — [Upswing Poker](https://upswingpoker.com/3-cash-game-exploits-regs-backed-by-data/)
- GTOW : « Mass data analysis shows that the BB is heavily under 3-bet » (qualitatif ; référence GTO citée : 5,4 % de 3-bet BB vs open min UTG à 100 bb) ; l'article montre par nodelock qu'une baisse de 5 % de la fréquence de stab adverse augmente de « almost 20% » la fréquence de mise des overpairs. — [GTO Wizard blog, The 3 Biggest Leaks (2 sept. 2025)](https://blog.gtowizard.com/the_3_biggest_leaks_killing_your_winrate/)
- Modèle « Fish » de GTOW : **+4 % du pot d'incitation à call et −6 % du pot d'incitation à check**, ce qui produit un joueur collant qui donk bet (~1/3 du temps sur le flop d'exemple) ; l'éditeur précise que ce n'est pas une représentation parfaite des récréatifs. — [GTO Wizard blog, Profiles Explained (15 oct. 2025)](https://blog.gtowizard.com/profiles_explained_modeling_exploitable_opponents/)
- Source faible (document QuintAce v0.1.0 du 16 avril 2026, portant sur le comportement de bots au format STR+Ante, affirmations de consultant) : le pool raise ~12 % face aux donks ½ et ¾ pot contre 25 %+ en GTO ; « donk frequency converges in ~30 hands » ; le marquage d'un joueur demanderait « 30–50 specific hands ». — [QuintAce, Opponent Modeling & Exploitation](https://quintace-external.github.io/articles/ad-hoc/books/book-4/)

**(3) Profils paramétriques (état de l'art produit)**
- GTOW Profiles : « action incentives » = petit bonus/malus **virtuel** sur une action à chaque décision, exprimé en % du pot (ex. « +5% pot incentive » à call), sur quatre actions (check, bet/raise, fold, call), appliqué à tout l'arbre, et « ignored in the final expected value calculations ». — [GTO Wizard blog, Profiles Explained](https://blog.gtowizard.com/profiles_explained_modeling_exploitable_opponents/)
- Limites reconnues : mêmes incitations pour tous les types de mains, alors que les vrais joueurs varient selon la main ; profils non « forward-looking » ; ne reproduit pas parfaitement le comportement humain. Exemple d'effet : contre la calling station, UTG mise 83 % de sa range (vs 71 % contre GTO) sur QJ5r à ¼ pot. — [GTO Wizard blog, Exploiting Profiles: Episode I (27 avril 2026)](https://blog.gtowizard.com/exploiting-profiles-episode-i-the-calling-station/)
- Verrouillage de fréquence GTOW (« Global Frequency ») : un bonus virtuel sur une action est auto-ajusté pendant le solve jusqu'à atteindre la fréquence cible, donnant « the least-exploitable strategy subject to that constraint » ; 3 à 6 fois moins exploitable que l'ancien algorithme sur 100 rivers aléatoires. — [GTO Wizard blog, Profiles Explained](https://blog.gtowizard.com/profiles_explained_modeling_exploitable_opponents/) ; [GTO Wizard blog, Nodelocking 2.0](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims/)
- QRE logit (référence théorique) : probabilité d'une action croissante avec son utilité espérée, paramètre de rationalité λ. — [Wikipedia, Quantal response equilibrium](https://en.wikipedia.org/wiki/Quantal_response_equilibrium)

**(4) Littérature de modélisation d'adversaire**
- *Bayes' Bluff* (Southey et al., 2005) : modèle bayésien séparant l'incertitude du jeu de celle de la stratégie adverse ; postérieur sur les stratégies adverses à partir d'un prior (Dirichlet sur un poker réduit, prior informé pour le hold'em) et des observations, puis réponse à ce postérieur. — [arXiv:1207.1411](https://arxiv.org/abs/1207.1411)
- DBBR (Ganzfried & Sandholm, AAMAS 2011) : modèle = équilibre pré-calculé + fréquences d'actions observées par ensemble d'historiques publics ; postérieur d'action avec prior de Dirichlet centré sur l'équilibre : `α_{n,a} = (p*_{n,a} · N_prior + c_{n,a}) / (N_prior + Σ_{a'} c_{n,a'})` ; les poids sont ensuite déplacés entre « buckets » de mains pour coller à ces fréquences en restant au plus près de l'équilibre (distance L1/L2 pondérée ou heuristique), puis meilleure réponse. Paramètres des expériences (limit hold'em) : T = 1000 mains d'équilibre avant d'exploiter, recalcul toutes les k = 50 mains, **N_prior = 5**, matchs de 3 000 mains dupliquées. — [Ganzfried & Sandholm, AAMAS 2011](https://www.cs.cmu.edu/~sandholm/opponentModeling.aamas11.pdf)
- RNR (Johanson, Zinkevich, Bowling, NIPS 2007) : l'adversaire est contraint de jouer le modèle σ_fix avec probabilité p et librement sinon ; p règle le compromis exploitation / exploitabilité. Le modèle fréquentiste demandait typiquement 5 millions de mains d'observation (1 million au minimum). Une meilleure réponse pure à un adversaire peut perdre contre d'autres adversaires. — [Johanson et al., NIPS 2007](https://poker.cs.ualberta.ca/publications/NIPS07-rnash.pdf)
- DBR (Johanson & Bowling, AISTATS 2009) : la confiance est fixée **par ensemble d'information** selon le nombre d'observations n_I : `σ₂(I,a) = P_conf(I)·σ_fix(I,a) + (1 − P_conf(I))·σ'₂(I,a)` ; fonctions proposées : 1-Step, 10-Step, **0-10 Linear** (`P_max·n_I/10` jusqu'à 10 observations) et s-Curve (`P_max·n_I/(s + n_I)`) ; P_conf = 0 là où il n'y a aucune observation (l'adversaire y est supposé pire cas). — [Johanson & Bowling, AISTATS 2009](https://proceedings.mlr.press/v5/johanson09a.html)
- Modélisation implicite (Bard et al., AAMAS 2013) : modéliser chaque paramètre demande un nombre prohibitif d'observations ; à la place, estimer en ligne l'utilité d'un **portefeuille fixe de réponses robustes pré-calculées** ; cette approche aurait gagné l'épreuve d'exploitation limit HU de l'ACPC 2011. — [Bard et al., AAMAS 2013](https://poker.cs.ualberta.ca/publications/AAMAS13-modelling.pdf)
- Safe opponent exploitation (Ganzfried & Sandholm, 2015) : on peut dévier de l'équilibre tout en garantissant la valeur du jeu, uniquement en risquant les « gifts » reçus ; expériences sur Kuhn poker. — [Ganzfried & Sandholm, TEAC 2015](https://www.cs.cmu.edu/~sandholm/safeExploitation.teac15.pdf)
- CS-RNR (Li & Huang, 31 juil. 2026, prépublication) : séquences de confiance « anytime-valid » sur des fréquences d'actions **poolées** ; une déviation n'est exploitée qu'une fois son intervalle séparé de la référence d'équilibre ; expériences sur Leduc ; « confirmation starvation at short horizons » dans le jeu le plus grand. — [arXiv:2607.28520](https://arxiv.org/abs/2607.28520)
- Repères d'échantillon côté produits : GTOW signale comme zones à faible échantillon les statistiques préflop sur < 200 mains ; PokerSnowie demande 5 000–10 000 mains pour un error rate stable. — [GTO Wizard blog, GTO Reports (21 mars 2025)](https://blog.gtowizard.com/major-upgrade-gto-reports-have-arrived-plus-tons-of-new-features/) ; [PokerSnowie manuel](https://www.pokersnowie.com/online-manual/import-and-analyze)
- Intervalle de confiance d'une proportion (Wilson, Jeffreys/Beta) : formules standard. — [Wikipedia, Binomial proportion confidence interval](https://en.wikipedia.org/wiki/Binomial_proportion_confidence_interval)

### Inferences
- **[PROPOSITION] Famille de transformations sur les tables de la bibliothèque (sans re-solve).** Pour l'adversaire au nœud n, main c, action a de type t(a) ∈ {fold, check, call, bet/raise}, avec stratégie GTO `σ*(a|c)`, EV par action `Q(c,a)`, pot `P` :

  `σ̃(a|c) ∝ (σ*(a|c) + ε₀) · exp( b_{t(a)} / τ ) · exp( (Q(c,a) − max_a' Q(c,a')) / (τ · P) )`

  - `b_t` = incitations en fraction du pot (même unité que GTOW ; ordre de grandeur publié : +4 % call / −6 % check pour le « Fish ») ; `τ` = bruit/irrationalité (0,02–0,10) ; `ε₀` (≈ 0,01) donne une masse aux actions de fréquence 0, d'autant plus faible que leur perte d'EV est grande (logique QRE).
  - Propriétés : avec b = 0 et ε₀ → 0 on retrouve σ* ; les mains proches de l'indifférence basculent en premier ; une main en fold pur ne se met à payer que si `b_call` compense sa perte relative au pot — comportement attendu d'une « calling station ».
  - Curseurs → paramètres : « paie trop / se couche trop » = `b_call − b_fold` ; « agressif / passif » = `b_bet − b_check` ; « bluffe trop / pas assez » = bonus `b_bluff` appliqué aux seules mains de mise dont l'equity contre la range de call est < 50 % (mains faibles/tirages) ; « imprévisible » = τ.
  - Calibration par fréquence cible : chaque curseur étant monotone, ajuster b par dichotomie pour atteindre une fréquence agrégée cible (ex. « fold face au c-bet = 35 % ») — équivalent bon marché du « frequency locking » de GTOW.
  - Limite : `Q` est l'EV avec continuation GTO. Pour un profil cohérent sur plusieurs streets, recalculer `Q` de bas en haut (river → flop) contre la stratégie GTO fixe du héros en appliquant la transformation à chaque nœud : une seule passe d'arbre (coût ≈ une itération de CFR).
- **[PROPOSITION] Estimation hiérarchique à partir de peu de mains.** Ne pas estimer des fréquences par nœud : estimer θ = (3–4 curseurs) par joueur avec un prior « récréatif home game » (ex. fish GTOW atténué), par maximum a posteriori sur la vraisemblance de toutes ses actions observées : `L(θ) = Π_obs Σ_c r(c) · σ̃_θ(a_obs | c)`. Chaque action observée, quel que soit le nœud, informe les mêmes 3–4 paramètres (c'est le « pooling » de CS-RNR et l'esprit du prior de DBBR). Un showdown donne un terme de vraisemblance beaucoup plus informatif (`σ̃_θ(ligne | c_révélée)`), à pondérer normalement — ne pas sur-réagir à une seule main montrée.
- **Ce qui est atteignable statistiquement (calculs personnels, intervalle de Wilson à 95 %).** n = 20, p̂ = 60 % → [39 % ; 78 %] ; n = 50, p̂ = 62 % → [48 % ; 74 %] ; n = 100, p̂ = 62 % → [52 % ; 71 %]. Détecter un écart de 14 points (62 % vs 48 %) à 5 % bilatéral avec 80 % de puissance demande ~100 occurrences **du même type de décision**. En HU, 40–50 mains contre un ami donnent ~20–25 décisions préflop par position, ~10 occasions de c-bet, 2–5 rivers face à une mise : on peut classer un ami sur 2 axes grossiers (large/serré, passif/agressif), pas sur ses fréquences river. Conséquence produit : les profils d'amis sont des **priors nommés ajustables à la main**, que les données ne font bouger que lentement (prior équivalent à N_prior ≈ 5–20 pseudo-observations par classe, dans l'esprit DBBR/DBR).
- Les chiffres de population publiés concernent des réguliers en ligne mid/high stakes ; ils donnent le **signe** des biais (sous-bluff river croissant avec la taille, sur-fold face aux lignes différées) mais pas leur amplitude pour des amis en live : amplitude à régler par curseur, par défaut modérée.

### Gaps
- Aucune base publique chiffrée sur les tendances de joueurs récréatifs en live / home game (fréquences par ligne) n'a été trouvée ; les articles GTOW sur la population restent qualitatifs.
- Valeurs d'incitation des profils GTOW autres que « Fish » (calling station, nit, maniac…) : non publiées dans les articles consultés. PokerNews mentionne huit profils par défaut (GTO-savvy, fish, calling stations, maniacs, TAG, LAG, nits, Glass Cannon) sans valeurs — [PokerNews](https://www.pokernews.com/strategy/gto-wizard-player-profiles-49903.htm).
- La famille de transformations proposée n'a pas été validée empiriquement ; à tester contre des nodelocks GTOW/Pio équivalents.

---

## B1. Agréger en bilan de session et détecter les fuites avec honnêteté statistique ; comment les outils existants présentent les fuites ; biais de sélection de la saisie manuelle

### Takeaway
Une fuite se classe par **EV totale perdue = fréquence de la situation × sévérité moyenne**, pas par la pire main ; GTOW a annoncé exactement ce principe (« Leak Finder ») et livre des rapports stats-vs-GTO avec indicateurs d'échantillon. Les écarts de fréquence doivent être testés contre la fréquence GTO **des mains effectivement reçues**, avec intervalles, seuil minimal d'occurrences et contrôle des comparaisons multiples ; les mains saisies « parce que mémorables » doivent être isolées des statistiques de fréquence.

### Cited Findings
- GTOW HH Analyzer 2.0 (27 nov. 2024) : statistiques ventilées par action préflop, position, street, agression préflop ; filtres (date, type de jeu, position, EV loss, session, statut, mains ayant vu un flop) ; rapports enregistrables ; tri par « Avg. EV Loss » ; filtre « Status: OK » pour ne garder que les mains ayant une solution GTO. — [GTO Wizard blog, HH Analyzer 2.0](https://blog.gtowizard.com/redefining-precision-introducing-hh-analyzer-2-0-and-much-more/)
- Annoncé dans le même billet : un « Leak Finder » qui doit « combine frequency data with EV impact to pinpoint specific weaknesses », et un tableau de bord avec courbes de tendance de l'EV et du GTO score. — [GTO Wizard blog, HH Analyzer 2.0](https://blog.gtowizard.com/redefining-precision-introducing-hh-analyzer-2-0-and-much-more/)
- GTO Reports (21 mars 2025) : VPIP, PFR, RFI, Limp, Squeeze, 3-Bet, 4-Bet, 5-Bet comparés à des références GTO ; affichage absolu ou relatif (écart) ; rouge = au-dessus de GTO, bleu = en dessous ; « Statistical confidence indicators highlight low-sample areas (<200 hands) » ; ventilation par position et matrice position-vs-position ; exemple : 4-bet 20,1 % vs 15,5 % GTO. Cash game et préflop uniquement à cette date. — [GTO Wizard blog, GTO Reports](https://blog.gtowizard.com/major-upgrade-gto-reports-have-arrived-plus-tons-of-new-features/)
- Mise à jour du 24 sept. 2025 : panneau « Mistakes » préflop (« the top 10 hands where you lost the most EV » pour une stat donnée, triées par EV loss en bb) et vue flop « Compare your stats vs. GTO benchmarks across flop situations » avec « sample-size tooltips and insufficiency indicators ». — [GTO Wizard blog, Redesigned Analyzer & Upgraded GTO Reports](https://blog.gtowizard.com/redesigned_analyzer_and_upgraded_gto_reports/)
- Conseils d'usage GTOW : trier par plus grosses pertes d'EV ; « Your biggest losses were not necessarily your biggest mistakes ». — [GTO Wizard Help, Tips & Tricks](https://help.gtowizard.com/tips-and-tricks-to-study-analyzed-hands/)
- Statistiques de pratique GTOW : nombre de mains/coups, erreurs, GTOW score, EV loss (bb et % pot), « frequency difference ». — [GTO Wizard Help, Measure Performance](https://help.gtowizard.com/measure-performance/)
- PokerTracker 4 LeakTracker : compare les statistiques du joueur à des plages de référence issues d'une base de joueurs gagnants, sous forme de graphiques (description par un revendeur, source secondaire). — [WorldPokerDeals, PokerTracker 4](https://worldpokerdeals.com/soft/trackers/poker-tracker-4)
- PokerSnowie : error rate par tour d'enchères, indépendant du résultat ; les erreurs river coûtent plus d'EV car le pot est plus gros. — [PokerSnowie manuel](https://www.pokersnowie.com/online-manual/import-and-analyze)
- Variance des résultats : un joueur meilleur de 10 mb/h (limit hold'em) a besoin de plus d'un million de mains pour être sûr à 95 % d'avoir gagné — d'où l'intérêt d'estimateurs fondés sur l'EV plutôt que sur les gains. — [Johanson et al., NIPS 2007](https://poker.cs.ualberta.ca/publications/NIPS07-rnash.pdf)
- Contrôle des comparaisons multiples (taux de fausses découvertes, Benjamini–Hochberg) et loi de Poisson-binomiale (somme de Bernoulli de probabilités différentes) : références standard. — [Wikipedia, False discovery rate](https://en.wikipedia.org/wiki/False_discovery_rate) ; [Wikipedia, Poisson binomial distribution](https://en.wikipedia.org/wiki/Poisson_binomial_distribution)

### Inferences
- **[PROPOSITION] Pipeline d'agrégation.**
  1. *Unité* = décision du héros, étiquetée par classe de nœud : street × position (SB/BB/BTN ; IP/OOP) × type de pot (limpé / SRP / 3-bet / all-in préflop) × rôle (agresseur / défenseur) × spot (open, limp, défense BB vs open, 3-bet, c-bet, face au c-bet, probe, river face à mise par tranche de taille, jam/call à tapis court par tranche de profondeur) × tranche de tapis effectif (5–10, 10–15, 15–25, 25–50, 50–100, 100–150 bb).
  2. *Par classe* : n décisions, ΔEV totale (bb), ΔEV moyenne et médiane, % d'erreurs et grosses erreurs, direction dominante de l'erreur (trop de fold / trop de call / trop de mise / trop passif).
  3. *Classement des fuites* par **EV totale perdue**, exprimée en bb/100 mains.
  4. *Phrases en clair* par gabarit, déclenchées seulement si l'évidence suffit : « Tu sur-paies les rivers face aux grosses mises (≥ 75 % pot) : 9 calls perdants sur 14 décisions, −6,3 bb au total ; GTO payait 4 de ces mains. »
- **[PROPOSITION] Test de fréquence correct à petit échantillon.** Ne pas comparer la fréquence du héros à la fréquence GTO *de la range* (« fold river 62 % vs GTO 48 % ») quand n est petit : les mains reçues ne sont pas représentatives. Comparer `k = Σ 1[action jouée = a]` à `E = Σ_i σ*(a | h_i, n_i)` (fréquence GTO **pour la main et le nœud réels** de chaque décision), variance sous H₀ `V = Σ_i p_i(1 − p_i)` (Poisson-binomiale), score `z = (k − E)/√V`. Afficher « 9 folds observés, 5,2 attendus en GTO avec tes mains ». Bien plus puissant, et insensible à la distribution des cartes.
- **Niveaux d'évidence affichés** : « piste » (n ≥ 8 et |z| ≥ 1,5), « probable » (n ≥ 20 et |z| ≥ 2), « établi » (n ≥ 50 et significatif après correction Benjamini–Hochberg sur l'ensemble des classes testées). En dessous : pas de phrase, seulement la liste des mains. Rétrécir les estimations par classe vers la moyenne globale du joueur (shrinkage bayésien empirique) pour le classement.
- **La détection par ΔEV est beaucoup moins bruitée que les résultats** : ΔEV par décision est déterministe à cartes données (aucune chance de tirage), seul l'échantillonnage des situations ajoute du bruit ; intervalle par bootstrap sur les mains. C'est ce qui rend un bilan utile dès 100–300 mains alors que le gain réel ne signifie rien à cette échelle.
- **Biais de sélection de la saisie manuelle.** Les mains mémorables sur-représentent gros pots, rivers et bad beats, et sous-représentent folds préflop et petits pots. Mesures :
  - champ obligatoire `mode_saisie` : *session complète* (toutes les mains d'une période) vs *main marquante* ; statistiques de fréquence et bb/100 calculés **uniquement** sur les blocs complets ;
  - sur les mains marquantes : seulement des métriques conditionnelles (ΔEV moyenne par décision dans la classe), jamais de fréquences ni de bb/100 ;
  - **coût standardisé** : `bb/100 estimé = Σ_classes (occurrences de la classe pour 100 mains en GTO-vs-GTO, tirées de la bibliothèque) × (ΔEV moyenne par décision observée dans la classe)` — repondération (post-stratification) qui corrige la sur-représentation des gros pots ;
  - mode « saisie éclair préflop » pour consigner toutes les mains d'une orbite ou d'une demi-heure ;
  - garder séparées les sources (live, en ligne saisi à la main, quiz, parties contre le bot) : les mains bot/quiz n'ont pas de biais de sélection et alimentent proprement les statistiques de fréquence.
- Les déviations exploitantes volontaires apparaissent comme des pertes d'EV (GTOW le signale) : permettre de marquer une décision « exploit assumé » pour l'exclure du classement des fuites, et l'évaluer contre le profil de l'adversaire.

### Gaps
- Le « Leak Finder » de GTOW était annoncé fin 2024 ; aucune note de version confirmant sa sortie ni sa méthode de calcul n'a été trouvée — état en novembre 2026 inconnu.
- Leak Buster, Hand2Note, Hold'em Manager : pas de documentation primaire consultée sur leurs seuils d'échantillon et leur présentation des fuites.
- Les seuils d'évidence proposés (n, z) sont des choix de conception à valider sur données réelles.

---

## B2. Modèle de données des mains stockées pour rendre ces analyses possibles

### Takeaway
Stocker les événements bruts (jetons) comme source de vérité, et à côté un enregistrement **par décision**, versionné par bibliothèque de solutions, contenant le nœud, la main, les fréquences GTO, l'EV de chaque action, la perte, la note, la méthode d'appariement (exact / traduit / re-résolu) et les étiquettes de classe. Les outils existants exposent précisément ces dimensions de filtrage.

### Cited Findings
- Dimensions de filtrage/tri de l'Analyzer GTOW : date, action préflop, type de jeu, position, agression préflop, EV loss, session, statut d'analyse, « went postflop » ; tableau des mains triable par EV loss, gains en bb, pot ; champs site / format / source. — [GTO Wizard blog, HH Analyzer 2.0](https://blog.gtowizard.com/redefining-precision-introducing-hh-analyzer-2-0-and-much-more/) ; [GTO Wizard blog, Redesigned Analyzer](https://blog.gtowizard.com/redesigned_analyzer_and_upgraded_gto_reports/)
- L'Analyzer conserve et affiche l'écart entre taille réelle et taille de la solution, ainsi qu'un statut par main (Analyzed / Non-existing GTO spot / Error) et la possibilité de changer de solution de référence. — [GTO Wizard Help, HH Analyzer](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/)
- Les grandeurs à stocker par décision sont directement disponibles dans le moteur : stratégie par main, EV par action et par main, poids normalisés des ranges. — [postflop-solver, doc API](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html)

### Inferences
**[PROPOSITION] Schéma logique (relationnel, SQLite/Postgres).**

| Table | Champs principaux |
|---|---|
| `session` | id, date, lieu/type (home game, en ligne saisi, bot, quiz), structure de blindes (niveaux), joueurs présents, `mode_saisie` (complète / mains marquantes), notes |
| `player` | id, nom, type (héros / ami / bot), profil courant (θ et incertitude) |
| `hand` | id, session_id, n° d'ordre, n_joueurs (2/3), SB/BB en jetons, positions, tapis de départ (jetons et bb), tapis effectif, cartes du héros, board, cartes adverses montrées (rare), résultat en jetons, tags libres, texte de saisie brut |
| `event` | hand_id, index, street, acteur, type (fold/check/call/bet/raise/all-in), montant jetons, montant bb, pot avant (bb), à payer (bb), taille en fraction du pot, tapis restants — **source de vérité**, jamais réécrite |
| `decision` (une ligne par action du héros, par version d'analyse) | hand_id, event_index, `library_version`, clé de solution (format, n_joueurs, tranche de tapis, ligne préflop, classe d'isomorphisme du board, chemin de nœud), `match_method` (exact / interpolé / voisin / re-résolu), détails de traduction (x réel, A, B, f), niveau de confiance (exact / approché), plancher de bruit ε, main du héros, poids GTO de cette main au nœud (drapeau hors range), `actions[]` = {libellé, taille, fréquence GTO pour la main, fréquence GTO de la range, EV en bb}, action jouée, EV max, EV jouée, **ΔEV (bb)**, **δ (% pot)**, **note**, sous-note de taille, résumé de la range adverse (référence vers un blob compressé de 1 326 poids, ou clé pour la recalculer), étiquettes de classe de nœud (cf. B1), drapeaux (ghostline adverse, exploit assumé) |
| `decision_exploit` | decision_id, profile_id et version, EV de chaque action contre le profil, meilleure action exploitante, gain vs action GTO, coût si le profil est faux (ΔEV GTO de cette action) |
| `villain_obs` (une ligne par action adverse) | hand_id, event_index, player_id, classe de nœud, action, tranche de taille, fréquence GTO de la range pour cette action (attendu), cartes montrées le cas échéant |
| `profile_state` | player_id, date, θ a priori / a posteriori, pseudo-comptes par classe, nombre d'observations |
| `leak_report` (vue matérialisée) | période, classe, n, ΔEV totale, bb/100 standardisé, k observé vs E attendu, z, niveau d'évidence |

- Règles : toute ligne `decision` est **recalculable** à partir de `event` + bibliothèque ; conserver l'historique des versions pour suivre les progrès sans mélanger des références différentes ; stocker les EV de toutes les actions (pas seulement la perte) pour pouvoir changer de barème sans re-solve ; index sur (classe de nœud, date) pour le bilan.

### Gaps
- Schéma interne de GTOW / des trackers non public ; la proposition ci-dessus est déduite des filtres visibles et des besoins de B1.
- Format de sérialisation des ranges (1 326 flottants par joueur et par nœud) et coût disque : à arbitrer avec le chercheur « stockage / bibliothèque ».

---

## C1. Bot GTO à partir d'une bibliothèque : échantillonnage, mises humaines hors arbre, suivi de range, vitesse, niveaux de difficulté

### Takeaway
Le bot GTO = tirage dans la stratégie mixte stockée pour sa main + suivi bayésien des deux ranges + traduction pseudo-harmonique **aléatoire** des tailles humaines, avec re-solve dès que possible parce que la traduction est structurellement exploitable (les bots à abstraction de l'ACPC perdaient plus de 3 000 mbb/main contre une meilleure réponse locale). Les « niveaux de difficulté » des trainers existants simplifient l'interface ou injectent des imperfections ; aucun éditeur ne documente de méthode ; l'approche principielle est une température sur les EV plus des fuites de profil.

### Cited Findings
- GTOW Trainer : « All players are simulated according to actual GTO frequencies » ; les trois niveaux **Standard / Grouped / Simple** portent sur la tâche du joueur (choisir la taille exacte ; choisir la catégorie small/medium/large/overbet ; choisir bet-raise / check-call / fold), le trainer sélectionnant l'action la plus fréquente du groupe ; modes Full Hand / Street / Spot ; pause après chaque action ou après chaque erreur ; jusqu'à 4 tables ; vitesses Normal / Fast / Turbo. — [GTO Wizard Help, How To Use the Trainer](https://help.gtowizard.com/how-to-use-the-trainer/)
- poker.academy : l'adversaire « answers from solver strategy at every node », option « Samples solver frequencies » ou « always most frequent ». — [poker.academy, Practice guide](https://poker.academy/blog/post/practice-full-hand-training-guide)
- Advanced Poker Training : bots MTT « GTO-style » avec 4 niveaux (easy, medium, hard, hardest), les bots faciles étant volontairement imparfaits (méthode non décrite). — [Advanced Poker Training blog](https://www.pokertraining.com/poker/blog/gto-style-mtt-bots-arrive-at-apt/)
- GTOW « Play Mode » : en mars 2025 le matchmaking est limité au format Heads-Up Hyper SnG ; il s'agit de parties contre des humains appariés par classement, chaque main étant analysée par le solveur après le match. — [GTO Wizard blog, GTO Reports](https://blog.gtowizard.com/major-upgrade-gto-reports-have-arrived-plus-tons-of-new-features/) ; [PokerListings](https://www.pokerlistings.com/news/gto-wizard-launches-free-1v1-poker-mode-a-new-way-to-practice-heads-up)
- Traduction aléatoire pseudo-harmonique en jeu réel (Claudico, 2015) et ses ratés : raise mappé vers le bas avec ~3 % de probabilité, pot mal perçu, erreurs « de faible probabilité » mais exploitables par des humains qui les cherchent. — [Ganzfried, arXiv:1510.08578](https://arxiv.org/abs/1510.08578)
- LBR (Lisý & Bowling) : borne inférieure d'exploitabilité obtenue en regardant un coup en avant et en supposant check/call ensuite, à partir de la range de l'adversaire. Résultats : Slumbot 2016 exploité de 4 020 ± 115 mBB/main (LBR limité à fold/call/pot/all-in sur turn-river), et « with 97.5% confidence, exploitability of each evaluated bot is over 3180 mBB/h », soit plus de 4 fois le coût de tout folder (750 mBB/main). — [Lisý & Bowling, arXiv:1612.07547](https://arxiv.org/abs/1612.07547)
- GTO Wizard AI « computes strategies in real-time » pour des profondeurs et tailles arbitraires, contrairement aux agents statiques à abstraction comme Slumbot, dont la méthode « limits its action space ». — [GTO Wizard Benchmark, arXiv:2603.23660](https://arxiv.org/abs/2603.23660)
- Purification / seuillage : arrondir à zéro les probabilités d'action sous un seuil puis renormaliser (seuil plus agressif sur les streets tardives) a été utilisé en compétition, et « a degree of thresholding has been demonstrated to actually reduce exploitability for a limit Texas hold 'em agent ». — [Ganzfried, arXiv:1510.08578](https://arxiv.org/abs/1510.08578)
- Réponse quantale : probabilité de choix croissante avec l'EV, paramètre de rationalité. — [Wikipedia, Quantal response equilibrium](https://en.wikipedia.org/wiki/Quantal_response_equilibrium)

### Inferences
- **Boucle du bot (lookup pur, réponse < 50 ms hors re-solve).** (1) identifier le nœud (tranche de tapis, ligne, board → classe d'isomorphisme) ; (2) si la dernière mise humaine est hors arbre : traduction **aléatoire** `f_{A,B}(x)` — un seul tirage par action, mémorisé pour le reste de la main ; (3) lire `σ*(· | main du bot)` et tirer l'action ; (4) convertir la taille choisie en fraction du **pot réel** ; (5) mettre à jour les deux ranges par Bayes (range du bot avec sa propre stratégie, range de l'humain avec la stratégie GTO du nœud mappé) — indispensable pour tout re-solve ultérieur et pour le débriefing ; (6) si le SPR réel dérive (> 15–20 %) ou si la street est la river/turn : re-solve du sous-jeu avec ranges suivies, pot et tapis exacts ; sinon spot voisin.
- Le délai de réponse n'est pas un sujet (lookup) ; ajouter éventuellement un délai artificiel court et constant pour le confort, sans corrélation avec la force de la main.
- **Exploitabilité due à la traduction** : inévitable hors re-solve (cf. LBR). Pour un outil d'étude c'est acceptable, mais l'utilisateur peut apprendre de mauvaises habitudes en exploitant des tailles bizarres : (i) enrichir les arbres aux tailles « home game » ; (ii) journaliser chaque traduction et son écart ; (iii) signaler dans le débriefing « le bot a approximé ta mise de 37 % pot par 33 % ».
- **[PROPOSITION] Niveaux de difficulté principiels.**

  | Niveau | Construction |
  |---|---|
  | GTO | tirage exact dans σ* |
  | GTO simplifié | purification (action la plus fréquente, ou seuillage à 10–15 %) et tailles réduites à 1–2 par nœud — plus lisible, légèrement exploitable |
  | Régulier imparfait | réponse quantale `σ ∝ (σ* + ε₀)·exp((Q − Q_max)/(τP))` avec τ faible : petites erreurs proportionnées à leur coût |
  | Récréatif | profil « fish » (incitations call/donk, sous-bluff river) + τ plus élevé |
  | Profils d'amis | paramètres θ du joueur (cf. A4/C2) |

  Éviter le bruit uniforme (« joue au hasard x % du temps ») : il produit des erreurs irréalistes (fold des nuts) ; la pondération par perte d'EV garde un bot crédible.
- Les niveaux « Simple / Grouped » de GTOW sont une difficulté **côté interface** : à reprendre pour le quiz (choisir d'abord le type d'action, puis la taille).
- Débriefing optionnel après chaque main : réutiliser tel quel le pipeline de notation (A1–A3), les décisions du bot n'étant pas notées.

### Gaps
- PokerSnowie, Postflop+, GTO Sensei, PeakGTO, Lucid Poker : aucune documentation trouvée sur la façon dont leurs bots sont affaiblis ou paramétrés.
- Méthode d'APT pour ses bots « easy » : non décrite.
- Existence d'un mode GTOW « jouer contre un bot profilé » (hors Trainer/Practice) en novembre 2026 : non confirmée.

---

## C2. Bots « profils » : node locking, transformations par curseurs, meilleure réponse exploitante (exacte vs robuste), présentation « GTO dit X ; contre ce profil Y »

### Takeaway
Le node locking classique verrouille un nœud et laisse le reste de l'arbre **se réadapter des deux côtés**, ce qui modélise mal une fuite globale ; les solutions récentes sont le verrouillage de fréquence par incitation virtuelle et les profils par incitations sur tout l'arbre (GTOW 2025). Pour un outil personnel : fixer **toute** la stratégie adverse par transformation (A4), puis calculer la meilleure réponse en une passe d'arbre ; tempérer l'exploitation par un schéma RNR/DBR (probabilité p de confiance au modèle) et afficher le gain et le coût si le profil est faux.

### Cited Findings

**Node locking dans les solveurs**
- `postflop-solver` : `lock_current_strategy(&mut self, strategy: &[f32])` verrouille la stratégie du nœud courant ; tableau de taille `#actions × #mains` ; une main est verrouillée si une valeur est positive pour au moins une action (probabilités renormalisées), **les autres mains restent ajustables** (verrouillage partiel par combo) ; à appeler après l'allocation mémoire et avant le solve (panique si déjà résolu) ; `unlock_current_strategy()` et `current_locking_strategy()` existent. Documentation ajoutée par l'auteur en février 2023. — [postflop-solver, doc API](https://b-inary.github.io/postflop_solver/postflop_solver/struct.PostFlopGame.html) ; [postflop-solver, discussion #20](https://github.com/b-inary/postflop-solver/discussions/20)
- PioSOLVER : interface « node locking 2.0 » (sélection de mains, curseurs, verrouillage de toute la range ou de combos) ; après verrouillage on re-résout pour trouver l'équilibre des deux joueurs compte tenu de la partie verrouillée ; commandes de script UPI `lock_node`, `unlock_node`, `combo_lock_node`. — [PioSOLVER docs, Node Locking interface](https://piosolver.com/docs/viewer/node_locking/) ; [PioSOLVER docs, UPI Commands](https://piosolver.com/docs/upi/commands/)
- PioSOLVER 3.12 (28 oct. 2026) contient des correctifs sur le re-solve et les verrous. — [PioSOLVER blog](https://piosolver.com/blog/2026-10-28-piosolver-3.12/)
- Limites du nodelock d'un seul nœud : « If you force a solver to play badly, it will course-correct before and after nodes to minimize the damage » ; « We are not modeling some leak throughout the entire tree, but rather, just a specific point in the tree » ; « modern tools don't accommodate multi-street nodelocks effectively ». — [GTO Wizard blog, How Solvers Work](https://blog.gtowizard.com/how-solvers-work/)
- GTOW Nodelocking 2.0 (12 août 2025) : verrouillage des nœuds précédents ; bascule de verrouillage de combos (« all hands keep their strategy while solving » vs « only locked hands keep their strategy ») ; verrouillage de fréquence « Global Frequency » par « dynamic virtual bounty system », 3–6× moins exploitable que l'algorithme d'origine sur 100 rivers. — [GTO Wizard blog, Nodelocking 2.0](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims/)
- GTOW Profiles (15 oct. 2025) : tendances persistantes sur tout l'arbre via incitations en % du pot ; la réponse du solveur « is not a 'max exploit' in the purest sense » : elle punit les erreurs du profil sur la street courante mais « assumes the opponent will play perfectly on later streets », présenté comme plus robuste ; profils custom et granularité par street/nœud annoncés mais non disponibles à cette date. — [GTO Wizard blog, Profiles Explained](https://blog.gtowizard.com/profiles_explained_modeling_exploitable_opponents/)

**Meilleure réponse et robustesse**
- Une meilleure réponse à une stratégie fixe se calcule « in time linear in the size of the game tree » (≈ 10 minutes en 2009 sur un jeu abstrait de 6,45 × 10⁹ états). — [Johanson & Bowling, AISTATS 2009](https://proceedings.mlr.press/v5/johanson09a.html)
- Fragilité de la meilleure réponse pure : les réponses fréquentistes (FBR) exploitent fortement l'adversaire visé mais, contre les autres, « the off-diagonal of the crosstable is generally negative and occasionally by a large amount » ; conclusion des auteurs : « best response is, in practice, a brittle computation, and can perform poorly when the model is wrong ». À l'inverse, une stratégie d'équilibre ne battait un programme très exploitable (> 2 000 mb/h) que de 93 mb/h, d'où la recherche d'un compromis. — [Johanson et al., NIPS 2007](https://poker.cs.ualberta.ca/publications/NIPS07-rnash.pdf)
- RNR : équilibre du jeu restreint où l'adversaire joue σ_fix avec probabilité p ; la famille paramétrée par p échange exploitation contre exploitabilité. — [Johanson et al., NIPS 2007](https://poker.cs.ualberta.ca/publications/NIPS07-rnash.pdf)
- DBR : confiance par ensemble d'information fonction du nombre d'observations (0-10 Linear, s-Curve…), ce qui corrige le sur-apprentissage de RNR quand les données sont rares. — [Johanson & Bowling, AISTATS 2009](https://proceedings.mlr.press/v5/johanson09a.html)
- Portefeuille de réponses robustes pré-calculées sélectionnées en ligne (modélisation implicite). — [Bard et al., AAMAS 2013](https://poker.cs.ualberta.ca/publications/AAMAS13-modelling.pdf)
- Exploitation sûre : ne risquer que les gains déjà « offerts » par l'adversaire. — [Ganzfried & Sandholm, TEAC 2015](https://www.cs.cmu.edu/~sandholm/safeExploitation.teac15.pdf)
- CS-RNR (prépublication 2026, Leduc) : à estimateur et niveau p identiques, une « mixture par trajectoire » joue une stratégie d'exploitabilité 2,04 contre 0,15 pour CS-RNR, « because a trajectory mixture inherits the extreme exploitability of the best response it mixes in » ; chaque stratégie candidate y est auditée par une meilleure réponse sur l'arbre complet avant d'être jouée. — [arXiv:2607.28520](https://arxiv.org/abs/2607.28520)
- Mise en garde éditeur : la simulation « calling station » suppose encore quelques folds face à une mise pot river ; l'auteur avertit de ne pas compter dessus contre des humains. — [GTO Wizard blog, Exploiting Profiles: Episode I](https://blog.gtowizard.com/exploiting-profiles-episode-i-the-calling-station/)

### Inferences
- **Deux façons de fabriquer un bot profil.**
  1. *Transformation directe des tables* (A4) : toute la stratégie adverse est fixée, rien ne « se réadapte » ; coût nul à l'exécution ; c'est aussi la stratégie que joue le bot profil. Recommandé en V1.
  2. *Re-solve avec verrous / incitations* : plus cohérent sur plusieurs streets (le profil « sait » ce qu'il fera ensuite) mais coûte un solve par spot et par profil ; réalisable avec `lock_current_strategy` en parcourant et verrouillant **tous** les nœuds du joueur profilé (l'API verrouille le nœud courant ; rien n'indique une limite au nombre de nœuds — à vérifier par test), ou en ajoutant des incitations aux utilités dans un fork du moteur.
- **Le problème « les nœuds non verrouillés s'adaptent »** disparaît si l'on verrouille l'intégralité des nœuds de l'adversaire : le solve du héros converge alors vers la meilleure réponse, que l'on obtient plus simplement par une passe unique de meilleure réponse (même routine que le calcul d'exploitabilité).
- **[PROPOSITION] Trois réponses à calculer et afficher.**
  - `X` = action GTO (bibliothèque).
  - `Y_max` = meilleure réponse au profil : `argmax_a Q^profil(n,h,a)`, continuation = meilleure réponse en aval (max-exploit) ; une passe d'arbre.
  - `Y_rob` = réponse robuste type RNR/DBR : solve où l'adversaire joue `p·σ̃ + (1−p)·σ'` avec `σ'` libre — implémentable comme un verrou « partiel pondéré » à chaque ensemble d'information de l'adversaire ; `p` croissant avec le nombre d'observations (0-10 Linear : p = P_max·min(n,10)/10, P_max ≈ 0,5–0,8). Variante économique sans solve : exploiter sur la street courante en gardant la continuation GTO (c'est le choix de GTOW Profiles).
  - Affichage : « GTO : **check** (mix 70/30). Contre *Paul (paie trop)* : **mise 75 %** (+0,4 bb). Si le profil est faux (adversaire GTO) : −0,15 bb. Confiance : faible (12 mains observées). » Le « coût si faux » est simplement la ΔEV GTO de Y, déjà dans la bibliothèque.
- **Garde-fous contre la sur-exploitation.** N'afficher Y que si (gain contre profil) > max(0,1 bb ; 2 × coût si faux × (1 − confiance)) ; plafonner les curseurs ; rappeler que le profil vient de quelques dizaines de mains (A4) ; garder GTO comme recommandation principale (« outil avant tout généraliste »).
- Limite structurelle des incitations uniformes (mêmes bonus pour toutes les mains, reconnue par GTOW) : d'où le curseur séparé « bluff » ciblant les mains faibles dans la transformation A4.

### Gaps
- `postflop-solver` : compatibilité du node locking avec le mode compressé, et comportement avec de nombreux nœuds verrouillés simultanément (mémoire, convergence) : non documentés — à tester.
- GTO+ : documentation du node locking non consultée.
- Aucune mesure publiée du gain réel (bb/100) d'une réponse RNR/DBR contre des joueurs humains récréatifs en NLHE ; la littérature porte sur limit hold'em, Kuhn et Leduc.
- État en novembre 2026 des profils custom GTOW (annoncés comme priorité en oct. 2025) : non vérifié.

---

## C3. Évaluer le bot : Slumbot, GTO Wizard Benchmark, AIVAT, Local Best Response

### Takeaway
Les deux bancs publics (Slumbot, GTO Wizard Benchmark) sont **heads-up à 200 bb remis à zéro à chaque main** : inadaptés à un outil tournoi 5–150 bb et au 3-handed, utilisables au mieux comme test de fumée de la partie profonde. L'évaluation utile est interne : exploitabilité exacte des sous-jeux résolus, LBR contre le bot complet (traduction comprise) et AIVAT pour réduire d'un facteur ~10 le nombre de mains nécessaires.

### Cited Findings
- API Slumbot : requêtes HTTP POST JSON sur `/slumbot/api/login`, `/slumbot/api/new_hand`, `/slumbot/api/act` ; blindes 50/100, **tapis de 200 BB (20 000 jetons) remis à zéro après chaque main** ; actions codées `b200c/kk/kk/kb200` (k = check, c = call, f = fold, bN = mise à N jetons sur la street) ; `client_pos` 0 = grosse blinde. — [Slumbot, sample_api.py](https://www.slumbot.com/sample_api.py)
- GTO Wizard Benchmark (24 mars 2026) : API publique et cadre d'évaluation standardisé en HUNL, blindes 50/100, tapis de 200 bb réinitialisés à chaque main ; score AIVAT (bb/100 ajustés de la chance) et écart-type AIVAT renvoyés ; AIVAT y apporte une réduction d'un facteur trois de l'écart-type, soit dix fois moins de mains pour la même significativité. — [GTO Wizard Benchmark, arXiv:2603.23660](https://arxiv.org/abs/2603.23660)
- Référence de force : GTO Wizard AI a battu Slumbot (champion ACPC 2018) de 19,4 ± 4,1 bb/100 sur 150 000 mains (2022) ; un bon professionnel tourne autour de 5 bb/100 ; meilleur LLM testé : −16 ± 3,0 bb/100. — [GTO Wizard Benchmark, arXiv:2603.23660](https://arxiv.org/abs/2603.23660)
- AIVAT : estimateur **sans biais** utilisant une estimation heuristique de la valeur des états et la stratégie explicite d'un sous-ensemble des agents ; réduit la variance due au hasard *et* aux choix des joueurs de stratégie connue ; en no-limit, réduit le nombre de mains nécessaires « by more than a factor of 10 » ; avec des fonctions de valeur imparfaites, réduction de l'écart-type de 48 % à 75 % par rapport au simple décompte des jetons. — [Burch et al., arXiv:1612.06915](https://arxiv.org/abs/1612.06915)
- LBR : meilleure réponse approchée à un coup d'horizon (EV de chaque action en supposant check/call jusqu'à la fin, avec la range adverse courante), sans abstraction de cartes ; résultats moyennés sur 2 × 50 000 mains dupliquées ; plus efficace quand LBR ne choisit activement que sur turn-river. — [Lisý & Bowling, arXiv:1612.07547](https://arxiv.org/abs/1612.07547)
- Mesure standard de précision d'une solution : Nash Distance / exploitabilité en % du pot. — [GTO Wizard blog, How Solvers Work](https://blog.gtowizard.com/how-solvers-work/)

### Inferences
- **Inadéquation des bancs publics.** 200 bb cash sans remontée de blindes ≠ tournoi winner-take-all 5–150 bb ; aucun banc public trouvé pour les tapis courts ni pour le 3-handed. Slumbot ou le benchmark GTOW ne valident que le code de jeu (traduction, suivi de range) si l'on étend ponctuellement la bibliothèque à 200 bb ; le résultat attendu d'un bot à bibliothèque contre GTO Wizard AI est une perte, non un critère de réussite.
- **[PROPOSITION] Plan d'évaluation interne, sans dépendance externe.**
  1. *Par spot* : exploitabilité exacte de chaque sous-jeu résolu (sortie du solveur), stockée dans la bibliothèque — c'est aussi le plancher de bruit ε des notes.
  2. *Bot complet* : LBR contre le bot (traduction et replis compris), en mBB/main, avec les tailles de LBR choisies **hors arbre** pour mesurer le coût réel de la traduction ; comparer « traduction seule » vs « traduction + re-solve river/turn ».
  3. *Cohérence* : en auto-jeu, l'EV moyenne par position doit retrouver les valeurs racine de la bibliothèque (détecte les erreurs de mapping, de pot, de side pot).
  4. *Bot contre humain / contre bots profils* : AIVAT avec les EV de la bibliothèque comme fonction de valeur et la stratégie connue du bot — applicable car le bot est « agent de stratégie connue » ; mains dupliquées pour les matchs bot-contre-bot.
  5. *Bots profils* : vérifier que la meilleure réponse gagne bien l'EV annoncée contre le profil (simulation), et mesurer ce qu'elle perd contre le bot GTO (coût de sur-exploitation).
- En 3-handed, l'exploitabilité n'a pas la même interprétation ; se limiter aux contrôles 3 et 4 et à des « tests de bon sens » (ranges de push/fold contre tables publiées, à la charge du chercheur validation).

### Gaps
- Conditions d'accès et limites d'usage de l'API GTO Wizard Benchmark (minimum de mains, quota mensuel, CGU pour un usage personnel) : une source secondaire évoque un minimum de 2 500 mains et un plafond de 100 000 mains/mois, non vérifiés dans l'article — voir [PokerListings](https://www.pokerlistings.com/news/gto-wizard-ai-beat-all-major-llms-in-poker-is-the-game-over).
- Conditions d'utilisation de l'API Slumbot (limites de débit, usage autorisé) : non documentées dans le fichier d'exemple.
- Aucune implémentation open source d'AIVAT ou de LBR pour NLHE prête à l'emploi n'a été recherchée ici (hors périmètre ; à vérifier par le chercheur « briques existantes »).
