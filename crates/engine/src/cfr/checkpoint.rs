//! Points de contrôle du MCCFR (spec § 7.3) : fichier binaire, entiers en petit-boutiste.
//!
//! ```text
//! "PSMCCFR2"                   8 octets
//! itération, graine            u64, u64
//! pondération linéaire         u8 (0 ou 1)
//! empreinte du jeu             u64 (longueur) + octets UTF-8 (`Game::fingerprint`)
//! données de l'appelant        u64 (longueur) + octets (opaques)
//! ensembles, longueur, blocs   u64 × 3 (disposition du jeu)
//! nombre de générateurs n      u64
//! états des générateurs        n × 4 × u64
//! regrets                      longueur × u32 (bits des f32)
//! sommes de stratégie          longueur × u64 (bits des f64)
//! ```
//!
//! Écrit dans `<chemin>.tmp`, synchronisé, puis renommé : un point de contrôle visible est
//! toujours complet.

use super::game::InfosetLayout;
use super::rng::Rng;
use super::tables::AtomicTables;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

const MAGIC: &[u8; 8] = b"PSMCCFR2";
/// Bornes de lecture des champs de longueur variable (un fichier corrompu ne fait pas allouer
/// des gigaoctets).
const MAX_FINGERPRINT: u64 = 4096;
const MAX_EXTRA: u64 = 1 << 30;

/// Tout ce qu'il faut, avec les tables, pour reprendre un calcul.
#[derive(Debug, PartialEq)]
pub(crate) struct Header {
    pub iteration: u64,
    pub seed: u64,
    pub linear: bool,
    pub fingerprint: String,
    pub extra: Vec<u8>,
    pub rngs: Vec<Rng>,
}

/// Empreinte de la disposition : nombre d'ensembles, longueur des tables, nombre de blocs.
fn layout_shape(layout: &InfosetLayout) -> [u64; 3] {
    [
        layout.num_infosets() as u64,
        layout.table_len() as u64,
        layout.blocks().len() as u64,
    ]
}

