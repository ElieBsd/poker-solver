#!/usr/bin/env bash
# Régénère les types TypeScript (ts-rs) dans web/src/lib/types/. À lancer depuis la racine du dépôt.
# Les fichiers sont versionnés ; la CI vérifie qu'ils sont à jour (git diff --exit-code).
set -euo pipefail
cd "$(dirname "$0")/.."
rm -rf web/src/lib/types
mkdir -p web/src/lib/types
# Chemin absolu : `cargo test` s'exécute dans le dossier de chaque crate.
TS_RS_EXPORT_DIR="$PWD/web/src/lib/types" cargo test --workspace --features server/ts export_bindings
