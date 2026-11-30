# Puissance de calcul gratuite (0 €) pour le pré-calcul du solveur — état au 30 novembre 2026

> Toutes les pages ont été consultées le **30 novembre 2026**. Quand une page officielle n'a pas pu être lue (403/404/JS), c'est signalé dans « Gaps ». Les conversions « core-heures » sont des calculs de ma part (section « Inferences »), pas des chiffres publiés.
> Vocabulaire : **vCPU x86 = 1 hyperthread** (≈ 0,5–0,65 cœur physique) sauf mention contraire ; **OCPU Arm Oracle / vCPU T2D / vCPU Arm = 1 cœur physique**.

## Question 1 — Quelles options donnent le plus de core-heures avec ≥ 16–24 Go de RAM à 0 €, et lesquelles respectent les CGU pour ce type de charge ? (classement)

### Takeaway
Le paysage a nettement changé en 2026 : **Oracle Always Free a été divisé par deux le 15 juin 2026 (2 OCPU / 12 Go au lieu de 4 / 24)**, Hugging Face Spaces n'offre plus de compute gratuit, SageMaker Studio Lab est fermé aux nouveaux inscrits, DigitalOcean a (apparemment) réduit son crédit d'essai et a disparu de la liste Cloud du GitHub Student Pack. La meilleure source de core-heures « ≥ 16 Go, conforme aux CGU, sans risque de facturation » est désormais **l'essai Google Cloud (300 $ / 90 jours, VM Spot T2D)**, suivie de **Kaggle (4 vCPU / ~30 Go, sessions batch de 12 h)**, **Modal (30 $/mois, batch natif)**, puis Oracle Always Free (seulement 12 Go) et les crédits étudiants Azure ; **GitHub Actions et Colab gratuit sont à exclure comme « ferme de calcul »** pour raisons de CGU.

### Cited Findings

