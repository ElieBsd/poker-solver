//! Tables de buckets sur disque : écriture atomique, manifeste, empreintes, relecture vérifiée.
//!
//! `flop.bin` (u16 petit-boutiste), `turn.bin` et `river.bin` (u8) : un bucket par indice
//! canonique. `manifest.json` : configuration, SHA-256 de chaque table et identifiant = 16 premiers
//! hex du SHA-256 de la concaténation des trois empreintes brutes (flop, turn, river).

use super::{AbstractionConfig, Bucketer};
use crate::cards::Card;
use crate::classes::{N_CLASSES, class_index};
use crate::iso::{flop_indexer, river_indexer, turn_indexer};
use crate::rules::Street;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

pub(crate) const FLOP_FILE: &str = "flop.bin";
pub(crate) const TURN_FILE: &str = "turn.bin";
pub(crate) const RIVER_FILE: &str = "river.bin";
pub(crate) const MANIFEST_FILE: &str = "manifest.json";

#[derive(Serialize, Deserialize)]
struct Manifest {
    id: String,
    #[serde(flatten)]
    config: AbstractionConfig,
    sha256: Hashes,
}

#[derive(Serialize, Deserialize)]
struct Hashes {
    flop: String,
    turn: String,
    river: String,
}

/// Tables de buckets chargées en mémoire (un bucket par indice canonique de `iso`).
pub struct TableAbstraction {
    pub(crate) id: String,
    pub(crate) config: AbstractionConfig,
    pub(crate) flop: Vec<u16>,
    pub(crate) turn: Vec<u8>,
    pub(crate) river: Vec<u8>,
}

fn invalid(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

impl TableAbstraction {
    /// Octets des trois tables en mémoire (flop en `u16`, turn et river en `u8`, une entrée par
    /// indice canonique) : ≈ 133 Mo, quel que soit le nombre de buckets. Vérifié contre les
    /// tailles des indexeurs par un test.
    pub const MEMORY_BYTES: u64 = 2 * 1_286_792 + 13_960_050 + 123_156_254;

    /// Lit `manifest.json`, `flop.bin`, `turn.bin` et `river.bin` de `dir` et vérifie tailles
    /// (celles des indexeurs), empreintes, identifiant et bornes des buckets. C'est à l'appelant
    /// de comparer `id()` à l'identifiant attendu (`AbstractionConfig::expected_id`).
    pub fn load(dir: &Path) -> io::Result<Self> {
        Self::load_sized(
            dir,
            [
                flop_indexer().size() as usize,
                turn_indexer().size() as usize,
                river_indexer().size() as usize,
            ],
        )
    }

    /// `load` avec des tailles de tables imposées (tests sur des tables minuscules).
    pub(crate) fn load_sized(dir: &Path, sizes: [usize; 3]) -> io::Result<Self> {
        let manifest: Manifest = serde_json::from_slice(&fs::read(dir.join(MANIFEST_FILE))?)
            .map_err(|e| invalid(format!("{MANIFEST_FILE} illisible : {e}")))?;
        let cfg = manifest.config;
        cfg.validate()?;
        let read =
            |name: &str, len: usize, expected_hex: &str| -> io::Result<(Vec<u8>, [u8; 32])> {
                let bytes = fs::read(dir.join(name))?;
                if bytes.len() != len {
                    return Err(invalid(format!(
                        "{name} : {} octets, {len} attendus",
                        bytes.len()
                    )));
                }
                let sha: [u8; 32] = Sha256::digest(&bytes).into();
                if hex(&sha) != expected_hex {
                    return Err(invalid(format!(
                        "{name} : empreinte différente de celle du manifeste"
                    )));
                }
                Ok((bytes, sha))
            };
        let (flop_bytes, sf) = read(FLOP_FILE, 2 * sizes[0], &manifest.sha256.flop)?;
        let (turn, st) = read(TURN_FILE, sizes[1], &manifest.sha256.turn)?;
        let (river, sr) = read(RIVER_FILE, sizes[2], &manifest.sha256.river)?;
        let id = table_id(&sf, &st, &sr);
        if id != manifest.id {
            return Err(invalid(format!(
                "identifiant {} du manifeste, {id} recalculé",
                manifest.id
            )));
        }
        let flop: Vec<u16> = flop_bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| u16::from_le_bytes(b))
            .collect();
        check_bound(FLOP_FILE, flop.iter().copied(), cfg.flop)?;
        check_bound(TURN_FILE, turn.iter().map(|&b| b as u16), cfg.turn)?;
        check_bound(RIVER_FILE, river.iter().map(|&b| b as u16), cfg.river)?;
        Ok(TableAbstraction {
            id,
            config: cfg,
            flop,
            turn,
            river,
        })
    }

    /// Configuration avec laquelle les tables ont été construites.
    pub fn config(&self) -> &AbstractionConfig {
        &self.config
    }
}

