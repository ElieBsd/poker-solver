# Solveur / IA de poker personnel — rapport de recherche et de cadrage

> **État : recherche en cours (rapport partiel).** Démarré le 30/11/2026.
> Ce fichier sera remplacé par le rapport complet à la fin de la recherche. En attendant, les notes de recherche détaillées (avec sources) s'accumulent, thème par thème, dans
> `research_notes/Cadrage solveur poker personnel/`. Si la session est interrompue, ces notes constituent le livrable partiel.

## Avancement des recherches

| # | Thème (questions du brief) | Fichier de notes | État |
|---|---|---|---|
| 1 | État de l'art algorithmique, HU vs 3 joueurs (Q1) | `01_algorithmes.md` | **terminé** |
| 2 | Inventaire des briques open source, licences, perfs (Q2) | `02_briques_existantes.md` | **terminé** |
| 3 | Tapis courts et préflop, push/fold, grilles de tapis (Q3) | `03_preflop_tapis_courts.md` | **terminé** |
| 4 | Postflop heads-up, pré-calcul, stockage (Q4, Q6) | `04_postflop_hu_precalcul.md` | **terminé** |
| 5 | Postflop à 3 joueurs (Q5) | `05_postflop_3_joueurs.md` | **terminé** |
| 6 | Puissance de calcul gratuite, GPU (Q7) | `06_calcul_gratuit.md` | **terminé** |
| 7 | Analyse de mains contre des ranges, fuites, bots, profils (Q8, Q9) | `07_analyse_bots_profils.md` | **terminé** |
| 8 | Saisie ultra-rapide, écran de résultat, explications (Q10, Q11) | `08_ux_saisie_explications.md` | **terminé** |
| 9 | Stack, déploiement, validation et tests (Q12, Q13) | `09_stack_validation.md` | **terminé** |

## Premiers résultats (provisoires, détail et sources dans les notes)

### Calcul gratuit (volet 6)

