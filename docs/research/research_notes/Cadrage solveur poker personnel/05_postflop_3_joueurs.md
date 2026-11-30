# Postflop à 3 joueurs (3-way) sur matériel grand public — faisabilité, mémoire, approches, qualité, temps de réponse

> Notes de recherche arrêtées au 30 novembre 2026. Périmètre : question 5 du § 6 du brief (« le point dur »).
> Conventions : « estimation » = calcul fait par moi (arithmétique montrée, incertitude indiquée) ; « non vérifié » = information vue seulement dans un extrait de moteur de recherche ou page non consultable (403/404).
> Les papiers Pluribus et Modicum ont été lus dans leur texte intégral (PDF extraits localement) ; les chiffres cités en viennent directement.

---

## 0. Synthèse : est-ce faisable sur 8 / 16 / 24 Go, et quelle stratégie retenir ?

### Takeaway
Oui, mais pas « un solveur 3-way général » : sur 8–24 Go, le 3-way postflop **exact** (vector-form DCFR, sans abstraction) n'est réaliste que pour les **rivers et turns** (quelques Mo à ~300 Mo, secondes à minutes) et pour les **flops à SPR ≤ 3–5 avec 1 taille de mise** (≈1–6 Gio) ; au-delà (SPR ≥ 10, plusieurs tailles), il faut du **MCCFR + bucketing** (2–8 Go, 30–60 min pour ~2 % du pot d'exploitabilité) ou une bibliothèque pré-calculée hors ligne. La stratégie pragmatique est en couches : réduction à du HU dès qu'un joueur se couche (cas très majoritaire), 3-way exact à la demande pour river/turn et petits SPR, flops 3-way pré-calculés ou approchés avec badge « approché ».

### Cited Findings
- Référence commerciale : GTO Wizard a lancé le solve 3-way postflop personnalisé en août 2025 ; il indique qu'un CFR naïf « could take weeks on servers requiring terabytes of RAM » pour un seul flop, et qu'ajouter un troisième joueur « can increase computational complexity by a factor of 1000 or more » — [GTO Wizard, annonce 3-way](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims)
- Un solveur 3-way **exact** open source récent (Rust, Discounted CFR, sans abstraction, stacks égaux) résout un flop 3-way « lean » (~2,0 M de nœuds, 1 taille par street) avec ~3,8 Go de RAM, ~7 s/itération sur 4 cœurs, 1,8 % du pot après 40 itérations (< 5 min) et 0,74 % après 60 (~7 min) — [PokerTrainer PR #9, 27 nov. 2026](https://github.com/poshakpathak/PokerTrainer/pull/9)
- Un solveur 3-way **MCCFR + buckets** (« Monker-shaped ») mesure sur un flop 3-way, ranges 100 %, SPR 4, 7,28 M de nœuds, 16 threads (Ryzen 9800X3D, 32 Go) : exploitabilité (best response exacte à 3 sièges) de 19–28 % du pot à 60 s, 6–9 % à 5 min, 2,3–2,5 % à 30 min, 1,6–1,8 % à 60 min ; pic mémoire 2,6 Go (preset 30×4 buckets) à 8,0 Go (200/200 buckets), contre 17 Go pour la variante vectorisée — [HoldemTools PR #87, 21 sept. 2026](https://github.com/rebrag/HoldemTools/pull/87)
- Un solveur « traditionnel » met « multiple minutes on machines with 64 cores » pour un turn 3-way à 0,1 % et « multiple days and would require up to terabytes of RAM » pour un flop avec plusieurs tailles — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)

### Inferences
- **8 Go (M2)** : river et turn 3-way exacts : oui (Mo à centaines de Mo). Flop 3-way exact : oui seulement à SPR ≤ ~3 avec 1 taille et ranges réalistes (≈1–2 Gio, voir § 1) ; SPR 5–10 : non en exact (5–12 Gio), possible en MCCFR bucketé (≈2,6 Go mesurés par HoldemTools pour un arbre comparable).
- **16 Go (PC)** : flop 3-way exact jusqu'à SPR ≈ 10 avec ranges réalistes et stockage 16 bits (≈6 Gio) ; ranges 100 % (pots limpés) seulement jusqu'à SPR ≈ 3 (≈3–6 Gio).
- **24 Go (Oracle ARM)** : flop 3-way exact jusqu'à SPR ≈ 10–13 (≈100 bb) avec 1 taille et ranges réalistes (≈9–19 Gio) ; 150 bb (SPR ≈ 20) hors de portée en exact (22–131 Gio) → MCCFR + buckets obligatoire.
- **VPS (2,3 Go libres)** : uniquement river 3-way exact à la demande (≤ ~2 Mio) et turn 3-way à petit SPR (≤ ~100–300 Mio), plus le service de la bibliothèque pré-calculée.
- Stratégie recommandée (détail au § 4) : (1) préflop 3-handed résolu à part (fournit les ranges) ; (2) **HU dès qu'un joueur a foldé** → `postflop-solver` ; (3) 3-way **river/turn exacts à la demande** ; (4) 3-way **flop à petit SPR** exact (hors ligne ou à la demande sur PC/Oracle, 5–30 min) ; (5) 3-way flop profond : bibliothèque MCCFR bucketée hors ligne + badge « approché » ; (6) heuristiques multiway en langage clair en repli.

### Gaps
- Aucune mesure directe sur M2 8 Go, sur Ampere A1 (Oracle) ni sur le VPS : tous les temps pour ce matériel sont des extrapolations à partir des deux PR GitHub ci-dessus et des chiffres GTO Wizard.
- Les deux solveurs open source 3-way trouvés sont des projets personnels très récents (sept.–nov. 2026), sans licence visible, non audités ; leurs chiffres sont auto-déclarés.

---

## 1. Modèle mémoire/temps d'un CFR vector-form à 3 joueurs (taille d'arbre, showdown à 3, estimations de RAM)

### Takeaway
À 1 taille de mise par street, l'arbre 3-way fait ≈7× (SPR 3) à ≈12–23× (SPR 10–20) l'arbre HU équivalent, et ~99 % de la mémoire est sur la river ; le coût par itération et par nœud n'est que ~1,5–2× celui du HU si le showdown à 3 est calculé par inclusion–exclusion (et non en O(n³)). Mes estimations de RAM (flop 3-way, 1 taille) : ~0,1–0,5 Gio à SPR 1, ~1–6 Gio à SPR 2–3, ~6–36 Gio à SPR 10, ~22–131 Gio à SPR 20 ; avec bucketing, de quelques Mo (imperfect recall à la Pluribus) à 2,6–8 Go (buckets par board à la Monker).

### Cited Findings
- Taille d'arbre : « Adding a third player usually increases tree size by at least 8x » ; exemple 1 (stacks 97,5, pot 7,5, bet 75 %, raise 100 %) = 7,5 M de nœuds ; exemple 2 court (stacks 18, pot 6 → SPR 3, bets 33 % et 75 %, raises 50 % et 100 %) ≈ 16 M de nœuds, ≈10× l'arbre HU — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- Coût par itération : à nombre de nœuds égal, une itération 3-way coûte ≈1,5× le HU au flop/turn et ≈2× à la river ; une implémentation naïve peut multiplier la complexité par « 1000x » — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- Résoudre street par street (avec des valeurs prédites aux feuilles) réduit l'exemple flop de 7,5 M de nœuds à 259 nœuds flop, « a reduction of 30000x in complexity » — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- Showdown à 3 exact avec card removal : un solveur Rust open source calcule les valeurs terminales 3-way par « inclusion-exclusion over the cards two opponent hands share » plus un balayage trié par force gérant les égalités (y compris à 3), vérifié contre la force brute sur toutes les paires de mains adverses — [PokerTrainer PR #9](https://github.com/poshakpathak/PokerTrainer/pull/9)
- Alternative par échantillonnage : en MCCFR « pinned hero » (chaque siège reçoit une main, parcours scalaire, external sampling), le showdown devient « one scalar showdown_share per showdown » ; débit mesuré 384–450 k deals/s (16 threads) contre 144 deals/s pour la variante vectorisée du même projet — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- Pluribus fait le même choix : MCCFR (Monte Carlo Linear CFR) pour les grands sous-jeux ou tôt dans la main, et « an optimized vector-based form of Linear CFR » qui n'échantillonne que les cartes du board pour les petits sous-jeux — [Brown & Sandholm, Science 2019](https://noambrown.com/papers/19-Science-Superhuman.pdf)
- Calibration mémoire observée : ~2,0 M de nœuds (CO open, BTN et BB call, Ks7d2c, 1 taille/street) → ~3,8 Go, exact, pas d'isomorphisme de couleurs — [PokerTrainer PR #9](https://github.com/poshakpathak/PokerTrainer/pull/9) ; 7,28 M de nœuds, ranges 100 %, SPR 4 → 17 Go (vectorisé), 8,0 Go (buckets 200/200), 2,6 Go (buckets 30×4) — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- `b-inary/postflop-solver` (base HU prévue) utilise Discounted CFR, sans abstraction, et est strictement heads-up ; développement suspendu depuis octobre 2023 — [postflop-solver](https://github.com/b-inary/postflop-solver)

### Inferences
**Modèle de stockage (estimation, la mienne).** Par nœud de décision du joueur *i* : `mains_i × actions × (regret + stratégie cumulée)`, soit 8 octets par (main, action) en f32 ou 4 octets en 16 bits compressés. Chaque nœud d'action du turn est répliqué pour 49 cartes, chaque nœud river pour 49 × 48 = 2 352 runouts ordonnés ; mains possibles par joueur : C(49,2) = 1 176 au flop, 1 128 au turn, 1 081 à la river (ranges 100 %).

**Énumération d'arbres (script maison, hypothèses : stacks égaux, pot = 1, bet 66 % pot, soit raise = all-in seulement, soit 1 raise taille pot ; all-in forcé si le reste < 20 % du pot ; pas d'isomorphisme ; nœuds de décision uniquement).** « Réalistes » = ~400 combos par joueur en moyenne (ex. BTN ~40 %, SB flat ~10–15 %, BB ~35–50 %).

