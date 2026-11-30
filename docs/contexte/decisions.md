# Décisions et écarts

Format : date, quoi, pourquoi.

- 2026-11-30 : on travaille dans ce dépôt existant, sur `main`, sans `git init` ni nouveau dépôt. Le plan (tâche 1, étape 7) disait `git init` ; le dépôt existait déjà avec les documents de cadrage.
- 2026-11-30 : la spec et le plan restent dans `docs/superpowers/…` et ne sont pas copiés en `docs/spec-jalon-1-1.md` / `docs/plan-jalon-1-1.md` (consigne de l'utilisateur, prime sur le plan).
- 2026-11-30 : `.gitignore` ajoute `.superpowers/` (espace de travail local) aux entrées du plan.
- 2026-11-30 : `rust-toolchain.toml` liste la cible `wasm32-unknown-unknown` (gardée comme demandé). rustup l'installe au premier appel de cargo, en local comme en CI ; aucun code wasm n'est compilé pour l'instant.
- 2026-11-30 : `Card` dérive `Clone, Copy, Debug, PartialEq, Eq, Hash` et se (dé)sérialise en chaîne (« As ») par implémentation serde manuelle.
- 2026-11-30 : `Card::parse` exige exactement deux octets (« Asd » rejeté).
- 2026-11-30 : CI : `rustup toolchain install` (sans argument, lit `rust-toolchain.toml` : source unique de la version) + `Swatinem/rust-cache` ; job nommé `rust`.
- 2026-11-30 : `exact.txt` contient aussi les 169 blocs « X vs. X » (14 365 = 169 + 14 196 paires distinctes) ; `xtask gen-equity` les lit comme les autres, l'antisymétrie impose 0,5 sur la diagonale. Les étiquettes (`AKs`, `AKo`, `32o`…) correspondent telles quelles à `class_from_label`.
- 2026-11-30 : `xtask` est un crate du workspace (`crates/xtask`, dépend de `engine`) ; `equity169.bin` est versionné (114 244 octets) et inclus par `include_bytes!`.
