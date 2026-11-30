# Pièges

- Rust n'est pas dans le PATH des shells (rustup installé avec `--no-modify-path`) : préfixer `export PATH="$HOME/.cargo/bin:$PATH" &&`.
- Cargo 1.100 émet l'avertissement `unused dependency thiserror` (lint cargo `unused_dependencies`) tant qu'aucun code ne l'utilise. Ce n'est pas un avertissement rustc/clippy : `-D warnings` ne l'attrape pas. Il disparaîtra à la première erreur typée.
- `Cargo.lock` est versionné (outil applicatif, builds reproductibles).