- **Oracle Always Free a été divisé par deux le 15 juin 2026** : 2 OCPU / 12 Go, et non plus 4 cœurs / 24 Go. L'hypothèse d'ouvrier « ARM 4 cœurs / 24 Go » du brief ne tient plus. Les cœurs Neoverse-N1 sont en outre lents (2 OCPU valent probablement moins d'un cœur P du M2, d'après Geekbench, pas d'après un benchmark CFR).
- **Meilleure source à 0 €** : l'essai GCP (300 $ / 90 jours, pas de facturation automatique). En VM Spot (8 vCPU / 32 Go à ~0,058 $/h), cela représente jusqu'à ~41 000 vCPU-heures, sous réserve du quota de vCPU de l'essai, non confirmé.
- **Budget gratuit estimé sur 3 mois** : 20 000 à 80 000 vCPU-heures (estimation centrale 35 000–45 000), puis 3 000–5 000 vCPU-heures/mois avec les sources permanentes (Mac la nuit, PC, Kaggle, Modal, Oracle, Azure for Students).
- **Exclus pour non-respect des CGU** : GitHub Actions comme ferme de calcul, Colab gratuit comme ouvrier, comptes multiples.
- **Attention facturation** : le crédit OVHcloud Public Cloud bascule automatiquement en payant ; Oracle en Pay As You Go facture au-delà des limites gratuites.
- **RTX 2080** : à ne pas intégrer comme GPU. Aucune implémentation GPU de CFR mûre et utile pour le poker n'a été trouvée ; le PC sert d'ouvrier CPU (16 Go).

### Algorithmes (volet 1)

- **Postflop HU, tabulaire** : DCFR (α=1,5, β=0, γ=2) reste le choix sûr ; le papier DCFR le donne égal ou supérieur à CFR+ sur des sous-jeux HUNL, en général d'un facteur 2 à 3. `postflop-solver` utilise γ=3. PCFR+ et PDCFR+ n'apportent rien sur le poker. Les gains récents (DCFR+, DDCFR, HS-DCFR) sont des réglages de pondération à tester en A/B.
- **3 joueurs et préflop complet** : MCCFR à échantillonnage externe avec pondération linéaire et abstraction par buckets, comme Pluribus et HRC.
- **Approches neuronales** : entraîner un réseau de valeurs général est hors de portée d'une RTX 2080 ou d'un M2 (DeepStack : plus de 175 années-cœur). Le schéma réaliste est la résolution à profondeur limitée façon Modicum (4 cœurs, 16 Go, ~700 heures-cœur) plus la re-résolution exacte des turns et rivers.
- **À 3 joueurs, ce qui est perdu** : CFR ne garantit plus un équilibre de Nash, les équilibres ne sont ni uniques ni interchangeables, et même un Nash exact ne donne aucun plancher d'EV. **Ce qui tient en pratique** : CFR atteint ε ≤ 0,017 en Leduc à 3 joueurs, et Pluribus a battu des pros d'environ 5 bb/100. Dès qu'un joueur se couche, on retombe sur un sous-jeu à 2 joueurs à somme nulle, conditionnellement aux ranges d'entrée.
- **Mesure de qualité à 3** : gain de meilleure réponse unilatérale par joueur. GTO Wizard annonce moins de 0,1 % du pot sur les rivers à 3 et ~0,20 % sur les turns.
- **Seuil d'exploitabilité** : le « 0,3–0,5 % du pot » du brief n'est appuyé que par une source secondaire ; GTO Wizard publie 0,3 % ou mieux pour ses solutions pré-calculées.

### Briques existantes (volet 2)

- **`b-inary/postflop-solver` reste le cœur HU postflop le mieux validé**, mais il est figé (dernier commit le 01/10/2023) et aucun fork n'a pris le relais. Vérifié dans le code : node locking, rake, arbres de mises par joueur et par street, sauvegarde/chargement avec zstd, compression 16 bits, Apple silicon et WASM. Il ne couvre que le postflop HU.
- **Chiffres publiés** (Ryzen 7 3700X, 6 threads, spot « 3betpotFAST » de Pio, cible 0,3 %) : 24,9 s et 679 Mo en 16 bits, contre 149 s et 2,84 Go pour TexasSolver ; PioSOLVER 28,2 s. Aucun chiffre publié pour un M2, le VPS ou une RTX 2080.
- **Nouveau concurrent : `MatthewPDingle/GTOpen`** (Rust, Apache-2.0, créé en juin 2026). Postflop HU exact, node locking, rapports agrégés, CUDA, préflop 2–9 joueurs (mais par modèle : 169 classes de mains, flops non joués) et postflop à 3 en bêta. Très jeune, benchmarks auto-déclarés : à essayer comme oracle de validation croisée, pas comme base unique.
- **Aucun solveur open source mûr** pour le préflop HU en arbre complet, ni pour le 3-handed. Briques partielles : GTOpen, `krukah/robopoker` (Rust, MIT), `slumbot2019`.
- **AGPL sur réseau Tailscale privé** : pas d'obligation pratique pour un utilisateur unique ; si des amis utilisent l'app, il faut leur proposer le code source (lecture du texte, pas un avis juridique).
- **À écrire soi-même** : push/fold HU et 3-handed, préflop HU 5–150 bb avec valeur de continuation postflop, tout le 3-handed, canonicalisation et mapping des flops, format de bibliothèque et re-résolution turn/river, couche produit, banc de validation.

### Saisie, écran de résultat, explications (volet 8)

- **Trois designs de saisie**, comparés sur la même main (3-handed, blindes 100/200, mises irrégulières, jusqu'à la river) :

  | Design | Main complète | Temps estimé (modèle KLM) | Jam/fold tapis court |
  |---|---|---|---|
  | 1. Ligne compacte, analysée à la volée | 33 frappes | ~12 s (expert) à ~17 s | 6 frappes, ~3–4 s |
  | 2. Assistant guidé « rejouer la main » | 38 frappes | ~13–19 s | 8 frappes |
  | 3. Phrase libre en français, analysée par LLM | 223 caractères | 45–62 s | non chiffré |

- **Recommandation** : le design 1 comme moteur unique, habillé des aides du design 2 (barre des actions légales, bandeau de relecture en direct). Le design 3 seulement en option V2, pour convertir des notes brouillon.
- **« Quelques secondes » n'est réaliste qu'au préflop** (3–5 s). Une main complète jusqu'à la river demande honnêtement 12 à 20 s. Ces temps sont des prédictions, pas des mesures.
- **Contexte de session** : comme seules les mains marquantes sont saisies après coup, la rotation du bouton et les tapis exacts ne peuvent pas être suivis automatiquement ; il faut des valeurs par défaut persistantes, modifiables en une touche.
- **Format de stockage** : PHH (licence MIT, analyseur PokerKit) comme format pivot.
- **Explications** : en V1, des templates déterministes en français alimentés par une fiche de faits calculée par le solveur (gratuit, instantané, le plus fiable). En V2, en option, un petit modèle par API qui reformule uniquement ces faits, avec un validateur et repli sur le template (~0,10–0,15 $ pour 1 000 explications). Un LLM ne doit jamais choisir le coup : le meilleur LLM perd 16 bb/100 contre GTO Wizard AI.
- **LLM local** : possible sur le M2 (modèle 4B, 6,5–11 s par explication) mais en concurrence avec le solveur pour la RAM ; impossible sur le VPS.

### Préflop et tapis courts (volet 3)

- **Jam/fold HU** : c'est un jeu 169×169 avec poids de card removal ; il se résout en 0,1 à 0,5 s par profondeur, avec une table d'équités de 114 Ko. Il peut donc être calculé à la demande, au tapis exact, sur le VPS. Un petit solveur écrit pendant la recherche reproduit le chart « No Ante » de HoldemResources sur les mains vérifiées (scripts conservés dans `research_notes/Cadrage solveur poker personnel/scripts_verification/`).
- **Limite du jam/fold** : il faut des arbres avec limp et min-raise dès 8–10 bb environ. Dans la solution HU sans ante de GTO Wizard à 10 bb, la SB joue ~88 % de ses mains mais ne fait tapis qu'avec ~22 %.
- **Winner-take-all** : sous l'hypothèse ICM, la probabilité de gagner est égale à la part de jetons ; le chipEV est donc cohérent, et à 3 joueurs chaque triplet de tapis est un jeu d'une seule main, indépendant des autres. Réserves : tapis de 2–3 bb ou moins, écarts de niveau, et aucune garantie de convergence à 3 joueurs.
- **Cible de validation à 3** : Ganzfried & Sandholm publient l'équilibre chipEV à 7,5/7,5/7,5 bb (BTN tapis 35,5 %, SB après fold 63,3 %…).
- **Grilles (estimations)** : 46 profondeurs en HU (pas de 1 bb de 5 à 25, puis 2,5 / 5 / 10 bb jusqu'à 150). À 3 joueurs, plafonner le plus gros tapis au deuxième réduit N³ triplets à (3N² − N)/2, soit 651 pour 21 profondeurs. Le stockage est négligeable : moins de 5 Mo pour le préflop HU, 50–150 Mo pour le 3-handed.
- **Valeurs postflop pour l'arbre préflop** : équité exacte pour les branches à tapis, MCCFR avec postflop en buckets pour le reste.
- **Interpolation entre profondeurs** : aucune littérature trouvée ; il est recommandé d'interpoler les EV par action plutôt que les fréquences, et de re-résoudre le jam/fold au tapis exact.
- **Manque principal** : aucun temps ni RAM publiés pour des arbres préflop complets à 25/50/100 bb ; il faudra un prototype.

### Postflop à 3 joueurs (volet 5)

Le postflop à 3 est faisable sur 8–24 Go **par couches**, pas comme solveur général. Les chiffres ci-dessous sont des estimations (incertitude d'un facteur 2 à 3), pour une taille de mise par street ; rien n'a été mesuré sur les machines du projet.

| Spot à 3 joueurs | Approche | RAM estimée | Où ça tient | Temps (extrapolé) |
|---|---|---|---|---|
| River | exacte | < 2 Mio | partout, VPS compris | secondes |
| Turn | exacte | 10–300 Mio | partout (VPS à SPR faible) | dizaines de secondes à minutes |
| Flop, SPR ≤ 1 | exacte | 0,1–0,5 Gio | M2 / PC | 0,5–5 min |
| Flop, SPR 2–3 | exacte | 1–6 Gio | M2 avec ranges étroites ; PC | 2–30 min |
| Flop, SPR 10–13 (~100 bb) | exacte | 6–19 Gio | PC en stockage 16 bits jusqu'à SPR ~10 | 15–90 min |
| Flop, SPR 20 (~150 bb) | exacte | 22–131 Gio | aucune machine | — |
| Flop profond | MCCFR + buckets | 2,6–8 Go (mesure d'un tiers) | M2 (réglage léger) / PC | heures, pour ~2 % du pot |

- **Stratégie recommandée** : (1) résoudre le préflop à 3 à part pour obtenir les ranges ; (2) revenir au HU dès qu'un joueur se couche, avec `postflop-solver` ; (3) rivers et turns à 3 résolus exactement à la demande ; (4) flops à 3 à SPR ≤ 3–5 résolus exactement en tâche de fond ; (5) flops profonds via une bibliothèque MCCFR hors ligne, avec le badge « approché ».
- **À ne pas faire** : approximer le 3-way par des duels HU deux à deux (écarts de fréquence de 20 à 35 points dans l'exemple de GTO Wizard).
- **Piège du SPR** : les pots limpés à 3 ont un SPR élevé même avec des tapis courts (SPR 8 à 25 bb).
- **Fréquence des vrais flops à 3** : aucune statistique publiée ; l'estimation de 1–4 % des mains à 18–25 bb repose sur des hypothèses non sourcées, et sera sans doute bien plus élevée en partie entre amis. L'outil devra la mesurer sur les mains saisies.
- **Aucun solveur open source mûr** pour le postflop à 3, seulement des projets personnels de 2026 sans licence visible.

### Stack, déploiement, validation (volet 9)

| Hypothèse du brief | Verdict | Recommandation |
|---|---|---|
| Moteur Rust sur `postflop-solver` | Confirmée | Fork embarqué à un commit fixe |
| Python pour les pipelines et l'orchestration | Remplacée | Rust partout sur le chemin critique (bibliothèque `engine`, binaire `worker`, serveur axum) ; Python seulement comme outillage hors production (oracle pokerkit, références OpenSpiel) |
| Bindings PyO3 | Reportée | Mûrs, mais imposent des wheels pour trois architectures sans bénéfice en V1 |
| Base de données | Précisée | SQLite en mode WAL + Litestream ; solutions en fichiers adressés par contenu |
| File de jobs | Précisée | Table `jobs` en SQLite + long-polling HTTP, baux, heartbeats, résultats vérifiés par hash ; Redis, NATS, Temporal écartés |
| Front TypeScript | Confirmée | Svelte 5 + SvelteKit en SPA statique servie par axum ; React + Vite comme alternative sûre |
| Accès Tailscale uniquement | Confirmée | tailscaled sur l'hôte, conteneur publié sur `127.0.0.1` seulement, `tailscale serve` (HTTPS et en-têtes d'identité, donc pas de système de mots de passe) |
| Docker sur le VPS | Confirmée | Trois conteneurs plafonnés à ~1,15–1,4 Go au total (app, solveur à la demande, sauvegarde) |
| Solveur WASM dans le navigateur | Option V2, désactivée par défaut | Faisable (~2× plus lent que natif, plafond 4 Go) ; à trancher par l'utilisateur |

- **Pièges de déploiement** : Docker contourne UFW pour tout port publié sur `0.0.0.0` ; les noms de machines apparaissent dans les journaux publics de certificats dès que le HTTPS Tailscale est activé (choisir un nom neutre) ; le Wake-on-LAN via Tailscale est impossible sans relais allumé sur le réseau local ; à tester en premier : un éventuel conflit entre `tailscale serve` sur le port 443 et le site perso existant.
- **Validation** : jeux jouets à valeur connue (Kuhn −1/18, Leduc −0,085606) ; évaluateur de mains contrôlé sur les 133 784 560 mains de 7 cartes ; TexasSolver comme moteur indépendant pour le postflop HU ; données brutes push/fold HU de HoldemResources pour le préflop court. Comparer les EV et l'exploitabilité, pas les fréquences main par main.
- **Référence à 3 joueurs** : l'essai de 14 jours de HRC est la seule référence jam/fold à 3 trouvée ; à 3, on rapporte un niveau de confiance (gain de meilleure réponse par joueur, stabilité entre graines), pas une garantie.
- **Badge « approché »** : à calibrer sur la distribution mesurée de l'EV perdue entre réponse approchée et re-résolution exacte.

### Postflop HU et plan de pré-calcul (volet 4)

Aucune résolution n'a été lancée sur les machines du projet : tous les temps sont extrapolés d'un seul benchmark public (Ryzen 7 3700X, 6 threads) et valent à un facteur 2 près au mieux. Les tailles viennent d'une ré-implémentation des règles de construction d'arbre de `postflop-solver`, vérifiée sur un seul exemple documenté.

- **Quoi stocker** : résoudre l'arbre complet, ne garder que la couche flop (~50–300 Ko par flop), puis re-résoudre turn et river à la demande. Une sauvegarde complète coûte 0,1 à 4,6 Go par flop : hors budget.
- **M2 (≈5 Gio utilisables, 1 000 combos par joueur, 16 bits)** : 1 taille de mise par street jusqu'à SPR ~20, 2 tailles jusqu'à SPR ~5, 3 tailles jusqu'à SPR ~3. Un flop à tapis court : 10 s à 2 min.
- **VPS en direct** : rivers en moins d'une seconde ; turns à 2 tailles jusqu'à SPR ~10 en 1–15 s ; flops seulement à SPR ≤ ~1,5.
- **Les pots limpés ne sont pas petits** : à 20 bb, un pot limpé a encore un SPR de 9,5.
- **Précision** : 0,3 % du pot pour la bibliothèque flop, 0,1–0,2 % pour les re-résolutions. Passer de 0,3 % à 0,1 % coûte ~1,8× le temps.
- **Tailles de mise** : une seule taille bien choisie perd peu au flop ; les tailles comptent surtout à la river. D'où des arbres maigres au flop et au turn, et des re-résolutions riches à la river. Ces mesures viennent du cash game à 100 bb, rien n'a été trouvé pour le HU à tapis courts.
- **Sous-ensembles de flops de PioSOLVER** : 25/49/75/95/184 (75, et non 74) ; aucune mesure publique de l'erreur d'un mapping vers le flop le plus proche.

| Palier de bibliothèque (estimations) | Résolutions | Heures (référence 3700X) | Couche flop (brut) | Couche turn (brut) |
|---|---|---|---|---|
| Minimal (6 profondeurs, 95 flops) | 1 900 | 41 h | 0,13 Go | 7,7 Go |
| Standard (13 profondeurs, 184 flops) | 7 912 | 178 h | 0,53 Go | 32 Go |
| Tapis courts ≤ 25 bb, 1 755 flops | 33 345 | 654 h | 2,7 Go | 143 Go |
| Complet (13 profondeurs, 1 755 flops) | 75 465 | 1 698 h | 5,0 Go | 307 Go |

La couche flop tient sur le VPS à tous les paliers ; la couche turn seulement au palier minimal. Les durées de campagne devront être recalculées avec l'Oracle à 2 OCPU / 12 Go.

### Analyse de mains, fuites, bots et profils (volet 7)

- **Note d'une décision** : GTO Wizard ne publie aucun seuil d'EV chiffré (ses classes reposent surtout sur les fréquences). Le seul seuil publié en bb est celui de PokerSnowie : grosse erreur à 2,0 bb. **Barème proposé** (non testé) : EV perdue rapportée au pot, seuils à 2,5 % et 10 % du pot, grosse erreur aussi dès 2 bb, plancher absolu de 0,05 bb, et plancher de bruit à deux fois l'exploitabilité de la solution.
- **Définition de l'EV** : EV contrefactuelle de chaque action pour la main exacte du héros, contre la range adverse obtenue par Bayes sur la ligne d'actions ; `postflop-solver` l'expose directement.
- **Cas difficile** : les lignes de fréquence nulle (l'adversaire fait une action que le GTO ne fait jamais). Proposition : ranges avec plancher ε, stratégie adverse lissée, puis re-résolution depuis le nœud réel.
- **Mises hors arbre** : mapping pseudo-harmonique f = (B−x)(1+A)/((B−A)(1+x)) ; pour l'analyse, mélanger les deux nœuds voisins avec les poids f et 1−f, et re-résoudre les rivers avec le pot et les tapis exacts.
- **Profils d'amis** : avec quelques dizaines de mains par ami, seuls deux ou trois curseurs grossiers sont statistiquement tenables (50 observations donnent ~±13 points). Approche proposée : transformer toute la stratégie adverse par curseurs, calculer la meilleure réponse en une passe d'arbre, et afficher « GTO : X ; contre ce profil : Y (+gain) ; coût si le profil est faux ».
- **Bilan de session** : classer les fuites par EV totale perdue ; tester les écarts de fréquence contre le GTO pour les mains réellement tenues ; afficher des niveaux de preuve. Biais de sélection : distinguer les sessions saisies en entier des mains « marquantes ».
- **Bot** : échelle de difficulté proposée (échantillonnage exact, stratégies purifiées, réponse quantale avec température, puis fuites de profil). Les bancs publics (Slumbot, GTO Wizard Benchmark) sont en HU à 200 bb et ne conviennent pas ; évaluation interne recommandée.

## Plan du rapport final

1. Résumé exécutif
2. État de l'art (algorithmes + briques existantes)
3. Architecture recommandée
4. Compromis chiffrés
5. Plan de pré-calcul et de ressources gratuites
6. Designs UX
7. Roadmap V1 / V2 / V3
8. Risques et inconnues
9. Décisions à trancher par l'utilisateur
10. Sources
