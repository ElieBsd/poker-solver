//! Format d'une solution préflop (une profondeur) : `zstd( "PFSOL1\n" + u32 LE longueur + JSON +
//! tableaux f32 LE )`, spec § 8.1. Le JSON porte l'en-tête et la méta des nœuds (chemin, type,
//! siège, actions) ; les tableaux suivent dans l'ordre des nœuds : `freq`, `ev` (169 × actions),
//! `reach[SB]`, `reach[BB]` (169 chacun).

use super::SOLVER_VERSION;
use super::evaluate::{NodeEval, Stability};
use super::tree::{PfNode, PreflopTree, Seat, TreeConfig};
use crate::analysis::NodeKind;
use crate::classes::N_CLASSES;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;

/// Version du format (champ `format` de l'en-tête).
pub const FORMAT: u32 = 1;
const MAGIC: &[u8] = b"PFSOL1\n";
/// Borne de la taille décompressée (contre une archive piégée) : 16 Mo, quand une vraie solution
/// pèse au plus ≈ 150 Ko avant compression à 150 bb.
const MAX_RAW: u64 = 16 << 20;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SolutionError {
    #[error("décompression impossible : {0}")]
    Zstd(String),
    #[error("signature de fichier inconnue")]
    Magic,
    #[error("fichier tronqué ou incohérent")]
    Truncated,
    #[error("en-tête illisible : {0}")]
    Json(String),
    #[error("format {0} non pris en charge")]
    Format(u32),
    #[error("fichier décompressé trop grand (plus de 16 Mo)")]
    TooLarge,
    #[error("en-tête incohérent : {0}")]
    Header(String),
}

