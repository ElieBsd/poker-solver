//! Ouvrier de calcul (spec 1.2 § 10.4) : revendique les jobs de la file du serveur, les calcule
//! avec points de contrôle et heartbeats, téléverse les solutions ; calcul hors ligne,
//! construction et vérification des tables d'abstraction, re-téléversement de la copie locale.
//!
//! Dossier de données (`--data-dir`, `~/poker-solver-data` par défaut) : `abstraction/` (tables),
//! `checkpoints/<clé du job>/` (points de contrôle), `solutions/` (copie locale des solutions).

pub mod abstraction_check;
pub mod abstraction_cmd;
pub mod bench;
pub mod client;
pub mod mirror;
pub mod r4;
pub mod run;
pub mod selftest;
pub mod solve;

use engine::abstraction::{AbstractionConfig, Bucketer, TableAbstraction, TrivialAbstraction};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Refus de démarrer sans les tables attendues (texte du plan, tâche 12).
pub const TABLES_REFUSED: &str = "Tables d'abstraction absentes ou différentes de celles attendues : \
     lancer worker abstraction build.";

/// Dossier de données de l'ouvrier.
#[derive(Clone, Debug)]
pub struct DataDir {
    pub root: PathBuf,
}

impl DataDir {
    pub fn new(root: impl Into<PathBuf>) -> DataDir {
        DataDir { root: root.into() }
    }

    /// `~/poker-solver-data` (`$HOME`, sinon le dossier courant).
    pub fn default_root() -> PathBuf {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("poker-solver-data")
    }

    pub fn abstraction(&self) -> PathBuf {
        self.root.join("abstraction")
    }

    pub fn checkpoints(&self) -> PathBuf {
        self.root.join("checkpoints")
    }

    pub fn solutions(&self) -> PathBuf {
        self.root.join("solutions")
    }
}

/// Abstraction du calcul : `trivial` (développement et tests, jamais en production) ou les tables
/// du dossier de données.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum AbstractionChoice {
    Trivial,
    Tables,
}

/// Charge l'abstraction choisie. `Tables` : `TableAbstraction::load` recalcule les empreintes des
/// tables, puis l'identifiant doit être celui de `crates/engine/data/abstraction.json` (compilé
/// dans le binaire) ; sinon `TABLES_REFUSED` suivi du détail.
pub fn load_abstraction(
    choice: AbstractionChoice,
    data: &DataDir,
) -> Result<Arc<dyn Bucketer>, String> {
    match choice {
        AbstractionChoice::Trivial => Ok(Arc::new(TrivialAbstraction)),
        AbstractionChoice::Tables => {
            let tables = check_tables(data)?;
            Ok(Arc::new(tables))
        }
    }
}

/// Tables du dossier de données, chargées et vérifiées contre l'identifiant attendu.
pub fn check_tables(data: &DataDir) -> Result<TableAbstraction, String> {
    let dir = data.abstraction();
    let expected = AbstractionConfig::expected_id();
    let tables = TableAbstraction::load(&dir)
        .map_err(|e| format!("{TABLES_REFUSED}\nDétail : {} : {e}.", dir.display()))?;
    if tables.id() != expected {
        return Err(format!(
            "{TABLES_REFUSED}\nDétail : identifiant {} dans {}, {expected} attendu \
             (crates/engine/data/abstraction.json).",
            tables.id(),
            dir.display()
        ));
    }
    Ok(tables)
}

/// Nombre au format français (virgule décimale, U+2212 pour le moins).
pub fn fr(x: f64, decimals: usize) -> String {
    if !x.is_finite() {
        return "—".into();
    }
    let s = format!("{:.*}", decimals, x.abs()).replace('.', ",");
    if x < 0.0 && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        format!("\u{2212}{s}")
    } else {
        s
    }
}

/// Écrit `path` atomiquement : fichier temporaire voisin, `sync_all`, renommage.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let written = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Nom de dossier sûr pour une clé de job (`preflop:pf1-…:20` → `preflop_pf1-…_20`) : tout
/// caractère hors `[A-Za-z0-9._-]` devient `_` (la clé vient du serveur ; `:` est refusé par
/// certains systèmes de fichiers).
pub fn dir_name(key: &str) -> String {
    let s: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() || s.chars().all(|c| c == '.') {
        format!("_{s}")
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_numbers() {
        assert_eq!(fr(1.5, 2), "1,50");
        assert_eq!(fr(-0.25, 2), "\u{2212}0,25");
        assert_eq!(fr(-0.0001, 2), "0,00");
        assert_eq!(fr(f64::INFINITY, 2), "—");
    }

    #[test]
    fn safe_dir_names() {
        assert_eq!(
            dir_name("preflop:pf1-trivial-8d722947:27.5"),
            "preflop_pf1-trivial-8d722947_27.5"
        );
        assert_eq!(dir_name("../x/y"), ".._x_y");
        assert_eq!(dir_name(".."), "_..");
        assert_eq!(dir_name(""), "_");
    }

    #[test]
    fn missing_tables_are_refused() {
        let d = std::env::temp_dir().join(format!("worker-lib-{}", std::process::id()));
        let err = load_abstraction(AbstractionChoice::Tables, &DataDir::new(&d))
            .err()
            .expect("refus sans tables");
        assert!(err.starts_with(TABLES_REFUSED), "{err}");
        let ok = load_abstraction(AbstractionChoice::Trivial, &DataDir::new(&d)).unwrap();
        assert_eq!(ok.id(), "trivial");
    }
}