fn check_bound(name: &str, mut buckets: impl Iterator<Item = u16>, k: u16) -> io::Result<()> {
    if buckets.any(|b| b >= k) {
        Err(invalid(format!("{name} : bucket hors de 0..{k}")))
    } else {
        Ok(())
    }
}

impl Bucketer for TableAbstraction {
    fn id(&self) -> &str {
        &self.id
    }

    fn n_buckets(&self, street: Street) -> u16 {
        match street {
            Street::Preflop => N_CLASSES as u16,
            Street::Flop => self.config.flop,
            Street::Turn => self.config.turn,
            Street::River => self.config.river,
        }
    }

    fn bucket(&self, street: Street, hole: [Card; 2], board: &[Card]) -> u16 {
        match street {
            Street::Preflop => class_index(hole[0], hole[1]) as u16,
            Street::Flop => self.flop[flop_indexer().index(hole, board) as usize],
            Street::Turn => self.turn[turn_indexer().index(hole, board) as usize] as u16,
            Street::River => self.river[river_indexer().index(hole, board) as usize] as u16,
        }
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Identifiant des tables : 16 premiers hex de SHA-256(sha_flop ‖ sha_turn ‖ sha_river).
fn table_id(flop: &[u8; 32], turn: &[u8; 32], river: &[u8; 32]) -> String {
    let mut h = Sha256::new();
    h.update(flop);
    h.update(turn);
    h.update(river);
    hex(&h.finalize()[..8])
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().expect("nom de fichier").to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Écrit `path` par un fichier temporaire voisin, synchronisé puis renommé : un lecteur ne voit
/// jamais de fichier partiel.
pub(crate) fn write_atomic(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    let tmp = tmp_path(path);
    let mut w = BufWriter::with_capacity(1 << 20, File::create(&tmp)?);
    write(&mut w)?;
    let file = w.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)
}

pub(crate) fn write_u16_le(w: &mut dyn Write, data: &[u16]) -> io::Result<()> {
    let mut buf = Vec::with_capacity(1 << 16);
    for chunk in data.chunks(1 << 15) {
        buf.clear();
        buf.extend(chunk.iter().flat_map(|v| v.to_le_bytes()));
        w.write_all(&buf)?;
    }
    Ok(())
}

/// Lit `n` valeurs `u16` petit-boutistes.
pub(crate) fn read_u16_le(r: &mut dyn Read, n: usize) -> io::Result<Vec<u16>> {
    let mut out = Vec::with_capacity(n);
    let mut buf = vec![0u8; 1 << 16];
    while out.len() < n {
        let take = (2 * (n - out.len())).min(buf.len());
        r.read_exact(&mut buf[..take])?;
        out.extend(
            buf[..take]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&b| u16::from_le_bytes(b)),
        );
    }
    Ok(out)
}

fn sha256_file(path: &Path) -> io::Result<[u8; 32]> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
}