| Flop 3-way, 1 bet / 1 raise | Séquences d'action F/T/R | Nœuds de décision (boards développés) | RAM ranges 100 % (16 bits / f32) | RAM ranges ~400 combos (16 bits / f32) | Ratio nœuds vs HU |
|---|---|---|---|---|---|
| SPR 1 | 12 / 12 / 12 | 28 824 | 0,23 / 0,46 Gio | 0,08 / 0,16 Gio | 3× |
| SPR 2–3 | 33 / 93 / 153 | 364 446 | 3,0 / 6,0 Gio | 1,0 / 2,1 Gio | 7× |
| SPR 5 | 57 / 264 / 699 | 1 657 041 | 14,3 / 28,6 Gio | 4,9 / 9,8 Gio | 11× |
| SPR 10 | 78 / 345 / 864 | 2 049 111 | 17,8 / 35,5 Gio | 6,1 / 12,2 Gio | 12× |
| SPR 13 (≈100 bb) | 78 / 375 / 1 269 | 3 003 141 | 27,1 / 54,3 Gio | 9,3 / 18,6 Gio | 11× |
| SPR 20 (≈150 bb) | 150 / 936 / 3 123 | 7 391 310 | 65,3 / 130,6 Gio | 22,4 / 44,7 Gio | 23× |

