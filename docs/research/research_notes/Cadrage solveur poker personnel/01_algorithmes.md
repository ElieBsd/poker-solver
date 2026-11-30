# État de l'art algorithmique pour résoudre le NLHE (HU et 3 joueurs) — notes au 30 novembre 2026

> Conventions de ces notes. « Vérifié » = page ouverte pendant cette session. Les liens marqués **[non rouvert]** pointent vers des articles classiques cités de mémoire (identifiants arXiv/DOI fiables mais page non rouverte) : le rédacteur peut les citer comme référence bibliographique, pas comme source d'un chiffre précis. Trois PDF (IJCAI-13 pseudo-harmonic, AAMAS-10 Abou Risk & Szafron, Science 2019 Pluribus) n'ont pas pu être lus en texte : les chiffres qui en dépendent viennent de sources secondaires vérifiées, signalées comme telles.

---

## 1. Famille CFR « tabulaire » (CFR, CFR+, Linear CFR, DCFR, PCFR+, variantes 2022–2026) : comparaisons empiriques, meilleur défaut pour un solveur postflop HU, et ce que disent utiliser les solveurs commerciaux

### Takeaway
Pour un solveur postflop HU tabulaire, **DCFR (α=1,5 ; β=0 ; γ=2) reste le défaut sûr** en novembre 2026 : sur les sous-jeux de poker, ni PCFR+ ni PDCFR+ ne le battent, et les seules améliorations publiées *spécifiques au poker de grande taille* sont des variantes de discounting (DCFR+, DDCFR, HS-DCFR) qui ne changent ni la mémoire ni la structure du code. Les éditeurs commerciaux ne documentent presque jamais leur algorithme ; seul GTO Wizard décrit une architecture (solveur classique + réseaux de neurones, une street à la fois, QRE depuis avril 2025).

### Cited Findings

