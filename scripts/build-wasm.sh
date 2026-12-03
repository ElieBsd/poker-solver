#!/usr/bin/env bash
# Compile la notation en WebAssembly vers web/src/lib/engine-pkg/ (artefact de build, non versionné).
# À lancer depuis la racine du dépôt.
set -euo pipefail
cd "$(dirname "$0")/.."
# Profil propre au wasm par variables d'environnement : un [profile] hors racine est ignoré par cargo,
# et le mettre à la racine ralentirait le solveur.
CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=true wasm-pack build crates/engine-wasm --release --target web --out-dir ../../web/src/lib/engine-pkg
