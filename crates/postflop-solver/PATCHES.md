# postflop-solver : copie locale

Source : <https://github.com/b-inary/postflop-solver>, commit `9d1509fe5077d019825f833eed04b16d342dfda1`
(« docs: update README »), licence AGPL-3.0-or-later (`LICENSE`, inchangé ; même texte que le
`LICENSE` à la racine du dépôt).

Copié : `Cargo.toml`, `LICENSE`, `README.md`, `CHANGES.md`, `src/`, `examples/`, `tests/`.
Non copié : `.github/`, `.gitignore`, l'historique git.

Utilisation : seul `crates/worker` en dépend, sans les fonctionnalités par défaut
(`default-features = false, features = ["rayon"]`) : pas de `bincode` (la version `2.0.0-rc.3`
demandée n'est plus compatible avec bincode 2.0 final), donc ni `file.rs` ni la sérialisation des
jeux, ni `zstd`. Le paquet est exclu du workspace (`exclude` dans le `Cargo.toml` racine) :
`cargo fmt`, `cargo clippy --workspace` et `cargo test --workspace` ne le touchent pas.

## Modifications

1. `src/action_tree.rs`, lignes 393, 396 et 408 (`ActionTree::current_node` et
   `current_node_skip_chance`) : `&*(*node).children[i].lock()` devient
   `&*(&(*node).children)[i].lock()`. Le lint `dangerous_implicit_autorefs`, refusé par défaut
   depuis Rust 1.89, rejette la référence implicite prise sur `(*node).children` (pointeur brut) ;
   la référence est désormais explicite, le code produit est le même.
2. `Cargo.toml` : table `[lints.rust]` ajoutée en fin de fichier (`deprecated` et
   `mismatched_lifetime_syntaxes` à `allow`) : 7 avertissements des compilateurs récents
   (`AtomicU64::fetch_update` renommé `try_update`, durées de vie élidées dans
   `MutexGuardLike`), sans effet sur le code, qui encombraient chaque compilation de l'ouvrier.

Aucune autre ligne n'est modifiée (`diff -r` contre le commit d'origine : ces deux points
seulement).