pub(crate) fn write(
    path: &Path,
    header: &Header,
    layout: &InfosetLayout,
    tables: &AtomicTables,
) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let file = File::create(&tmp)?;
    let mut w = BufWriter::new(file);
    w.write_all(MAGIC)?;
    w.write_all(&header.iteration.to_le_bytes())?;
    w.write_all(&header.seed.to_le_bytes())?;
    w.write_all(&[u8::from(header.linear)])?;
    for bytes in [header.fingerprint.as_bytes(), &header.extra[..]] {
        w.write_all(&(bytes.len() as u64).to_le_bytes())?;
        w.write_all(bytes)?;
    }
    let rest = layout_shape(layout)
        .into_iter()
        .chain([header.rngs.len() as u64])
        .chain(header.rngs.iter().flat_map(|r| r.state));
    for x in rest {
        w.write_all(&x.to_le_bytes())?;
    }
    for x in &tables.regrets {
        w.write_all(&x.load(Ordering::Relaxed).to_le_bytes())?;
    }
    for x in &tables.strategy_sum {
        w.write_all(&x.load(Ordering::Relaxed).to_le_bytes())?;
    }
    let file = w.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)
}

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Lit un point de contrôle écrit pour `layout` ; toute incohérence (autre format, autre
/// disposition, fichier tronqué ou trop long) est une erreur `InvalidData`.
pub(crate) fn read(path: &Path, layout: &InfosetLayout) -> io::Result<(Header, AtomicTables)> {
    let mut r = BufReader::new(File::open(path)?);
    let eof = |e: io::Error| {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            invalid("point de contrôle tronqué")
        } else {
            e
        }
    };
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic).map_err(eof)?;
    if &magic != MAGIC {
        return Err(invalid("pas un point de contrôle MCCFR"));
    }
    let u64_at = |r: &mut BufReader<File>| -> io::Result<u64> {
        let mut b = [0u8; 8];
        r.read_exact(&mut b).map_err(eof)?;
        Ok(u64::from_le_bytes(b))
    };
    let iteration = u64_at(&mut r)?;
    let seed = u64_at(&mut r)?;
    let mut flag = [0u8; 1];
    r.read_exact(&mut flag).map_err(eof)?;
    let linear = match flag[0] {
        0 => false,
        1 => true,
        _ => return Err(invalid("drapeau de pondération invalide")),
    };
    let bytes_at = |r: &mut BufReader<File>, max: u64| -> io::Result<Vec<u8>> {
        let n = u64_at(r)?;
        if n > max {
            return Err(invalid(format!("champ de {n} octets")));
        }
        let mut b = vec![0u8; n as usize];
        r.read_exact(&mut b).map_err(eof)?;
        Ok(b)
    };
    let fingerprint = String::from_utf8(bytes_at(&mut r, MAX_FINGERPRINT)?)
        .map_err(|_| invalid("empreinte du jeu illisible"))?;
    let extra = bytes_at(&mut r, MAX_EXTRA)?;
    let shape = [u64_at(&mut r)?, u64_at(&mut r)?, u64_at(&mut r)?];
    if shape != layout_shape(layout) {
        return Err(invalid(format!(
            "disposition du point de contrôle {shape:?}, du jeu {:?}",
            layout_shape(layout)
        )));
    }
    let n = u64_at(&mut r)?;
    if n == 0 || n > 4096 {
        return Err(invalid(format!("{n} générateurs")));
    }
    let mut rngs = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let state = [
            u64_at(&mut r)?,
            u64_at(&mut r)?,
            u64_at(&mut r)?,
            u64_at(&mut r)?,
        ];
        rngs.push(Rng { state });
    }
    let len = layout.table_len();
    let mut regrets = Vec::with_capacity(len);
    let mut b = [0u8; 4];
    for _ in 0..len {
        r.read_exact(&mut b).map_err(eof)?;
        regrets.push(AtomicU32::new(u32::from_le_bytes(b)));
    }
    let mut strategy_sum = Vec::with_capacity(len);
    let mut b = [0u8; 8];
    for _ in 0..len {
        r.read_exact(&mut b).map_err(eof)?;
        strategy_sum.push(AtomicU64::new(u64::from_le_bytes(b)));
    }
    let tables = AtomicTables {
        regrets,
        strategy_sum,
    };
    if r.read(&mut [0u8; 1])? != 0 {
        return Err(invalid("octets en trop à la fin du point de contrôle"));
    }
    let header = Header {
        iteration,
        seed,
        linear,
        fingerprint,
        extra,
        rngs,
    };
    Ok((header, tables))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_rejections() {
        let dir = std::env::temp_dir().join(format!("checkpoint-rt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.ck");
        let layout = InfosetLayout::from_counts(&[2, 3, 3]);
        let tables = AtomicTables::new(&layout);
        tables.regrets[3].store(1.5f32.to_bits(), Ordering::Relaxed);
        tables.strategy_sum[7].store((-0.25f64).to_bits(), Ordering::Relaxed);
        let header = Header {
            iteration: 42,
            seed: 9,
            linear: true,
            fingerprint: "jeu".into(),
            extra: vec![1, 2, 3],
            rngs: vec![Rng::seeded(1), Rng::seeded(2)],
        };
        write(&path, &header, &layout, &tables).unwrap();
        // Signature, itération et graine, drapeau, empreinte, données de l'appelant, disposition,
        // nombre et états des générateurs, regrets (8 × u32) et sommes (8 × u64).
        assert_eq!(
            std::fs::metadata(&path).unwrap().len(),
            8 + 16 + 1 + (8 + 3) + (8 + 3) + 24 + 8 + 64 + 32 + 64
        );
        let (h, t) = read(&path, &layout).unwrap();
        assert_eq!(h, header);
        let bits = |v: &[AtomicU32]| {
            v.iter()
                .map(|x| x.load(Ordering::Relaxed))
                .collect::<Vec<_>>()
        };
        let bits64 = |v: &[AtomicU64]| {
            v.iter()
                .map(|x| x.load(Ordering::Relaxed))
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(&t.regrets), bits(&tables.regrets));
        assert_eq!(bits64(&t.strategy_sum), bits64(&tables.strategy_sum));

        let kind = |p: &Path, l: &InfosetLayout| read(p, l).expect_err("refus attendu").kind();
        // Autre disposition.
        assert_eq!(
            kind(&path, &InfosetLayout::from_counts(&[2, 3])),
            io::ErrorKind::InvalidData
        );
        // Octet en trop, puis tronqué, puis autre format.
        let bytes = std::fs::read(&path).unwrap();
        let other = dir.join("u.ck");
        std::fs::write(&other, [&bytes[..], &[0]].concat()).unwrap();
        assert_eq!(kind(&other, &layout), io::ErrorKind::InvalidData);
        std::fs::write(&other, &bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(kind(&other, &layout), io::ErrorKind::InvalidData);
        std::fs::write(&other, b"bonjour").unwrap();
        assert_eq!(kind(&other, &layout), io::ErrorKind::InvalidData);
        assert_eq!(kind(&dir.join("absent"), &layout), io::ErrorKind::NotFound);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
