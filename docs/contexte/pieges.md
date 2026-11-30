# Pièges

- Rust n'est pas dans le PATH des shells (rustup installé avec `--no-modify-path`) : préfixer `export PATH="$HOME/.cargo/bin:$PATH" &&`.
- Cargo 1.100 émet l'avertissement `unused dependency thiserror` (lint cargo `unused_dependencies`) quand aucun code compilé ne l'utilise. Ce n'est pas un avertissement rustc/clippy : `-D warnings` ne l'attrape pas. Depuis la tâche 3, seul `PushFoldError` (feature `solver`) l'utilise : l'avertissement subsiste avec `--no-default-features` jusqu'à la première erreur typée hors solveur.
- `Cargo.lock` est versionné (outil applicatif, builds reproductibles).
- Solveur tapis/passe : une exploitabilité de 1e-6 bb fixe la valeur et les EV à mieux que 1e-5 près, mais pas les fréquences des mains presque indifférentes entre tapis et passe. À S = 2, la part de tapis vaut 89,70 % à 1e-6, 89,47 % à 1e-7 (valeur de la spec, calculée à 1e-7), 89,44 % à 1e-8 ; le test passe (tolérance 0,3 point) avec 0,07 point de marge seulement. Ne pas en conclure à un bogue ; ne pas non plus resserrer l'arrêt sans mesurer : en dessous de ~1e-8, RM+ stagne (1e-9 non atteint en 1 000 000 d'itérations à S = 5, 7, 10, 15).
- Pas de numpy dans le `python3` système : le script de référence `pushfold_vecteurs_jalon_1_1.py` ne tourne pas tel quel ; les vérifications de la tâche 3 ont été faites côté Rust (sonde temporaire).
