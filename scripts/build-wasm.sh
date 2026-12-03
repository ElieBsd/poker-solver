#!/usr/bin/env bash
# Compile la notation en WebAssembly vers web/src/lib/engine-pkg/ (artefact de build, non versionné).
# À lancer depuis la racine du dépôt.
set -euo pipefail
cd "$(dirname "$0")/.."
wasm-pack build crates/engine-wasm --release --target web --out-dir ../../web/src/lib/engine-pkg
