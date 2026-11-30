# Décisions et écarts

Format : date, quoi, pourquoi.

- 2026-11-30 : on travaille dans ce dépôt existant, sur `main`, sans `git init` ni nouveau dépôt. Le plan (tâche 1, étape 7) disait `git init` ; le dépôt existait déjà avec les documents de cadrage.
- 2026-11-30 : la spec et le plan restent dans `docs/superpowers/…` et ne sont pas copiés en `docs/spec-jalon-1-1.md` / `docs/plan-jalon-1-1.md` (consigne de l'utilisateur, prime sur le plan).
- 2026-11-30 : `.gitignore` ajoute `.superpowers/` (espace de travail local) aux entrées du plan.
- 2026-11-30 : `rust-toolchain.toml` ne liste pas de cible dans le plan pour l'instant sauf `wasm32-unknown-unknown` (gardée comme demandé) ; la CI n'installe pas cette cible (inutile tant qu'aucun code wasm n'est compilé). À ajouter à la CI quand le crate wasm arrivera.
- 2026-11-30 : `Card` dérive `Clone, Copy, Debug, PartialEq, Eq, Hash` et se (dé)sérialise en chaîne (« As ») par implémentation serde manuelle.
- 2026-11-30 : `Card::parse` exige exactement deux octets (« Asd » rejeté).
- 2026-11-30 : CI avec `dtolnay/rust-toolchain` (toolchain `1.100`) + `Swatinem/rust-cache` ; job nommé `rust`.