/// En-tête d'une solution. `stability` vaut `Stability::UNKNOWN` (infini) quand elle n'a pas été
/// mesurée ; le JSON l'écrit alors `null` (voir `HeaderJson`).
#[derive(Clone, Debug, PartialEq)]
pub struct SolutionHeader {
    pub format: u32,
    pub solver_key: String,
    pub depth_bb: f64,
    pub sb_post_bb: f64,
    pub tree: TreeConfig,
    pub iterations: u64,
    pub duration_s: f64,
    pub stability: Stability,
    pub worker: String,
    pub abstraction_id: String,
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreflopSolution {
    pub header: SolutionHeader,
    pub nodes: Vec<NodeEval>,
}

/// JSON ne sait pas écrire un flottant infini (`null`, puis refus de relire) : les valeurs
/// possiblement infinies sont des `Option`, `None` = non mesuré (infini).
#[derive(Serialize, Deserialize)]
struct HeaderJson {
    format: u32,
    solver_key: String,
    depth_bb: f64,
    sb_post_bb: f64,
    tree: TreeConfig,
    iterations: u64,
    duration_s: Option<f64>,
    stability_ev_bb: Option<f64>,
    stability_freq_pts: Option<f64>,
    worker: String,
    abstraction_id: String,
    seed: u64,
}

#[derive(Serialize, Deserialize)]
struct NodeMeta {
    path: String,
    kind: NodeKind,
    actor: Seat,
    actions: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Meta {
    header: HeaderJson,
    nodes: Vec<NodeMeta>,
}

fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

impl PreflopSolution {
    /// Octets du fichier (compressés, avec somme de contrôle zstd).
    pub fn encode(&self) -> Vec<u8> {
        let h = &self.header;
        let meta = Meta {
            header: HeaderJson {
                format: h.format,
                solver_key: h.solver_key.clone(),
                depth_bb: h.depth_bb,
                sb_post_bb: h.sb_post_bb,
                tree: h.tree.clone(),
                iterations: h.iterations,
                duration_s: finite(h.duration_s),
                stability_ev_bb: finite(h.stability.ev_bb),
                stability_freq_pts: finite(h.stability.freq_pts),
                worker: h.worker.clone(),
                abstraction_id: h.abstraction_id.clone(),
                seed: h.seed,
            },
            nodes: self
                .nodes
                .iter()
                .map(|n| NodeMeta {
                    path: n.path.clone(),
                    kind: n.kind,
                    actor: n.actor,
                    actions: n.actions.clone(),
                })
                .collect(),
        };
        let json = serde_json::to_vec(&meta).expect("en-tête de solution sérialisable");
        let mut raw = Vec::with_capacity(MAGIC.len() + 4 + json.len());
        raw.extend_from_slice(MAGIC);
        raw.extend_from_slice(&(json.len() as u32).to_le_bytes());
        raw.extend_from_slice(&json);
        for n in &self.nodes {
            for v in [&n.freq, &n.ev, &n.reach[0], &n.reach[1]] {
                for x in v.iter() {
                    raw.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        let mut c = zstd::bulk::Compressor::new(19).expect("zstd");
        c.include_checksum(true).expect("zstd");
        c.compress(&raw).expect("compression en mémoire")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SolutionError> {
        let mut raw = Vec::new();
        zstd::stream::read::Decoder::new(bytes)
            .and_then(|d| d.take(MAX_RAW + 1).read_to_end(&mut raw))
            .map_err(|e| SolutionError::Zstd(e.to_string()))?;
        if raw.len() as u64 > MAX_RAW {
            return Err(SolutionError::TooLarge);
        }
        let rest = raw.strip_prefix(MAGIC).ok_or(SolutionError::Magic)?;
        let (len, rest) = rest
            .split_first_chunk::<4>()
            .ok_or(SolutionError::Truncated)?;
        let len = u32::from_le_bytes(*len) as usize;
        if rest.len() < len {
            return Err(SolutionError::Truncated);
        }
        let (json, mut data) = rest.split_at(len);
        let meta: Meta =
            serde_json::from_slice(json).map_err(|e| SolutionError::Json(e.to_string()))?;
        let hj = meta.header;
        if hj.format != FORMAT {
            return Err(SolutionError::Format(hj.format));
        }
        let mut take = |n: usize| -> Result<Vec<f32>, SolutionError> {
            let bytes = n.checked_mul(4).ok_or(SolutionError::Truncated)?;
            if data.len() < bytes {
                return Err(SolutionError::Truncated);
            }
            let (head, tail) = data.split_at(bytes);
            data = tail;
            Ok(head
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect())
        };
        let mut nodes = Vec::with_capacity(meta.nodes.len());
        for m in meta.nodes {
            let cells = N_CLASSES
                .checked_mul(m.actions.len())
                .ok_or(SolutionError::Truncated)?;
            let freq = take(cells)?;
            let ev = take(cells)?;
            let r0 = take(N_CLASSES)?;
            let r1 = take(N_CLASSES)?;
            nodes.push(NodeEval {
                path: m.path,
                kind: m.kind,
                actor: m.actor,
                actions: m.actions,
                freq,
                ev,
                reach: [r0, r1],
            });
        }
        if !data.is_empty() {
            return Err(SolutionError::Truncated);
        }
        let header = SolutionHeader {
            format: hj.format,
            solver_key: hj.solver_key,
            depth_bb: hj.depth_bb,
            sb_post_bb: hj.sb_post_bb,
            tree: hj.tree,
            iterations: hj.iterations,
            duration_s: hj.duration_s.unwrap_or(f64::INFINITY),
            stability: Stability {
                ev_bb: hj.stability_ev_bb.unwrap_or(f64::INFINITY),
                freq_pts: hj.stability_freq_pts.unwrap_or(f64::INFINITY),
            },
            worker: hj.worker,
            abstraction_id: hj.abstraction_id,
            seed: hj.seed,
        };
        Ok(PreflopSolution { header, nodes })
    }

    /// Sens de l'en-tête, que `decode` ne contrôle pas : profondeur finie dans [5, 150] bb,
    /// `solver_key` égale à celle de l'abstraction et de l'arbre de l'en-tête, chemins de nœuds
    /// uniques. À appeler avant d'accepter ou de charger une solution reçue.
    pub fn validate(&self) -> Result<(), SolutionError> {
        let h = &self.header;
        let bad = |why: String| Err(SolutionError::Header(why));
        if !(h.depth_bb.is_finite() && (5.0..=150.0).contains(&h.depth_bb)) {
            return bad(format!("profondeur {} hors de [5, 150] bb", h.depth_bb));
        }
        let expected = solver_key(&h.abstraction_id, &h.tree);
        if h.solver_key != expected {
            return bad(format!(
                "solver_key {} différente de celle de l'abstraction et de l'arbre ({expected})",
                h.solver_key
            ));
        }
        let mut seen = std::collections::HashSet::new();
        if let Some(n) = self.nodes.iter().find(|n| !seen.insert(n.path.as_str())) {
            return bad(format!("chemin de nœud en double : « {} »", n.path));
        }
        Ok(())
    }

    /// Fréquences uniformes, EV nulles, atteinte 1 : tests et développement. En-tête cohérent
    /// (`solver_key` tirée de `abstraction_id` et de l'arbre : passe `validate` entre 5 et 150 bb).
    pub fn uniform(depth_bb: f64, tree: &TreeConfig, abstraction_id: &str) -> Self {
        let pf = PreflopTree::build(depth_bb, tree);
        let nodes = pf
            .nodes
            .iter()
            .filter_map(|n| match n {
                PfNode::Decision {
                    kind,
                    actor,
                    path,
                    actions,
                    ..
                } => {
                    let k = actions.len();
                    Some(NodeEval {
                        path: path.clone(),
                        kind: *kind,
                        actor: *actor,
                        actions: actions.iter().map(|a| a.id()).collect(),
                        freq: vec![1.0 / k as f32; N_CLASSES * k],
                        ev: vec![0.0; N_CLASSES * k],
                        reach: [vec![1.0; N_CLASSES], vec![1.0; N_CLASSES]],
                    })
                }
                _ => None,
            })
            .collect();
        PreflopSolution {
            header: SolutionHeader {
                format: FORMAT,
                solver_key: solver_key(abstraction_id, tree),
                depth_bb,
                sb_post_bb: 0.5,
                tree: tree.clone(),
                iterations: 0,
                duration_s: 0.0,
                stability: Stability::UNKNOWN,
                worker: "uniform".into(),
                abstraction_id: abstraction_id.into(),
                seed: 0,
            },
            nodes,
        }
    }
}

/// `pf1-{abstraction}-{empreinte de l'arbre}`.
pub fn solver_key(abstraction_id: &str, tree: &TreeConfig) -> String {
    format!("{SOLVER_VERSION}-{abstraction_id}-{}", tree.hash())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_round_trip() {
        let v1 = TreeConfig::v1();
        let mut s = PreflopSolution::uniform(150.0, &v1, "trivial");
        // Valeurs non triviales, dont une non finie dans les tableaux (bit à bit).
        for (i, n) in s.nodes.iter_mut().enumerate() {
            for (j, x) in n.ev.iter_mut().enumerate() {
                *x = (i * 31 + j) as f32 * 0.37 - 5.0;
            }
        }
        s.nodes[0].reach[1][3] = f32::NAN;
        s.header.iterations = 12_345;
        s.header.duration_s = 7.5;
        s.header.stability = Stability {
            ev_bb: 0.01,
            freq_pts: 0.4,
        };
        let bytes = s.encode();
        assert!(bytes.len() < 1_000_000, "{} octets", bytes.len());
        let back = PreflopSolution::decode(&bytes).unwrap();
        assert_eq!(back.header, s.header);
        assert_eq!(back.nodes.len(), s.nodes.len());
        for (a, b) in back.nodes.iter().zip(&s.nodes) {
            assert_eq!((&a.path, a.kind, a.actor), (&b.path, b.kind, b.actor));
            assert_eq!(a.actions, b.actions);
            let bits = |v: &Vec<f32>| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&a.freq), bits(&b.freq));
            assert_eq!(bits(&a.ev), bits(&b.ev));
            assert_eq!(bits(&a.reach[0]), bits(&b.reach[0]));
            assert_eq!(bits(&a.reach[1]), bits(&b.reach[1]));
        }
        // Octets altérés, tronqués, étrangers : erreur.
        for i in [bytes.len() / 2, bytes.len() - 1, 10] {
            let mut bad = bytes.clone();
            bad[i] ^= 0x55;
            assert!(PreflopSolution::decode(&bad).is_err(), "octet {i}");
        }
        assert!(PreflopSolution::decode(&bytes[..bytes.len() - 5]).is_err());
        assert!(PreflopSolution::decode(b"pas une solution").is_err());
    }

    #[test]
    fn unknown_stability_survives_json() {
        let v1 = TreeConfig::jam_fold();
        let s = PreflopSolution::uniform(10.0, &v1, "trivial");
        assert_eq!(s.header.stability, Stability::UNKNOWN);
        let back = PreflopSolution::decode(&s.encode()).unwrap();
        assert_eq!(back.header.stability, Stability::UNKNOWN);
        let mut t = s.clone();
        t.header.duration_s = f64::INFINITY;
        let back = PreflopSolution::decode(&t.encode()).unwrap();
        assert_eq!(back.header, t.header);
    }

    #[test]
    fn oversized_payload_is_refused() {
        // 16 Mo + 1 octet de zéros décompressés (quelques Ko compressés) : erreur dédiée.
        let raw = vec![0u8; (16 << 20) + 1];
        let bytes = zstd::bulk::compress(&raw, 1).unwrap();
        assert_eq!(
            PreflopSolution::decode(&bytes),
            Err(SolutionError::TooLarge)
        );
        // Exactement 16 Mo : lu jusqu'au bout (puis refusé pour sa signature).
        let bytes = zstd::bulk::compress(&raw[1..], 1).unwrap();
        assert_eq!(PreflopSolution::decode(&bytes), Err(SolutionError::Magic));
    }

    #[test]
    fn header_semantics_are_checked() {
        let v1 = TreeConfig::v1();
        let good = |depth: f64| PreflopSolution::uniform(depth, &v1, "trivial");
        for depth in [5.0, 27.5, 150.0] {
            assert_eq!(good(depth).validate(), Ok(()), "{depth}");
        }
        let header_err =
            |s: &PreflopSolution| matches!(s.validate(), Err(SolutionError::Header(_)));
        for depth in [4.99, 150.01, f64::NAN, f64::INFINITY] {
            let mut s = good(10.0);
            s.header.depth_bb = depth;
            assert!(header_err(&s), "{depth}");
        }
        // Clé qui ne correspond pas à l'abstraction ou à l'arbre de l'en-tête.
        let mut s = good(10.0);
        s.header.abstraction_id = "0123456789abcdef".into();
        assert!(header_err(&s));
        let mut s = good(10.0);
        s.header.tree = TreeConfig::jam_fold();
        assert!(header_err(&s));
        // Chemins en double.
        let mut s = good(10.0);
        let first = s.nodes[0].clone();
        s.nodes.push(first);
        assert!(header_err(&s));
    }

    #[test]
    fn solver_key_format() {
        let k = solver_key("trivial", &TreeConfig::v1());
        let hash = k.strip_prefix("pf1-trivial-").expect("préfixe");
        assert_eq!(hash.len(), 8);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(hash, TreeConfig::v1().hash());
    }

    #[test]
    fn sha256_known_value() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