/// Calcule les empreintes des trois tables de `dir` et écrit `manifest.json` ; renvoie l'id.
pub(crate) fn write_manifest(dir: &Path, cfg: &AbstractionConfig) -> io::Result<String> {
    let sf = sha256_file(&dir.join(FLOP_FILE))?;
    let st = sha256_file(&dir.join(TURN_FILE))?;
    let sr = sha256_file(&dir.join(RIVER_FILE))?;
    let manifest = Manifest {
        id: table_id(&sf, &st, &sr),
        config: cfg.clone(),
        sha256: Hashes {
            flop: hex(&sf),
            turn: hex(&st),
            river: hex(&sr),
        },
    };
    let json = serde_json::to_vec_pretty(&manifest).map_err(io::Error::other)?;
    write_atomic(&dir.join(MANIFEST_FILE), |w| w.write_all(&json))?;
    Ok(manifest.id)
}

#[cfg(test)]
/// Écrit les trois tables puis le manifeste ; renvoie l'identifiant.
pub(crate) fn write_tables(
    dir: &Path,
    cfg: &AbstractionConfig,
    flop: &[u16],
    turn: &[u8],
    river: &[u8],
) -> io::Result<String> {
    write_atomic(&dir.join(FLOP_FILE), |w| write_u16_le(w, flop))?;
    write_atomic(&dir.join(TURN_FILE), |w| w.write_all(turn))?;
    write_atomic(&dir.join(RIVER_FILE), |w| w.write_all(river))?;
    write_manifest(dir, cfg)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn memory_bytes_match_indexer_sizes() {
        let expected = 2 * u64::from(flop_indexer().size())
            + u64::from(turn_indexer().size())
            + u64::from(river_indexer().size());
        assert_eq!(TableAbstraction::MEMORY_BYTES, expected);
    }

    /// Dossier temporaire propre au test, vidé à la création.
    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "poker-solver-abstraction-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tiny_config() -> AbstractionConfig {
        AbstractionConfig {
            flop: 3,
            turn: 2,
            river: 2,
            bins: 4,
            seed: 1,
            kmeans_iters: 1,
        }
    }

    #[test]
    fn table_round_trip() {
        let dir = temp_dir("round-trip");
        let cfg = tiny_config();
        let (flop, turn, river) = (vec![0u16, 2, 1, 2], vec![1u8, 0, 1], vec![1u8, 0]);
        let id = write_tables(&dir, &cfg, &flop, &turn, &river).unwrap();
        assert_eq!(id.len(), 16);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        let t = TableAbstraction::load_sized(&dir, [4, 3, 2]).unwrap();
        assert_eq!(t.id, id);
        assert_eq!(t.config, cfg);
        assert_eq!(
            (t.flop, t.turn, t.river),
            (flop.clone(), turn.clone(), river.clone())
        );
        // Mêmes tables, même identifiant ; aucun fichier temporaire restant.
        assert_eq!(write_tables(&dir, &cfg, &flop, &turn, &river).unwrap(), id);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["flop.bin", "manifest.json", "river.bin", "turn.bin"]
        );
        // Autre table, autre identifiant.
        let other = write_tables(&dir, &cfg, &flop, &turn, &[0, 1]).unwrap();
        assert_ne!(other, id);
        // Fichier altéré (même taille) : refusé.
        std::fs::write(dir.join("river.bin"), [1u8, 1]).unwrap();
        assert!(TableAbstraction::load_sized(&dir, [4, 3, 2]).is_err());
        // Taille inattendue : refusée.
        write_tables(&dir, &cfg, &flop, &turn, &river).unwrap();
        assert!(TableAbstraction::load_sized(&dir, [4, 3, 3]).is_err());
        // Bucket hors bornes (tables cohérentes avec leur manifeste) : refusé.
        write_tables(&dir, &cfg, &flop, &turn, &[2, 0]).unwrap();
        assert!(TableAbstraction::load_sized(&dir, [4, 3, 2]).is_err());
        write_tables(&dir, &cfg, &flop, &turn, &river).unwrap();
        // Les vraies tailles (indexeurs) ne correspondent pas aux tables minuscules.
        assert!(TableAbstraction::load(&dir).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