**Bornes et résultats de base**
- CFR (Zinkevich et al., NeurIPS 2007) : minimisation du regret contrefactuel par information set ; en 2 joueurs somme nulle la stratégie moyenne converge vers un Nash — [NeurIPS 2007](https://proceedings.neurips.cc/paper/2007/hash/08d98638c6fcd194a4b1e6992063e944-Abstract.html) **[non rouvert]**.
- La meilleure borne connue pour CFR et CFR+ est O(1/ε²) itérations (soit une exploitabilité en O(1/√T)) ; le théorème 2 du papier DCFR donne à DCFR(3/2, 0, 2) une borne qui ne diffère de celle de CFR que d'un facteur constant — [Brown & Sandholm, DCFR, arXiv 1809.04040](https://ar5iv.labs.arxiv.org/html/1809.04040).
- CFR+ (Tammelin) : a permis de résoudre le HU Limit Hold'em à 0,986 mbb/game d'exploitabilité — [arXiv 1407.5042](https://arxiv.org/pdf/1407.5042) ; papier IJCAI-15 associé : [Solving Heads-up Limit Texas Hold'em](https://www.cs.ualberta.ca/~games/poker/publications/2015-ijcai-cfrplus.pdf).

**DCFR (Brown & Sandholm, AAAI 2019)**
- Mise à jour : à l'itération t, les regrets positifs cumulés sont multipliés par t^α/(t^α+1), les regrets négatifs par t^β/(t^β+1), et les contributions à la stratégie moyenne par (t/(t+1))^γ. Citation : « Setting α=3/2, β=0, and γ=2 led to performance that was consistently stronger than CFR+ » — [arXiv 1809.04040](https://ar5iv.labs.arxiv.org/html/1809.04040).
- Linear CFR (LCFR) = DCFR(1,1,1) : l'itération t pèse t ; borne de regret seulement 2/√3 fois celle de CFR — [même source](https://ar5iv.labs.arxiv.org/html/1809.04040).
- Résultats sur sous-jeux HUNL issus de Libratus : DCFR(3/2,0,2) « matches or outperforms CFR+ across the board », typiquement d'un facteur 2 à 3 ; CFR+ « does relatively poorly in games where some actions are very costly mistakes » ; LCFR est bon sur les sous-jeux à grosses erreurs possibles mais asymptotiquement moins bon que CFR+ — [même source](https://ar5iv.labs.arxiv.org/html/1809.04040).
- Avec pruning, les auteurs suggèrent DCFR(3/2, 1/2, 2) (β>0 facilite le pruning) — [même source](https://ar5iv.labs.arxiv.org/html/1809.04040).
- En pratique open source : `b-inary/postflop-solver` utilise DCFR avec **γ = 3,0** « instead of the 2.0 recommended in the original paper » et **remet à zéro la stratégie cumulée quand le numéro d'itération est une puissance de 4** ; option de compression 16 bits par valeur + un facteur d'échelle float32 par nœud — [README GitHub](https://github.com/b-inary/postflop-solver).

**PCFR+ (Farina, Kroer, Sandholm, ICML 2021)**
- PCFR+ = CFR avec Predictive Regret Matching+ (prédiction = dernier vecteur de pertes observé), mises à jour alternées et moyenne quadratique. Sur Battleship / Pursuit-evasion : 3 à 6 ordres de grandeur plus rapide après 500 itérations. Mais les auteurs concluent « on poker games DCFR is the fastest » : sur un river endgame HUNL, PCFR+ fait à peu près comme CFR+ ; sur Leduc, léger gain sur CFR+ — [arXiv 2007.14358](https://ar5iv.labs.arxiv.org/html/2007.14358).

**DCFR+ / PDCFR+ (Xu et al., IJCAI 2024)**
- DCFR+ : regrets cumulés escomptés par (t−1)^α/((t−1)^α+1) puis tronqués à 0 (comme CFR+), moyenne pondérée par ((t−1)/t)^γ, avec α=1,5 et γ=4 (hyperparamètres issus d'une recherche évolutionnaire, c.-à-d. AutoCFR). PDCFR+ : même discounting + terme prédictif à la PCFR+, α=2,3 et γ=5 — [arXiv 2404.13891](https://arxiv.org/html/2404.13891v1) ; version publiée : [IJCAI 2024](https://www.ijcai.org/proceedings/2024/583).
- Résultats : PDCFR+ gagne de 4 à 8 ordres de grandeur sur les jeux non-poker ; **sur les sous-jeux HUNL (Subgame 3 et 4 de Libratus), « PDCFR+ performs comparably to CFR+ and PCFR+, while DCFR+ emerges as the fastest algorithm »** ; sur Leduc, PDCFR+ est derrière DCFR et CFR+ jusqu'à ~10 000 itérations. Seules des courbes sont données, pas de valeurs numériques pour les sous-jeux HUNL — [arXiv 2404.13891](https://arxiv.org/html/2404.13891v1).
- AutoCFR (Xu et al., AAAI 2022) : recherche évolutionnaire de variantes de CFR, à l'origine de DCFR+ — [arXiv 2206.03686](https://arxiv.org/abs/2206.03686) **[non rouvert]**.

**DDCFR (Xu et al., ICLR 2024, spotlight)**
- Dynamic Discounted CFR : le schéma de discounting (α, β, γ variables dans le temps) est une politique apprise par evolution strategies sur de petits jeux puis appliquée telle quelle, y compris à des sous-jeux HUNL ; code publié (github.com/rpSebastian/DDCFR) — [ICLR 2024](https://proceedings.iclr.cc/paper_files/paper/2024/hash/a89331e2ecbbd9d9618bc94717a91155-Abstract-Conference.html).

**Hyperparameter Schedules (Zhang, McAleer, Sandholm ; arXiv avril 2024, v2 février 2026, publié à AAAI 2026)**
- Schedules sans apprentissage, « a few lines of code » : HS-DCFR avec α = 1 + 3t/n, β = −1 − 2t/n, γ = 30 − 5t/n (variante γ(15) = 15 − 5t/n), où n est le nombre total d'itérations ; HS-PCFR+ n'applique que le schedule de γ — [arXiv 2404.09097v2](https://arxiv.org/html/2404.09097v2) ; [AAAI 2026](https://ojs.aaai.org/index.php/AAAI/article/view/38784).
- Chiffres rapportés : HS-PCFR+(30) dépasse le meilleur SoTA antérieur de 12,5 ordres de grandeur en moyenne sur dix jeux ; HS-DCFR(30) dépasse DDCFR de ~3,1 ordres de grandeur en moyenne. Sur les 4 endgames HUNL (issus de Libratus), HS-DCFR bat « consistently » DDCFR, sans écart chiffré dans le texte. **Les auteurs recommandent HS-DCFR(30) pour les grands jeux de poker et HS-PCFR+(30) pour le reste** — [arXiv 2404.09097v2](https://arxiv.org/html/2404.09097v2).
- Limites déclarées : runs uniques déterministes sans intervalles de confiance ; budget principal de 1 000 itérations ; preuves pour mises à jour simultanées alors que les expériences utilisent des mises à jour alternées ; PCFR+ non comparé sur HUNL faute de code ; l'avantage relatif pourrait diminuer avec la taille du jeu — [arXiv 2404.09097v2](https://arxiv.org/html/2404.09097v2).

**Autres résultats 2025–2026 (existence vérifiée)**
- APCFR+ / SAPCFR+ (Meng et al., mars 2025, révisé nov. 2025) : asymétrie de pas entre regrets implicites et explicites pour rendre PCFR+ robuste aux mauvaises prédictions ; SAPCFR+ = changement d'une ligne ; testés sur 5 jeux standards et 2 sous-jeux HUNL, meilleurs que PCFR+ « in most tested games » ; l'idée améliore aussi DCFR — [arXiv 2503.12770](https://arxiv.org/abs/2503.12770).
- IREG-PRM+ (arXiv oct. 2025, v3 fév. 2026) : variante de PRM+ sans paramètre et invariante d'échelle, avec convergence T^{-1/2} du (meilleur) itéré ; pas de comparaison poker-vs-DCFR visible — [arXiv 2510.04407](https://arxiv.org/abs/2510.04407v3).
- VR-DeepDCFR+ / VR-DeepPDCFR+ (Xu et al., nov. 2025, preprint) : versions neuronales model-free de DCFR+/PDCFR+ — [arXiv 2511.08174](https://arxiv.org/html/2511.08174v1).
- CFR sur GPU (Kim, 2024) : CFR reformulé en opérations matricielles denses/creuses ; jusqu'à ~203,6× plus rapide que l'implémentation C++ d'OpenSpiel, au prix de plus de mémoire — [arXiv 2408.14778](https://arxiv.org/abs/2408.14778).
- Sélection d'équilibre (Leal, juin 2026, preprint mono-auteur) : en 2 joueurs somme nulle, quand l'ensemble des Nash est un polytope, l'algorithme détermine quel équilibre sort : CFR, CFR+ et fictitious play dérivent vers une face de plus faible entropie, les méthodes régularisées (R-NaD, magnetic mirror descent) vers l'équilibre d'entropie maximale (CFR+ strictement en dessous dans 94 % de 180 jeux aléatoires) — [arXiv 2606.28308](https://arxiv.org/abs/2606.28308).

**Solveurs commerciaux : ce qu'ils disent**
- PioSOLVER : la documentation (FAQ, « Meaning of numbers ») ne nomme pas l'algorithme ; elle définit seulement l'exploitabilité — [FAQ piofiles](https://piofiles.com/faq/), [docs PioSOLVER](https://piosolver.com/docs/viewer/numbers_in_piosolver/). Une revue tierce le décrit comme « built on the CFR algorithm » (source secondaire) — [vip-grinders](https://www.vip-grinders.com/?p=144391). Besoins mémoire annoncés : 8 Go confortable pour du postflop avec 2–3 tailles par endroits, 16 Go pour de très gros arbres, ≥ 64 Go pour le solveur préflop — [FAQ piofiles](https://piofiles.com/faq/).
- GTO Wizard AI (ex-Ruse AI, acquis en 2023) : « traditional solving methods with predictive neural networks », résolution une street à la fois avec des réseaux qui estiment les valeurs aux frontières de street ; **la river est résolue exactement, sans réseau**, à 0,1 % de Nash distance ; depuis avril 2025 le moteur custom cible un **Quantal Response Equilibrium** proche de Nash au lieu d'un Nash — [GTO Wizard AI Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/), [Introducing QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/), [PokerNews sur l'origine Ruse](https://www.pokernews.com/strategy/gto-wizard-player-profiles-49903.htm).
- GTO Wizard, mode « Fast » (fév. 2026) : « Dynamic-Depth-Limited Solving », lookaheads courts + re-solve répété dans la même street, méthode dite « abstraction- and blueprint-free » — [Custom Multiway Solving](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/).
- Comparaison éditeur (à lire comme un argument commercial) : spot HU SRP 100bb A♠7♥3♦, arbre de 95 Go : PioSOLVER ~4 862 s pour 0,23 % sur 16 cœurs 5 GHz / 128 Go, contre ~1 s pour 0,11 % avec GTO Wizard AI sur 2 cœurs / 8 Go — [GTO Wizard AI Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/).
- MonkerSolver : « Solve Omaha and Hold'em from any street with any number of players », « State of the art abstraction techniques to reduce game size », minimum 8 Go de RAM ; algorithme non nommé — [monkerware.com](https://monkerware.com/solver.html).
- HRC (HoldemResources Calculator) : mode Monte Carlo avec, depuis la v3 (2023), du betting postflop sur abstraction imperfect recall (« HRC groups similar board/hand combinations into "buckets" », 64 à 16k buckets, en citant Johanson et al. 2013) ; le développeur indique sur 2+2 que HRC propose Fictitious Play et CFR+ pour le calcul Nash — [blog HRC v3](https://www.holdemresources.net/blog/2023-hrc-v3-release/), [fil 2+2 HRC](https://forumserver.twoplustwo.com/167/poker-software/holdemresources-calculator-hrc-1705032/index28.html).

**Tableau comparatif (toutes les lignes sourcées ci-dessus)**

| Algorithme | Stockage par (infoset, action) | Comportement publié sur sous-jeux poker | Statut |
|---|---|---|---|
| CFR vanilla | regret + stratégie cumulée | référence lente, O(1/√T) | historique |
| CFR+ | idem | bon, mais mauvais quand des actions sont de grosses erreurs | dépassé par DCFR (×2–3) |
| LCFR | idem | bon sur sous-jeux à grosses erreurs ; s'adapte à MCCFR | utilisé par Pluribus (MCCFR) |
| DCFR(1.5, 0, 2) | idem | ≥ CFR+ partout, ×2–3 | défaut de fait |
| PCFR+ | idem + vecteur de prédiction (inférence) | ≈ CFR+ sur river endgames | excellent hors poker |
| DCFR+ / PDCFR+ | comme CFR+ / PCFR+ | DCFR+ le plus rapide sur HUNL subgames ; PDCFR+ ≈ CFR+ | IJCAI 2024 |
| DDCFR | idem DCFR | meilleur que DCFR, schéma appris | ICLR 2024 |
| HS-DCFR(30) | idem DCFR | bat DDCFR sur 4 endgames HUNL | AAAI 2026 |

### Inferences
- **Défaut recommandé pour le postflop HU tabulaire : DCFR**, soit la version du papier (1,5 ; 0 ; 2), soit celle de `postflop-solver` (γ=3 + reset aux puissances de 4), qui est déjà en production dans la brique pressentie. Les gains publiés des variantes récentes sur poker sont réels mais (a) mesurés en « ordres de grandeur d'exploitabilité à 1 000–10 000 itérations », régime plus précis que les 0,1–0,5 % du pot où un solveur d'étude s'arrête ; (b) sans intervalles de confiance. Tester HS-DCFR ou DCFR+ est peu coûteux (quelques lignes, même mémoire), à valider par mesure d'exploitabilité sur 20–50 spots réels avant adoption.
- Les schedules HS dépendent du nombre total d'itérations n fixé à l'avance : c'est moins naturel pour un solveur qui s'arrête sur un seuil d'exploitabilité (il faut choisir n, ou redémarrer le schedule).
- PCFR+/PDCFR+ ne sont pas rentables pour ce projet : mémoire supplémentaire probable (vecteur de prédiction) sur des machines à 8 Go, sans gain démontré sur poker.
- Le résultat de Leal (2026) et le passage de GTO Wizard au QRE rappellent que même en HU « la » stratégie GTO n'est pas unique et que les nœuds rarement atteints sont mal convergés : pour un outil qui note des mains d'amis jouant des lignes inhabituelles, il faudra re-résoudre le sous-arbre réellement atteint (ou régulariser) plutôt que lire une fréquence dans un nœud à faible reach.
- CFR sur GPU (RTX 2080, 8 Go VRAM) : théoriquement intéressant, mais le papier signale un surcoût mémoire ; avec 8 Go de VRAM cela ne vaut que pour des arbres turn/river.

### Gaps
- Aucune déclaration publique trouvée sur l'algorithme de **GTO+**, ni confirmation officielle de celui de PioSOLVER ou de MonkerSolver.
- « Greedy Weights » (Zhang, Lerer, Brown, 2022, [arXiv 2204.04826](https://arxiv.org/abs/2204.04826) **[non rouvert]**) et les résultats « RM+ / PCFR+ avec restarts » (Cai, Farina et al., [arXiv 2311.00676](https://arxiv.org/abs/2311.00676) **[non rouvert]**) n'ont pas été re-vérifiés : je n'ai trouvé aucun chiffre sur des sous-jeux de poker pour ces deux lignes de travail.
- Pas de benchmark indépendant, à seuil pratique (0,3 % du pot, temps mur), comparant DCFR, DCFR+, DDCFR et HS-DCFR sur des arbres flop NLHE complets.

---

## 2. Variantes MCCFR (external, outcome, chance, public chance sampling, Linear MCCFR, VR-MCCFR, ESCHER) : quand les préférer au CFR vectoriel sur arbre complet

### Takeaway
MCCFR devient préférable dès que l'arbre (avec abstraction) ne tient plus en RAM ou qu'une itération complète coûte trop cher : préflop complet, arbres multi-streets à 3 joueurs. Pour un arbre postflop HU à ranges explicites qui tient en mémoire, le CFR vectoriel (DCFR) reste plus efficace et donne une exploitabilité mesurable exactement.

### Cited Findings
- MCCFR (Lanctot, Waugh, Zinkevich, Bowling, NeurIPS 2009) : « We define a family of Monte Carlo CFR minimizing algorithms (MCCFR), that differ in how they sample the game tree on each iteration » ; tout membre de la famille avec un échantillonnage raisonnable minimise le regret global — [texte sur ERA, U. Alberta](https://era.library.ualberta.ca/items/944add23-5c61-4b7a-afa5-8059479a0443/download/b8226187-17cd-42bb-a299-09cae015d415).
- External sampling : « the game tree is traversed for one player at a time, alternating back and forth » (toutes les actions du joueur traversant, échantillonnage des adversaires et du hasard) — description reprise dans [Deep CFR, arXiv 1811.00164](https://arxiv.org/pdf/1811.00164).
- Public Chance Sampling (Johanson et al., AAMAS 2012) : n'échantillonne que les cartes publiques, ce qui évite de recalculer les probabilités de stratégie et permet de faire le travail O(n²) des nœuds terminaux en O(n) ; converge plus vite que chance-sampled CFR sur poker et Bluff — [page du papier](https://webdocs.cs.ualberta.ca/~bowling/publications/b2hd-12aamas-pcs.html).
- Discounting et sampling : les modifications de CFR+ (plancher des regrets, moyenne linéaire) n'améliorent pas MCCFR ; un discounting de type LCFR oui (multiplier regrets et stratégie moyenne par n/(n+1) après chaque période de 10^7 nœuds touchés), « superior performance in HUNL compared to vanilla MCCFR » — [arXiv 1809.04040](https://ar5iv.labs.arxiv.org/html/1809.04040).
- Pluribus : blueprint par « an improved variant of iterative Monte Carlo CFR », 8 jours sur un serveur 64 cœurs, < 512 Go de RAM, sans GPU, moins de 150 $ de cloud — [blog Meta AI](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/) ; 12 400 core-hours contre ~15 millions pour Libratus — [CMU News](https://www.cmu.edu/news/stories/archives/2019/july/cmu-facebook-ai-beats-poker-pros.html).
- Modicum (Brown, Sandholm, Amos 2018) mélange les deux familles selon la taille : MCCFR pendant 10–30 s au préflop/flop, puis 150–1 000 itérations de CFR+ modifié au turn et 300–2 000 à la river — [arXiv 1805.08195](https://ar5iv.labs.arxiv.org/html/1805.08195).
- HRC : mode Monte Carlo recommandé pour toute main qui n'est pas strictement push/fold ; « postflop calculations need larger sample sizes than preflop calculations » — [blog HRC v3](https://www.holdemresources.net/blog/2023-hrc-v3-release/).
- VR-MCCFR (Schmid et al., 2018) : baselines pour réduire la variance de MCCFR — [arXiv 1809.03057](https://arxiv.org/abs/1809.03057) **[non rouvert]**. ESCHER (McAleer et al., 2022) : supprime l'importance sampling en apprenant une fonction de valeur d'historique — [arXiv 2206.04122](https://arxiv.org/abs/2206.04122) **[non rouvert]**.
- Preprint 2025 (non relu par les pairs, abstract seul) : MCCFR « performs best in heads-up situations » et CFR reste la méthode la plus forte en multi-way parmi celles testées — [arXiv 2509.23747](https://arxiv.org/abs/2509.23747).

### Inferences
- Règle pratique : **arbre qui tient en RAM avec ranges explicites (turn, river, flop HU à tailles raisonnables) → CFR vectoriel/DCFR** ; **arbre trop grand (préflop 2–3 joueurs avec postflop abstrait, 3-way multi-streets) → external-sampling MCCFR avec discounting linéaire et abstraction de cartes**, comme Pluribus et HRC.
- Mémoire : MCCFR ne supprime pas le stockage (regret + stratégie moyenne par infoset abstrait), il réduit le coût par itération. Le gain mémoire vient de l'abstraction (buckets), pas du sampling.
- MCCFR ne fournit pas l'exploitabilité « gratuitement » : il faut un passage de best response séparé, coûteux et à faire dans le jeu abstrait. C'est un argument pour garder DCFR partout où c'est possible, afin d'afficher un badge de précision fiable.
- L'ordre de grandeur Pluribus (12 400 core-hours, < 512 Go) est celui d'un blueprint 6-max à 100 bb ; un blueprint 3-handed à profondeur fixe est plus petit, mais le projet veut 5–150 bb et des combinaisons de tapis, ce qui multiplie le nombre de blueprints.

### Gaps
- Pas de chiffres vérifiés cette session sur les détails internes du blueprint Pluribus (durée du discounting linéaire, seuils de pruning des regrets négatifs, tailles d'abstraction) : ils sont dans l'article et le supplément de [Science 2019](https://www.science.org/doi/10.1126/science.aay2400) **[non rouvert, PDF illisible]**.
- Pas de comparaison chiffrée récente MCCFR vs DCFR à mémoire égale sur un arbre flop NLHE.

---

## 3. Abstraction (cartes, actions, imperfect recall) et action translation (pseudo-harmonic mapping)

### Takeaway
L'abstraction de cartes standard reste le clustering k-means avec earth mover's distance sur des distributions d'equity « potential-aware » en imperfect recall ; elle n'est nécessaire que là où l'arbre ne tient pas en mémoire. Pour ramener une mise réelle x entre deux tailles connues A < B, le pseudo-harmonic mapping joue A avec la probabilité f(x) = (B−x)(1+A) / ((B−A)(1+x)), tailles exprimées en fraction du pot.

### Cited Findings
- Potential-aware imperfect-recall abstraction avec EMD (Ganzfried & Sandholm, AAAI 2014) : premier algorithme de ce type ; l'approche de référence précédente utilisait k-means avec earth mover's distance ; amélioration mesurée sur NLHE — [AAAI 2014](https://ojs.aaai.org/index.php/AAAI/article/view/8816). Un papier de 2025 note que cette méthode (« PAAEMD ») a été intégrée dans DeepStack, Libratus et Pluribus — [arXiv 2511.12089](https://arxiv.org/html/2511.12089v1).
- HRC applique exactement cette famille en produit grand public : buckets imperfect recall de 64 à 16k, prenant en compte la réalisation d'equity sur les streets futures, avec le compromis « Larger abstractions have higher accuracy potential but require more training » — [blog HRC v3](https://www.holdemresources.net/blog/2023-hrc-v3-release/).
- Les bots à abstraction sont très exploitables hors abstraction : Local Best Response gagne 4 020 mbb/g contre Slumbot (2016), 4 675 contre Hyperborean (2014), 3 302 contre Act1, alors que tout folder perd 750 mbb/g — chiffres repris dans [DeepStack, arXiv 1701.01724](https://ar5iv.labs.arxiv.org/html/1701.01724) ; méthode LBR : [Lisý & Bowling, arXiv 1612.07547](https://arxiv.org/abs/1612.07547).
- Travaux récents sur l'abstraction d'information : WEVA (mai 2026) fait quelques itérations de CFR de warm-up (W=10 suffit), extrait des EV par main et clusterise par k-means++, réduction d'exploitabilité « up to over 80% » face aux abstractions equity/rank — [arXiv 2605.10900](https://arxiv.org/abs/2605.10900) ; « Abstraction Agent » (sept. 2026) fait construire les features par un LLM, −62 % d'exploitabilité contre une baseline expected hand strength sur des turn endgames HUNL — [arXiv 2609.04303](https://arxiv.org/abs/2609.04303) ; résolutions plus fines que l'imperfect recall « outcome-based » — [arXiv 2510.15094](https://arxiv.org/pdf/2510.15094) (titre vu, non lu).
- Action abstraction en re-solving, exemple DeepStack : fold, call, ½ pot, pot, all-in en première action, puis fold, call, pot, all-in ; ½ pot et 2× pot ajoutés à la river — [arXiv 1701.01724](https://ar5iv.labs.arxiv.org/html/1701.01724). Student of Games réduit ~20 000 actions à 4 ou 5 par abstraction de mises randomisée — [arXiv 2112.03178](https://ar5iv.labs.arxiv.org/html/2112.03178).
- Pseudo-harmonic mapping (Ganzfried & Sandholm, IJCAI 2013) : les mappings antérieurs étaient des heuristiques sans justification théorique, « highly exploitable », violant des desiderata naturels ; le nouveau mapping les satisfait et a une exploitabilité nettement plus faible, tout en jouant de façon compétitive contre les agents de l'ACPC 2012 — [IJCAI 2013](https://ijcai.org/proceedings/2013/29).
- Formule telle que restituée par Ganzfried (2015) : pour une mise x entre deux tailles A et B de l'abstraction, la probabilité de mapper x vers A est **(B−x)(1+A) / ((B−A)(1+x))** ; exemple : mise de 0,2 pot (100 dans 500) avec A = 0 (check) et B = 0,25 pot → 1/6 de chances d'être traitée comme un check, sinon comme 0,25 pot — [arXiv 1510.08578](https://arxiv.org/pdf/1510.08578).
- Alternative antérieure : probabilistic state translation (Schnizlein, Bowling, Szafron, IJCAI 2009) — [IJCAI 2009](https://ijcai.org/proceedings/2009/55).

### Inferences
- **Justification de la formule (recalculée, cohérente avec l'exemple 1/6)** : dans un jeu jouet de type « clairvoyance », le défenseur à l'équilibre paie une mise x (en fraction du pot) avec la fréquence 1/(1+x) (minimum defense frequency). Le mapping est l'interpolation qui restitue cette fréquence : f·1/(1+A) + (1−f)·1/(1+B) = 1/(1+x), d'où f = (B−x)(1+A)/((B−A)(1+x)). Le point médian (f = ½) est x* = (A+B+2AB)/(A+B+2), plus proche de A que le milieu arithmétique. Vérifications : f(A)=1, f(B)=0, f décroissante en x.
- Pour l'outil : (1) convertir les jetons en fraction du pot ; (2) pour les streets résolues à la demande, **ne pas traduire** — insérer la taille réelle dans l'arbre et re-résoudre (c'est ce que font DeepStack/Libratus/Pluribus pour les mises hors arbre) ; (3) ne réserver le pseudo-harmonic mapping qu'aux bibliothèques pré-calculées (préflop, flops) où l'on doit se rabattre sur une taille connue ; en mode analyse déterministe, on peut afficher les deux solutions voisines pondérées par f et 1−f plutôt que tirer au sort.
- Pour un seul utilisateur avec ranges explicites en postflop HU (1 326 combos), l'abstraction de cartes est inutile et nuisible à la précision ; elle ne se justifie que pour le préflop à postflop abstrait et le 3-way.

### Gaps
- Le PDF IJCAI-13 n'a pas pu être lu en texte : la liste exacte des axiomes (boundary constraints, monotonicity, scale invariance, action robustness, boundary robustness — de mémoire) et les chiffres d'exploitabilité comparés aux mappings arithmétique/géométrique ne sont pas vérifiés.
- Pas de chiffre sourcé sur le nombre de buckets nécessaire pour un niveau d'exploitabilité donné en NLHE 3-handed.

---

## 4. Approches deep learning et search (Deep CFR, SD-CFR, DREAM, NFSP, DeepStack, Libratus, Modicum, Pluribus, ReBeL, Student of Games, travaux 2023–2026) : coûts et réalisme sur RTX 2080 / M2

### Takeaway
L'idée utile pour ce projet est le **depth-limited solving** (résoudre une street avec des valeurs estimées aux feuilles) : Modicum l'a fait sur un portable 4 cœurs / 16 Go pour ~700 core-hours. Entraîner un réseau de valeurs généraliste de type DeepStack/ReBeL/GTO Wizard demande en revanche des ordres de grandeur de calcul hors de portée d'une RTX 2080 ou d'un M2 8 Go.

### Cited Findings
- DeepStack (Moravčík et al., Science 2017) : continual re-solving + deep counterfactual value networks. Réseau turn entraîné sur 10 millions de situations aléatoires résolues sur 6 144 cœurs CPU, plus de 175 core-years ; réseau flop sur 1 million de situations, 20 GPU, ~½ GPU-year ; 7 couches cachées de 500 unités ; en jeu : une seule GTX 1080, re-solve de ~10^7 points de décision en moins de 5 s ; 486 ± 40 mbb/g contre 33 pros sur 44 852 mains ; LBR ne trouve aucune exploitation — [arXiv 1701.01724](https://ar5iv.labs.arxiv.org/html/1701.01724).
- Libratus (Brown & Sandholm, Science 2018) : blueprint + nested safe subgame solving ; ~15 millions de core-hours de développement et 1 400 cœurs en jeu — [CMU News](https://www.cmu.edu/news/stories/archives/2019/july/cmu-facebook-ai-beats-poker-pros.html) ; article : [Science 2018](https://www.science.org/doi/10.1126/science.aao1733) **[non rouvert]** ; safe and nested subgame solving : [arXiv 1705.02955](https://arxiv.org/abs/1705.02955) **[non rouvert]**.
- Modicum / depth-limited solving (Brown, Sandholm, Amos, NeurIPS 2018) : 4 cœurs, 16 Go de RAM ; ~700 core-hours blueprint compris ; blueprint ~5 Go en float32 ; ~20 s par main en moyenne. Aux feuilles, l'adversaire choisit entre plusieurs continuation strategies : 10 valeurs par état au premier tour (méthode self-generative), 4 stratégies au second (blueprint ; fold ×10 renormalisé ; biais check/call ; biais bet/raise). Résultats : +6 ± 5 mbb/g contre Baby Tartanian8 et +11 ± 9 contre Slumbot, alors que le blueprint seul perd −57 ± 13 et −11 ± 8. Comparaison de coûts : Baby Tartanian8 ~2 millions de core-hours et 18 To de RAM ; Slumbot ~250 000 core-hours et 2 To ; DeepStack > 1 000 000 core-hours — [arXiv 1805.08195](https://ar5iv.labs.arxiv.org/html/1805.08195).
- Garantie de Modicum : si l'adversaire peut choisir parmi suffisamment de stratégies pures à la profondeur limite, la solution du sous-jeu tronqué fait partie d'un Nash du jeu complet (Proposition 1) ; en pratique moins de dix stratégies suffisent ; les premiers tours utilisent de l'unsafe solving sans garantie — [même source](https://ar5iv.labs.arxiv.org/html/1805.08195).
- Pluribus (Brown & Sandholm, Science 2019) : blueprint MCCFR (voir § 2) + search « just a few moves ahead » où, à une feuille, chaque joueur choisit entre quatre stratégies (blueprint, biaisé fold, biaisé call, biaisé raise) ; en jeu : deux CPU et < 128 Go, 1 à 33 s par sous-jeu, ~20 s par main ; ~5 bb/100 contre 5 pros sur 10 000 mains (p = 0,021, après AIVAT) — [blog Meta AI](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/). CMU News parle de 28 cœurs en jeu et de *cinq* continuation strategies par joueur — [CMU News](https://www.cmu.edu/news/stories/archives/2019/july/cmu-facebook-ai-beats-poker-pros.html) (divergence avec le blog Meta, qui en décrit quatre).
- Deep CFR (Brown, Lerer, Gross, Sandholm, ICML 2019) : réseau de 7 couches et 98 948 paramètres ; sur Flop Hold'em Poker, exploitabilité ~37 mbb/g contre ~47 pour NFSP ; sur HU Limit, bat NFSP de 43 ± 2 mbb/g, bat une abstraction Linear MCCFR à 3,3·10^6 buckets (+6 ± 2) mais perd contre 3,3·10^7 (−6 ± 2) et 3,3·10^8 (−11 ± 2) ; matériel et temps non rapportés — [arXiv 1811.00164](https://ar5iv.labs.arxiv.org/html/1811.00164).
- Single Deep CFR — [arXiv 1901.07621](https://arxiv.org/abs/1901.07621) ; DREAM — [arXiv 2006.10410](https://arxiv.org/abs/2006.10410) ; NFSP — [arXiv 1603.01121](https://arxiv.org/abs/1603.01121) **[tous trois non rouverts ; pas de chiffres repris ici]**.
- ReBeL (Brown, Bakhtin, Lerer, Gong, NeurIPS 2020) : génération de données sur 90 machines DGX-1 (8 GPU V100 32 Go chacune), 1 750 epochs de 2,56 millions d'exemples ; en jeu < 2 s par main en moyenne ; +45 ± 5 mbb/g contre Slumbot, +9 ± 4 contre BabyTartanian8, +165 ± 69 contre Dong Kim ; garanties uniquement en 2 joueurs somme nulle ; code poker non publié (seul Liar's Dice l'est) — [arXiv 2007.13544](https://ar5iv.labs.arxiv.org/html/2007.13544).
- Student of Games / Player of Games (Schmid et al., Science Advances 2023) : GT-CFR + counterfactual value-and-policy network ; +7 ± 3 mbb/main contre Slumbot2019 ; LBR ne l'exploite pas (+434 ± 9 pour SoG) ; théorie limitée au 2 joueurs somme nulle ; pas de coût d'entraînement poker dans le texte lu ; tableau comparatif vs Slumbot : Modicum 11 ± 5, ReBeL 45 ± 5, Supremus 176 ± 44 — [arXiv 2112.03178](https://ar5iv.labs.arxiv.org/html/2112.03178). Supremus (réimplémentation GPU de DeepStack) : [arXiv 2007.10442](https://arxiv.org/pdf/2007.10442v1.pdf) (existence vue, non lu).
- AlphaHoldem (AAAI 2022, RL end-to-end sans CFR) : entraîné en trois jours sur un serveur de 8 GPU et 64 cœurs ; son tableau comparatif attribue ~1,53·10^6 heures CPU + 1,31·10^4 heures GPU à DeepStack et > 3·10^6 heures CPU à Libratus — [AAAI 2022](https://ojs.aaai.org/index.php/AAAI/article/view/20394/20153) (chiffres vus via extrait de recherche).
- GTO Wizard AI : bat Slumbot de 19,4 ± 4,1 bb/100 sur 150 000 mains ; benchmark public avec API et AIVAT (mars 2026) ; les LLM zero-shot testés (GPT-5.4, Claude Opus 4.6, Gemini 3.1 Pro, Grok 4) restent « far below » la baseline — [GTO Wizard Benchmark, arXiv 2603.23660](https://arxiv.org/abs/2603.23660).
- Reevaluating Policy Gradient Methods (Rudolph et al., ICLR 2026) : sur plus de 7 000 runs et cinq grands jeux avec exploitabilité exacte, les approches deep RL fondées sur FP, double oracle et CFR ne font pas mieux que des policy gradients génériques type PPO — [arXiv 2502.08938](https://arxiv.org/abs/2502.08938).
- LLM et poker : SpinGPT (Maugin & Cazenave, 2025) vise précisément le **Spin & Go à 3 joueurs** ; fine-tuning sur 320k décisions puis RL sur 270k mains de solveur ; 78 % d'accord avec le solveur en « tolerant accuracy » ; 13,4 ± 12,9 BB/100 contre Slumbot — [arXiv 2509.22387](https://arxiv.org/pdf/2509.22387). PokerBench — [arXiv 2501.08328](https://arxiv.org/abs/2501.08328) **[non rouvert]**.

### Inferences
- **Réaliste sur le matériel du projet** : (a) re-solve exact turn/river (aucun réseau, comme GTO Wizard pour la river) ; (b) depth-limited solving à la Modicum avec valeurs de feuille issues d'un blueprint/rollouts biaisés (4 continuation strategies) — c'est l'approche à plus faible coût publiée (700 core-hours, 16 Go) ; (c) éventuellement un petit réseau de valeurs spécialisé (une profondeur, un type de pot) entraîné sur des solves produits par le solveur tabulaire, la RTX 2080 servant à l'entraînement et non à la génération.
- **Irréaliste** : reproduire ReBeL (90 DGX-1), DeepStack (175 core-years) ou un réseau généraliste de type GTO Wizard couvrant 5–150 bb. Le goulot est la génération de millions de sous-jeux résolus, pas l'entraînement.
- Deep CFR / DREAM / NFSP : pas adaptés. Deep CFR perd contre une abstraction tabulaire de taille moyenne en HU Limit, et le résultat ICLR 2026 suggère que ces méthodes n'apportent rien de décisif à ressources égales. Un LLM (SpinGPT : 78 % d'accord) n'est pas assez fiable comme moteur de référence, mais peut servir à la couche d'explication.
- L'unsafe solving « depuis le début de la street » est jugé « nearly safe in practice » par GTO Wizard et utilisé par Modicum aux premiers tours : acceptable pour un outil d'étude, à signaler dans le badge de précision.

### Gaps
- Coût d'entraînement des réseaux de GTO Wizard AI : non publié. Coût d'entraînement poker de Student of Games : non trouvé dans la partie lue.
- Je n'ai trouvé aucun papier ouvert 2023–2026 décrivant un réseau de valeurs NLHE entraînable sur un seul GPU grand public avec exploitabilité mesurée.

---

## 5. Théorie à 3 joueurs : absence de garantie de convergence vers Nash, ce qui est connu empiriquement, traitement par les solveurs multiway

### Takeaway
À 3 joueurs (même à somme nulle), CFR garantit seulement la convergence vers un coarse correlated equilibrium et l'élimination des stratégies itérativement strictement dominées ; et un Nash exact lui-même ne garantit plus aucune valeur plancher. Empiriquement, CFR produit pourtant des stratégies à très faible gain de déviation unilatérale (ε ≤ 0,017 en Leduc 3 joueurs) et des agents champions (ACPC 2009–2013, Pluribus).

### Cited Findings
- Abou Risk & Szafron (AAMAS 2010) : pour les jeux à trois joueurs ou plus, « we lose all theoretical guarantees » ; leurs agents CFR de Limit Hold'em à 3 joueurs ont pourtant fini 1er et 2e de l'épreuve 3 joueurs de la Computer Poker Competition 2009 ; ils introduisent le strategy grafting / experts heads-up pour le passage à l'échelle — [résumé du papier](https://webdocs.cs.ualberta.ca/~duane/publications/abstracts/2010aamas.shtml), [mémoire de master d'Abou Risk](https://poker.cs.ualberta.ca/publications/abourisk.msc.pdf).
- Gibson (2013/2014) : premières propriétés théoriques du regret minimization hors somme nulle 2 joueurs — CFR élimine la domination stricte itérée (« eliminate iterative strict domination ») ; agent Hold'em 3 joueurs vainqueur des épreuves 3 joueurs de l'ACPC 2012 ; une modification de CFR pour plus de deux joueurs atteint la même qualité en un quart du temps et la moitié de la mémoire — [arXiv 1305.0034](https://arxiv.org/abs/1305.0034). Thèse : agents vainqueurs de six des sept épreuves 3 joueurs disputées de 2010 à 2013 — [thèse Gibson](https://www.cs.ualberta.ca/~games/poker/publications/gibson.phd.pdf) (via extrait de recherche).
- Pluribus : « The algorithms we used to construct Pluribus are not guaranteed to converge to a Nash equilibrium outside of two-player zero-sum games » ; « in a game with more than two players, it is possible to lose even when playing an exact Nash equilibrium strategy » ; « it is not generally possible to efficiently compute a Nash equilibrium in a game with three or more players » — [blog Meta AI](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/).
- Si CFR converge en multijoueur, la moyenne des stratégies est un équilibre ; mais sans garantie de convergence, rien n'assure que les stratégies obtenues soient proches d'un Nash — [Ganzfried, Nowak, Pinales, arXiv 1804.04789](https://arxiv.org/html/1804.04789). Le même papier montre qu'un agent jouant un Nash exact dans un jeu à 3 joueurs à information imparfaite bat une variété d'adversaires réalistes — [résumé](https://arxiv.org/abs/1804.04789).
- Leduc à 3 joueurs : Abou Risk & Szafron avaient obtenu seulement un 0,130-Nash avec CFR ; MacQueen & Wright (NeurIPS 2023) trouvent que CFR+ en self-play « always computed an approximate Nash equilbrium with ϵ≤0.013 » et CFR ε ≤ 0,017 — [arXiv 2310.11518](https://arxiv.org/html/2310.11518v3).
- Garantie conditionnelle (MacQueen & Wright) : si le jeu est δ-proche d'un jeu polymatriciel à somme constante (CSP) et γ-subgame stable, la « vulnerability » (perte maximale face au pire profil adverse non corrélé) d'une stratégie issue de tout algorithme no-external-regret est ≤ (n−1)·γ + 2δ. Leduc 3 joueurs : δ = 0,009 et γ = 0,004 en moyenne. Que le Texas Hold'em soit bien approché par un tel jeu reste une **conjecture non vérifiée** ; l'analyse suppose des adversaires qui ne se coordonnent pas — [arXiv 2310.11518](https://arxiv.org/html/2310.11518v3).
- Kuhn à 3 joueurs : famille infinie d'équilibres paramétrée (Szafron, Gibson, Sturtevant, AAMAS 2013) ; le joueur 2 peut choisir un paramètre β ∈ [0, 1/4] sans changer son EV et ainsi « distribute a certain EV however he likes between Players 1 and 3 », sans aucune collusion — [GTO Wizard, Quirks of Nash Equilibrium in Multiway](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/).
- Fictitious play vs CFR en multijoueur : Ganzfried rapporte que fictitious play donne de meilleures approximations de Nash que (counterfactual) regret minimization sur diverses classes et tailles de jeux ; avec redémarrages aléatoires il résout aussi des cas où la version standard échoue — [arXiv 2001.11165](https://arxiv.org/abs/2001.11165).
- Juin 2026 : Projected Exploitability Descent (Ganzfried) sur un Kuhn généralisé à 3 joueurs ; « No prior exact algorithms scale to the version of the game with deck size larger than 4 » ; FP et CFR sont nettement meilleurs dans les premières itérations, d'où un hybride FP-PED — [arXiv 2606.29169](https://arxiv.org/abs/2606.29169).
- NashConv à 3 joueurs : CFR vanilla sur Leduc atteint à l'itération 500 un NashConv de ~0,064 à 2 joueurs et ~0,194 à 3 joueurs — [Lanctot et al., arXiv 1711.00832](https://arxiv.org/pdf/1711.00832) (via extrait de recherche).
- GTO Wizard sur ses solutions 3-way (août 2025) : « NE solutions don't have the same properties and guarantees as two-player zero-sum games » ; la stratégie optimale multiway est « more of an ill-defined problem » ; le solveur vise un QRE très proche de Nash et la qualité est mesurée en Nash distance — [3-way Benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/).
- GTO Wizard sur la collusion : un Nash « can be exploited if two or more opponents simultaneously change their strategy to collude against you » — [What does GTO aim to achieve?](https://blog.gtowizard.com/what-does-gto-aim-to-achieve/) ; « There is no such thing as an unexploitable strategy in multiway scenarios » — [10 Tips for Multiway Pots](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/) (les deux via extraits de recherche).
- GTO Wizard nuance pour le NLHE réel : dans un exemple 3-way (UTG open, BTN et BB call), forcer une déviation ne reproduit pas le transfert d'EV du Kuhn ; conclusion « these clean opportunities for EV transfers are practically nonexistent » et « Nash Equilibriums provide a strong baseline » — [Quirks of Nash Equilibrium in Multiway](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/).
- Chiffres de faisabilité GTO Wizard 3-way : river 3-way résolue exactement en quelques secondes à < 0,1 % du pot (100 spots, SPR 1 à 20) ; turn : perte d'EV moyenne 0,20 % du pot, 90 % des spots < 0,31 % (175 spots) ; à nombre de nœuds égal, une itération 3-way coûte ~1,5× (flop/turn) à ~2× (river) une itération HU ; l'arbre grossit « by at least 8x » ; un solveur traditionnel met « multiple minutes on machines with 64 cores » pour un turn 3-way à 0,1 %, et un flop 3-way à plusieurs tailles demande « multiple days » et « up to terabytes of RAM » — [3-way Benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/).
- GTO Wizard préflop multiway (fév. 2026) : jusqu'à 9 joueurs mais au plus 3 joueurs voient le flop ; il est « intractable to compute the Nash distance in preflop multiway spots » — validation par comparaison à des solveurs tiers et à des recherches plus profondes, sans chiffre publié — [Custom Multiway Solving](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/).
- HRC : indicateur « Exploit% » par joueur (« In a real Nash Equilibrium all "Exploit%" values have to be zero ») ; CFR+ conseillé si Exploit% converge mal sur des mains complexes — [fil 2+2 HRC](https://forumserver.twoplustwo.com/167/poker-software/holdemresources-calculator-hrc-1705032/index28.html).
- MonkerSolver : la page produit ne dit rien de l'exploitabilité ni des garanties en multiway — [monkerware.com](https://monkerware.com/solver.html).
- PioSOLVER, cas analogue en HU non somme nulle (rake, ICM) : « minimizing the EV of the opponent is not the same as maximizing the MES EV » ; une solution d'exploitabilité nulle peut encore laisser un joueur changer de stratégie à son profit au détriment de l'autre — [docs PioSOLVER](https://piosolver.com/docs/viewer/numbers_in_piosolver/).

### Inferences
- **Pourquoi la garantie tombe** : en 2 joueurs somme nulle, regret moyen → 0 implique que la stratégie *moyenne* est un ε-Nash (minimax). À 3 joueurs, regret → 0 implique seulement que la distribution empirique des profils joués est un coarse correlated equilibrium ; les marginales par joueur (ce que le solveur affiche) n'ont pas à former un Nash. Le format du projet (winner-take-all en chipEV) rend la main à 3 joueurs à somme nulle, mais cela ne restaure rien : tout jeu à 2 joueurs à somme générale se plonge dans un jeu à 3 joueurs à somme nulle.
- **Trois pertes distinctes**, à ne pas confondre : (1) *convergence* — l'algorithme peut ne pas atteindre un Nash ; (2) *sélection* — il existe plusieurs Nash, non interchangeables : si chaque joueur joue « sa » part d'un équilibre différent, le profil n'est pas un équilibre ; (3) *sécurité* — même un Nash exact ne garantit pas d'EV plancher, car deux adversaires déviant (même sans se concerter) peuvent vous coûter de l'EV.
- **Ce qui reste mesurable et doit être mesuré** : le gain de best response unilatéral de chaque joueur (ε_i), c'est-à-dire NashConv = Σ ε_i, ou max ε_i (c'est la « Nash distance » de GTO Wizard et l'« Exploit% » de HRC). Si tous les ε_i sont petits, le profil est un ε-Nash *certifié a posteriori*, indépendamment de l'absence de garantie a priori. C'est faisable exactement au préflop push/fold et à la river 3-way, et seulement dans l'abstraction pour le reste.
- La garantie polymatricielle suggère (sans le prouver pour le hold'em) que le poker est « presque » décomposable en duels, donc que les stratégies CFR à 3 joueurs sont peu vulnérables face à des adversaires non coordonnés — ce qui est exactement le cadre de parties entre amis sans collusion délibérée.
- Dès qu'un joueur a foldé, le sous-jeu restant est un 2 joueurs à somme nulle en chipEV (avec argent mort) : toutes les garanties HU reviennent **conditionnellement aux ranges d'entrée**, qui héritent, elles, de l'arbitraire de l'équilibre préflop à 3.

### Gaps
- Je n'ai pas pu lire le PDF AAMAS-10 : les résultats exacts d'Abou Risk & Szafron sur Kuhn à 3 joueurs et le nombre d'itérations associé au 0,130-Nash de Leduc ne sont pas vérifiés.
- Les travaux de Ganzfried & Sandholm sur le jam/fold à 3 joueurs (AAMAS 2008, IJCAI 2009) relèvent d'un autre chercheur du projet et n'ont pas été rouverts ici.
- Aucune mesure publiée d'ε-Nash ou de vulnerability pour des stratégies NLHE 3-handed complètes (préflop + postflop) ; GTO Wizard déclare lui-même ne pas pouvoir calculer la Nash distance préflop multiway.
- Aucune documentation trouvée de MonkerSolver ou de GTO+ sur les limites théoriques du multiway.

---

## 6. Concrètement : fiabilité des conseils à 3 joueurs (préflop vs postflop) et avertissements honnêtes à afficher

### Takeaway
À 3 joueurs, le conseil doit être présenté comme « une stratégie d'équilibre approché, stable face à des adversaires qui jouent chacun pour soi », pas comme « le coup inexploitable ». La fiabilité est élevée en préflop à tapis courts et dans tous les pots devenus heads-up, moyenne en préflop profond, et nettement plus faible en postflop 3-way.

### Cited Findings
- Aucune stratégie n'est inexploitable en multiway et la garantie d'EV minimale disparaît — [GTO Wizard, 10 Tips for Multiway Pots](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/) ; [Meta AI, Pluribus](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/).
- Les stratégies d'équilibre multiway restent une base utile : faible Nash distance = jeu « more stable and predictable », point de départ pour la modélisation adverse — [GTO Wizard, Quirks](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/) ; succès empirique contre des humains d'élite — [Meta AI, Pluribus](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/) ; succès d'un agent Nash exact à 3 joueurs — [arXiv 1804.04789](https://arxiv.org/abs/1804.04789).
- Précision atteignable : river 3-way < 0,1 % du pot en quelques secondes en résolution exacte ; turn 3-way ~0,20 % du pot de perte d'EV moyenne avec réseaux de neurones ; flop 3-way multi-tailles hors de portée d'un solveur traditionnel sans téraoctets de RAM — [GTO Wizard 3-way Benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/).
- La qualité préflop multiway n'est pas certifiable par Nash distance sur l'arbre complet, même chez le leader commercial — [GTO Wizard, Custom Multiway Solving](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/).
- Les nœuds rarement atteints sont mal convergés dans un solveur Nash (« ghostlines ») ; métrique TPWL river ~0,38 % en Nash contre ~0,01 % en QRE — [GTO Wizard, QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/).
- Pluribus « does not adapt its strategy to the observed tendencies of its opponents » — [Meta AI, Pluribus](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/).

### Inferences

**Grille de fiabilité proposée pour l'outil**

| Situation à 3 joueurs | Ce que le solveur peut certifier | Fiabilité du conseil | Raison |
|---|---|---|---|
| Préflop push/fold (≤ ~10–15 bb) | ε_i exact par joueur (arbre énumérable) | Élevée | ε-Nash vérifiable a posteriori ; reste la non-unicité |
| Préflop avec raises/calls (15–150 bb) | ε_i seulement dans l'abstraction postflop | Moyenne | dépend du modèle postflop ; Nash distance non calculable sur le jeu complet |
| Pot devenu HU après un fold | exploitabilité HU exacte | Élevée, conditionnelle aux ranges | sous-jeu 2 joueurs somme nulle ; ranges issues d'un équilibre à 3 non unique |
| River 3-way | ε_i exact | Bonne | arbre petit, résolution exacte possible |
| Turn 3-way | ε_i exact si l'arbre tient en RAM, sinon approché | Moyenne | coût ×8 en nœuds et ×1,5–2 par itération |
| Flop 3-way | ε_i dans l'abstraction seulement | Faible à moyenne | abstraction agressive ou depth-limit obligatoire |

**Conséquences pour la notation des coups**
- La « perte d'EV » d'un coup à 3 joueurs est une perte *par rapport à ce profil d'équilibre approché*, pas par rapport à une valeur de jeu. Deux solves légitimes peuvent donner des fréquences différentes, voire des EV différentes pour un même joueur (cf. Kuhn à 3 : un joueur peut déplacer de l'EV entre les deux autres à EV constante pour lui).
- Recommandation de conception : (1) seuils de notation plus larges à 3 joueurs qu'en HU ; (2) ne jamais classer en « erreur » un écart d'EV inférieur à max(ε_i mesuré, bruit de sampling) ; (3) noter sur l'EV des actions, pas sur l'écart aux fréquences de mix ; (4) stocker et afficher ε_i par joueur pour chaque solution 3-way ; (5) fixer les graines et les paramètres pour que la même situation redonne le même conseil.
- Contre des amis qui ne jouent pas l'équilibre, la réponse exploitante (best response à un profil estimé) est à 3 joueurs *mieux fondée* que la référence « GTO » : elle ne dépend pas d'une garantie de Nash. La référence d'équilibre garde sa valeur comme défaut quand on ne sait rien des adversaires.

**Avertissements à afficher (formulations proposées)**
- Badge permanent sur toute solution 3-way : « Équilibre approché à 3 joueurs — pas de garantie d'inexploitabilité. »
- Info-bulle : « À 3 joueurs, il existe plusieurs équilibres possibles. Ce conseil est le meilleur coup *si les deux autres joueurs suivent cette même solution*. Si les deux adversaires dévient en même temps (même sans se concerter), votre EV peut baisser. »
- Indicateur chiffré : « Gain maximal qu'un joueur obtiendrait en déviant seul : SB x %, BB y %, BTN z % du pot » (ou « non mesurable sur l'arbre complet, mesuré dans l'abstraction »).
- Sur les pots redevenus HU : « Exact en heads-up à partir d'ici, pour les ranges supposées. »
- Sur le postflop 3-way abstrait : « Approché : mains regroupées par familles / profondeur limitée. Écarts d'EV inférieurs à N bb non significatifs. »
- Sur les lignes rares : « Ligne rarement atteinte à l'équilibre : solution recalculée localement » (ou, à défaut, « peu fiable »).

### Gaps
- Pas de donnée publique chiffrant la variabilité des fréquences et des EV entre deux solves 3-handed NLHE indépendants (graines ou algorithmes différents) : à mesurer soi-même en phase de validation.
- Pas de seuils de notation « façon échecs » publiés et justifiés pour le multiway ; les seuils proposés ci-dessus sont à calibrer empiriquement.

---

## 7. Métriques d'exploitabilité (mbb/main, % du pot, NashConv) et seuils jugés bons

### Takeaway
Les solveurs postflop expriment l'exploitabilité en % du pot (moyenne des gains de best response des deux joueurs) et visent 0,1–0,5 % ; la recherche l'exprime en mbb/main sur le jeu entier, avec ~1 mbb/g comme définition de « essentiellement résolu ». À 3 joueurs, il faut rapporter un gain de déviation par joueur (NashConv), pas une exploitabilité unique.

### Cited Findings
- PioSOLVER : « The exploitability is defined as the difference between the EV of the current strategy and the MES EV » ; valeur affichée = (MES(OOP) − EV(OOP) + MES(IP) − EV(IP)) / 2 ; la page ne recommande aucun seuil — [docs PioSOLVER](https://piosolver.com/docs/viewer/numbers_in_piosolver/). « Perfect equlibirum has exploitability of 0 » ; plus la solution est précise, plus les écarts d'EV entre actions mixées se réduisent — [FAQ piofiles](https://piofiles.com/faq/).
- GTO Wizard : la Nash distance est le gain d'EV maximal obtenu par déviation unilatérale, en part du pot ; solutions pré-calculées résolues à 0,3 % du pot ou mieux (souvent ~0,1 % pour les spots à faible SPR, 3BP/4BP) ; solutions custom flop : moyenne 0,12 % depuis avril 2025 (0,165 % de nov. 2024 à avr. 2025, 0,21 % avant), la plupart entre 0,06 % et 0,18 % ; river re-résolue à 0,1 % — [GTO Wizard AI Benchmarks](https://blog.gtowizard.com/gto-wizard-ai-benchmarks/). Ancienne page : 0,2–0,3 % pour les solutions — [Understanding Nash Distance](https://old.gtowizard.com/understanding-nash-distance/) (via extrait de recherche).
- Règle d'usage côté joueurs (source secondaire, site de formation) : arrêter le solve sous 0,5 % du pot pour l'étude — [Deuces Cracked](https://www.deucescracked.com/poker/strategy/solver-fundamentals).
- Temps typiques à 0,1 % sur river : 0,32 s en Nash, 0,36 s en QRE chez GTO Wizard — [QRE](https://blog.gtowizard.com/introducing-quantal-response-equilibrium-the-next-evolution-of-gto/).
- Référence recherche : HU Limit Hold'em résolu à 0,986 mbb/g — [arXiv 1407.5042](https://arxiv.org/pdf/1407.5042). Repères NLHE : tout folder = 750 mbb/g ; LBR extrait 3 302 à 4 675 mbb/g des bots à abstraction de 2014–2016 ; LBR n'extrait rien de DeepStack — [arXiv 1701.01724](https://ar5iv.labs.arxiv.org/html/1701.01724). LBR n'est qu'une borne inférieure peu coûteuse de la best response — [arXiv 1612.07547](https://arxiv.org/abs/1612.07547).
- ReBeL : sur turn endgame hold'em, exploitabilité équivalente à ~125 itérations de CFR tabulaire sur le jeu complet ; le papier note que les meilleurs agents utilisent typiquement 100 à 1 000 itérations de CFR — [arXiv 2007.13544](https://ar5iv.labs.arxiv.org/html/2007.13544).
- NashConv (somme sur les joueurs du gain de best response) est la métrique usuelle à n joueurs, p. ex. 0,194 pour CFR sur Leduc à 3 joueurs à l'itération 500 — [arXiv 1711.00832](https://arxiv.org/pdf/1711.00832) ; HRC l'expose par joueur sous le nom Exploit% — [fil 2+2 HRC](https://forumserver.twoplustwo.com/167/poker-software/holdemresources-calculator-hrc-1705032/index28.html).
- En non somme nulle (rake, ICM), une exploitabilité nulle n'a plus le sens minimax — [docs PioSOLVER](https://piosolver.com/docs/viewer/numbers_in_piosolver/). Hors périmètre ici (chipEV sans rake), sauf à 3 joueurs.
- Évaluation par parties jouées : AIVAT réduit d'environ 10× le nombre de mains nécessaire à significativité — [arXiv 2603.23660](https://arxiv.org/abs/2603.23660) ; ~85 % de réduction d'écart-type chez DeepStack — [arXiv 1701.01724](https://ar5iv.labs.arxiv.org/html/1701.01724).

### Inferences
- Seuils raisonnables pour l'outil en HU : **≤ 0,5 % du pot pour l'affichage « approché », ≤ 0,3 % pour la bibliothèque flop, ≤ 0,1 % pour turn/river re-résolus à la demande** (alignés sur la pratique GTO Wizard). Viser moins de 0,1 % a peu d'intérêt pédagogique.
- Conversion : % du pot → bb en multipliant par le pot de départ du sous-arbre. Exemple : 0,3 % d'un pot de 5,5 bb ≈ 0,0165 bb = 16,5 mbb par main atteignant ce flop. Les mbb/g de la recherche portent sur le jeu complet et ne sont pas directement comparables.
- Le seuil de notation des coups doit être nettement supérieur au seuil d'exploitabilité du solve : une « imprécision » plus petite que l'exploitabilité affichée est du bruit.
- À 3 joueurs : afficher ε_i par joueur en % du pot et leur maximum ; préciser si la mesure est faite sur le jeu réel ou dans l'abstraction.
- L'exploitabilité mesurée dans un arbre à tailles de mise restreintes ne dit rien de l'exploitabilité face à des tailles hors arbre (leçon des résultats LBR) : à mentionner dans la section validation.

### Gaps
- Aucune recommandation officielle de seuil trouvée dans la documentation PioSOLVER (la fourchette « 0,3–0,5 % du pot en pratique Pio » évoquée dans le brief n'est confirmée que par des sources secondaires).
- Pas de seuil de NashConv « bon » publié pour le NLHE à 3 joueurs ; les seuls chiffres sont ceux de GTO Wizard (< 0,1 % river, ~0,2 % turn), fournis par l'éditeur et non reproduits indépendamment.
