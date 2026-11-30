# Tapis courts et préflop (NLHE HU et 3-handed, chipEV, sans ante, 5–150 bb) — état au 30 novembre 2026

Conventions de ces notes :
- **[calcul propre]** = vérification numérique faite pendant cette recherche (petit solveur jam/fold CFR+ en Python/numpy sur la table d'equities exactes publique de G. Irving). Ce ne sont pas des chiffres publiés : ils sont rangés dans « Inferences » et sont reproductibles.
- **[estimation]** = ordre de grandeur avec l'arithmétique montrée.
- **(extrait de moteur de recherche)** = la page source a renvoyé 403/404 à la consultation directe ; l'affirmation vient du résumé de recherche et doit être re-vérifiée.
- Valeurs en bb par main, relatives au tapis avant pose des blindes (SB qui fold = −0,5 bb).

---

## 1. Push/fold (jam/fold) heads-up : Sklansky-Chubukov vs Nash, domaine de validité, calcul

### Takeaway
Le jam/fold HU est un jeu 169×169 résolu exactement en moins d'une seconde par profondeur ; les nombres de Sklansky-Chubukov (S-C) sont une borne « main face visible » beaucoup trop serrée par rapport au vrai Nash. Le jam/fold est quasi optimal jusqu'à ~6–7 bb effectifs (résultat prouvé), raisonnable jusqu'à ~10 bb, et devient clairement perdant au-delà : il faut un arbre limp/min-raise dès ~8–10 bb.

### Cited Findings
- HoldemResources publie le chart Nash push/fold HU (SB : push ou fold ; BB : call ou fold), avec un onglet **« No Ante »** et un onglet « Ante 10% ». Chaque case donne le tapis effectif maximal (en bb) auquel la main est poussée / payée ; chart affiché jusqu'à 20 bb, **données brutes téléchargeables de 1 à 200 bb par pas de 0,05 bb**. — [HoldemResources HU Nash](https://www.holdemresources.net/hune)
- Valeurs lues sur l'onglet No Ante (lecture automatique, à re-contrôler sur la page) : A2o push 20+ / call 15,8 ; K2s push 19,3 / call 10,7 ; 22 push 20+ / call 15,0 ; JTs push 20+ / call 18,0 ; 72o push 1,6 / call 2,6 ; 32o push 1,4 / call 2,6 ; exemples donnés par la page : T3s push 7,7 ; Q2o call 5,6. — [HoldemResources HU Nash](https://www.holdemresources.net/hune)
- Pièges signalés par la page : certaines mains ont un **intervalle de push non connexe** (ex. 63s poussée entre 7,1 et 5,1 bb puis sous 2,3 bb) ; le chart **omet les stratégies mixtes** ; les charts d'autres sources (SNGPT, *Mathematics of Poker*) diffèrent légèrement à cause des choix de simplification. La page dit que le push-or-fold n'est typiquement recommandé que jusqu'à ~10 bb et qu'au-dessus de 20 bb c'est « presque certainement une mauvaise idée ». Solution calculée et publiée en 2007, inspirée de *Mathematics of Poker* (Chen & Ankenman). — [HoldemResources HU Nash](https://www.holdemresources.net/hune)
- Définition S-C : tapis maximal avec lequel pousser depuis la SB est rentable **en supposant que la BB connaît notre main et joue parfaitement contre elle** (paie avec toutes les mains meilleures, se couche sinon), sans ante, en bb de tapis effectif. Exemples : AQs 137 ; A8o 36 ; K9o 18 ; J7s 9 ; 98s 8 ; 86s 5 ; exemple travaillé de l'article : K6o poussable à 13,3 bb ou moins. — [PokerListings, « A Fail-Safe, Profitable Strategy »](https://www.pokerlistings.com/poker-strategies/tournament-nl-holdem/a-fail-safe-profitable-strategy-for-some-parts-of-poker-tournaments)
- Les S-C sont décrits comme des **bornes inférieures** (« beaucoup trop serrés dans la plupart des cas réalistes ») ; une règle empirique citée est de multiplier par 1,5 avec antes. — [PokerStrategy, Nash Ranges for Push-or-Fold](https://www.pokerstrategy.com/strategy/sit-and-go/1779/) (extrait de moteur de recherche, article partiellement payant)
- Résultat prouvé (Miltersen & Sørensen, AAMAS 2007, rapporté par Ganzfried & Sandholm) : tournoi HU SB = 300 / BB = 600, **8 000 jetons au total (13,3 bb en jeu, donc ≤ 6,67 bb effectifs)** ; si G(i, s) est le tournoi où le joueur i est restreint au jam/fold et l'autre non, V1 + V2 ≥ 0,986 : **aucun joueur ne gagne plus de 0,014 de probabilité de victoire en déviant du jam/fold**. États discrétisés par multiples de 50 jetons. — [Ganzfried & Sandholm, AAMAS 2008, §3](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf) ; référence de l'article original : [researchr MiltersenS07](https://researchr.org/publication/MiltersenS07)
- Mêmes auteurs (via G&S) : la stratégie optimale utilise **très peu de randomisation** (au plus une main mixte par joueur et par état) ; il **n'existe pas de classement fixe des mains** (A poussée et B couchée à un tapis, l'inverse à un autre) ; la stratégie optimale d'une **main isolée de cash game est presque identique à celle du tournoi** en HU. — [Ganzfried & Sandholm, AAMAS 2008, §3](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- Solutions GTO Wizard « GTO, no ante » en HU : à **10 bb**, la SB a un VPIP d'environ **88 %** dont seulement **~22 % d'all-in** (le reste = limps et petites relances) ; à 20 bb, les mains à forte equity min-raisent surtout, les mains moyennes mixent limp/raise, les mains faibles limpent ; à 16 bb la fréquence de min-raise baisse. — [GTO Wizard, « Isolating Limpers in Short Stack HU », 26 sept. 2025](https://blog.gtowizard.com/isolating_limpers_in_short_stack_hu/)
- Analyse PokerStrategy (calcul à la main, non solveur) : à 7–10 bb la petite relance reste souvent viable ; ce n'est que vers **~6 bb** que toute relance engage le tapis et que shove/fold deviennent les seules options ; les antes rendent l'open-shove plus attractif. — [PokerStrategy, Critical analysis of the 10 BB shove/fold rule](https://www.pokerstrategy.com/strategy/sit-and-go/critical-analysis-10bb-shove-fold-rule/)
- Table d'equities all-in préflop exactes pour toutes les paires de mains : 169 classes, 14 196 paires non ordonnées distinctes, **C(48,5) = 1 712 304 boards par confrontation, 87,3 milliards de parties** au total ; ~45 min sur un portable 4 cœurs 2,3 GHz (OpenMP), ~16 min en OpenCL GPU, **~5 min** après optimisation (~0,5 milliard d'évaluations/s). Données : `exact.txt` (victoires/défaites/égalités en fractions exactes), code open source. — [G. Irving, « Exact poker win probabilities »](https://naml.us/post/exact-poker-probabilities/) ; [exact.txt](https://raw.githubusercontent.com/girving/poker/master/exact.txt) ; [github.com/girving/poker](https://github.com/girving/poker)

### Inferences
- **[calcul propre] Validation du pipeline.** CFR+ (regret matching+, moyenne linéaire) sur 169×169 classes, pondération exacte par nombre de paires de combos compatibles (card removal : matrice de poids 169×169 sommant à 1326×1225), equities = (win + tie/2) de `exact.txt`. Le résultat reproduit le chart HoldemResources : K2s poussée à 19 bb mais pas à 20 (seuil publié 19,3) ; K2s payée à 10 mais pas à 15 (10,7) ; A2o payée à 15 mais pas à 19 (15,8) ; JTs non payée à 19 (18,0) ; ranges à 10 bb = **push 58,3 % / call 37,4 %**. Conclusion : la table 169×169 pondérée suffit, une matrice 1326×1326 n'apporte rien en jam/fold HU (les stratégies ne dépendent que de la classe).
- **[calcul propre] Valeur du jeu jam/fold pour la SB (bb/main) et largeur des ranges :**

| Tapis eff. (bb) | Valeur SB jam/fold | Push SB | Call BB |
|---|---|---|---|
| 3 | +0,052 | 77,8 % | 92,3 % |
| 5 | +0,056 | 71,5 % | 62,1 % |
| 7 | +0,017 | 66,3 % | 48,6 % |
| 8 | −0,004 | 61,9 % | 45,0 % |
| 10 | −0,045 | 58,3 % | 37,4 % |
| 12 | −0,083 | 53,2 % | 33,0 % |
| 15 | −0,127 | 45,7 % | 28,5 % |
| 20 | −0,183 | 40,2 % | 21,7 % |
| 25 | −0,229 | 36,3 % | 17,3 % |
| 30 | −0,269 | 32,8 % | 14,8 % |
| 40 | −0,324 | 24,9 % | 11,1 % |
| 50 | −0,360 | 20,1 % | 8,8 % |

  La valeur jam/fold de la SB s'annule vers **7,8 bb** (7,5 bb : +0,006 ; 7,8 bb : −0,0001 ; 8 bb : −0,004).
- **Quantification de la perte d'EV du jam/fold (borne, pas mesure).** La valeur de la SB dans le jeu complet est ≥ sa valeur jam/fold (la restriction ne peut que lui nuire, la BB n'ayant que call/fold face à un jam). Si l'on admet que la SB (bouton, position postflop) a une valeur GTO ≥ 0 dans le jeu complet — hypothèse usuelle mais non sourcée ici — la perte du jam/fold pur est **au moins ≈ 0,045 bb/main (4,5 bb/100) à 10 bb, 0,13 à 15 bb, 0,18 à 20 bb, 0,23 à 25 bb**. La vraie perte = (valeur GTO du jeu complet) − (valeur jam/fold) : à mesurer avec l'arbre complet du module.
- Recommandation de périmètre : jam/fold pur comme **solution exacte et instantanée ≤ ~7 bb**, comme « réponse approchée immédiate » entre 7 et ~12 bb, et seulement comme sous-arbre (branches jam / call-vs-jam) au-delà. Le fait qu'à 10 bb la solution GTO ne jamme que ~22 % pour 88 % de VPIP montre que les fréquences jam/fold sont déjà très différentes du GTO à 10 bb, même si la perte d'EV reste faible.
- **[calcul propre] S-C recalculés avec la même table** (unité bb, SB face visible) : KK 477 ; AKs 278 ; QQ 239 ; AKo 166 ; AQs 137,4 ; A8o 36,0 ; 22 24,6 ; A2o 23,1 ; JTs 18,5 ; K9o 18,3 ; K2s 13,9 ; K6o 13,8 ; J7s 9,1 ; 98s 8,1 ; 86s 5,0 ; 72o 1,6 ; 32o 1,4. Concordance avec les valeurs PokerListings (137 / 36 / 18 / 9 / 8 / 5 ; K6o 13,8 recalculé, cohérent avec l'exemple à 13,3 bb). Écart S-C vs Nash : 98s, 86s, J7s, K9o, A8o sont des pushes Nash à 20 bb [calcul propre] alors que S-C les limite à 8 / 5 / 9 / 18 / 36 bb. Certaines tables S-C circulent avec des valeurs doubles (AKs « 554 », KK « 954 », contre 277 et 477 bb ici ; une table trouvée par le moteur de recherche donne bien AKs = 277) : il s'agit probablement de tapis exprimés en dollars avec blindes 1 $/2 $ (explication non sourcée) ; source de confusion à documenter. S-C n'est utile que comme test unitaire et comme borne « pousser est rentable même face visible ».
- **[calcul propre] Temps de calcul :** construction des poids + parsing 0,5 s ; à 10 bb, exploitabilité 3,4e-4 bb après 100 itérations (0,04 s), 4e-5 bb après 300 itérations (0,12 s), < 1e-5 bb après 1 000 itérations (0,45 s), numpy mono-thread non optimisé. 25 profondeurs × 3 000 itérations = 35 s. **[estimation]** grille complète façon HoldemResources (1–200 bb par 0,05 bb = 3 981 points) × 0,12 s ≈ 8 min en numpy ; quelques secondes en Rust. Le jam/fold HU peut donc être résolu à la demande sur le VPS pour le tapis exact (pas besoin d'interpoler).
- Taille de la table d'equities HU : 169×169 = 28 561 flottants → **114 Ko en float32** (`exact.txt` fait 1,76 Mo en texte). Une table 1326×1326 ferait 1 758 276 entrées ≈ 7 Mo en float32, inutile ici.

### Gaps
- Aucun tableau publié trouvé donnant la **perte d'EV (bb/100) du jam/fold contre la solution HU complète à 10/15/20/25 bb** ; les chiffres de Will Tipton (*Expert Heads Up NLHE* vol. 1) n'ont pas pu être consultés en ligne. À mesurer soi-même.
- Le PDF original de Miltersen & Sørensen (itu.dk) renvoie 404 ; le résultat 0,986 est cité via Ganzfried & Sandholm.
- Les tables jam/fold de Chen & Ankenman (*Mathematics of Poker*) ne sont pas en ligne ; HoldemResources indique seulement qu'elles diffèrent légèrement par simplification.
- Dépôt `rt500/Heads-Up-Push-or-Fold` (solveur Nash open source cité par les moteurs de recherche) : 404 à la consultation, non vérifié.

---

## 2. Jam/fold à 3 joueurs (Ganzfried & Sandholm) et chipEV vs probabilité de victoire en winner-take-all

### Takeaway
G&S résolvent un tournoi 3 joueurs **avec paiements 50/30/20** par fictitious play (boucle interne) + value/policy iteration sur 946 états de tapis ; ils donnent aussi l'équilibre « main isolée » (= chipEV), qui est exactement ce dont le projet a besoin et qui supprime toute la boucle externe. En winner-take-all, ICM donne P(victoire) = part des jetons, donc chipEV est l'approximation cohérente avec ICM ; les écarts connus viennent des blindes à poser, de la position et du skill, et ne pèsent qu'aux tapis très courts.

### Cited Findings
- Jeu étudié : 3 joueurs, **13 500 jetons au total, SB = 300, BB = 600** (22,5 bb en jeu ; paramètres de fin de SNG PokerStars), aucune ante dans le modèle décrit, paiements **50 $/30 $/20 $**. État = (x1 bouton, x2 SB, x3 BB), tapis multiples de 300 (= 0,5 bb), somme 13 500 → **946 états non terminaux** ; les états à 2 joueurs sont terminaux (résolus par la méthode HU). — [Ganzfried & Sandholm, AAMAS 2008](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf) ; [IJCAI 2009](https://www.ijcai.org/Proceedings/09/Papers/034.pdf)
- Espace de stratégie par état : 169 mains ; **169 information sets pour le bouton, 2×169 pour la SB, 3×169 pour la BB** (soit 6×169 = 1 014 probabilités de jam par état). — [AAMAS 2008, §5.1](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- Algorithme VI-FP : boucle interne = fictitious play (smoothed) à chaque état en prenant les valeurs des états futurs comme paiements terminaux ; boucle externe = itération sur les valeurs, **initialisées par ICM** ; arrêt quand aucune valeur ne bouge de plus de δ. Le fictitious play n'a pas de garantie de convergence à 3 joueurs, mais **si les distributions empiriques convergent, le profil limite est un équilibre de Nash**. — [AAMAS 2008, §5](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- Résultats : équilibre approché avec ε = 0,001 $ (boucle interne) et δ = 0,05 ; **21 itérations externes de plusieurs heures chacune** ; le fictitious play converge en quelques centaines d'itérations pour ε = 0,001 $ et en moins de 100 pour ε = 0,01 $. Vérification ex post : aucun joueur ne gagne plus de **0,0488 $** (pool de 100 $) en déviant, depuis n'importe quel état. — [AAMAS 2008, §7](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- IJCAI 2009 : VI-FP **peut converger vers un non-équilibre** (exemple : valeurs initiales trop hautes → tout le monde fold) ; procédure de vérification ex post (MDP induit + policy iteration) confirmant ε ≈ 0,049 $ ; nouveaux algorithmes **PI-FP** (policy iteration externe) et FP-MDP, qui ne peuvent converger que vers un équilibre. Sur **16 processeurs 3 GHz**, une itération externe de VI-FP/PI-FP prend ~2 h ; PI-FP atteint ε = 0,05 $ le plus vite, VI-FP met presque 3× plus longtemps, FP-MDP n'y arrive pas en 20 h. — [Ganzfried & Sandholm, IJCAI 2009](https://www.ijcai.org/Proceedings/09/Papers/034.pdf)
- Coût des equities 3-way : un « rollout 11 cartes » (6 cartes privées + 5 board) a pris **un mois sur 16 processeurs** malgré l'exploitation des symétries de couleurs ; sortie = pour chaque triplet de mains, la distribution sur **13 issues** (ordres d'arrivée avec égalités). Table réduite de 169³×13 ≈ 63 M d'entrées à **≈ 11 M d'entrées** par indexation de multisets (« 881805×13 » dans l'article). — [AAMAS 2008, §6](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- G&S calculent aussi l'équilibre d'une **main isolée de cash game** (1 jeton = 1 $, ε = 0,01 $) aux mêmes paramètres. À tapis égaux 4 500 (7,5 bb chacun), probabilités totales tournoi / main isolée : bouton jam **0,376 / 0,355** ; SB jam après jam 0,088 / **0,234** ; SB jam après fold 0,652 / **0,633** ; BB après jam-fold 0,145 / **0,308** ; BB après fold-jam 0,273 / **0,466** ; BB après jam-jam 0,021 / **0,197**. Conclusion des auteurs : à 3 joueurs, tournoi payé et main isolée **diffèrent fortement** (jeu bien plus agressif en main isolée), contrairement au HU. — [AAMAS 2008, §7.2, Table 2](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- Comme en HU : pas de classement fixe des mains et très peu de randomisation à 3 joueurs. — [AAMAS 2008, §8](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- HU : la probabilité de gagner le tournoi est « très proche » de s_i/(s_1+s_2), identique à la ruine du joueur à pile ou face ; « jetons et argent coïncident à deux joueurs » mais pas nécessairement à plus de deux **avec une échelle de paiements** (exemple 5000/4900/100 avec 50/30/20). — [AAMAS 2008, §3–4](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- ICM : « la chance de chaque joueur de finir 1er est proportionnelle à son nombre de jetons » ; les formules Harville-Malmuth ne coïncident avec la ruine du joueur qu'à 2 joueurs et donnent à 3+ « des probabilités trompeuses, mais approximent correctement le paiement espéré » ; ICM ignore le skill ; pour 3–4 joueurs la ruine du joueur se résout exactement par éléments finis. — [Wikipedia, Independent Chip Model](https://en.wikipedia.org/wiki/Independent_Chip_Model)
- Diaconis & Ethier (ruine du joueur à 3) : ICM est jugé **inadéquat pour les probabilités d'ordre d'élimination** ; un ajustement par régression est proposé. — [arXiv:2011.07610](https://arxiv.org/abs/2011.07610)
- Argument d'indifférence donnant f(x) = x (probabilité de gagner = part des jetons) : (1−f(x))(−x) + f(x)(1−x) = 0. — [Gilbert, « The Independent Chip Model and Risk Aversion », arXiv:0911.3100](https://arxiv.org/pdf/0911.3100.pdf) (extrait de moteur de recherche)
- Limites d'ICM mesurées par G&S (avec 50/30/20) : sur 946×3 = 2 838 valeurs, 2 104 s'écartent d'ICM de moins de 0,5 $, 626 de 0,5–1 $, **108 de 1–3 $**. Cas extrême (300 / 12 300 / 900) : ICM donne 28,85 $ à la BB contre 25,86 $ à l'équilibre, parce qu'ICM ignore que la BB doit **poser 2/3 de son tapis en blindes à la main suivante**. — [AAMAS 2008, §7.1, Table 1](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- FGS (« Future Game Simulation », HRC et ICMIZER) : alternative à ICM qui corrige son **aveuglement positionnel** en simulant les mains suivantes (profondeur n = n mains d'avance) ; recommandé quand les blindes sont hautes ; plus lent qu'ICM. — [ICMIZER, How FGS works](https://icmizer.com/en/blog/how-fgs-future-game-simulation-calculator-works) ; [fil de support HRC sur PokerStrategy](https://www.pokerstrategy.com/forum/poker-tools-1361/official-support-thread-holdemresources-calculator-213128/paged/24/) (extraits de moteur de recherche)

### Inferences
- **Simplification en winner-take-all.** Avec un seul prix, l'equity ICM = prix × P(1er) = prix × part des jetons : fonction **linéaire** des jetons, donc maximiser l'equity ICM d'une main = maximiser le chipEV. Plus généralement, si le jeu futur est « équitable » (le tapis de chaque joueur est une martingale), P(gagner tous les jetons) = part des jetons pour tout nombre de joueurs (arrêt optionnel) ; la critique de Diaconis-Ethier vise l'ordre d'élimination (2e/3e), sans objet quand seul le 1er est payé. chipEV est donc l'approximation cohérente — et il supprime la boucle externe de G&S : **chaque triplet de tapis devient un jeu indépendant à une main**, comme leur « single hand of a cash game ».
- **Réserves à écrire dans le rapport :** (1) blindes à poser et position à la main suivante (effet FGS) : significatif seulement quand un tapis vaut ≤ 2–3 bb, cf. l'exemple 300/12 300/900 ; (2) avantage de skill (ICM l'ignore) ; (3) à 3 joueurs l'équilibre de Nash n'est ni unique ni « sûr » (collusion implicite, pas de garantie de valeur) ; (4) fictitious play/CFR sans garantie de convergence à 3 joueurs → toujours calculer ex post le gain de déviation unilatérale de chaque joueur (facile en jam/fold : best response exacte sur 1 014 information sets).
- Scripts de vérification utilisés pour les [calcul propre] (éphémères, non livrés) : `/tmp/claude-1001/-home-elie-poker-solver-research/f08dc055-0a27-464b-aab8-cf0b45316ae0/scratchpad/scripts/pf.py` et `/tmp/claude-1001/-home-elie-poker-solver-research/f08dc055-0a27-464b-aab8-cf0b45316ae0/scratchpad/scripts/pf2.py` ; la méthode décrite au §1 suffit à les réécrire.
- **Cible de validation directe** pour un solveur jam/fold 3 joueurs chipEV sans ante : la colonne « single hand » de la Table 2 de G&S à 7,5/7,5/7,5 bb (0,355 / 0,234 / 0,633 / 0,308 / 0,466 / 0,197).
- **[estimation] Table d'equities 3-way.** Nombre de multisets de 3 classes parmi 169 : C(171,3) = 818 805 (l'article imprime « 881805 », probable coquille ou convention différente) ; ×13 issues ≈ 10,6 M d'entrées ≈ 43 Mo en float32. Coût brut : C(52,2)·C(50,2)·C(48,2)/6 = 305 377 800 triplets de mains × C(46,5) = 1 370 754 boards ≈ 4,2×10^14 boards ; au débit d'Irving (~0,5 milliard d'évaluations de main/s sur un portable de 2013) ≈ 2,5×10^6 s ≈ 29 jours sans symétries ; ÷ ~20 avec isomorphismes de couleurs → **~1–2 jours de CPU portable**, moins sur M2. Alternatives : Monte Carlo (10^5 boards par triplet → erreur-type ≈ 0,15 point d'equity) ou MCCFR échantillonnant directement les donnes (pas de table).
- **[estimation] Coût par état jam/fold 3 joueurs :** chez G&S, ~2 h × 16 cœurs / 946 états ≈ 2 cœur-minutes par état (CPU 3 GHz de 2009, plusieurs centaines d'itérations de fictitious play). En chipEV (une seule passe) : ~1 000 états ≈ 30 cœur-heures de 2009, soit quelques heures sur un M2 (accès table dominant).

### Gaps
- Pas de source trouvée traitant explicitement « chipEV vs probabilité de victoire en winner-take-all à 3 joueurs » avec des chiffres d'erreur (les mesures de G&S portent sur 50/30/20). L'ampleur de l'effet blindes/position en winner-take-all 3-handed reste à mesurer (possible : value iteration à la G&S avec paiement 1/0/0 sur une petite grille, et comparer au chipEV).
- La documentation HRC consultée (pages /docs) ne décrit pas FGS ; les éléments FGS viennent d'ICMIZER et de forums.
- Pas de table publique d'equities all-in 3-way par classes trouvée.

---

## 3. Arbres préflop complets 5–150 bb (HU et BTN/SB/BB) : actions standard et outils existants

### Takeaway
Les outils commerciaux convergent vers deux familles : (i) MCCFR + abstraction postflop par buckets (HRC, MonkerSolver, Simple Preflop) et (ii) CFR + réseau de valeurs (GTO Wizard AI, « en secondes », HU jusqu'à 250 bb, multiway depuis février 2026). Les bibliothèques publiées donnent des précédents utiles de grilles (HU SNG 1–72 bb en 45 profondeurs ; Spins 1–25 bb en 28 profondeurs + 187 à 600+ configurations asymétriques).

### Cited Findings
- **Actions HU observées dans les solutions GTO Wizard (no ante)** : à 20 bb, SB = fold / limp / min-raise ; la BB isole un limp avec all-in, gros (à 6 bb) ou petit (à 3 bb) ; à 10 bb, tailles d'iso 2,5 bb, 4 bb et all-in (10 bb) ; SB all-in ≈ 22 %, VPIP ≈ 88 %. — [GTO Wizard, Isolating Limpers in Short Stack HU](https://blog.gtowizard.com/isolating_limpers_in_short_stack_hu/)
- **Spins (3-max) GTO Wizard** : open SB au choix 2,5x, 2,25x, 2x, 2x+limp ou « GTO » (taille variable selon la profondeur) ; solutions « Research » préflop-only avec beaucoup plus de tailles pour étudier le sizing ; solutions symétriques + **plus de 600 situations de tapis asymétriques** (ex. 5-20-20, y compris bouton short) ; précision annoncée 0,1 %–0,017 % du pot ; format Spin + Ante séparé (ante 0,17 bb/joueur, départ 16 bb). — [GTO Wizard, New Spins solutions, 23 févr. 2023](https://blog.gtowizard.com/new-spins-solutions-study-plans-and-ev-comparison/)
- **Grilles GTO Wizard (page d'état, publiée en mars 2021, sans date de mise à jour)** : Spin & Go General/Complex **1–25 bb, 28 profondeurs** ; « General – varying stacks » **187 configurations** (ex. BTN 10 / SB 4 / BB 10), précision 0,25 % du pot ; **HU SNG General 1–72 bb, 45 profondeurs** (inclut des tapis en demi-blindes), précision 0,075–0,25 % du pot ; HU SNG Complex 1–25 bb, 30 profondeurs. — [GTO Wizard, Status and info about our solutions](https://blog.gtowizard.com/status-and-info-about-our-solutions/)
- **GTO Wizard AI HU preflop solver (31 oct. 2023)** : résout le préflop HU « en quelques secondes », arbre de mises personnalisable, **tapis jusqu'à 250 bb**, antes optionnelles, avec ou sans limps, nodelocking ; réservé à l'abonnement Elite ; entraîné spécifiquement sur du NLHE HU. — [GTO Wizard blog](https://blog.gtowizard.com/introducing-gto-wizard-ai-heads-up-preflop-solver/)
- **GTO Wizard multiway preflop (3 févr. 2026)** : jusqu'à 9 joueurs, approche hybride « CFR traditionnel + estimation de valeur par réseau de neurones » entraîné en self-play, **tapis exacts en jetons par joueur**, tailles d'open personnalisées, complete SB, un limper, Chip EV supporté, résolution « en secondes » ; **accès gratuit pour les spots jusqu'à 10 bb**. — [GTO Wizard blog](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)
- **HRC (Holdem Resources Calculator)** : tailles préflop exprimables en bb, en multiple de la relance précédente ou en % du pot (recommandation : bb pour les opens, multiplicateur/% pot pour 3-bet/4-bet/5-bet) ; « All-in Threshold % » convertit une relance en all-in au-delà d'une fraction du tapis effectif ; « Add All-in SPR » ajoute l'all-in sous un SPR donné ; mode postflop « Off » = pots joués en check-down, à réserver au push/fold. — [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/)
- HRC, abstraction postflop : buckets **imperfect recall**, de 64 à 16k (Classic plafonné à 256) ; défaut Pro **1024 / 256 / 256** (flop/turn/river), hausses suggérées 2048/512/512 ou 4096/1024/1024, « au-delà de 4k rarement nécessaire », privilégier le flop ; les abstractions tiennent compte de la réalisation d'equity sur les streets futures (réf. Johanson et al. 2013). — [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/) ; [HRC v3 release](https://www.holdemresources.net/blog/2023-hrc-v3-release/)
- HRC Classic : limite de **25 000 nœuds**, présentée comme suffisante avec postflop simple jusqu'à **~25–30 bb de tapis moyen** ; Pro sans limite (99,99 $/an vs 299,99 $/an). Une page revendeur annonce 50 000 nœuds pour Classic. — [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/) ; [HRC v3 release](https://www.holdemresources.net/blog/2023-hrc-v3-release/) ; contredit par [PokerStrategy, page produit HRC](https://www.pokerstrategy.com/poker-software-tools/holdem-resources-calculator/)
- HRC, convergence : « Convergence Indicator » heuristique (stabilité des stratégies préflop) ; CI < 10 par défaut (ranges d'open stables, lignes rares non convergées), CI < 5 bon pour la plupart des spots, CI 2–3 rendements décroissants. Aucun temps ni nombre d'itérations publié. — [HRC, Monte Carlo sampling](https://holdemresources.net/docs/monte-carlo-sampling/)
- HRC reconnaît que ses stratégies postflop vues depuis un calcul préflop sont « pour exploration seulement » (abstraction forte) et que les solveurs HU spécialisés font mieux en postflop HU simple. — [HRC, Postflop Calculations](https://holdemresources.net/docs/postflop/)
- **MonkerSolver** : Hold'em et Omaha depuis n'importe quelle street, **nombre quelconque de joueurs**, « techniques d'abstraction » ; minimum **8 Go de RAM**, la taille d'arbre résoluble croît avec la RAM, le temps avec le CPU ; 499 €. La page de comparaison d'abstractions ne donne que des ratios en limit hold'em face à Cepheus (abstraction « 30/Large » = 1/19 000 du jeu complet sans erreur nette ; « 30/None » = 1/1 150 000 avec erreurs préflop visibles). — [MonkerWare, solver](https://monkerware.com/solver.html) ; [MonkerWare, compare](https://monkerware.com/compare.html)
- **Simple Preflop Holdem** : 2 à 10 joueurs, abstractions postflop au niveau réglable, modèles ChipEV ou ICM, **16 Go de RAM requis**, Windows 64 bits uniquement, 250 $/an, installeur d'essai gratuit. — [SimplePoker](https://simplepoker.com/en/Solutions/Simple_Preflop_Holdem)
- **PioSOLVER** : le solveur préflop est dans l'édition Edge, avec 64 Go recommandés selon un guide tiers. — [vip-grinders](https://www.vip-grinders.com/?p=144391) (source secondaire, fiabilité moyenne)

### Inferences
- **Jeux d'actions proposés par profondeur (synthèse à valider par expérimentation) :**
  - HU ≤ 7 bb : fold / jam (+ limp SB en option) ; BB : call / fold, jam sur limp.
  - HU 7–15 bb : SB fold / limp / min-raise (2x) / jam ; BB vs limp : check / iso ~2,5–3 bb / jam ; BB vs min-raise : fold / call / jam ; SB vs iso : fold / call / jam. Pas de 3-bet non all-in (le « All-in Threshold » de HRC formalise cette règle).
  - HU 15–30 bb : idem + 3-bet non all-in de la BB (~3x l'open) au-dessus de ~20 bb, 4-bet = jam ; iso en deux tailles.
  - HU 30–150 bb : open 2–2,5x (+ limp), 3-bet ~3,5–4x hors de position, 4-bet ~2,2–2,5x, 5-bet jam ; tailles de 3-bet/4-bet exprimées en multiplicateur.
  - 3-handed : BTN fold / min-raise (2–2,3x) / jam (≤ ~15 bb) (+ limp BTN en option aux tapis très courts) ; SB vs fold comme en HU hors de position (limp / 2–2,5x / jam) ; SB et BB vs open : fold / call / 3-bet / jam ; squeeze = jam sous ~25 bb.
- Les deux précédents de grille (45 profondeurs HU pour 1–72 bb ; 28 profondeurs + 187 à 600+ triplets en Spins) montrent qu'une bibliothèque de l'ordre de **50 profondeurs HU et de quelques centaines de triplets 3-handed** est jugée suffisante par le leader commercial.
- Le module préflop gratuit de GTO Wizard (≤ 10 bb, tapis exacts, Chip EV, jusqu'à 9 joueurs) est le meilleur oracle de validation 3-handed tapis courts, à utiliser à la main et hors partie.

### Gaps
- Aucun chiffre public trouvé sur RAM/temps de MonkerSolver ou Simple Preflop pour un arbre préflop HU ou 3-max à 25/50/100 bb (pages officielles muettes, fils 2+2 en 403, Reddit inaccessible).
- Tailles préflop exactes des bibliothèques GTO Wizard HU SNG/Spins par profondeur (seuils limp → raise → jam) : non publiées dans les pages consultées, visibles seulement dans l'application.
- Un résumé de recherche mentionne une extension récente des Spins GTO Wizard à 33 bb (25 bb pour Spin + Ante) avec 90 et 360 nouvelles solutions : **URL primaire non retrouvée, non vérifié**. Les pages consultées ne disent pas explicitement que les solutions Spins/HU SNG sont en chipEV.
- Fréquences d'open-jam BTN 3-handed par profondeur : pas de chart no-ante public chiffré trouvé hors Table 2 de G&S (7,5 bb : 35,5 %).

---

## 4. La difficulté centrale : donner des valeurs postflop à l'arbre préflop

### Takeaway
Cinq options existent ; pour un outil personnel sur 8–24 Go, la combinaison réaliste est (a) all-in-equity exact pour les branches jam, (b) MCCFR avec buckets postflop pour tout le reste, et (d) sous-ensembles de flops résolus finement uniquement comme contrôle ou pour l'analyse postflop. (e) les réseaux de valeurs sont l'état de l'art commercial mais demandent un entraînement lourd.

### Cited Findings
- **(a) All-in equity / check-down.** HRC « Postflop: Off » joue les pots en check-down et le réserve explicitement au push/fold ou aux lignes qui ne dépendent pas du postflop. Avant l'ajout du postflop, HRC évaluait le postflop en check-down forcé, ce qui **sur-évaluait les flat calls**. — [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/) ; [fil de support HRC](https://www.pokerstrategy.com/forum/poker-tools-1361/official-support-thread-holdemresources-calculator-213128/paged/24/) (extrait de moteur de recherche)
- **(b) Buckets + Monte Carlo.** C'est l'approche de HRC (imperfect recall, 64 à 16k buckets, défaut 1024/256/256), de MonkerSolver et de Simple Preflop ; HRC précise que les grosses abstractions ont plus de potentiel de précision mais demandent plus d'échantillonnage, et que le postflop exige des échantillons plus grands que le préflop. — [HRC v3 release](https://www.holdemresources.net/blog/2023-hrc-v3-release/) ; [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/) ; [MonkerWare](https://monkerware.com/solver.html) ; [SimplePoker](https://simplepoker.com/en/Solutions/Simple_Preflop_Holdem)
- **(d) Sous-ensembles de flops (PioSOLVER).** 22 100 flops, 1 755 stratégiquement distincts ; sous-ensembles publiés de **25, 49, 75, 95 et 184 flops** (l'article dit 75, pas 74), obtenus par recherche aléatoire (mutation + conservation des améliorations) minimisant un écart quadratique sur un mélange d'equities (vs range complète, vs 50 %, vs AA…) et d'EV réelles tirées de solutions sur les 1 755 flops, avec jeux d'entraînement/test séparés. Le sous-ensemble de 103 flops de Will Tipton est jugé équivalent à leurs 25 flops et nettement moins bon que leurs 50+ ; le 184 « performs really well ». **Aucune erreur chiffrée n'est donnée** (graphiques seulement). Mise à jour : le dossier `preflop_subsets` de l'installation contient des sous-ensembles améliorés de **3 à 362 flops**. — [PioSOLVER blog, Flop Subsets, 5 nov. 2015](https://piosolver.com/blog/2015-11-05-flop-subsets/)
- Même article : faire tenir même des jeux très simples avec postflop complet demande « quelques téraoctets de RAM », d'où l'intérêt des sous-ensembles. — [PioSOLVER blog](https://piosolver.com/blog/2015-11-05-flop-subsets/)
- Indications des développeurs Pio sur 2+2 (2016–2022) : ~40 flops pour une vue d'ensemble, **60–70 pour une solution raisonnablement précise, 74 « presque parfait en pratique »** ; **64 Go de RAM limitent à ~60–70 flops pour un HU 100 % vs 100 %** ; précision préflop à exprimer en bb/100, **2–3 bb/100 suffisant** pour la plupart des usages ; les poids servent à l'agrégation et au solve préflop et ne sont pas des fréquences d'apparition ; depuis la v1.10 seuls les sous-ensembles recommandés sont livrés. — [2+2, Piosolver preflop solving](https://forumserver.twoplustwo.com/15/poker-theory-amp-gto/piosolver-preflop-solving-1809016/) ; [2+2, fil PioSOLVER](https://forumserver.twoplustwo.com/167/poker-software/piosolver-postflop-equilibrium-solver-holdem-1516187/index148.html) (extraits de moteur de recherche, pages en 403)
- **(e) Réseaux de valeurs.** GTO Wizard : préflop HU en secondes jusqu'à 250 bb (2023), puis multiway par « CFR + estimation de valeur neuronale » entraînée en self-play sur des milliards de mains avec tapis/blindes/antes variés (2026). — [GTO Wizard HU preflop](https://blog.gtowizard.com/introducing-gto-wizard-ai-heads-up-preflop-solver/) ; [GTO Wizard multiway](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)

### Inferences
- **Tableau de décision (jugements à confirmer par prototype) :**

| Option | Précision attendue | Calcul / RAM | Faisable sur 8 Go / 24 Go |
|---|---|---|---|
| (a) equity all-in seule | Exacte pour jam/call ; fausse dès qu'un flop est vu (sur-évalue limp/call) | ms à s, < 1 Mo | Oui partout (y compris VPS) |
| (b) MCCFR + buckets | Bonne pour les ranges préflop ; stratégies postflop grossières | min à heures ; 0,1–2 Go HU tapis courts, plus à 3 joueurs/profond | Oui HU ≤ 150 bb ; 3-handed ≤ ~40 bb sur 8 Go, plus profond plutôt sur 24 Go |
| (c) facteurs EQR | Moyenne ; dépend d'un calibrage par position/SPR/classe de main | ms | Oui ; utile comme réponse instantanée « approchée » |
| (d) sous-ensemble de flops plein détail | La meilleure hors réseau (2–3 bb/100 visés) | ~1 Go par flop chez Pio (64 Go ≈ 60–70 flops) | Non tel quel sur 8/24 Go, sauf arbres très réduits (≤ 25 flops, 1 taille) |
| (e) réseau de valeurs | État de l'art (GTO Wizard) | Entraînement très lourd, inférence rapide | Entraînement hors budget ; RTX 2080 envisageable seulement pour un petit réseau HU tapis courts |

- **[estimation] Mémoire de (b) en implémentation maison**, 8 octets par (information set, action) (regret + moyenne en float32), 3 actions par nœud, buckets 1024/256/256 : HU tapis court, ~15 lignes préflop menant à un flop × ~10 nœuds d'action flop × 1024 × 3 × 8 o ≈ 3,7 Mo ; turn : 15 × 100 × 256 × 3 × 8 ≈ 9 Mo ; river : 15 × 1 000 × 256 × 3 × 8 ≈ 92 Mo → **~100 Mo**. Recoupement : la limite HRC Classic de 25 000 nœuds (jugée suffisante jusqu'à ~25–30 bb) × 256 buckets × 3 actions × 8 o ≈ 154 Mo. À 100–150 bb avec 2 tailles par street, compter ×10 à ×50 → 1–5 Go HU (limite pour le M2 8 Go, à faire sur la VM 24 Go). 3-handed : ×10–30 selon le nombre de lignes multiway autorisées.
- Tables de buckets : le mapping (main, board) → bucket se stocke par classe canonique ; les décomptes canoniques souvent cités (1 286 792 flop, 13 960 050 turn, 123 156 254 river, isomorphisme de mains de Waugh) donneraient ≈ 2,6 Mo + 28 Mo + 246 Mo à 2 octets : **chiffres cités de mémoire, non re-vérifiés dans cette recherche**.
- Hybride recommandé : sous ~12–15 bb, la plupart des pots sont all-in avant le flop ou joués à SPR < 3 ; (a) pour les branches jam + (b) avec peu de buckets donne l'essentiel de la précision. L'option (d) reste pertinente pour **valider** quelques profondeurs (ex. HU 20 bb avec 25 flops à une taille) si le solveur postflop HU du projet sait enchaîner un solve préflop sur sous-ensemble.
- (c) EQR : aucun jeu de facteurs public et validé n'a été trouvé ; à calibrer contre (b), ce qui en fait au mieux un niveau « réponse instantanée approchée » de l'interface.

### Gaps
- Listes de flops + poids des sous-ensembles Pio (25/49/75/95/184) : non reproduites dans l'article ; elles sont dans le dossier `preflop_subsets` d'une installation PioSOLVER (licence payante). Précision chiffrée par sous-ensemble : non publiée.
- Le « ~1 Go par flop » est une déduction du chiffre 2+2 (64 Go ↔ 60–70 flops, HU 100 % vs 100 %, tailles et profondeur non précisées) et non une donnée Pio documentée.
- Aucun benchmark public comparant (b), (c), (d) et (e) sur un même spot préflop HU ou 3-max tapis courts.

---

## 5. Discrétisation des profondeurs (HU) et des combinaisons de tapis (3-handed) : tailles de grille, temps, stockage

### Takeaway
En HU, ~45–50 profondeurs non uniformes suffisent (pas de 1 bb jusqu'à 25 bb, plus large ensuite), et le jam/fold se calcule au tapis exact. À 3 joueurs en chipEV, plafonner le plus gros tapis au deuxième réduit le cube N³ à (3N² − N)/2 triplets : quelques centaines de configurations, soit le même ordre que les 187 à 600+ de GTO Wizard. Le stockage préflop est négligeable (kilo-octets par arbre).

### Cited Findings
- Précédents commerciaux : HU SNG General **1–72 bb en 45 profondeurs** (avec demi-blindes aux tapis très courts) ; HU SNG Complex 1–25 bb en 30 profondeurs ; Spins **1–25 bb en 28 profondeurs** + **187 configurations asymétriques** (2021), puis **600+** (2023). — [GTO Wizard, Status](https://blog.gtowizard.com/status-and-info-about-our-solutions/) ; [GTO Wizard, New Spins solutions](https://blog.gtowizard.com/new-spins-solutions-study-plans-and-ev-comparison/)
- HoldemResources : jam/fold HU tabulé de **1 à 200 bb par pas de 0,05 bb**. — [HoldemResources HU Nash](https://www.holdemresources.net/hune)
- G&S : pas de **0,5 bb** (300 jetons) sur la somme fixe de 22,5 bb → 946 triplets. — [AAMAS 2008](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- Les Spin & Go démarrent typiquement à **25 bb**. — [SoMuchPoker, Best Spin and Go Tools 2026](https://somuchpoker.com/news/the-best-spin-and-go-tools-2026)
- Le multiway preflop de GTO Wizard accepte des tapis exacts en jetons par joueur (pas de grille côté utilisateur, grâce au réseau de valeurs). — [GTO Wizard multiway](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)

### Inferences
- **[calcul propre] Vitesse de variation des ranges jam/fold HU** (tableau du §1) : le range de push perd ~2,6 points par bb entre 5 et 15 bb (71,5 % → 45,7 %), ~0,9 point/bb entre 15 et 25 bb, ~0,65 point/bb entre 25 et 50 bb ; le range de call perd ~4,9 points/bb entre 5 et 10 bb, puis ~1,8 (10–15), ~1,1 (15–25) et ~0,35 (25–50). D'où un pas fin en bas, large en haut.
- **Grille HU proposée (46 points) [estimation]** : 5–25 bb par pas de 1 (21) ; 27,5–50 par 2,5 (10) ; 55–100 par 5 (10) ; 110–150 par 10 (5). Jam/fold : résolu au tapis exact à la demande, ou pré-tabulé par 0,1 bb de 1 à 25 bb (241 profondeurs × 2 tables × 169 octets ≈ **81 Ko**).
- **Réduction 3-handed en chipEV [inférence].** Dans une main isolée, les jetons du plus gros tapis au-delà du deuxième ne peuvent jamais être misés : on normalise (a, b, c) en plafonnant le maximum au deuxième plus grand. Le nombre de triplets sur une grille de N valeurs où le maximum est atteint au moins deux fois vaut Σ_{m=1..N}(3m − 2) = **(3N² − N)/2**. Exact en chipEV par main (c'est précisément ce que l'hypothèse chipEV autorise) ; faux dans un modèle à valeurs futures type G&S.

| Schéma de grille par joueur | N | Cube N³ | Triplets normalisés (3N² − N)/2 |
|---|---|---|---|
| 1–25 bb par 1 bb | 25 | 15 625 | 925 |
| 5–25 bb par 1 bb | 21 | 9 261 | 651 |
| {5,6,7,8,9,10,12,14,16,18,20,25,30,40,50,75,100,150} | 18 | 5 832 | 477 |
| {5,7,9,11,13,16,20,25,35,50,100,150} | 12 | 1 728 | 210 |

  La grille à 12 valeurs (210 triplets) est du même ordre que les 187 + 28 solutions Spins de GTO Wizard en 2021 ; celle à 21 valeurs (651) que leurs 600+ de 2023.
- **Stockage [estimation].** Jam/fold 3 joueurs : 6×169 = 1 014 probabilités par état → 1 Ko en uint8 ; 925 états ≈ **0,94 Mo** (≈ 5 Mo avec les EV par action en float16). Arbre préflop HU complet : ~15 nœuds de décision à ≤ 25 bb (30–60 à 100 bb+) × 169 mains × ~4 actions × 3 octets (fréquence uint8 + EV float16) ≈ 30 Ko (≤ 120 Ko profond) par profondeur → **< 5 Mo pour 46 profondeurs**. Arbre préflop 3-handed : ~150 nœuds × 169 × 3 actions × 3 octets ≈ 228 Ko par triplet → **~150 Mo pour 651 triplets**, ~50 Mo pour 210. La bibliothèque préflop tient donc entièrement en RAM sur le VPS (2,3 Go libres) ; le coût est dans le calcul, pas dans le stockage.
- **Temps [estimation] :** jam/fold HU = secondes pour toute la grille ; jam/fold 3 joueurs = quelques heures CPU pour ~1 000 triplets une fois la table 3-way disponible (§2) ; arbres complets avec postflop bucketé = inconnue principale, à mesurer sur un prototype (les outils du marché ne publient pas de temps).

### Gaps
- Aucune source ne justifie quantitativement une grille (erreur d'EV en fonction du pas) ; les grilles commerciales sont des faits accomplis non documentés. Test proposé : résoudre deux profondeurs voisines et mesurer la perte d'EV quand on joue la stratégie de l'une à l'autre.
- Les profondeurs exactes des 45 points HU SNG et des 28 points Spins de GTO Wizard ne sont pas listées publiquement.
- Composition exacte (quels triplets) des 187 / 600+ configurations asymétriques : non publiée.

---

## 6. Interpolation entre profondeurs / plus proche voisin

### Takeaway
Aucune littérature ni documentation d'outil trouvée sur l'interpolation de stratégies entre tailles de tapis ; les outils de bibliothèque servent le point de grille choisi et les outils « AI » re-résolvent au tapis exact. Les propriétés connues du jam/fold (pas de classement fixe des mains, intervalles non connexes, très peu de mixage) rendent l'interpolation de fréquences risquée près des seuils.

### Cited Findings
- Pas de classement fixe des mains d'un tapis à l'autre et au plus une main mixte par joueur et par état (HU) ; mêmes phénomènes à 3 joueurs. — [Ganzfried & Sandholm, AAMAS 2008, §3 et §8](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- Intervalles de push non connexes (63s : 7,1–5,1 bb puis < 2,3 bb) et stratégies mixtes omises dans les charts simplifiés. — [HoldemResources HU Nash](https://www.holdemresources.net/hune)
- GTO Wizard contourne le problème par résolution au tapis exact avec réseau de valeurs (HU jusqu'à 250 bb ; multiway avec tapis exacts en jetons). — [GTO Wizard HU preflop](https://blog.gtowizard.com/introducing-gto-wizard-ai-heads-up-preflop-solver/) ; [GTO Wizard multiway](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)
- HRC recalcule chaque main avec ses tapis réels (arbre configuré par main) plutôt que d'interpoler. — [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/)

### Inferences
- Stratégie conseillée : (1) jam/fold HU et 3-handed re-résolus au tapis exact (ms à secondes) : pas d'interpolation ; (2) arbres complets : stocker les **EV par action** en plus des fréquences et interpoler linéairement les EV entre les deux profondeurs encadrantes, puis recalculer le coup recommandé ; afficher le badge « approché » et signaler les mains dont le meilleur coup diffère entre les deux voisins (« main seuil ») ; (3) ne jamais interpoler à travers un changement de structure d'arbre (profondeur où une taille devient all-in, où le 3-bet non all-in apparaît) : faire coïncider ces ruptures avec des points de grille ; (4) à 3 joueurs, interpolation barycentrique sur les triplets normalisés voisins, sinon plus proche voisin en distance relative (log des tapis), en priorisant l'exactitude du plus petit tapis effectif.
- L'erreur de plus proche voisin se borne empiriquement par le test du §5 (jouer la stratégie de la profondeur d contre la best response à d ± pas).

### Gaps
- « Je n'ai trouvé aucune source fiable » sur l'interpolation de stratégies préflop entre profondeurs (ni article académique, ni doc d'outil). Point à traiter comme risque et à valider expérimentalement.

---

## 7. Spécificités sans ante et références de validation publiées

### Takeaway
Le format du projet (sans ante, chipEV, 2–3 joueurs) correspond aux formats HU SNG et Spin & Go, bien couverts : chart Nash HU No Ante de HoldemResources (données brutes 1–200 bb), solutions « GTO, no ante » de GTO Wizard, tables single-hand de G&S pour le 3-way, et le solveur préflop gratuit ≤ 10 bb de GTO Wizard.

### Cited Findings
- HoldemResources sépare explicitement les solutions **No Ante** et Ante 10 % et fournit les données brutes 1–200 bb (pas 0,05) ; outils gratuits associés : HU Push/Fold Tables, Nash Calculator, ICM Equity Calculator. — [HoldemResources HU Nash](https://www.holdemresources.net/hune) ; [HRC docs](https://www.holdemresources.net/docs)
- Les antes rendent l'open-shove plus attractif (meilleure cote, plus d'argent mort) ; sans ante, à 10 bb un min-raise poussé dessus laisse un pot de 12,5 bb pour 8 bb à payer. — [PokerStrategy, Critical analysis of the 10 BB shove/fold rule](https://www.pokerstrategy.com/strategy/sit-and-go/critical-analysis-10bb-shove-fold-rule/)
- GTO Wizard distingue Spin & Go (sans ante) et Spin & Go + Ante (0,17 bb/joueur, 16 bb) ; les solutions HU courtes de l'article cité sont légendées « GTO, no ante ». — [GTO Wizard, New Spins solutions](https://blog.gtowizard.com/new-spins-solutions-study-plans-and-ev-comparison/) ; [GTO Wizard, Isolating Limpers](https://blog.gtowizard.com/isolating_limpers_in_short_stack_hu/)
- GTO Wizard multiway preflop : Chip EV, antes paramétrables, tapis exacts, **gratuit jusqu'à 10 bb**. — [GTO Wizard multiway](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)
- G&S : tables de probabilités de jam par main (arrondies à 1 %) pour 3 joueurs à 7,5 bb chacun, SB 300 / BB 600 **sans ante**, en tournoi (Tables 5–10) et en **main isolée** (Tables 11–16), plus agrégats de la Table 2. — [AAMAS 2008, §7.2](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf)
- SnapShove : ranges shove / call / reshove issues d'un « équilibre de Nash ChipEV » ; gratuit = 1 calcul par jour ; la page ne précise ni le nombre de joueurs ni les options d'ante. — [SnapShove](https://www.snapshove.com/)
- ICMIZER 2 est utilisé en mode chip-EV pour le 3-handed et le HU en Spins. — [SoMuchPoker](https://somuchpoker.com/news/the-best-spin-and-go-tools-2026)
- Equities exactes préflop pour tests unitaires (AA vs KK, etc.) : `exact.txt`. — [github.com/girving/poker](https://github.com/girving/poker)

### Inferences
- Sans ante, le pot de départ n'est que de 1,5 bb : les ranges d'open/jam sont plus serrés que dans les charts MTT avec BB ante (2,5 bb de pot de départ). **Ne pas valider contre des charts MTT** ; n'utiliser que des références HU SNG / Spins / « no ante ».
- Batterie de validation proposée : (1) equities : comparaison exacte à `exact.txt` ; (2) S-C recalculés (valeurs du §1) ; (3) jam/fold HU : seuils HoldemResources No Ante sur les 169 mains pour pusher et caller + ranges 58,3 %/37,4 % à 10 bb ; (4) jam/fold 3 joueurs : Table 2 « single hand » de G&S ; (5) arbres complets HU 10/16/20 bb : ordres de grandeur GTO Wizard (VPIP SB ≈ 88 % et jam ≈ 22 % à 10 bb) ; (6) 3-handed ≤ 10 bb : comparaisons ponctuelles manuelles avec le solveur gratuit GTO Wizard ; (7) toujours : exploitabilité / gain de déviation calculé en interne.

### Gaps
- Pas de chart public gratuit et chiffré d'arbre complet (limp/raise) HU ou 3-max sans ante par profondeur : les solutions sont derrière les applications (GTO Wizard, packs de charts payants).
- Capacités exactes du Nash Calculator gratuit de HoldemResources (chipEV, 3 joueurs sans ante) et du niveau gratuit d'ICMIZER : non vérifiées.
- Différence chiffrée ante vs no-ante sur les ranges (en points de range par profondeur) : non trouvée dans une source ; calculable directement avec le solveur jam/fold (onglet Ante 10 % de HoldemResources comme contrôle).

---

## 8. Ramener une taille irrégulière (ex. open 3,7x) sur l'arbre préflop résolu

### Takeaway
La référence académique est le pseudo-harmonic mapping (Ganzfried & Sandholm, IJCAI 2013), conçu pour des bots ; pour un outil d'étude avec un arbre préflop minuscule, mieux vaut re-résoudre le sous-arbre avec la taille réelle quand c'est bon marché, et sinon interpoler les réponses entre les deux tailles encadrantes.

### Cited Findings
- Pseudo-harmonic mapping : pour une mise adverse x entre deux tailles A < B de l'abstraction (en fractions du pot), probabilité de mapper x sur A : **f(x) = (B − x)(1 + A) / ((B − A)(1 + x))** ; dérivé de l'équilibre d'un jeu simplifié, moins exploitable que les mappings antérieurs, Lipschitz-continu en A et B. — [Ganzfried & Sandholm, IJCAI 2013](https://ijcai.org/proceedings/2013/29) ; [cours Sandholm, CMU](https://www.cs.cmu.edu/~sandholm/cs15-888F26/Lecture_15_game%20abstraction2.pdf) ; [Ganzfried, arXiv:1510.08578](https://arxiv.org/pdf/1510.08578)
- Le même article montre des paradoxes : inclure des actions sous-optimales et exclure des actions optimales de l'abstraction peut améliorer la performance. — [IJCAI 2013](https://ijcai.org/proceedings/2013/29)
- HRC paramètre les tailles en bb / multiplicateur / % du pot et convertit en all-in au-delà d'un seuil de tapis : l'arbre est reconstruit par main avec les tailles réelles. — [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/)
- GTO Wizard permet des tailles d'open personnalisées et l'édition de nœuds après résolution. — [GTO Wizard HU preflop](https://blog.gtowizard.com/introducing-gto-wizard-ai-heads-up-preflop-solver/) ; [GTO Wizard multiway](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)

### Inferences
- Règles proposées : (1) convertir jetons → bb, puis taille → fraction du pot ; (2) si la taille engage plus d'un seuil du tapis effectif (ex. ≥ 40–50 %), la traiter comme un jam (analogue du « All-in Threshold % ») ; (3) tapis courts (≤ ~15 bb) : re-résoudre le sous-arbre de réponse avec la taille exacte (réponses essentiellement fold / call / jam ; avec valeurs all-in + buckets c'est rapide) ; (4) sinon, interpoler les EV des réponses entre les tailles encadrantes avec le poids pseudo-harmonique f(x), **de façon déterministe** (mélange pondéré, pas de tirage aléatoire : c'est un outil d'analyse, pas un bot), avec badge « approché » ; (5) noter que la taille irrégulière est elle-même une déviation : l'EV perdue par le joueur qui l'a choisie se lit en comparant à la meilleure taille de l'arbre.
- Exemple chiffré : open à 3,7 bb sur pot de 1,5 bb, soit une relance de 2,7 bb au-dessus du call ; entre les tailles d'arbre 2 bb et 2,5 bb il n'y a pas d'encadrement par le haut : le voisin supérieur est le jam. Prévoir une taille « grosse » (3–4x) dans l'arbre des profondeurs ≥ 15 bb uniquement pour servir de borne de mapping aux parties entre amis.

### Gaps
- Pas de source sur la qualité de l'action translation spécifiquement **préflop tapis courts** (les travaux portent sur 200 bb, bots ACPC).
- Convention exacte du pseudo-harmonic pour une relance préflop (définition de « taille en fraction du pot » face aux blindes) : à fixer par le développeur ; non spécifiée dans les sources consultées.

---

## 9. Chiffres concrets récapitulatifs (temps, RAM, tailles)

### Takeaway
Tout le jam/fold (HU et 3 joueurs) tient en mégaoctets et en secondes à heures de calcul sur le matériel disponible ; pour les arbres préflop complets, les outils du marché ne publient presque aucun temps : les seuls repères sourcés sont des limites de RAM, et le budget réel devra être mesuré sur prototype.

### Cited Findings
- Equities HU exactes 169×169 : 87,3 milliards de parties, 5–45 min sur un portable de 2013. — [G. Irving](https://naml.us/post/exact-poker-probabilities/)
- Jam/fold 3 joueurs (tournoi 946 états, 2008–2009) : table 3-way = 1 mois × 16 processeurs ; résolution = 21 itérations externes de plusieurs heures (VI-FP) ; ~2 h par itération externe sur 16 processeurs 3 GHz. — [AAMAS 2008](https://aamas.csc.liv.ac.uk/Proceedings/aamas08/proceedings/pdf/paper/AAMAS08_0313.pdf) ; [IJCAI 2009](https://www.ijcai.org/Proceedings/09/Papers/034.pdf)
- HRC : limite mémoire par défaut **4 Go** ; réglage conseillé MaxRAMPercentage 75 % sur 8 Go, 80 % sur 16 Go, 85 % sur 32 Go ; garder 1–2 Go hors heap ; ajouter les données de stratégie postflop **double** à peu près la taille du calcul. — [HRC, First Steps](https://holdemresources.net/docs/first-steps/) ; [HRC, Memory limit](https://holdemresources.net/docs/memory-limit/) ; [HRC, Postflop](https://holdemresources.net/docs/postflop/)
- HRC Classic : 25 000 nœuds, ~25–30 bb de tapis moyen avec postflop simple. — [HRC, Tree Configuration](https://www.holdemresources.net/docs/tree-config/)
- MonkerSolver : 8 Go minimum ; Simple Preflop : 16 Go requis. — [MonkerWare](https://monkerware.com/solver.html) ; [SimplePoker](https://simplepoker.com/en/Solutions/Simple_Preflop_Holdem)
- PioSOLVER préflop : 64 Go ≈ 60–70 flops en HU 100 % vs 100 % ; « quelques téraoctets » pour un postflop complet sans sous-ensemble. — [2+2](https://forumserver.twoplustwo.com/15/poker-theory-amp-gto/piosolver-preflop-solving-1809016/) (extrait de moteur de recherche) ; [PioSOLVER blog](https://piosolver.com/blog/2015-11-05-flop-subsets/)
- Un guide tiers avance pour le préflop multiway haut de gamme « 64+ cœurs et 64 Go », un 6-max en 4–8 h sur ce matériel et ~24 h (ou non-convergence) sur 16 threads. — [vip-grinders](https://www.vip-grinders.com/?p=144391) (source secondaire non officielle, à prendre avec prudence)
- GTO Wizard AI : préflop HU et multiway « en secondes » côté serveur (réseau de valeurs). — [GTO Wizard HU preflop](https://blog.gtowizard.com/introducing-gto-wizard-ai-heads-up-preflop-solver/) ; [GTO Wizard multiway](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)

### Inferences
- Synthèse (mesures propres et estimations des sections précédentes) :

| Objet | Taille | Temps | Machine |
|---|---|---|---|
| Table equities HU 169×169 | 114 Ko (float32) | 5–45 min, ou téléchargement de `exact.txt` | n'importe laquelle |
| Jam/fold HU, une profondeur | 338 octets (2×169 uint8) | 0,1–0,5 s en numpy [calcul propre], ms en Rust [estimation] | VPS, à la demande |
| Jam/fold HU, grille 1–25 bb par 0,1 | 81 Ko | < 2 min en numpy [estimation] | VPS |
| Table equities 3-way par classes | ~43 Mo [estimation] | ~1–2 jours CPU avec symétries, ou Monte Carlo [estimation] | M2 / PC, une fois |
| Jam/fold 3 joueurs, ~650–925 triplets | ~1–5 Mo | quelques heures CPU [estimation] | M2 |
| Arbres préflop HU complets, 46 profondeurs | < 5 Mo de stratégies ; 0,1–5 Go de RAM de calcul [estimation] | non sourcé, à mesurer | M2 (≤ 50 bb), VM 24 Go au-delà |
| Arbres préflop 3-handed, 210–651 triplets | 50–150 Mo de stratégies [estimation] | non sourcé, poste de calcul dominant | VM 24 Go / PC |

- Ordre de construction conseillé : (1) jam/fold HU exact (validation immédiate contre HoldemResources) ; (2) table 3-way + jam/fold 3 joueurs chipEV (validation Table 2 de G&S) ; (3) arbre HU limp/raise/jam ≤ 25 bb avec MCCFR + buckets ; (4) extension HU profond ; (5) arbres 3-handed complets.

### Gaps
- Temps de résolution d'un arbre préflop HU à 25/50/100 bb et 3-handed dans HRC, MonkerSolver, Simple Preflop, PioSOLVER : **aucun chiffre fiable trouvé** (docs muettes, forums inaccessibles). Seul moyen sérieux : essai gratuit de Simple Preflop ou HRC, ou prototype.
- Mémoire par nœud / par bucket de HRC et de Monker : non publiée.
- Tous les chiffres [estimation] de ce tableau reposent sur des hypothèses de nombre de nœuds non mesurées.