- Arithmétique type (SPR 2–3, f32, ranges 100 %) : actions F/T/R = 75 / 195 / 315 ; mémoire = 75×1 176×8 + 195×49×1 128×8 + 315×2 352×1 081×8 octets ≈ 0,7 Mo + 86 Mo + 6,4 Go ≈ 6,0 Gio. La river pèse 98–99 % du total dans tous les cas.
- Incertitude : facteur ×2–3. Sources d'écart : isomorphisme de couleurs (réduit), buffers temporaires et structures d'arbre (+20–50 %), ranges réelles, règles d'all-in. Recoupement : mes ordres de grandeur encadrent les deux mesures publiées (3,8 Go pour ~2 M de nœuds en ranges étroites ; 17 Go pour 7,28 M de nœuds en ranges 100 % à SPR 4), et mon ratio 3-way/HU (7–23×) est cohérent avec le « at least 8x / ~10x » de GTO Wizard.
- **Sous-jeux partiels (estimation, f32, ranges 100 %)** : river 3-way seule = 12 à 78 nœuds de décision → 0,2 à 1,5 Mio ; turn 3-way (turn + 48 rivers) = 588 nœuds (SPR ≤ 1, ~10 Mio), 4 497 nœuds (SPR 2–3, ~78 Mio), 16 638 nœuds (SPR 10, ~300 Mio). Tout cela tient même sur le VPS.
- **Avec bucketing, deux styles très différents** : (a) buckets de mains *par nœud de board* (style Monker/HoldemTools) : mémoire ≈ nœuds × buckets × actions × octets ; avec 120 buckets au lieu de 1 081 mains, gain ≈ ×9 sur les ranges 100 % (SPR 10 : ~36 → ~4 Gio en f32) — cohérent avec les 2,6–8,0 Go mesurés ; (b) *imperfect recall* à la Pluribus (buckets partagés entre boards, flop lossless 1 176 + 200 buckets turn + 200 buckets river par séquence d'action) : (186×1 176 + 759×200 + 1 860×200) × 8 octets ≈ 5,7 Mio à SPR 10, ≈17 Mio à SPR 20 — la mémoire n'est plus une contrainte, c'est la qualité de l'abstraction qui le devient.
- **Coût du showdown à 3 (dérivation personnelle, à valider à l'implémentation)** : naïf = somme sur toutes les paires de mains adverses pour chaque main du héros, O(n³) ≈ 1 081³ ≈ 1,26 × 10⁹ opérations par terminal. Efficace : trier par force ; poids de victoire de la main *h* = P_j(h)·P_k(h) (produits de sommes préfixes des reach adverses) − corrections de card removal : paires (a, b) partageant une carte = Σ_c P_j^c(h)·P_k^c(h) − doublons (a = b), et retrait des mains contenant une carte de *h* via des sommes préfixes par carte. Coût ≈ O(n × ~50) par terminal et par joueur au pire, soit ~50 k opérations au lieu de ~1 k en HU — compatible avec le « ~2× par nœud à la river » annoncé par GTO Wizard si les sommes par carte sont maintenues incrémentalement.
- **SPR réels à 3 joueurs (arithmétique)** : pot min-raisé 3-way = 6 bb, SPR = (S − 2)/6 → S = 8 bb : 1 ; 14 bb : 2 ; 20 bb : 3 ; 25 bb : 3,8. Pot limpé 3-way = 3 bb, SPR = (S − 1)/3 → 7 bb : 2 ; 10 bb : 3 ; 16 bb : 5 ; 25 bb : 8 ; 31 bb : 10. Open 2,5× à 100 bb : 97,5/7,5 = 13 ; à 150 bb : ≈19,7. Conséquence : « SPR < 2 » ne couvre que les pots relancés ≤ ~14 bb ou limpés ≤ ~7 bb ; un pot **limpé** à 25 bb est déjà à SPR 8.

### Gaps
- Je n'ai trouvé aucune publication académique décrivant l'évaluation vectorielle exacte d'un showdown à 3 avec card removal ; la seule source est une description de PR GitHub (non auditée). La façon dont MonkerSolver le fait n'est pas documentée publiquement (il échantillonne des mains, ce qui contourne le problème, d'après la rétro-ingénierie HoldemTools).
- Un dépôt `RaduPelea/poker-gto` annoncerait un solveur 3 joueurs turn/river avec card removal « first-order » (approché) : page en 404 lors de la consultation — non vérifié.
- Pas de mesure de l'effet de l'isomorphisme de couleurs sur un arbre 3-way (le solveur PokerTrainer n'en a pas).

---

## 2. Outils existants : ce qu'ils font et ce que rapportent les utilisateurs

### Takeaway
Fin 2026, le 3-way postflop « grand public » est dominé par GTO Wizard AI (réseaux de neurones + solve street par street, quelques secondes, ~0,2 % du pot au turn) ; MonkerSolver et HRC le font localement par MCCFR + buckets (qualité moindre, RAM élevée pour les gros arbres) ; PioSOLVER et `postflop-solver` restent HU. Il n'existe **aucune brique open source mature** pour le 3-way postflop, seulement des projets personnels de 2026.

### Cited Findings
**GTO Wizard (commercial, SaaS)**
- Lancement du 3-way postflop personnalisé en août 2025 : ranges et tailles de mise libres, nodelocking, stacks asymétriques, side pots, rake, bunching effect ; pas d'ICM, de sizing dynamique ni de rapports agrégés au lancement — [GTO Wizard, annonce](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims) ; [PokerNews, 13 août 2025](https://www.pokernews.com/news/2025/08/gto-wizard-becomes-even-more-powerful-3-way-postflop-spots-49408.htm)
- Technique : flop et turn utilisent des « predictive neural networks » combinés à du solving classique ; la river est résolue exactement (« no sampling, no neural networks ») ; l'équilibre visé est un QRE « very close to Nash » — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- Précision publiée : rivers 3-way sous 0,1 % du pot en quelques secondes (100 spots, SPR 1–20) ; turns : perte d'EV moyenne 0,20 % du pot sur 175 spots (7 spots préflop dont 4 en MTT ChipEV 25 bb, 25 turns chacun, 3 tailles de bet et 2 de raise), 90 % des turns sous 0,31 % ; le **flop n'est pas benchmarké** (les auteurs se disent « confident ») — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- « Most multiway spots solve accurately in just a few seconds » ; des limites de complexité d'arbre sont imposées (arbre trop gros → invitation à simplifier) — [GTO Wizard, annonce](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims)
- Février 2026 : solve préflop multiway jusqu'à 9 joueurs, « abstraction-free and blueprint-free », mais **toujours limité à 3 joueurs atteignant le flop** (ce plafond réduit le temps de solve d'environ 20× dans l'exemple cité) ; le postflop multiway reste limité au 3-way ; le calcul de la Nash distance y est déclaré intractable — [GTO Wizard, Custom Multiway Solving, 3 févr. 2026](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/)
- Août 2026 : extension annoncée du 3-way postflop à l'ICM et aux bounties — [PokerFuse](https://pokerfuse.com/latest-news/2026/8/gtowizard-launches-multiway-icm-postflop-solving/) (lu via extrait de recherche, non vérifié en détail)

**MonkerSolver (commercial, local)**
- Résout Hold'em et Omaha « from any street with any number of players » ; minimum Windows 64 bits ou macOS avec 8 Go de RAM ; la taille d'arbre solvable dépend de la RAM ; 499 € ; version gratuite limitée au turn et à la river — [MonkerWare](https://monkerware.com/solver.html)
- Repose sur l'abstraction : fusion de mains « stratégiquement similaires » en buckets partageant les mêmes fréquences ; plusieurs réglages d'abstraction — [MonkerWare, compare](https://monkerware.com/compare.html)
- Rétro-ingénierie de ses tables (tiers, non officiel) : bucket = 4 × strength + tier ; flop et turn = 30 quantiles de force × 4 tiers d'un second moment ; river = 30 buckets de force ; 69 à 117 buckets « vivants » par flop canonique ; 1 755 flops et 16 432 turns canoniques — [HoldemTools PR #86](https://github.com/rebrag/HoldemTools/pull/86)
- Forme de l'algorithme d'après le même auteur : chaque siège reçoit une main, lookup de bucket par nœud, parcours scalaire, external sampling (« single-sample MCCFR in the abstract game ») — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- Retours de forum (posts ~2019–2020, **non vérifiés** : forum en 403, lus via extraits de recherche) : « 3 way NL 100bb takes really long like one day on 5820k 32gb ram » ; 128 Go conseillés pour bien couvrir le 3-handed, 256 Go pour le 4-handed ; 128 Go jugés insuffisants pour un 3-way postflop multi-tailles ; 64 Go « good for some postflop sims, but still very limited » — [2+2, fil MonkerSolver](https://forumserver.twoplustwo.com/167/poker-software/monkersolver-1651569/)
- Un revendeur de sims Monker prévient que les simulations peuvent prendre des semaines sur serveurs dédiés à très forte RAM — [monkerguy.com](https://www.monkerguy.com/help.htm) (extrait de recherche)

**Simple 3-Way (SimplePoker, commercial, local)**
- « Nash solver » pour spots 3-way postflop à partir d'arbres d'action et de ranges de trois joueurs ; river 3-way gratuite ; configuration requise : Intel Core i5 et **au moins 16 Go de RAM** ; 249 $ pour 1 an ; Windows — [SimplePoker, Simple 3-way](https://simplepoker.com/en/Solutions/Simple_3-way)

**HRC (HoldemResources Calculator, commercial, local)**
- Calculs postflop dédiés pour pots « heads-up and multiway » ; abstractions : Strict [HQ+] (isomorphismes seuls), Balanced [HQ], Relaxed [MQ], Imperfect Recall [LQ] (issu de l'option 16k buckets, dégrade surtout la river, EV non affichées sur cette street) ; les flops multiway produisent de très gros arbres, la river peut nécessiter le LQ — [HRC docs, Postflop](https://www.holdemresources.net/docs/postflop/)
- Pour les sims préflop avec modèle postflop : défaut HRC Pro 1024 / 256 / 256 buckets flop/turn/river ; Classic fixe à 256 buckets, Pro jusqu'à 16 384 — [HRC docs, Tree config](https://www.holdemresources.net/docs/tree-config/) ; [HRC pricing](https://www.holdemresources.net/hrc/pricing)

**Open source (GitHub, recherche du 30 nov. 2026)**
- `poshakpathak/PokerTrainer` : solveur 3-way flop/turn/river exact (Rust, DCFR), stacks égaux, pas de side pots, pas d'isomorphisme, pas de nodelocking ; validé contre `postflop-solver` sur des spots HU (accord à 0,01 jeton) ; licence non indiquée — [PR #9](https://github.com/poshakpathak/PokerTrainer/pull/9)
- `rebrag/HoldemTools` (`htsolver`) : multiway 3+ sièges en MCCFR external sampling + buckets, outil `engine plan` d'estimation mémoire/débit ; 0 étoile, licence non visible ; depth-limiting proposé mais non implémenté — [PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- `ericgjackson/slumbot2019` (C++, MIT, 178 étoiles, dernier push 2023) : « Supports multiplayer » mais seulement via MCCFR (pas CFR+), pas de best response réelle en multijoueur ; recommande un arbre de mises « reentrant » car l'arbre explose en multijoueur — [slumbot2019](https://github.com/ericgjackson/slumbot2019)
- `happybigmtn/robopokermulti` (Rust, MIT, 1 étoile) : fork multiway de robopoker, MCCFR external sampling + abstraction k-means/EMD, PostgreSQL ; machine d'entraînement recommandée 16 vCPU / 120 Go ; aucun résultat publié — [robopokermulti](https://github.com/happybigmtn/robopokermulti)
- `MatthewPDingle/GTOpen` (Python, Apache-2.0, 111 étoiles) et `Ollienel777/poker-solver` (Rust) : préflop multiway mais **postflop HU uniquement** — [GTOpen](https://github.com/MatthewPDingle/GTOpen) ; [Ollienel777/poker-solver](https://github.com/Ollienel777/poker-solver)

### Inferences
- Le « Monker preset » (30×4 buckets) coûte à lui seul ~2,2 % du pot sur le test turn de HoldemTools (0,39 % avec 200/200 buckets) : c'est un ordre de grandeur plausible de la qualité « petite abstraction » de Monker en Hold'em, à prendre avec réserve (mesure tierce, un seul arbre).
- Aucun des projets open source 3-way n'est réutilisable tel quel (pas de licence = tous droits réservés ; projets d'une personne, quelques semaines d'existence). Ils valent comme **preuves de faisabilité chiffrées** et comme sources d'idées (inclusion–exclusion, « pinned hero », `engine plan`).
- L'exigence « 16 Go minimum » de Simple 3-Way et les 3,8 Go de PokerTrainer pour un flop lean confirment que le flop 3-way exact à petit arbre tient sur une machine de bureau.

### Gaps
- Simple 3-Way : algorithme, abstraction éventuelle, temps de solve et RAM par arbre non documentés sur la page produit.
- MonkerSolver : aucune source primaire consultable sur la RAM/temps d'un flop 3-way Hold'em ; les chiffres de forum sont anciens et non vérifiés.
- PioSOLVER : non recherché ici (HU uniquement, d'après le brief). DeepSolver, Odin, Supremus : non vérifiés dans cette session pour le multiway.
- La précision **flop** 3-way de GTO Wizard n'est pas publiée.

---

## 3. Approches de recherche (Pluribus, Modicum, réseaux de valeur, MCCFR) et coût d'une version réduite à 3 joueurs

### Takeaway
La recette académique éprouvée en multijoueur est Pluribus : blueprint MCCFR très abstrait (200 buckets par street) + recherche temps réel à profondeur limitée (4 stratégies de continuation aux feuilles, 500 buckets pour les streets futures), sans garantie théorique à 3+ joueurs. Modicum prouve qu'une version HU tient sur 4 cœurs / 16 Go (700 core-hours). Une version « 3-max seulement, petite abstraction » est plausible sur 16–24 Go, mais demande un blueprint par configuration de tapis — c'est le nombre de configurations, pas la RAM, qui coûte.

### Cited Findings
**Pluribus (6-max, 100 bb)**
- Blueprint : « computed in 8 days on a 64-core server for a total of 12,400 CPU core hours. It required less than 512 GB of memory » ; coût estimé ~144 $ en spot cloud — [Brown & Sandholm, Science 2019](https://noambrown.com/papers/19-Science-Superhuman.pdf)
- En jeu : deux Intel Haswell E5-2695 v3 (28 cœurs), moins de 128 Go ; recherche de 1 à 33 s par sous-jeu ; 20 s par main en moyenne — [Brown & Sandholm, Science 2019](https://noambrown.com/papers/19-Science-Superhuman.pdf)
- Abstraction d'information : lossless au premier tour (169 mains) ; « lossy abstraction on each betting round after the first one, with 200 buckets per round » dans le blueprint ; en recherche, lossless pour la street en cours et « 500 buckets per round » pour les suivantes — [Supplément Pluribus](https://noambrown.com/papers/19-Science-Superhuman_Supp.pdf)
- Abstraction d'action : 664 845 654 séquences d'action dans le blueprint, dont 413 507 309 effectivement rencontrées (mémoire allouée à la volée) ; en recherche, 1 à 6 tailles de raise et 100 à 2 000 séquences d'action par sous-jeu — [Supplément Pluribus](https://noambrown.com/papers/19-Science-Superhuman_Supp.pdf)
- Feuilles : 4 stratégies de continuation au choix de chaque joueur (blueprint, blueprint biaisé fold, biaisé call, biaisé raise) — [Meta AI, Pluribus](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/)
- Le blueprint n'est joué tel quel qu'au premier tour d'enchères ; ensuite la recherche le remplace — [Brown & Sandholm, Science 2019](https://noambrown.com/papers/19-Science-Superhuman.pdf)
- Sans depth-limit, la recherche au flop avec plus de trois joueurs est « likely infeasible » — [Supplément Pluribus](https://noambrown.com/papers/19-Science-Superhuman_Supp.pdf)
- Garanties : les algorithmes sont « not guaranteed to converge to a Nash equilibrium outside of two-player zero-sum games » ; « it is possible to lose even when playing an exact Nash equilibrium strategy » à plus de deux joueurs — [Meta AI, Pluribus](https://ai.meta.com/blog/pluribus-first-ai-to-beat-pros-in-6-player-poker/)

**Modicum (HU, Brown, Sandholm & Amos 2018)**
- Construit avec « only a 4-core CPU and 16 GB of memory » ; blueprint MCCFR de 700 core-hours ; stratégie stockée en floats 4 octets = 5 Go ; 169 mains préflop puis 30 000 buckets par street — [arXiv 1805.08195](https://arxiv.org/abs/1805.08195)
- Temps réel : depth-limited solving sur les deux premiers tours (MCCFR 30 s préflop, 10–30 s au flop) ; à partir du turn, résolution jusqu'à la fin (150–1 000 itérations d'un CFR+ modifié au turn, 300–2 000 à la river) ; ~20 s par main — [arXiv 1805.08195](https://arxiv.org/abs/1805.08195)
- Variante avec petit réseau aux feuilles : DNN de 2 couches cachées × 64 neurones, 180 M d'exemples par joueur, évaluation des feuilles en 5–10 s, valeurs stockées en ~50 Mo — [arXiv 1805.08195](https://arxiv.org/abs/1805.08195)
- Comparaison de coûts citée : Slumbot ~250 000 core-hours et 2 To de RAM ; Baby Tartanian8 ~2 M core-hours et 18 To ; DeepStack « over 1,000,000 core hours » — [arXiv 1805.08195](https://arxiv.org/abs/1805.08195)
- Le papier suppose un jeu à deux joueurs à somme nulle, « though many of the ideas extend to general sum and more than two players » — [arXiv 1805.08195](https://arxiv.org/abs/1805.08195)

**Travaux récents (2026)**
- « Safe Subgame Resolving in Multiplayer Games » (Li & Huang, 19 nov. 2026) : premier théorème de sûreté *conditionnel* pour le resolving à 3+ joueurs, sous forme de certificat a posteriori (une passe de best response par adversaire) ; sur Leduc à 3 et Kuhn à 3–6 joueurs, le resolving « unsafe » dégrade le profil dans 12 % à 100 % des mises à jour ; non testé sur de grands jeux — [arXiv 2611.25981](https://arxiv.org/abs/2611.25981)
- « Real-Time Parallel CFR » (Li & Huang, mai 2026) : pipeline CPU-GPU pour le depth-limited CFR, feuilles évaluées par réseau sur GPU, 3,3–3,4× d'accélération postflop, ~47–54 ms/itération — mais **HUNL uniquement** — [arXiv 2605.19928](https://arxiv.org/abs/2605.19928)
- ReBeL : convergence prouvée vers un équilibre de Nash uniquement dans les jeux à deux joueurs à somme nulle — [arXiv 2007.13544](https://arxiv.org/abs/2007.13544) (rappel de mémoire du résumé ; papier non relu dans cette session, à confirmer par le chercheur « algorithmes »)

### Inferences
- **Mémoire d'une recherche « à la Pluribus » pour un sous-jeu 3-way (estimation)** : 2 000 séquences × (≈700 lignes en moyenne entre 1 081 mains lossless et 500 buckets) × 3 actions × 8 octets ≈ 34 Mo. La mémoire n'est pas le verrou ; les « < 128 Go » de Pluribus servent à garder le blueprint 6-max compressé en RAM.
- **Temps d'une telle recherche sur 4–8 cœurs (estimation grossière)** : Pluribus = 1–33 s sur 28 cœurs Haswell de 2014 en 6-max. À scaling linéaire en cœurs et gain par cœur ×2–3 sur M2, on obtient ~2–60 s par sous-jeu pour du 3-max ; plutôt ~5–150 s sur l'Oracle ARM (cœurs plus lents). Incertitude ×3 au moins.
- **Blueprint 3-max réduit (estimation, forte incertitude)** : avec 1 taille postflop, un arbre flop 3-way compte ~280 (SPR 3) à ~1 700 (SPR 13) séquences de décision (cf. § 1). En supposant ~30 lignes préflop menant à un flop 3-way et ~100 lignes HU (~170 séquences chacune) : ≈68 000 séquences × 200 buckets × ~2,5 actions × 8 octets ≈ 270 Mo par configuration de tapis ; ≈10–20× plus avec 2 tailles (≈3–5 Go). Temps : borne basse par règle de trois sur Pluribus (12 400 × 1 M / 414 M ≈ 30 core-hours pour ~1 M de séquences), borne haute de l'ordre de Modicum (700 core-hours pour un blueprint HU à 30 000 buckets) → **~30 à ~1 000 core-hours par configuration de tapis**, soit ~8 h à ~10 jours sur 4 cœurs Oracle. Avec une grille de profondeurs (5–150 bb) × combinaisons de 3 tapis, la facture se multiplie par 20–100 : c'est un projet de plusieurs mois de calcul gratuit, à réserver à une V3.
- Les réseaux de valeur « maison » pour le 3-way (style DeepStack/GTO Wizard) sont hors budget : la génération des données d'entraînement (millions de sous-jeux résolus) coûte bien plus que la RTX 2080 ne peut fournir ; le précédent DeepStack (> 1 M core-hours en HU) donne l'échelle. Le petit DNN de Modicum (2 × 64) montre toutefois qu'un réseau minuscule suffit *si* l'on dispose d'un blueprint pour générer les cibles.
- Le resolving multijoueur n'ayant pas de garantie de sûreté (arXiv 2611.25981), un garde-fou simple est applicable dans l'outil : après un solve 3-way, mesurer le gain de best response de chaque joueur dans le sous-jeu et afficher le badge de confiance en conséquence.

### Gaps
- Aucun chiffre publié sur le coût d'un blueprint Pluribus restreint à 3 joueurs ; mon estimation repose sur des règles de trois fragiles.
- Supremus, Student of Games, DeepStack multiway : non vérifiés dans cette session (couverts par le chercheur « algorithmes »). Je n'ai trouvé aucun papier 2023–2026 proposant un réseau de valeur ouvert pour le NLHE à 3 joueurs.
- La thèse de Gibson (arXiv 1305.0034, agents 3 joueurs de l'ACPC) est apparue en recherche mais n'a pas été lue ici.

---

## 4. Approximations pragmatiques, leur qualité, et fréquence réelle des spots 3-way

### Takeaway
La réduction à du HU dès qu'un joueur a foldé couvre l'essentiel du postflop 3-handed : en jeu « solveur » à 18–25 bb, j'estime qu'un flop 3-way ne survient que dans ~1–4 % des mains (estimation, hypothèses non sourcées) — mais nettement plus souvent en partie entre amis où l'on limpe. Les vrais spots 3-way se traitent par ordre de coût : river/turn exacts, flop à petit SPR exact, flop profond en MCCFR bucketé hors ligne, heuristiques multiway en repli ; l'approximation « paires de HU » est biaisée et à proscrire.

### Cited Findings
**Fréquences préflop 3-handed (éléments partiels)**
- À 18 bb, tapis égaux, le BTN min-raise 31,9 % et limpe 1 % ; fréquence d'ouverture BTN à tapis égaux : 32,4 % à 15 bb, 42,1 % à 34 bb — [GTO Preflop, comparatif outils Spin & Go](https://gtopreflop.com/posts/best-spin-and-go-tools)
- À 16–25 bb, le BTN « min-raises roughly 40% of hands » ; la BB défend ~65–70 % contre un min-raise ; « a big share » des pots se décide préflop — [GTO Gecko, Spin & Go strategy](https://gtogecko.com/blog/spin-and-go-strategy)
- SB premier à parler à 15 bb (BTN a foldé) : all-in 19,6 %, raise 2,5× 23,3 %, limp 19,5 %, fold 37,7 % (capture GTO Wizard) — [bitB Spins](https://bitb-spins.com/articles/spin-and-go-strategy/)
- Cold call de la SB contre un min-raise BTN ≈ 6 % selon un solveur (profondeur non précisée, contexte probablement cash) — [888poker](https://www.888poker.com/magazine/debunking-small-blind-sb-myths) (extrait de recherche, non vérifié)
- « Half of a Spin mirrors a heads-up hyper SNG » ; plus de 95 % des Spin & Go sont winner-takes-all — [GTO Wizard, Introduction to Spin & Gos](https://blog.gtowizard.com/an-introduction-to-spin-gos/)

**Pourquoi le multiway ne se déduit pas du HU (biais des approximations par paires)**
- Défense partagée : les fréquences de fold des défenseurs se multiplient ; chaque défenseur folde en moyenne α^(1/n) avec α = s/(s+1) ; exemple : contre un overbet 125 % pot, ~25 % de défense par joueur en multiway contre 44 % en HU ; le joueur qui clôt l'action défend généralement plus — [GTO Wizard, 10 Tips for Multiway Pots](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/)
- Le range bet « fails miserably in most multiway spots » ; tailles plus petites, ranges de mise plus linéaires, overbets « much rarer than in HU pots », peu de purs bluffs — [GTO Wizard, 10 Tips for Multiway Pots](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/)
- Effet du joueur « au milieu » (BTN face à un c-bet ¼ pot du CO sur T♠7♥4♠) : en HU fold ~10 % / call ~73 % / raise ~17 % ; en 3-way (BB derrière) fold ~31 % / call ~39 % / raise ~30 % ; la réponse devient « tighter, more aggressive, and more linear » ; les heuristiques HU « are especially likely to steer you wrong » — [GTO Wizard, Monkey in the Middle, 2 mars 2026](https://blog.gtowizard.com/monkey-in-the-middle-3-way-pot-heuristics/)
- Dans le même exemple, la BB folde ~85 % après c-bet + raise contre ~45 % après c-bet + call — [GTO Wizard, Monkey in the Middle](https://blog.gtowizard.com/monkey-in-the-middle-3-way-pot-heuristics/)

**Qualité mesurée des approximations « abstraction + MCCFR »**
- Coût de la seule abstraction (test turn, % du pot) : preset Monker 30×4 = 2,17 ; histogramme 200/200 = 0,39 ; moments 200×4/200 = 0,68 — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- EV racine après 1 h sur le flop 3-way test : 29,97 / 32,43 / 37,61 (buckets 200/200) et 29,88 / 32,38 / 37,74 (preset) contre 29,99 / 32,55 / 37,46 pour MonkerSolver (valeurs rapportées par l'auteur) — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- HRC déconseille le bucketing imperfect-recall quand la précision river compte et recommande l'abstraction la plus fine sur la première street, plus lâche ensuite — [HRC docs, Postflop](https://www.holdemresources.net/docs/postflop/)

**Plafonner à 3 joueurs au flop**
- Même pour des sims préflop à 9 joueurs, GTO Wizard AI limite à 3 le nombre de joueurs atteignant le flop, avec « a limited impact on the strategy and EVs » — [GTO Wizard, Custom Multiway Solving](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/)

### Inferences
**(a) Réduction à du HU dès qu'un joueur folde.** Une fois un joueur couché (préflop ou postflop), le reste de la main est un jeu à deux joueurs à somme nulle (pot + argent mort) : `postflop-solver` le résout exactement *étant donné les ranges*. Deux réserves : les ranges d'entrée viennent de la stratégie 3-way amont (préflop ou flop 3-way), donc héritent de son approximation ; le card removal des mains foldées (« bunching ») est ignoré — effet faible à 3 joueurs.

**Fréquence d'un flop 3-way en 3-handed (estimation, hypothèses explicites).** P(flop 3-way) ≈ P(BTN relance) × P(SB flat) × P(BB overcall). Avec BTN 32–40 % (sourcé), SB flat 6–15 % (un seul point sourcé à 6 %, le reste supposé), BB overcall 40–60 % (supposé) : 0,32 × 0,06 × 0,40 ≈ 0,8 % à 0,40 × 0,15 × 0,60 ≈ 3,6 % des mains. Les pots limpés 3-way sont négligeables à l'équilibre (BTN limp ~1 %). Sous ~12–15 bb le jeu devient largement jam/fold et la fréquence tend vers 0 (hors all-in préflop 3-way sans décision postflop). **En partie entre amis, les limps sont fréquents : la fréquence réelle peut être plusieurs fois supérieure** — à mesurer sur les mains saisies dans l'outil (compteur « flop vu à 3 »).

**(d) Spots 3-way à très petit SPR.** SPR ≤ 1 : 12 séquences de décision par street, ~29 000 nœuds développés, 0,1–0,5 Gio pour un flop entier (§ 1) → exact à la demande, même sur le M2. Un joueur déjà all-in préflop et deux joueurs encore en jetons : même taille qu'un arbre HU pour les décisions (seuls deux joueurs agissent), seul le showdown est à 3.

**(b) River et turn 3-way exacts.** River : ≤ 1,5 Mio, secondes ; turn : 10–300 Mio, dizaines de secondes à minutes (§ 6). Limite : il faut les ranges à l'entrée de la street, donc une stratégie flop 3-way (exacte, pré-calculée ou approchée). Résoudre le turn avec des ranges issues d'un flop approché reste utile : l'erreur du flop se propage aux ranges, pas à la résolution locale.

**(c) Flop 3-way en MCCFR + buckets.** D'après HoldemTools : 2,6–8 Go et ~30–60 min sur 16 threads pour ~1,6–2,5 % du pot d'exploitabilité, dont 0,4–2,2 % imputables à l'abstraction. Sur 4–8 cœurs : ~2–4 h (extrapolation linéaire). Acceptable pour une bibliothèque hors ligne, pas pour du temps réel.

**(e) Heuristiques en repli (explications).** Formule de défense partagée appliquée au 3-way (2 défenseurs) contre un bet 66 % pot : α = 0,66/1,66 = 0,398 ; en HU défense = 60 % ; à deux défenseurs, fold moyen = √0,398 = 0,63, soit ~37 % de défense chacun, le dernier à parler défendant plus. Utilisable pour le panneau « pourquoi ce coup » et comme garde-fou de vraisemblance d'une solution approchée.

**(f) Bibliothèque 3-way hors ligne (estimation).** Flops exacts à petit SPR : ~2–30 min et 1–6 Gio chacun sur PC/Oracle → 100 flops représentatifs × 5 configurations de tapis × 15 min ≈ 125 h machine. Flops profonds en MCCFR bucketé : ~2–4 h chacun sur 4–8 cœurs → 100 flops × 3 configurations ≈ 600–1 200 h (1–2 mois d'Oracle 24/7) — à limiter à une poignée de textures.

**(g) Approximation « paires de HU ».** Résoudre BTN-vs-BB et BTN-vs-SB séparément puis combiner ignore la défense partagée (sur-défense de chaque joueur), l'action non close du joueur du milieu (sur-call, sous-raise) et le resserrement des ranges de mise : l'exemple GTO Wizard montre des écarts de 20–35 points de fréquence. Biais systématique → à ne pas utiliser comme « solution », seulement comme point de départ d'affichage immédiat, explicitement étiqueté.

### Gaps
- **Pas de statistique publiée trouvée** sur la part de mains 3-handed allant au flop à 3 (ni solveur agrégé, ni population Spin & Go) ; les fréquences de flat SB et d'overcall BB en 3-max 20–25 bb ne sont pas sourcées. L'estimation 1–4 % est à valider avec la propre solution préflop de l'outil.
- Aucune mesure publiée de l'erreur commise en résolvant un turn/river 3-way à partir de ranges flop approchées.
- La synthèse de l'article « Monkey in the Middle » sur le fold de la BB était ambiguë dans l'extraction ; les chiffres 85 % / 45 % sont à revérifier à la source avant citation dans le rapport.

---

## 5. Qualité : comment la mesurer, quelles réserves, quelle sensibilité au choix d'équilibre

### Takeaway
À 3 joueurs on mesure, pour chaque joueur, le gain de sa best response unilatérale contre les deux autres stratégies figées (en % du pot) ; c'est calculable exactement dans un sous-jeu vector-form, mais un ε faible ne donne ni unicité ni garantie de ne pas perdre. En pratique, GTO Wizard rapporte que les transferts d'EV entre équilibres sont difficiles à trouver en Hold'em réaliste, et vise ~0,1–0,3 % du pot ; un outil personnel doit viser < 0,5–1 % en exact et afficher honnêtement ~2 % et plus en bucketé.

### Cited Findings
- « Finding an optimal strategy in multiway spots is more of an ill-defined problem » ; la métrique retenue est une « Nash distance » : pour chaque joueur, sa stratégie turn est verrouillée dans un solveur traditionnel, les autres se ré-optimisent librement, on mesure la perte d'EV du joueur verrouillé, puis on moyenne sur les joueurs — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- Un équilibre multijoueur n'offre pas « the same kind of security or unexploitable guarantee found in the two-player zero-sum case » ; deux joueurs peuvent, volontairement ou non, ajuster leurs stratégies d'une manière qui exploite le troisième — [GTO Wizard, Quirks of Nash Equilibrium in Multiway](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/)
- Non-unicité : au Kuhn poker à 3 joueurs « there are infinitely many equilibria » ; le joueur 2 peut, sans changer sa propre EV, répartir une certaine EV entre les joueurs 1 et 3 — [GTO Wizard, Quirks](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/)
- Portée pratique : « this EV transfer problem doesn't seem to be a large concern in Hold'em » ; les auteurs « came up short » en cherchant des exemples réalistes ; l'équilibre reste « a strong baseline that protects you from making costly errors » — [GTO Wizard, Quirks](https://blog.gtowizard.com/quirks_of_nash_equilibrium_in_multiway/)
- Mise en garde grand public : en multiway, « The GTO solution is no longer guaranteed to be unexploitable » — [GTO Wizard, 10 Tips](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/)
- Mesure open source : exploitabilité par « exact 3-seat best response » en % du pot ; à 60 s, 19–28 % du pot, jugé « not a strategy to ship at the minute mark » — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- Limite d'outillage : dans slumbot2019, les best responses « real-game » ne sont pas calculables en multijoueur — [slumbot2019](https://github.com/ericgjackson/slumbot2019)
- Resolving multijoueur : aucune garantie de sûreté inconditionnelle ; un certificat a posteriori (une passe de best response par adversaire) détecte les mises à jour nuisibles — [arXiv 2611.25981](https://arxiv.org/abs/2611.25981)

### Inferences
- Métrique recommandée pour l'outil : ε_i = EV(best response de i contre σ_−i) − EV_i(σ), par joueur, en % du pot ; afficher max_i ε_i. Coût : une passe de best response par joueur, du même ordre qu'une itération de CFR. À noter : la métrique GTO Wizard (adversaires ré-optimisés contre un joueur verrouillé) n'est pas identique à ce gain unilatéral ; les chiffres ne sont pas directement comparables.
- En abstraction, distinguer deux erreurs : convergence *dans* le jeu abstrait (mesurable) et perte due à l'abstraction (mesurable seulement par best response dans le jeu réel, donc sur petits arbres). Ordre de grandeur mesuré : 0,4–2,2 % du pot pour 200 à 120 buckets au turn.
- Non-unicité : deux solves du même spot (graines ou algorithmes différents) peuvent donner des fréquences différentes pour une EV proche. Conséquence UX : noter les décisions sur la **perte d'EV** (robuste) plutôt que sur l'écart de fréquence, et élargir les seuils « imprécision / erreur » en 3-way. Test de stabilité simple : relancer avec 2–3 graines et comparer EV et action majoritaire.
- La notation « façon échecs » en 3-way doit porter un badge distinct (« équilibre approché à 3 joueurs — pas de garantie d'inexploitabilité »).

### Gaps
- Aucune étude quantitative trouvée sur l'ampleur des écarts de stratégie entre équilibres dans des spots NLHE 3-way réalistes (seulement l'affirmation qualitative de GTO Wizard).
- La définition formelle de la « Nash distance » de GTO Wizard n'est pas publiée ; l'exploitabilité 3-way de MonkerSolver n'est documentée nulle part.

---

## 6. Temps de réponse par approche sur le matériel disponible ; pré-calcul vs à la demande

### Takeaway
Ordres de grandeur : river 3-way = secondes partout (y compris VPS) ; turn 3-way = dizaines de secondes à quelques minutes ; flop 3-way exact à petit SPR = 5–30 min sur M2/PC/Oracle ; flop 3-way profond = heures en MCCFR bucketé. Seuls river et turn sont servables « à la demande » ; les flops 3-way relèvent de la bibliothèque ou d'un job en arrière-plan.

### Cited Findings
- Flop 3-way exact lean (~2 M de nœuds, ~3,8 Go) : ~7 s/itération sur 4 cœurs ; ~10 s/itération pour un pot limpé à ranges larges ; < 5 min pour 1,8 % du pot, ~7 min pour 0,74 % — [PokerTrainer PR #9](https://github.com/poshakpathak/PokerTrainer/pull/9)
- Flop 3-way MCCFR bucketé (7,28 M de nœuds, 16 threads) : 5 min → 6–9 % ; 30 min → ~2,4 % ; 60 min → 1,6–1,8 % du pot — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- Turn 3-way par solveur traditionnel à 0,1 % : « multiple minutes on machines with 64 cores » (3 tailles de bet, 2 de raise) ; rivers 3-way : sous 0,1 % « in a few seconds » — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- MonkerSolver : ~1 jour pour un 3-way NL 100 bb sur i7-5820K / 32 Go (forum, ~2019–2020, non vérifié) — [2+2, fil MonkerSolver](https://forumserver.twoplustwo.com/167/poker-software/monkersolver-1651569/)
- Pluribus : 1–33 s par sous-jeu sur 28 cœurs — [Brown & Sandholm, Science 2019](https://noambrown.com/papers/19-Science-Superhuman.pdf) ; Modicum : 10–30 s au flop, ~20 s par main sur 4 cœurs (HU) — [arXiv 1805.08195](https://arxiv.org/abs/1805.08195)

### Inferences
Tableau d'ordres de grandeur (**estimations**, 1 taille de mise, cible ~0,5–1 % du pot en exact ; incertitude ×3) :

| Spot 3-way | Approche | RAM | VPS 2 vCPU | M2 8 Go | PC 16 Go | Oracle ARM 24 Go | Mode |
|---|---|---|---|---|---|---|---|
| River | exact vector-form | < 2 Mio | 2–20 s | < 2 s | < 2 s | 1–5 s | à la demande |
| Turn, SPR ≤ 3 | exact | 10–80 Mio | 1–5 min | 10–60 s | 10–60 s | 30 s–2 min | à la demande |
| Turn, SPR 10 | exact | ~300 Mio | 5–20 min | 1–4 min | 1–4 min | 2–8 min | à la demande / job |
| Flop, SPR ≤ 1 | exact | 0,1–0,5 Gio | non (RAM) | 0,5–3 min | 0,5–3 min | 1–5 min | à la demande |
| Flop, SPR 2–3 | exact | 1–6 Gio | non | 2–15 min (ranges étroites) | 2–15 min | 5–30 min | job / bibliothèque |
| Flop, SPR 5–13 | exact | 5–19 Gio (ranges étroites) | non | non | 15–40 min (16 bits, SPR ≤ 10) | 30–90 min | bibliothèque |
| Flop, SPR 5–20 | MCCFR + buckets, ~2 % | 2,6–8 Go | non | 2–4 h (preset léger) | 2–4 h | 3–6 h | bibliothèque |

- Base des extrapolations : PokerTrainer (4 cœurs, 7 s/itération pour ~2 M de nœuds, 40–60 itérations) mis à l'échelle au nombre de nœuds du § 1 ; HoldemTools mis à l'échelle au nombre de cœurs (16 → 4–8) ; cœurs Ampere A1 supposés ~2× plus lents qu'un cœur P du M2 (hypothèse non mesurée).
- RTX 2080 : aucune implémentation GPU ouverte de CFR 3-way trouvée (GTOpen a un backend CUDA, mais HU uniquement) → ne pas compter dessus pour le 3-way.
- « Réponse instantanée puis affinage » en 3-way : (1) immédiat : bibliothèque (flop le plus proche, même configuration) ou, à défaut, heuristique multiway étiquetée ; (2) secondes à minutes : solve exact river/turn avec les ranges issues de la bibliothèque ; (3) job de fond : flop exact à petit SPR sur PC/Oracle, résultat ajouté à la bibliothèque.
- À pré-calculer : flops 3-way (toutes profondeurs), ranges d'entrée par ligne préflop. À résoudre à la demande : rivers, turns, flops à SPR ≤ 1, et tous les sous-jeux devenus HU.

### Gaps
- Aucun benchmark sur le matériel exact de l'utilisateur ; un prototype de river 3-way (1–2 jours de travail) permettrait de calibrer tout le tableau.
- Temps de solve de Simple 3-Way et de HRC en 3-way : non publiés.

---

## 7. Side pots et joueurs all-in dans un pot 3-way en chipEV : notes de modélisation

### Takeaway
En chipEV, l'utilité est linéaire en jetons, donc un showdown avec side pots se décompose exactement en une somme de showdowns par « couche » de pot (pot principal à 3, side pot à 2) ; la difficulté est d'implémentation (types de terminaux, remboursement de mise non suivie, card removal du troisième joueur), pas théorique. Les outils commerciaux le gèrent ; le seul solveur open source 3-way exact ne le fait pas.

### Cited Findings
- GTO Wizard 3-way gère « asymmetric stacks, side pots with all-in players, any rake structure, and the bunching effect » — [GTO Wizard, 3-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/)
- Le solveur open source PokerTrainer est limité : « Equal stacks only, with no side pots » ; le rake y exclut la mise non suivie — [PokerTrainer PR #9](https://github.com/poshakpathak/PokerTrainer/pull/9)
- Le format visé (winner-take-all) justifie le chipEV : plus de 95 % des Spin & Go sont winner-takes-all, ce qui réduit l'impact de l'ICM — [GTO Wizard, Introduction to Spin & Gos](https://blog.gtowizard.com/an-introduction-to-spin-gos/)
- GTO Wizard n'a ajouté l'ICM au 3-way postflop qu'en 2026, un an après le chipEV — [PokerFuse, août 2026](https://pokerfuse.com/latest-news/2026/8/gtowizard-launches-multiway-icm-postflop-solving/) (extrait de recherche)

### Inferences
- **État de jeu** : par joueur, jetons engagés, tapis restant, drapeaux foldé / all-in. Les pots se déduisent au terminal en triant les montants engagés : couche 1 = min des engagements × nombre de contributeurs (+ argent mort des joueurs foldés), couche 2 = excédent entre les deux plus gros tapis, etc. Rembourser la part non suivie de la plus grosse mise.
- **Types de terminaux à prévoir** : (1) tous foldent sauf un ; (2) showdown à 3 sans side pot ; (3) showdown à 3 avec side pot (pot principal à 3 + side pot à 2) ; (4) un joueur all-in, puis l'un des deux autres folde plus tard : ce n'est **pas** un terminal « fold-win » mais un showdown HU pour le pot principal entre le joueur all-in et le joueur restant, le side pot allant au joueur restant ; (5) all-in avant la river : le tirage des cartes restantes se poursuit sans décision.
- **Évaluation** : utilité = Σ_couches part de la couche gagnée − jetons engagés. La couche à 3 utilise l'évaluateur 3-way (§ 1) ; la couche à 2 utilise l'évaluateur HU en O(n), mais pondérée par la masse de reach du troisième joueur compatible (card removal), ce qui se calcule par la même inclusion–exclusion.
- **Dynamique « dry side pot »** : quand un joueur est all-in et que le side pot est vide, bluffer ne rapporte que si cela fait folder une meilleure main pour le pot principal. En chipEV, il n'y a pas d'incitation ICM à « checker pour éliminer » ; le solveur trouve naturellement moins de bluffs, sans règle ad hoc.
- **Joueur all-in préflop + deux joueurs en jetons** : l'arbre de décision postflop est de taille HU (deux acteurs), seuls les terminaux sont à 3 ; c'est le cas 3-way le moins cher et l'un des plus fréquents à tapis courts → bon premier jalon d'implémentation.
- **Tapis inégaux** : la grille de pré-calcul 3-handed passe d'une dimension (tapis effectif) à deux ou trois (tapis de chaque joueur) ; pour le postflop 3-way, paramétrer la bibliothèque par (pot, deux plus petits tapis restants) réduit l'explosion, le plus gros tapis étant sans effet au-delà du second.
- Tests unitaires indispensables : conservation des jetons (somme des utilités = 0 sans rake), comparaison à une énumération brute sur petits ranges, cas d'égalités à 2 et à 3 sur chaque couche.

### Gaps
- Aucune source technique publique ne détaille l'implémentation des side pots dans un solveur vector-form 3-way ; les points ci-dessus sont du raisonnement, à valider par tests contre force brute.
- Effet de l'ordre de parole et des blindes mortes sur la paramétrisation de la bibliothèque : non étudié.

---

## 8. Impact sur l'architecture en cas d'extension ultérieure à 4 joueurs et plus

### Takeaway
Le vector-form exact ne passe pas l'échelle au-delà de 3 joueurs (arbre et inclusion–exclusion explosent) : à 4+, tout l'existant bascule en MCCFR à mains échantillonnées + abstraction (forme Monker/Pluribus), et même GTO Wizard plafonne à 3 joueurs au flop. Il suffit donc de rendre le *modèle de jeu* N-joueurs dès maintenant, sans chercher à généraliser le solveur exact.

### Cited Findings
- GTO Wizard AI : préflop jusqu'à 9 joueurs, mais « always limited to 3 players reaching the flop » ; le postflop à 4, 5 joueurs et plus est « in development » (février 2026) — [GTO Wizard, Custom Multiway Solving](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/)
- Pluribus : « additional players increase the size of subgames exponentially » ; la recherche au flop à plus de trois joueurs est jugée infaisable sans depth-limit ; l'allocation paresseuse des séquences d'action divise la mémoire par plus de 2 en 6-max — [Supplément Pluribus](https://noambrown.com/papers/19-Science-Superhuman_Supp.pdf)
- HoldemTools : au-delà de deux sièges, le reach des autres sièges « rides along (Pluribus) » ; dispersion entre graines à la river de 0,25–0,50 % du pot pour 4/6/8 sièges en ranges 100 % — [HoldemTools PR #87](https://github.com/rebrag/HoldemTools/pull/87)
- slumbot2019 : le multijoueur n'est supporté que par MCCFR et exige un arbre de mises « reentrant » — [slumbot2019](https://github.com/ericgjackson/slumbot2019)
- Retours Monker (non vérifiés) : 128 Go pour bien couvrir le 3-handed, 256 Go pour le 4-handed — [2+2, fil MonkerSolver](https://forumserver.twoplustwo.com/167/poker-software/monkersolver-1651569/)

### Inferences
- À rendre N-joueurs dès la V1 (coût faible) : représentation de l'état (tableaux par siège, liste de pots en couches), constructeur d'arbre, format d'historique de main, schéma de la bibliothèque (clé incluant le nombre de joueurs actifs), évaluateur de showdown par couches.
- À garder spécialisé : solveur HU (`postflop-solver`), solveur 3-way exact (inclusion–exclusion codée pour exactement 2 adversaires). Prévoir une interface commune `solve(sous-jeu) → stratégie + EV + métrique de qualité` pour brancher plus tard un moteur MCCFR N-joueurs.
- Un moteur MCCFR bucketé écrit pour le flop 3-way profond (§ 4c) est directement réutilisable à 4+ joueurs : c'est l'argument principal pour le concevoir générique en nombre de sièges.
- Politique à reprendre de GTO Wizard si l'on passe à 4+ : plafonner à 3 le nombre de joueurs voyant le flop dans les sims préflop.

### Gaps
- Aucun chiffre fiable sur la RAM/temps d'un flop 4-way en Hold'em sur matériel grand public ; hors périmètre du brief.