#### Oracle Cloud (Always Free + essai)
- La doc officielle indique maintenant : « All tenancies get the first **1,500 OCPU hours and 9,000 GB hours per month** for free for VM instances using the VM.Standard.A1.Flex shape… For Always Free tenancies, this is equivalent to **2 OCPUs and 12 GB of memory** » (copyright 2026, pas de date de mise à jour) — [Oracle docs, Always Free Resources](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- Changement effectif le **15 juin 2026**, sans annonce publique : de 4 OCPU / 24 Go (3 000 OCPU-h, 18 000 GB-h) à 2 OCPU / 12 Go ; sur les comptes gratuits, les instances au-dessus de la nouvelle limite sont **arrêtées** jusqu'à redimensionnement — [InfoQ, 3 juillet 2026](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/) ; confirmé par [Linuxiac](https://linuxiac.com/oracle-quietly-cuts-free-tier-ampere-a1-resources-in-half/) et [FreeTierWatch](https://buttondown.com/freetierwatch/archive/oracle-quietly-halved-its-famous-free-tier-and/)
- Des utilisateurs rapportent (22 juin 2026) que des agents du support disent que les comptes **Pay As You Go conserveraient 4 OCPU / 24 Go gratuits** ; **non confirmé** par Oracle, et la doc dit « All tenancies » sans distinguer les types de compte ; InfoQ signale le risque de facturation silencieuse des anciennes configurations 4 OCPU en PAYG — [InfoQ](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/) ; fil d'origine : [r/oraclecloud](https://www.reddit.com/r/oraclecloud/comments/1ubk2qy/new_always_free_tier_limits_21june2026_update/)
- Conflit de sources : une copie plus ancienne de la doc Oracle affiche encore 3 000 OCPU-h / 18 000 GB-h — [Oracle docs (ancienne copie resourceref)](https://docs.oracle.com/iaas/Content/FreeTier/resourceref.htm) ; contredit par la [page courante](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- AMD micro : 2 instances VM.Standard.E2.1.Micro, « 1/8th of an OCPU » et 1 Go de RAM chacune — [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- Stockage : 200 Go de Block Volume (boot + data confondus), 5 backups ; Object Storage 20 Go (comptes Always Free) et 50 000 requêtes API/mois ; 10 To/mois de trafic sortant — [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- Récupération des instances inactives : une instance Always Free est jugée idle si, sur 7 jours, **toutes** les conditions sont vraies : « CPU utilization for the 95th percentile is less than 20% », « Network utilization is less than 20% », « Memory utilization is less than 20% (applies to A1 shapes only) » ; elle « may be reclaimed by Oracle » — [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- « Out of host capacity » : Oracle recommande d'essayer un autre availability domain, d'attendre, ou de passer en Pay As You Go ; « Oracle doesn't charge for Always Free resources after you upgrade, and will only charge you for resource usage above the Always Free limits » — [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- Essai : crédit de **300 US$ valable 30 jours** ; carte de crédit/débit exigée pour vérification d'identité ; Oracle **n'accepte pas** les cartes virtuelles, à usage unique ou prépayées ; à la fin des 30 jours, sans action, on conserve les services Always Free — [oracle.com/cloud/free](https://www.oracle.com/cloud/free/)
- Anecdotes de suspension/résiliation sans motif (forums Oracle, Trustpilot), d'upgrade PAYG bloqué « in progress » pendant des semaines (oct. 2026), et un cas de tenancy suspendue en mai 2026 pour « Coin-Mining Activity » détectée — [forum Oracle](https://forums.oracle.com/ords/apexds/post/always-free-tier-account-suspended-without-clear-reason-3380), [Oracle community](https://community.oracle.com/CustomerConnect/discussion/958417/free-tier-tenancy-suspended-for-coin-mining-ref-a2f83f35-need-help-retrieving-boot-volume-data), [Trustpilot](https://ca.trustpilot.com/review/cloud.oracle.com) (témoignages auto-déclarés, non vérifiés)
- Performance par cœur (indicatif, Geekbench 6 single-core, résultats soumis par des utilisateurs) : Ampere Altra / Neoverse-N1 ≈ **850–1 130** ; Apple M2 ≈ **2 650** ; VM AMD EPYC 7763 ≈ 1 130–1 185 — [Geekbench Altra 3,0 GHz (1133)](https://browser.geekbench.com/v6/cpu/18441706), [Geekbench Altra (≈850–880)](https://browser.geekbench.com/v6/cpu/1590435), [Geekbench iPad Air M2 (2655)](https://browser.geekbench.com/v6/cpu/15919398), [Geekbench EPYC 7763 KVM](https://browser.geekbench.com/v6/cpu/15667944)

#### Google Cloud (essai, Free Tier, Colab, Cloud Shell)
- Essai : « $300 Welcome credit to spend over 90 days ». Restrictions de l'essai : pas de GPU sur les VM, pas de demande d'augmentation de quota, pas de Windows Server, pas de Marketplace ; « may not use Google Cloud products or services to mine cryptocurrency during your Free Trial » (seule activité de calcul explicitement interdite) — [Google Cloud, Free cloud features and trial offer](https://docs.cloud.google.com/free/docs/free-cloud-features)
- Fin d'essai : **pas de facturation automatique** ; le compte de facturation d'essai se ferme quand les 300 $ sont dépensés ou après 90 jours ; les ressources sont arrêtées, 30 jours de grâce pour passer en payant avant suppression ; moyen de paiement obligatoire à l'inscription (autorisation temporaire de 0 à 1 $) — [Google Cloud](https://docs.cloud.google.com/free/docs/free-cloud-features)
- Free Tier permanent : 1 VM e2-micro non préemptible (us-west1/us-central1/us-east1), 30 Go de disque standard, 1 Go d'egress/mois — [Google Cloud](https://docs.cloud.google.com/free/docs/free-cloud-features)
- Quotas vCPU en essai : la doc dit seulement que les comptes d'essai « might have lower quota values » et ne peuvent pas demander d'augmentation ; les valeurs observées (8 vCPU par région dans un fil de 2018, CPUS_ALL_REGIONS = 12 dans un autre) sont **anecdotiques et anciennes** — [Google quotas overview](https://docs.cloud.google.com/docs/quotas/overview), [forum Linux Foundation](https://forum.linuxfoundation.org/discussion/comment/20811), [Google dev forum](https://discuss.google.dev/t/increase-cpus-all-regions-quota/136570/1)
- Prix Spot (données du 29 nov. 2026) : **t2d-standard-8 (8 vCPU, 32 Go)** : 0,0584 $/h en Spot dans la région la moins chère (europe-southwest1, Madrid) ; on-demand le moins cher 0,2231 $/h (asia-south1), moyenne on-demand 0,4068 $/h — [gcloud-compute.com](https://gcloud-compute.com/t2d-standard-8.html) (agrégateur tiers des prix Google)
- Les prix Spot varient selon l'offre et la demande (jusqu'à une fois par jour selon la page anglaise) ; exemples c4-highmem-2 Spot : 0,064–0,077 $/h selon l'instantané — [Google Spot VMs pricing](https://cloud.google.com/spot-vms/pricing)
- **Colab gratuit** — activités interdites sur tous les runtimes : « file hosting, media serving… », torrents, proxies, « mining cryptocurrency », DoS, password cracking, « using multiple accounts to work around access or usage restrictions », deepfakes. Interdites **sur les runtimes gratuits** (résiliables sans préavis) : « remote control such as SSH shells, remote desktops », « bypassing the notebook UI to interact primarily via a web UI », « **chess training** », « **running distributed computing workers** ». Colab « prioritizes interactive compute » — [Colab FAQ](https://research.google.com/colaboratory/faq.html)
- Colab gratuit : au plus 12 h par session « depending on availability and usage patterns », déconnexion en cas d'inactivité (durée non publiée), limites dynamiques non publiées, GPU « heavily restricted », RAM standard seulement — [Colab FAQ](https://research.google.com/colaboratory/faq.html)
- « Colab Pro for Education » (Colab Pro gratuit 1 an) était réservé aux étudiants/enseignants d'universités **américaines** et **n'accepte plus de nouvelles inscriptions** — [Colab FAQ](https://research.google.com/colaboratory/faq.html)
- Cloud Shell : quota hebdomadaire de 50 h, 5 Go de $HOME persistant, arrêt après 40 min d'inactivité, sessions plafonnées à 12 h — [Cloud Shell quotas and limits](https://docs.cloud.google.com/shell/docs/quotas-limits)

#### Kaggle Notebooks
- Sessions : 12 h max pour CPU et GPU, 9 h pour TPU ; 20 Go de disque auto-sauvegardé (/kaggle/working) — [The Kaggle Book (Packt), citant la doc](https://packtpub.com/en-at/product/the-kaggle-book-9781801817479/chapter/working-and-learning-with-kaggle-notebooks-4/section/working-and-learning-with-kaggle-notebooks-4), [Spheron, comparatif 2026](https://www.spheron.network/blog/google-colab-alternatives-8-gpu-clouds-compared-2026/)
- RAM/CPU : sources **contradictoires** — 4 cœurs CPU / 16 Go (CPU) et 2 cœurs / 13 Go (GPU) dans une source ancienne — [Packt](https://packtpub.com/en-at/product/the-kaggle-book-9781801817479/chapter/working-and-learning-with-kaggle-notebooks-4/section/working-and-learning-with-kaggle-notebooks-4) ; 4 cœurs / 29 Go pour les notebooks GPU dans des sources plus récentes — [Medium (F. Khan)](https://medium.com/@fareedkhandev/kaggles-new-29gb-ram-gpus-the-power-you-need-absolutely-free-b458c3c501ba)
- GPU : P100 (16 Go) ou 2× T4 ; quota hebdomadaire ≈ 30 h (affiché dans les paramètres du compte, pas dans la doc), remis à zéro chaque semaine — [Spheron 2026](https://www.spheron.network/blog/google-colab-alternatives-8-gpu-clouds-compared-2026/), [gpuperhour, « Free Cloud GPUs in 2026 »](https://gpuperhour.com/blog/free-cloud-gpus-and-credits)

#### AWS
- Nouveaux comptes : 100 $ de crédits à l'inscription + jusqu'à 100 $ en explorant des services (200 $ max), sur **6 mois** ; « Free plan » vs « Paid plan » ; le compte Free plan « closes on its own 6 months after you open it or when your credits run out, whichever comes first » ; « You won't be charged unless you convert to a Paid plan » ; le Free plan n'a accès qu'à une sélection de services — [aws.amazon.com/free](https://aws.amazon.com/free/)
- Types EC2 « Free tier eligible » pour les comptes créés à partir du 15 juillet 2025 : t3.micro, t3.small, t4g.micro, t4g.small, **c7i-flex.large, m7i-flex.large** (c7g absent) ; le Free Tier dure 6 mois ou jusqu'à épuisement des crédits — [AWS EC2 docs](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/ec2-free-tier-usage.html)
- Référence Spot : c7g.4xlarge (16 vCPU Graviton3, 32 Go) on-demand 0,580 $/h, Spot 0,269 $/h (relevé du 30 nov. 2026, région non précisée) — [Vantage instances](https://instances.vantage.sh/aws/ec2/c7g.4xlarge)
- SageMaker Studio Lab : **fermé aux nouveaux clients** (effectif le 30/07/2026) ; les clients existants continuent — [AWS docs, Studio Lab availability change](https://docs.aws.amazon.com/sagemaker/latest/dg/studio-lab-availability-change.html)

#### Microsoft Azure
- Azure for Students : « $100 credit to use on Azure services within 12 months », « No credit card required », « Renew your subscription annually and continue to get free access to Azure as long as you're a student », « limit of one account per person » ; à épuisement du crédit, sans passage en pay-as-you-go, « your subscription and products will be disabled » ; VM gratuites incluses : 750 h chacune de B1s, B2pts v2 (Arm), B2ats v2 (AMD) — [Azure for Students](https://azure.microsoft.com/en-us/free/students)
- Restrictions rapportées (communauté/Q&A Microsoft, pas doc officielle) : régions limitées par une policy « Allowed resource deployment regions », **pas de demande d'augmentation de quota**, familles de VM souvent bloquées (« NotAvailableForSubscription ») — [Microsoft Tech Community](https://techcommunity.microsoft.com/discussions/microsoft-learn-for-educators/sku-quota-and-policy-restrictions-on-azure-for-students-and-free-subscriptions/4525160), [Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/5640602/azure-for-students-cannot-create-vm-due-to-region)
- Les Spot VM ont un quota vCPU séparé, toutes familles confondues — [Azure spot quota](https://learn.microsoft.com/azure/quotas/spot-quota)
- Compte gratuit classique : 200 $ de crédit sur 30 jours ; « You won't be charged anything unless you decide to move to pay-as-you-go pricing » ; retenue de vérification d'environ 1 $ ; les Spot VM ne s'achètent qu'après passage en pay-as-you-go — [Azure free account terms](https://azure.microsoft.com/en-us/offers/ms-azr-0044p/), [Azure free VMs](https://azure.microsoft.com/en-us/free/virtual-machines)

#### GitHub (Student Pack, Codespaces, Actions)
- Offres « Cloud » du Student Developer Pack visibles le 30 nov. 2026 : **Microsoft Azure** (« Free access to 25+ Microsoft Azure cloud services plus $100 in Azure credit », 18+), **Heroku** (« a credit of $13 USD per month for 24 months »), Visual Studio Dev Essentials (« 1 free year of Azure services with $200 credit for the 1st month »), Appwrite, New Relic, LocalStack, Requestly ; **DigitalOcean n'apparaît pas** sur cette page — [education.github.com/pack?tag=Cloud](https://education.github.com/pack?tag=Cloud)
- Un guide tiers indique que le crédit DigitalOcean de 200 $ a quitté le pack après le 31 juillet 2026 (un autre guide de juillet 2026 le liste encore) — [perkstack, guide Student Pack](https://perkstack.co/blog/github-student-pack-guide)
- Codespaces : 120 core-heures + 15 GB-mois/mois (GitHub Free), **180 core-heures + 20 GB-mois (GitHub Pro)** ; machines 2 à 32 cœurs (0,18 $/h pour 2 cœurs … 2,88 $/h pour 32) ; sans moyen de paiement, « usage is blocked once you use up your quota » — [GitHub docs, Codespaces billing](https://docs.github.com/en/billing/concepts/product-billing/github-codespaces)
- Étudiants vérifiés : quota Codespaces équivalent à celui de GitHub Pro — [GitHub docs, GitHub Education for students](https://docs.github.com/en/education/about-github-education/github-education-for-students/about-github-education-for-students)
- Codespaces : idle timeout par défaut 30 min, réglable de 5 à 240 min ; la saisie et **la sortie terminal** réinitialisent le timer — [GitHub docs, timeout](https://docs.github.com/en/codespaces/setting-your-user-preferences/setting-your-timeout-period-for-github-codespaces)
- CGU Codespaces (version du 27 août 2026) : interdits « Cryptomining », toute activité imposant une charge « disproportionate to the benefits provided to users » (ex. CDN, « part of a serverless application », hébergement de production), et « **Any other activity unrelated to the development or testing of the software project associated with the repository where GitHub Codespaces is initiated** » — [GitHub Terms for Additional Products and Features](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features)
- Actions : « Use of the standard GitHub-hosted runners is free and unlimited on public repositories » ; runners standard dépôts publics : ubuntu x64 **4 cœurs / 16 Go / 14 Go SSD**, ubuntu-24.04-arm 4 cœurs / 16 Go ; dépôts privés 2 cœurs / 8 Go — [GitHub docs, GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
- Actions, limites : 6 h par job, 35 jours par workflow run, matrice de 256 jobs, 20 jobs simultanés (Free) / 40 (Pro) — [GitHub docs, Actions limits](https://docs.github.com/en/actions/reference/limits)
- CGU Actions : « Actions should not be used for: Cryptomining; … Any activity that places a burden on our servers, where that burden is disproportionate to the benefits provided to users (for example, don't use Actions as a content delivery network or as part of a serverless application, but a low benefit Action could be ok if it's also low burden); **If using GitHub-hosted runners, any other activity unrelated to the production, testing, deployment, or publication of the software project associated with the repository where GitHub Actions are used.** » — [GitHub Terms for Additional Products and Features](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features)

#### Plateformes « serverless / notebook »
- **Modal** : plan Starter « $0 + compute », **30 $/mois de crédits gratuits** ; CPU 0,0000131 $/cœur/s — « Physical core (2 vCPU equivalent) » ; mémoire 0,00000222 $/GiB/s ; T4 0,000164 $/s ; 250 conteneurs et 10 GPU simultanés en Starter — [modal.com/pricing](https://modal.com/pricing)
- **Lightning AI** : plan Free = « Up to 30 credits to start » **en une fois** (5 à l'inscription + 25 si on ajoute une carte), expirant après 12 mois ; 1 Studio gratuit à la fois (CPU par défaut, 16 Go) qui tourne 24/7 mais **doit redémarrer toutes les 4 h** ; téléphone exigé, pas de carte pour le palier gratuit ; CPU 32 Go 0,51 $/h, T4 0,55 $/h — [lightning.ai/pricing](https://lightning.ai/pricing) ; la doc mentionne « 1 free 4-CPU Studio » — [Lightning docs, billing FAQ](https://lightning.ai/docs/platform/overview/faq/billing.md) ; passage de crédits mensuels à un octroi unique rapporté au 21 sept. 2026 — [UsagePricing](https://www.usagepricing.com/blueprint/activity/lightning-ai-2026-09-21-gpu-rate-card-reprice)
- **Hugging Face Spaces** : « Gradio and Docker Spaces run on compute and **require a paid plan to create** (PRO…) » ; les comptes gratuits ne gardent que les Spaces statiques et 2 Spaces Gradio ZeroGPU ; le matériel CPU Basic (2 vCPU / 16 Go) reste à 0 $/h mais suppose un plan payant ; mise en veille sur matériel gratuit — [HF docs, Spaces overview](https://huggingface.co/docs/hub/spaces-overview)

#### Autres essais / crédits
- **DigitalOcean** : la page d'essai annonce encore 200 $ / 60 jours avec carte valide — [try.digitalocean.com](https://try.digitalocean.com/freetrialoffer) ; mais une analyse du 9 sept. 2026 relève sur la page de prix officielle une FAQ « How does the $5 free credit work? » et situe la baisse vers le 15 juillet 2026 (source secondaire, non confirmée) — [Findstack](https://findstack.com/resources/digitalocean-free-credit)
- **Akamai/Linode** : 100 $ de crédit, expirant au bout de 60 jours ou à épuisement, nouveaux clients uniquement — [Akamai, offre 100 $](https://www.akamai.com/lp/free-credit-100), [Akamai community](https://www.akamai.com/community/questions/25055/refferal-expires-in-60-days-but-no-way-to-spend-it)
- **Kamatera** : essai 30 jours avec 100 $ de crédit ; exigence de carte **contradictoire** selon les sources (sans carte mais limité à 1 serveur vs « valid physical credit card ») — [bestusavps (mars 2026)](https://bestusavps.com/deals/kamatera-coupon/), [hostscore](https://hostscore.net/review/kamatera-free-vps-trial/)
- **OVHcloud Public Cloud** : crédit de **200 €**, essai d'un mois pour un premier projet Public Cloud ; moyen de paiement valide requis ; **une fois les 200 € consommés, la facturation bascule automatiquement sur le moyen de paiement par défaut** — [OVHcloud, essai gratuit Public Cloud](https://www.ovhcloud.com/fr/public-cloud/free-trial/)
- **Scaleway** : 100 € de crédit à la création d'un compte **Business** ; il faut n'avoir jamais eu de facture Scaleway — [Scaleway signup trial](https://scaleway.com/en/signup-trial)
- **Ressources académiques** : les heures GENCI doivent donner lieu à publication (« Les résultats des travaux réalisés grâce à l'allocation d'heures de calcul sur les moyens nationaux doivent donner lieu à publication ») — [GENCI, modalités d'accès](https://genci.fr/sites/default/files/brique/fichier/09-2023/Modalitesdacces_1.pdf) ; Grid'5000 est un instrument scientifique pour la recherche expérimentale en informatique, comptes possibles pour les académiques (étudiants compris) dont le travail est compatible avec la politique d'usage, publications à citer et déposer sur HAL — [Grid'5000 Usage Policy](https://grid5000.fr/w/Grid5000:UsagePolicy), [Grid'5000 Get an account](https://grid5000.fr/w/Grid5000:Get_an_account)

### Inferences

**Classement (core-heures à 0 €, RAM ≥ 16 Go, conformité CGU) — calculs personnels à partir des chiffres ci-dessus :**

| Rang | Option | Capacité estimée sur ~3 mois | RAM par machine | CGU pour solves CFR batch | Remarques |
|---|---|---|---|---|---|
| 1 | **GCP essai 300 $/90 j, Spot T2D** | ~10 000 vCPU-h en on-demand (300 / 0,2231 × 8) ; jusqu'à ~41 000 vCPU-h en Spot à 0,0584 $/h (300 / 0,0584 × 8), **plafonné par le quota vCPU de l'essai** : 8 vCPU × 2 160 h = 17 280 vCPU-h, 12 vCPU → 25 920 | 32 Go (t2d-standard-8), highmem possible | Conforme (IaaS généraliste ; seul le minage est nommément interdit en essai) | Aucune facturation auto. Spot = préemption → jobs idempotents. Pas de GPU en essai |
| 2 | **Kaggle CPU notebooks** | 4 vCPU × 12 h par session ; ~3 000–8 000 vCPU-h selon l'assiduité de relance (max théorique 4 × 24 × 90 = 8 640) | ~30 Go (à confirmer : 16 vs 29–30 Go selon les sources) | **Zone grise** : plateforme data-science ; clause exacte non retrouvée | Exécution en arrière-plan « Save & Run All » ; sortie 20 Go ; relance manuelle toutes les 12 h |
| 3 | **Modal 30 $/mois** | Job 4 cœurs physiques / 16 GiB ≈ 0,316 $/h (4 × 0,047 + 16 × 0,008) → ~95 h/mois → **~380 cœurs physiques-h/mois, ~1 100 sur 3 mois** (≈ 2 300 vCPU-h) | Au choix (facturée au GiB-s) | **Conforme** : le batch compute est le produit | Idéal en rafale (250 conteneurs) ; crédits mensuels récurrents, non cumulables |
| 4 | **Oracle Always Free A1** | 2 OCPU × 24 h × 91 j ≈ **4 370 OCPU-h** (cœurs N1 lents : ≈ 0,3–0,45 cœur P de M2 chacun d'après Geekbench) | **12 Go seulement** (sous le seuil 16–24 Go) | Conforme (IaaS) ; le solveur à 100 % CPU évite la récupération « idle » | Permanent ; capacité aléatoire ; l'hypothèse « 24 Go gratuits » du brief n'est plus vraie |
| 5 | **Lightning AI Studio gratuit** | 4 CPU / 16 Go, redémarrage toutes les 4 h → ~2 000–4 000 vCPU-h si relancé 2–3 fois/jour | 16 Go | Non vérifié | Peu automatisable |
| 6 | **Azure for Students 100 $** (+ compte gratuit 200 $/30 j si cumulable) | ~2 000 vCPU-h par 100 $ à ~0,05 $/vCPU-h on-demand (ordre de grandeur usuel, prix non revérifié) | Selon familles autorisées (souvent série B) | Conforme (IaaS) | Sans carte ; quotas non augmentables ; renouvelable chaque année |
| 7 | **AWS crédits 100–200 $ (Free plan)** | Types éligibles plafonnés à 2 vCPU / 8 Go (m7i-flex.large) → quelques milliers de vCPU-h au mieux ; ~11 900 vCPU-h en Spot c7g (200 / 0,269 × 16) **seulement en Paid plan** | 8 Go (Free plan) | Conforme (IaaS) | Peu adapté aux solves gourmands en RAM tant qu'on reste en Free plan |
| 8 | **GitHub Codespaces (Pro étudiant)** | 180 core-h/mois → **540 core-h** | 16–32 Go+ selon machine | Conforme **si lié au dev/test du dépôt** ; pas pour la production en masse | Réserver au développement, benchmarks, quelques gros solves de validation |
| — | Oracle essai 300 $/30 j | Potentiellement > 10 000 OCPU-h, **non chiffrable de façon fiable** (prix A1 et limites de service de l'essai non vérifiés) | Flexible | Conforme (IaaS) | L'horloge démarre à la création du compte |
| — | Linode 100 $/60 j, Kamatera 100 $/30 j | Ordre de 2 000–4 000 vCPU-h chacun (non vérifié) | 16–32 Go possibles | Conforme (IaaS) | Carte requise ; à garder en réserve |
| ✗ | **GitHub Actions comme ferme de solves** | Théorique : 20 jobs × 4 vCPU × 24 h × 90 j = 172 800 vCPU-h | 16 Go | **Non conforme** dans une lecture honnête : produire des milliers de solutions n'est pas « production, testing, deployment, or publication of the software project » et c'est une charge disproportionnée | **Exclu**, sauf CI, tests, benchmarks courts du solveur |
| ✗ | **Colab gratuit comme worker** | 2 vCPU, ≤ 12 h | RAM standard | **Non conforme** : « running distributed computing workers », SSH/remote control et (par analogie directe) « chess training » sont interdits sur le gratuit | **Exclu** ; usage interactif ponctuel seulement |
| ✗ | HF Spaces, SageMaker Studio Lab, Colab Pro étudiant, GENCI / Grid'5000 | — | — | Indisponibles (payant / fermé / US uniquement) ou réservés à la recherche publiée | **Exclus** |

- **L'hypothèse d'architecture du brief (« Oracle Always Free, ARM 4 cœurs / 24 Go ») est obsolète depuis le 15 juin 2026** : il faut tabler sur 2 OCPU / 12 Go. Les jobs de 16–20 Go doivent aller sur GCP (32 Go), Kaggle (~30 Go), Modal ou le PC fixe (16 Go).
- En débit de calcul, 2 cœurs Neoverse-N1 valent probablement moins qu'un seul cœur P du M2 (Geekbench 6 : ~850–1 130 contre ~2 650) : l'intérêt d'Oracle est la **disponibilité 24/7 et les 12 Go de RAM**, pas la vitesse. Le MacBook M2 (la nuit) reste probablement le worker le plus rapide du parc pour les jobs ≤ ~6 Go. Geekbench n'est qu'un proxy : le CFR est surtout limité par la bande passante mémoire.
- Passer Oracle en Pay As You Go pour contourner « out of capacity » était le conseil standard ; en 2026 c'est **plus risqué** : statut des 4 OCPU en PAYG non confirmé, risque de facturation au-delà de 2 OCPU / 12 Go, upgrades bloqués rapportés. Recommandation : rester en compte gratuit à 2 OCPU / 12 Go.
- L'absence des VM Spot dans la liste des restrictions de l'essai GCP suggère qu'elles sont utilisables avec le crédit ; à vérifier dès la création du compte (console → Quotas : `CPUS`, `CPUS_ALL_REGIONS`, `PREEMPTIBLE_CPUS`).
- Sur les vCPU x86 hyperthreadés (AWS, Azure, Kaggle, Codespaces, Lightning), compter ~0,5–0,65 cœur physique par vCPU pour comparer avec les cœurs Arm / T2D / M2.
- Pratiques **exclues** car contraires aux CGU : comptes multiples (interdit explicitement par Colab ; « one account per person » chez Azure for Students), réinscriptions en série aux essais, fausses identités, scripts « keep-alive » simulant une activité interactive sur Colab, détournement de GitHub Actions.

### Gaps
- **Kaggle** : la page officielle (kaggle.com/docs/notebooks, rendue en JavaScript) n'a pas pu être lue ; RAM exacte des sessions CPU (16 vs ~30 Go), existence d'un quota CPU hebdomadaire, nombre de sessions simultanées, accès internet (vérification téléphonique) et **clause des CGU sur le calcul non-ML** non confirmés. À vérifier dans un notebook (`nproc`, `free -g`) et dans les Terms.
- **Quota vCPU exact d'un compte d'essai GCP en 2026** et confirmation officielle que les VM Spot sont payables avec le crédit : non trouvés.
- **Oracle** : prix A1 à l'heure (page prix en 403) et limites de service A1 pendant l'essai 300 $ ; statut officiel des comptes PAYG (4 OCPU gratuits ou non) ; sélection de la région (home region non modifiable d'après mes connaissances, non revérifié) ; score Geekbench propre à VM.Standard.A1.Flex.
- **AWS** : le Free plan autorise-t-il d'autres types EC2 que les « free tier eligible » et le Spot ? Quotas vCPU des nouveaux comptes ? Prix on-demand de m7i-flex.large non relevé. AWS Educate non étudié.
- **Azure for Students** : quota vCPU exact (un post de forum évoque 4 vCPU, sans source officielle), familles de VM autorisées, cumul possible avec le compte gratuit 200 $.
- **Vultr, Alibaba Cloud, IBM Cloud, Fly.io, Render, Railway, Saturn Cloud, Deepnote, Paperspace Gradient, Gitpod/Ona, Replit** : aucune information officielle récente obtenue (termes Vultr contradictoires selon les sources tierces : 300 $/30 j vs 100 $/14 j). A priori peu pertinents pour des jobs de 16+ Go, mais non vérifié.
- **Colab** : RAM et vCPU exacts du runtime gratuit non publiés ; offres étudiantes liées aux abonnements Google AI en France non clarifiées.
- **Mésocentres universitaires** : aucune source trouvée sur l'accès d'un étudiant pour un projet personnel ; dépend de l'établissement (probablement réservé à la recherche et à l'enseignement).
- RAM exacte des machines Codespaces (4 cœurs / 16 Go, 8 cœurs / 32 Go d'après mes connaissances) non confirmée sur la page lue ; durée de vie maximale d'un codespace à confirmer.

## Question 2 — Budget gratuit total réaliste sur ~3 mois (core-heures), en fourchette

### Takeaway
En additionnant uniquement les options conformes aux CGU, le budget gratuit réaliste sur 3 mois se situe entre **~20 000 et ~80 000 vCPU-heures** (scénario central ≈ 35 000–45 000), dont la majorité vient de l'essai GCP en Spot ; seule une partie (GCP, Kaggle, Modal, Codespaces, Lightning) offre ≥ 16 Go par machine. Le matériel possédé (M2 la nuit, PC fixe) s'y ajoute à coût nul.

### Cited Findings
- GCP : 300 $ sur 90 jours ; t2d-standard-8 Spot à 0,0584 $/h (région la moins chère), on-demand à partir de 0,2231 $/h — [Google Cloud](https://docs.cloud.google.com/free/docs/free-cloud-features), [gcloud-compute.com (29 nov. 2026)](https://gcloud-compute.com/t2d-standard-8.html)
- Oracle Always Free : 1 500 OCPU-h et 9 000 GB-h par mois (2 OCPU / 12 Go) — [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- Modal : 30 $/mois ; 0,0000131 $/cœur physique/s ; 0,00000222 $/GiB/s — [modal.com/pricing](https://modal.com/pricing)
- Codespaces : 180 core-heures/mois pour le niveau Pro (équivalent étudiant) — [GitHub docs](https://docs.github.com/en/billing/concepts/product-billing/github-codespaces), [GitHub Education](https://docs.github.com/en/education/about-github-education/github-education-for-students/about-github-education-for-students)
- Azure for Students : 100 $ sur 12 mois, sans carte — [Azure for Students](https://azure.microsoft.com/en-us/free/students)
- AWS : jusqu'à 200 $ sur 6 mois — [aws.amazon.com/free](https://aws.amazon.com/free/)
- Kaggle : sessions de 12 h, 4 cœurs — [Packt](https://packtpub.com/en-at/product/the-kaggle-book-9781801817479/chapter/working-and-learning-with-kaggle-notebooks-4/section/working-and-learning-with-kaggle-notebooks-4)
- Lightning AI : 1 Studio CPU gratuit, redémarrage toutes les 4 h — [lightning.ai/pricing](https://lightning.ai/pricing)

### Inferences

| Source | Bas (prudent) | Haut (optimiste) | Hypothèses |
|---|---|---|---|
| GCP essai | 10 000 vCPU-h | 26 000–40 000 vCPU-h | Bas : on-demand. Haut : Spot ~0,06 $/h par VM 8 vCPU, quota 12–20 vCPU, peu de préemptions |
| Oracle Always Free | 4 000 OCPU-h | 4 400 OCPU-h (8 700 si 4 OCPU PAYG avéré) | 2 OCPU 24/7 ; obtention de capacité incertaine |
| Oracle essai 300 $/30 j | 0 | ~10 000+ OCPU-h | Non chiffré de façon fiable (prix et limites non vérifiés) |
| Kaggle CPU | 3 000 vCPU-h | 8 000 vCPU-h | 1 session 4 vCPU ; relance 1 à 2 fois/jour |
| Modal | 2 000 vCPU-h | 2 800 vCPU-h | 90 $ sur 3 mois ; plus de RAM = moins d'heures |
| Azure (Students ± compte gratuit) | 1 500 vCPU-h | 5 000 vCPU-h | ~0,05 $/vCPU-h, selon quotas |
| AWS (Free plan) | 0 | 4 000 vCPU-h | Machines 2 vCPU / 8 Go : peu utile en RAM |
| Lightning AI | 0 | 4 000 vCPU-h | Si CGU compatibles et relances manuelles |
| Codespaces | 300 core-h | 540 core-h | Surtout dev/tests |
| Linode + Kamatera (réserve) | 0 | ~5 000 vCPU-h | Ordre de grandeur non vérifié |
| **Total** | **≈ 20 000** | **≈ 80 000** | Central : 35 000–45 000 vCPU-h |

- En « équivalent cœur physique moderne », diviser grossièrement par ~1,5 (hyperthreads x86, cœurs N1 lents) : **≈ 13 000 à 50 000 cœurs-heures effectifs**.
- Budget avec **≥ 16 Go de RAM par machine** : GCP (jusqu'à ~40 000), Kaggle (~3 000–8 000 si ~30 Go confirmés), Modal (~2 000–2 800), Lightning (16 Go), Codespaces — soit environ **15 000 à 55 000 vCPU-h**. Oracle (12 Go) et AWS Free plan (8 Go) ne servent qu'aux jobs petits et moyens.
- Les ressources **permanentes** (au-delà de 3 mois) : Oracle Always Free (~1 460 OCPU-h/mois), Modal (30 $/mois ≈ 700–950 vCPU-h/mois), Kaggle, Codespaces (180 core-h/mois), Azure for Students (100 $/an). Soit un « régime de croisière » d'environ **3 000–5 000 vCPU-h/mois** sans aucun essai.
- Le matériel possédé s'ajoute : M2 (8 h/nuit × 8 cœurs ≈ 5 800 cœurs-h sur 90 nuits, limité à 8 Go de RAM) et CPU du PC fixe (16 Go) — souvent **plus rapide par cœur** que les vCPU gratuits.

### Gaps
- Le besoin total en core-heures du pré-calcul est chiffré par un autre chercheur ; je ne peux pas dire ici si la fourchette suffit.
- Taux de préemption réel des VM Spot GCP et surcoût associé (travail perdu) : non mesuré ; d'où l'importance de jobs courts ou de checkpoints.
- Les hypothèses de prix on-demand Azure / AWS / Linode / Kamatera (~0,03–0,05 $/vCPU-h) n'ont pas été revérifiées sur les pages officielles.

## Question 3 — Profil exact de risque de facturation de chaque essai (conversion automatique en payant ou non)

### Takeaway
Les essais « sûrs » (aucune conversion automatique) sont **GCP, AWS Free plan, Azure (gratuit et Students), Oracle (tant qu'on ne passe pas en PAYG), Kaggle, Colab, Codespaces sans moyen de paiement** ; les essais **à risque** sont **OVHcloud (bascule automatique sur le moyen de paiement), DigitalOcean / Linode / Kamatera (carte débitée au-delà du crédit ou après expiration)** et Modal / Lightning dès qu'une carte est enregistrée.

### Cited Findings
- **GCP** : pas de facturation tant qu'on n'active pas un compte payant ; fermeture automatique du compte d'essai à 300 $ ou 90 jours ; carte exigée (autorisation de 0–1 $) — [Google Cloud](https://docs.cloud.google.com/free/docs/free-cloud-features)
- **AWS** : « You won't be charged unless you convert to a Paid plan » ; le compte Free plan se ferme seul après 6 mois ou à épuisement des crédits ; activer un service réservé au Paid plan entraîne des frais — [aws.amazon.com/free](https://aws.amazon.com/free/)
- **Azure compte gratuit** : aucune facturation sauf passage volontaire en pay-as-you-go (suppression de la spending limit) ; retenue de vérification d'environ 1 $ — [Azure free account terms](https://azure.microsoft.com/en-us/offers/ms-azr-0044p/)
- **Azure for Students** : pas de carte ; à épuisement, abonnement désactivé si l'on ne passe pas en pay-as-you-go — [Azure for Students](https://azure.microsoft.com/en-us/free/students)
- **Oracle** : carte obligatoire (pas de carte virtuelle / prépayée / à usage unique) ; retenues d'autorisation temporaires qui « do not result in actual charges » ; à la fin de l'essai on conserve l'Always Free ; après upgrade PAYG, facturation de tout usage au-delà des limites Always Free — [oracle.com/cloud/free](https://www.oracle.com/cloud/free/), [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- **Oracle, risque spécifique 2026** : en PAYG, les anciennes configurations 4 OCPU pourraient être facturées silencieusement depuis la réduction — [InfoQ](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/)
- **OVHcloud** : après consommation des 200 €, « la facturation bascule automatiquement » sur le moyen de paiement par défaut — [OVHcloud essai gratuit](https://www.ovhcloud.com/fr/public-cloud/free-trial/)
- **DigitalOcean** : carte ou PayPal requis ; les ressources facturent tant qu'elles existent (arrêter un Droplet ne stoppe pas la facturation, il faut le détruire) ; crédit non prolongeable — [Findstack, 9 sept. 2026](https://findstack.com/resources/digitalocean-free-credit)
- **Linode/Akamai** : le crédit expire à 60 jours ou à épuisement — [Akamai community](https://www.akamai.com/community/questions/25055/refferal-expires-in-60-days-but-no-way-to-spend-it)
- **Codespaces** : sans moyen de paiement, usage bloqué à épuisement du quota ; avec moyen de paiement, dépenses limitées par les budgets ; alertes e-mail à 90 % et 100 % — [GitHub docs](https://docs.github.com/en/billing/concepts/product-billing/github-codespaces)
- **Lightning AI** : pas de carte pour le palier gratuit (téléphone requis) ; ajouter une carte donne 25 crédits supplémentaires — [lightning.ai/pricing](https://lightning.ai/pricing)
- **Colab gratuit** : pas de facturation ; les runtimes gratuits peuvent être coupés sans préavis — [Colab FAQ](https://research.google.com/colaboratory/faq.html)

### Inferences

| Offre | Carte requise | Conversion auto en payant | Niveau de risque | Garde-fou recommandé |
|---|---|---|---|---|
| GCP 300 $/90 j | Oui | **Non** (fermeture auto) | Très faible | Ne jamais cliquer « Activate full account » ; alerte budget à 50/90 % |
| AWS Free plan | Oui | **Non** (fermeture auto à 6 mois) | Très faible | Ne pas passer en Paid plan ; AWS Budgets |
| Azure gratuit 200 $/30 j | Oui | **Non** (spending limit) | Très faible | Ne pas retirer la spending limit |
| Azure for Students | **Non** | Non | Nul | — |
| Oracle Always Free + essai | Oui (carte physique) | **Non** tant que le compte reste « Free Tier » | Faible (mais risque de suspension arbitraire) | Ne pas passer en PAYG ; rester ≤ 2 OCPU / 12 Go / 200 Go ; sauvegarder les résultats hors d'Oracle |
| Oracle PAYG (contournement capacité) | Oui | Facturation réelle au-delà du gratuit | **Moyen** | À éviter en 2026 ; sinon budget + alerte + quotas de compartiment |
| Kaggle, Colab gratuit | Non | Non | Nul | — |
| Codespaces | Non | Non si aucun moyen de paiement | Nul / faible | Ne pas enregistrer de carte, ou budget à 0 $ |
| Modal 30 $/mois | Non confirmé | Dépassement facturé si carte enregistrée (inférence) | Faible à moyen | Plafond de dépense du workspace ; surveiller le solde |
| Lightning AI | Non (téléphone) | Non sans carte | Faible | Ne pas ajouter de carte |
| OVHcloud 200 € | Oui | **Oui, automatique** | **Élevé** | À éviter, ou supprimer le projet avant épuisement |
| DigitalOcean, Linode, Kamatera | Oui | Débit de la carte au-delà du crédit / après expiration | Moyen à élevé | Rappel calendrier J-3 ; **détruire** (pas seulement arrêter) toutes les ressources ; retirer la carte si possible |

- Règle générale : un service « arrêté » continue souvent de facturer disques, IP et snapshots ; à la fin de chaque essai, **supprimer** VM, disques, IP réservées, buckets, puis fermer le projet ou le compte.
- Carte : Oracle refuse les cartes virtuelles et prépayées ; pour les autres fournisseurs, une carte à plafond réglable ou verrouillable depuis l'application bancaire limite le pire cas (acceptation non vérifiée fournisseur par fournisseur).
- Le risque principal chez Oracle n'est pas financier mais **opérationnel** (suspension sans motif, capacité introuvable) : ne jamais y stocker l'unique copie des solutions.

### Gaps
- Modal : obligation de carte et comportement exact à épuisement des 30 $ non confirmés sur la page de prix.
- Kamatera : exigence de carte et facturation post-essai — sources tierces contradictoires, page officielle non lue.
- OVHcloud : éligibilité d'un client existant (l'utilisateur a déjà un VPS OVH) au crédit Public Cloud non vérifiée ; date de validité de l'offre peu claire.
- DigitalOcean : montant actuel du crédit (5 $ vs 200 $) non confirmé sur une page officielle lisible.

## Question 4 — Angle GPU : la RTX 2080 (8 Go de VRAM) et les T4/P100 gratuits sont-ils utiles pour le CFR ?

### Takeaway
Non pour la V1 : les travaux « GPU CFR » publiés sont soit des preuves de concept sur de petits jeux (Kim 2024, CFR vanilla, plus gros poker testé = Leduc), soit très récents et non éprouvés (GPU-CFR, sept. 2026, mesuré sur A100), et le seul solveur postflop GPU grand public (TexasSolver GPU) est un binaire Windows aux gains auto-déclarés. **Verdict : utiliser le CPU du PC fixe (16 Go) comme worker et garder la 2080 pour une expérimentation optionnelle**, pas comme brique du pipeline.

### Cited Findings
- **Kim, « GPU-Accelerated Counterfactual Regret Minimization »** (arXiv 2408.14778, 27 août 2024, v5 du 2 déc. 2024) : CFR **vanilla uniquement** (« We only explore parallelizing the vanilla CFR algorithm »), implémenté en opérations matricielles denses et creuses ; jusqu'à ~401,2× plus rapide que l'implémentation Python d'OpenSpiel et jusqu'à ~203,6× que la version C++ (Battleship), mais jusqu'à 85,5× **plus lent** sur les petits jeux ; matériel : Ryzen 9 3900X, 128 Go de RAM, **RTX 4090 24 Go** ; plus gros jeu de poker testé : Leduc (9 457 nœuds) ; plus gros jeu : Battleship (57,9 M de nœuds) ; limite déclarée : la méthode « stores values for every node », « impractical for extremely large games », mise en place jusqu'à ~6 737 s — [arXiv abs](https://arxiv.org/abs/2408.14778), [arXiv HTML v5](https://arxiv.org/html/2408.14778v5)
- **Li & Huang, « GPU-CFR: 80x Faster CFR by Compiling the Game to Static Dataflow and CUDA Graph Replay »** (arXiv 2609.11923, 10 sept. 2026) : compile un jeu fixe en tableaux plats et rejoue chaque itération via CUDA Graph ; 29,8–80,4× plus rapide que le précédent CFR GPU le plus rapide sur **une A100** ; 14–258× plus rapide que LiteEFG (CPU) sur les quatre plus grands jeux ; fait notable, la représentation compilée exécutée **sur 8 threads CPU** est 2,2–51,1× plus rapide que la baseline GPU — [arXiv abs](https://arxiv.org/abs/2609.11923) ; un extrait de recherche mentionne 0,397 ms par itération CFR+ sur un sous-jeu turn HUNL de 83 k infosets et un code public sur GitHub (non vérifié sur la page abs) — [arXiv PDF](https://arxiv.org/pdf/2609.11923)
- **Li & Huang, « Real-Time Parallel Counterfactual Regret Minimization »** (arXiv 2605.19928, 19 mai 2026) : pipeline hétérogène CPU–GPU pour le solving à profondeur limitée, le GPU servant à l'**inférence batchée du réseau de valeur aux feuilles** ; 3,3–3,4× d'accélération sur les streets postflop en HUNL par rapport à une baseline mono-thread ; ~47–54 ms par itération sur un arbre de plus d'un milliard d'historiques ; matériel NVIDIA DGX Spark — [arXiv abs](https://arxiv.org/abs/2605.19928)
- **TexasSolver GPU** : se présente comme « The world's first GPU solver for poker », revendique « 10× the solving speed of PioSolver » (auto-déclaré, sans matériel ni protocole de test), build Windows, « Completely free for personal use » ; VRAM requise et licence du code non indiquées — [page TexasSolver GPU](https://bupticybee.github.io/texassolver_gpu_page)
- **b-inary/postflop-solver** (la base envisagée) : bibliothèque Rust, Discounted CFR, CPU ; développement suspendu depuis octobre 2023 ; aucune mention de GPU — [GitHub b-inary/postflop-solver](https://www.github.com/b-inary/postflop-solver)
- Les GPU ne sont pas utilisables dans l'essai GCP (« Add GPUs to your VM instances » est exclu) — [Google Cloud](https://docs.cloud.google.com/free/docs/free-cloud-features) ; les GPU gratuits restants sont Kaggle (P100 ou 2× T4, ~30 h/semaine) — [Spheron 2026](https://www.spheron.network/blog/google-colab-alternatives-8-gpu-clouds-compared-2026/)

### Inferences
- Aucune des implémentations GPU open source vérifiées ne s'intègre à un pipeline Rust fondé sur postflop-solver (DCFR, isomorphismes de suits, compression 16 bits). Les réécrire pour une carte de 2018 avec 8 Go de VRAM — alors que les solves visés consomment 2–20 Go — est un chantier de recherche, pas de cadrage V1.
- Le résultat le plus exploitable de GPU-CFR est d'ordre **CPU** : la « compilation » du jeu en tableaux plats accélère déjà fortement sur 8 threads. C'est une piste d'optimisation du moteur, indépendante du GPU.
- 8 Go de VRAM limitent la taille des arbres en mémoire GPU : seuls de petits sous-jeux (river, turn avec peu de sizings) tiendraient — précisément ceux qui sont déjà rapides sur CPU.
- Usage raisonnable de la RTX 2080 : (a) outil de **contre-vérification** hors pipeline (TexasSolver GPU sous Windows, si la VRAM suffit) ; (b) plus tard (V3), entraînement de **petits réseaux de valeur** (type Deep CFR / leaf evaluation), domaine où 8 Go de VRAM et les T4/P100 de Kaggle (30 h/semaine) suffisent en principe — mais c'est un projet de R&D à part entière.
- **Verdict** : ne pas intégrer la 2080 au plan de pré-calcul ; exploiter le CPU et les 16 Go du PC hôte comme worker classique.

### Gaps
- Usage GPU de GTO Wizard AI : aucune source trouvée dans cette recherche.
- `noambrown/poker_solver` (solveur river GPU ?) : existence et contenu non confirmés par mes recherches.
- Rudolf 2021 « GPUCFR » : non retrouvé / non vérifié.
- Faisabilité chiffrée de Deep CFR ou de l'entraînement d'un value-net sur 8 Go de VRAM : aucune source consultée ; l'affirmation ci-dessus est une inférence.
- VRAM requise et benchmarks indépendants de TexasSolver GPU : non trouvés (les revendications 4× et 10× coexistent selon les pages).
- Dépôt de code de GPU-CFR (2609.11923) et tailles exactes des sous-jeux HUNL testés : à vérifier dans le PDF.

## Question 5 — Repli payant le moins cher : que coûteraient N core-heures ?

### Takeaway
Si le gratuit ne suffit pas, le repli le moins cher vérifié est le **Spot GCP T2D (~0,007 $/vCPU-h, cœurs physiques, 4 Go/vCPU)** : environ **75 $ pour 10 000 vCPU-heures** ; Hetzner reste compétitif en vCPU partagé mais a augmenté ses prix le 15 juin 2026 et souffre de disponibilité limitée.

### Cited Findings
- GCP Spot t2d-standard-8 (8 vCPU / 32 Go) : 0,0584 $/h (europe-southwest1), relevé du 29 nov. 2026 — [gcloud-compute.com](https://gcloud-compute.com/t2d-standard-8.html)
- AWS c7g.4xlarge (16 vCPU / 32 Go) : Spot 0,269 $/h, on-demand 0,580 $/h (30 nov. 2026) — [Vantage](https://instances.vantage.sh/aws/ec2/c7g.4xlarge)
- Modal : 0,047 $/cœur physique-h + 0,008 $/GiB-h (calculé à partir des prix à la seconde) — [modal.com/pricing](https://modal.com/pricing)
- Hetzner : ajustement de prix effectif le **15 juin 2026** (nouvelles commandes et rescales) ; hausses de l'ordre de 30–37 % selon les gammes rapportées par la presse ; depuis le 26 juin 2026, avis « Limited availability of cloud instances » ; les 8 plans Cost-Optimized (CX23–CX53, CAX11–CAX41) apparaissaient non commandables à plusieurs dates en sept.–oct. 2026 — [Tom's Hardware](https://www.tomshardware.com/tech-industry/hetzner-to-raise-prices-by-up-to-37-percent-from-april-1), [heise](https://heise.de/-11333037), [bitdoze](https://www.bitdoze.com/hetzner-cloud-cost-optimized-plans/)
- Hetzner (page officielle, 30 nov. 2026) : Cost-Optimized à partir de 5,99 €/mois (« Currently not available »), Regular Performance à partir de 5,49 €/mois, General Purpose (vCPU dédiés) à partir de 36,99 €/mois, hors TVA — [hetzner.com/cloud](https://www.hetzner.com/cloud/)
- Hetzner CAX41 (Arm) passé de 31,49 € à 40,99 €/mois (+30 %) ; CCX33 à 140,99 €/mois et CPX51 à 237,99 €/mois (tarifs relevés pour les sites US) — [bitdoze ES](https://www.bitdoze.com/es/hetzner-cloud-precios-2026/), [bitdoze review](https://www.bitdoze.com/hetzner-cloud-review/) (source tierce)
- Hugging Face « CPU Upgrade » : 8 vCPU / 32 Go à **0,03 $/h** (plan payant PRO requis pour créer un Space de calcul) — [HF docs](https://huggingface.co/docs/hub/spaces-overview)
- Codespaces au-delà du quota : 0,18 $/h pour 2 cœurs (0,09 $/core-h) — [GitHub docs](https://docs.github.com/en/billing/concepts/product-billing/github-codespaces)
- RunPod CPU : ordre de 0,03–0,07 $/vCPU-h selon des sources tierces non datées — [RunPod (article)](https://runpod.io/articles/alternatives/vastai), [getdeploying](https://getdeploying.com/runpod-vs-vultr)

### Inferences

| Option payante | $/vCPU-h (calculé) | Coût de 10 000 vCPU-h | Remarques |
|---|---|---|---|
| GCP Spot T2D (Madrid) | ~0,0073 $ | ~73 $ (+ disques) | Cœurs physiques, 4 Go/vCPU, préemptible, prix variable |
| Hetzner CAX41 (16 vCPU Arm partagés, 32 Go, 40,99 €/mois) | ~0,0035 € (40,99 / 730 / 16) | ~35 € | vCPU **partagés**, charge soutenue à 100 % potentiellement mal vue ; disponibilité incertaine fin 2026 ; prix à confirmer |
| HF Spaces CPU Upgrade (8 vCPU / 32 Go) | ~0,004 $ | ~38 $ + abonnement PRO | Pas conçu pour le batch ; CGU non vérifiées — à ne pas retenir sans vérification |
| AWS Spot c7g | ~0,0168 $ | ~168 $ | 2 Go/vCPU seulement |
| Hetzner CCX33 (8 vCPU dédiés, 32 Go, ~141 €/mois) | ~0,024 € | ~240 € | vCPU dédiés, pas de préemption |
| Modal | ~0,024 $/vCPU + mémoire | ~300–400 $ | Zéro administration, parallélisme massif |

- Un pré-calcul de 50 000 vCPU-h coûterait donc de l'ordre de **350–400 $ en Spot GCP** si tout le gratuit était épuisé : un plafond utile pour arbitrer le temps passé à jongler entre les essais.
- Louer du GPU (Vast.ai / RunPod) n'a pas d'intérêt tant qu'aucun solveur GPU n'est retenu (voir question 4).

### Gaps
- Tableau officiel Hetzner post-15 juin 2026 (prix horaires EU par plan) : page docs en 404, non lu ; **Hetzner Server Auction** : aucune donnée obtenue.
- Vast.ai : aucun prix CPU-only trouvé ; RunPod : prix CPU non confirmé sur la page officielle.
- Prix Spot GCP d'autres familles (N2D, C4A, E2) et prix Spot Azure : non relevés.

## Question 6 — Orchestration pratique sur machines éphémères et plan de calcul concret à 0 €

### Takeaway
Concevoir d'abord un worker portable (binaire Rust statique x86_64 + aarch64) qui tire des jobs idempotents depuis une file HTTPS exposée par le VPS via Tailscale (nœuds éphémères) et pousse les résultats vers le VPS ou un stockage objet gratuit ; **ne démarrer aucun essai chronométré avant que ce pipeline soit validé sur le Mac et le PC**, puis consommer les essais l'un après l'autre (GCP d'abord), en gardant Oracle, Kaggle et Modal comme fond permanent.

### Cited Findings
- Tailscale : les nœuds éphémères se créent avec une **ephemeral auth key** (`tailscale up --auth-key=…`), sont retirés automatiquement ~30–60 min après leur dernière activité (ou immédiatement avec `tailscale logout`), et sont prévus pour conteneurs, cloud functions et CI/CD ; l'usage éphémère est gratuit jusqu'à une limite mensuelle en minutes selon le plan — [Tailscale docs, ephemeral nodes](https://tailscale.com/kb/1111/ephemeral-nodes)
- Cloudflare R2 : 10 GB-mois de stockage gratuits par mois, 1 M d'opérations classe A, 10 M classe B, **egress gratuit** — [Cloudflare R2 pricing](https://developers.cloudflare.com/r2/pricing)
- Backblaze B2 : les 10 premiers Go toujours gratuits ; 6,95 $/To/mois ensuite ; egress gratuit jusqu'à 3× le stockage moyen — [Backblaze pricing](https://www.backblaze.com/cloud-storage/pricing)
- Oracle Object Storage : 20 Go gratuits (compte Always Free), 50 000 requêtes API/mois ; 10 To/mois de trafic sortant — [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- Colab gratuit interdit SSH/remote control et les « distributed computing workers » — [Colab FAQ](https://research.google.com/colaboratory/faq.html)
- Kaggle : 12 h par session, 20 Go de sortie — [Packt](https://packtpub.com/en-at/product/the-kaggle-book-9781801817479/chapter/working-and-learning-with-kaggle-notebooks-4/section/working-and-learning-with-kaggle-notebooks-4)
- GitHub Actions : 6 h par job, runners 4 vCPU / 16 Go sur dépôt public, usage limité aux activités liées au projet logiciel du dépôt — [Actions limits](https://docs.github.com/en/actions/reference/limits), [GitHub Terms](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features)
- Oracle : une instance A1 est « idle » seulement si CPU (p95), réseau et mémoire sont tous < 20 % sur 7 jours — [Oracle docs](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)

### Inferences

**Principes d'orchestration (recommandations)**
- **Jobs idempotents et courts** : 1 job = 1 solve (flop / config) identifié par un hash de ses paramètres ; résultat = fichier compressé + métadonnées (exploitabilité atteinte, itérations, durée). Bail (lease) avec expiration côté file : un worker préempté (Spot GCP, fin de session Kaggle, redémarrage Lightning) rend son job automatiquement.
- **Checkpointing** seulement pour les solves de plus d'une heure environ (sérialisation périodique de l'état du solveur vers le stockage objet) ; sinon, simplement relancer.
- **File de jobs** sur le VPS : simple API HTTPS « claim / heartbeat / complete » (SQLite ou Postgres), accessible via Tailscale. Workers cloud : clé d'authentification éphémère et taguée, ACL limitant l'accès au seul port de la file. Sur les plateformes sans TUN (Kaggle, conteneurs Modal), utiliser le mode userspace de Tailscale ou, plus simple, un stockage objet comme boîte aux lettres (manifestes de jobs + résultats), le VPS synchronisant périodiquement.
- **Résultats** : upload vers R2 (10 Go, egress gratuit) comme tampon, puis rapatriement vers le VPS (25 Go libres) ; B2 (10 Go) et OCI Object Storage (20 Go) en secours. Ne jamais laisser l'unique copie chez un fournisseur d'essai.
- **Binaires** : compiler une fois en `x86_64-unknown-linux-musl` et `aarch64-unknown-linux-musl` (statiques) via la CI GitHub Actions — usage parfaitement conforme — et les publier en release ; les workers n'ont plus qu'à télécharger et exécuter (aucune toolchain Rust à installer sur Kaggle ou Modal).
- **Routage par RAM** : chaque job porte une estimation de RAM ; chaque worker annonce sa RAM disponible.

**Plan de calcul à 0 € (ordre conseillé)**

| Étape | Quand | Plateforme | Types de jobs | Garde-fous |
|---|---|---|---|---|
| 0. Mise au point | S0–S2 | MacBook M2, PC fixe, Codespaces (dev), GitHub Actions (CI/build uniquement) | Pipeline complet sur un échantillon ; mesure des core-h et de la RAM par solve | Aucun compte d'essai créé à ce stade |
| 1. Fond permanent | Dès S2, en continu | **M2 la nuit** (jobs ≤ ~6 Go : préflop, push/fold, river/turn) ; **PC fixe** (jobs ≤ ~14 Go) ; **Azure for Students** (sans carte, 100 $) | Flux régulier | — |
| 2. Notebooks batch | Dès S2 | **Kaggle CPU** (4 vCPU / ~30 Go, 12 h) : jobs 16–28 Go ; relance 1–2×/jour avec « Save & Run All » | Flops profonds gourmands en RAM | Usage modéré, un seul compte ; relire les Terms |
| 3. Rafales | Chaque mois | **Modal** (30 $/mois) : centaines de petits solves en parallèle, ou quelques jobs 16–32 GiB | Rattrapage, re-solves ciblés | Plafond de dépense ; pas de carte si possible |
| 4. Gros du volume | Quand le pipeline est stable | **GCP 300 $ / 90 j** : MIG de VM **Spot t2d-standard-8** (ou highmem) dans la région la moins chère ; saturer le quota vCPU 24/7 | Le cœur de la bibliothèque postflop HU | Ne pas « upgrader » ; alertes budget ; disques petits ; tout supprimer avant J+90 |
| 5. Oracle | Créer le compte quand des jobs sont prêts (l'essai de 30 j démarre à l'inscription) | **Essai 300 $ / 30 j** : grosses instances A1 / x86 si les limites le permettent ; puis **Always Free 2 OCPU / 12 Go** 24/7 pour jobs ≤ 10 Go et rôle de worker « à la demande » permanent | Jobs moyens ; affinage à la demande | Rester en Free Tier (pas de PAYG) ; CPU > 20 % ; copies hors Oracle |
| 6. Réserves | Si besoin | **AWS Free plan** (100–200 $, 6 mois ; petits jobs ≤ 8 Go), **Azure gratuit 200 $ / 30 j**, Linode 100 $ / 60 j, Kamatera 30 j | Compléments | Un essai à la fois ; rappel calendrier ; destruction des ressources |
| 7. Repli payant | Seulement si nécessaire | GCP Spot (~75 $ / 10 000 vCPU-h) ou Hetzner | — | Budget plafonné décidé par l'utilisateur |

- **Exclus du plan** : GitHub Actions et Colab gratuit comme workers de production, OVHcloud Public Cloud (bascule automatique en facturation), comptes multiples et réinscriptions aux essais, GENCI / Grid'5000 (recherche avec obligation de publication).
- **Séquencer les essais plutôt que les lancer en parallèle** : chaque horloge (30 / 60 / 90 jours) démarre à l'inscription ; un essai lancé avant que la file de jobs soit pleine est en grande partie gaspillé.
- Comme la capacité Oracle est tombée à 12 Go, le rôle de « worker à la demande 24 Go » prévu dans l'architecture doit être repensé : spots lourds en différé (file) sur le PC fixe ou Kaggle, ou sizing des arbres pour tenir en ≤ 10 Go.

### Gaps
- Fonctionnement réel de Tailscale en userspace dans un notebook Kaggle ou un conteneur Modal : non testé ni documenté dans les sources lues.
- Limite mensuelle de minutes « éphémères » du plan Tailscale Personal : non relevée.
- Exécution de binaires arbitraires et accès internet sur Kaggle (vérification téléphonique) : non confirmés sur la doc officielle.
- Limites mémoire maximales par conteneur Modal et par Studio Lightning gratuit : non vérifiées.
