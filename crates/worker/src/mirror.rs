//! `worker push-mirror` : re-téléverse toute la copie locale (`solutions/*.pfsol`, spec 1.2 § 8.2),
//! par exemple vers le VPS reconstruit, ou un autre dossier (`--dir`, solutions calculées sur une
//! autre machine). Idempotent : le serveur ne crée ni ligne ni fichier pour
//! une solution qu'il a déjà (200 au lieu de 201).

use crate::client::{Client, HttpError};
use engine::preflop::sha256_hex;
use std::path::Path;

/// Bilan d'un passage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MirrorReport {
    pub files: usize,
    /// Nouvelles pour le serveur (201).
    pub created: usize,
    /// Déjà présentes (200).
    pub present: usize,
    /// Refusées pour une autre `solver_key` que celle du serveur (409) : pas fausses, inutiles ici.
    pub other_key: usize,
    pub errors: usize,
}

/// Téléverse chaque `*.pfsol` de `dir` (la copie locale `solutions/` du dossier de données, ou un
/// dossier donné par `--dir`), par ordre de nom.
pub fn push_mirror(dir: &Path, server: &str, token: &str) -> Result<MirrorReport, String> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("Lecture de {} impossible : {e}.", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "pfsol"))
        .collect();
    paths.sort();
    let client = Client::new(server, token);
    let mut r = MirrorReport {
        files: paths.len(),
        ..MirrorReport::default()
    };
    for path in &paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("{name} : lecture impossible ({e}).");
                r.errors += 1;
                continue;
            }
        };
        let sha = sha256_hex(&bytes);
        match client.upload(&sha, &bytes) {
            Ok(u) if u.created => {
                println!("{name} : téléversée (solution {}).", u.id);
                r.created += 1;
            }
            Ok(_) => r.present += 1,
            Err(HttpError::Status(409, m)) => {
                println!("{name} : ignorée ({m}).");
                r.other_key += 1;
            }
            Err(e @ HttpError::Status(401 | 403, _)) => {
                return Err(format!("Téléversement refusé : {e}."));
            }
            Err(e) => {
                eprintln!("{name} : {e}.");
                r.errors += 1;
            }
        }
    }
    println!(
        "push-mirror : {} fichier(s), {} téléversé(s), {} déjà présent(s), {} ignoré(s) (autre \
         solver_key), {} erreur(s).",
        r.files, r.created, r.present, r.other_key, r.errors
    );
    Ok(r)
}
