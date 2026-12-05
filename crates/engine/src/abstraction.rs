//! Abstraction en buckets (spec § 6.2–6.3) : après le flop, un joueur ne connaît que le bucket de
//! sa main sur la street courante.
//!
//! - River : EHS (équité contre une main adverse uniforme, 990 mains énumérées), buckets =
//!   quantiles de même masse.
//! - Turn et flop : histogramme de l'EHS river sur toutes les cartes à venir, k-means sur les
//!   fonctions de répartition (L2).
//!
//! Les tables (`river.bin`, `turn.bin`, `flop.bin`) donnent un bucket par indice canonique de
//! `iso` ; elles sont construites une fois par `build` (calcul long, sur le Mac) et relues par
//! `TableAbstraction::load`, qui vérifie leurs empreintes. `TrivialAbstraction` (un bucket par
//! street) sert aux tests et au développement.

mod ehs;
mod kmeans;
mod pipeline;
mod tables;

pub use ehs::{ehs_histogram, river_ehs, river_ehs_board};
pub use kmeans::kmeans_cdf;
pub use pipeline::{BuildProgress, build, estimate_build_seconds};
pub use tables::TableAbstraction;

use crate::cards::Card;
use crate::classes::{N_CLASSES, class_index};
use crate::rules::Street;
use serde::{Deserialize, Serialize};
use std::io;
use std::sync::{Mutex, OnceLock};

/// Bucket d'une main sur une street. Préflop : la classe (0..169, `classes::class_index`).
pub trait Bucketer: Send + Sync {
    /// `"trivial"` ou 16 caractères hexadécimaux (empreinte des tables).
    fn id(&self) -> &str;
    /// Nombre de buckets de la street (169 au préflop).
    fn n_buckets(&self, street: Street) -> u16;
    /// Bucket de (main, board) ; `board` a 0, 3, 4 ou 5 cartes selon la street.
    fn bucket(&self, street: Street, hole: [Card; 2], board: &[Card]) -> u16;
}

/// Abstraction de développement : un seul bucket par street après le flop (jamais en production).
#[derive(Clone, Copy, Debug, Default)]
pub struct TrivialAbstraction;

impl Bucketer for TrivialAbstraction {
    fn id(&self) -> &str {
        "trivial"
    }

    fn n_buckets(&self, street: Street) -> u16 {
        match street {
            Street::Preflop => N_CLASSES as u16,
            _ => 1,
        }
    }

    fn bucket(&self, street: Street, hole: [Card; 2], _board: &[Card]) -> u16 {
        match street {
            Street::Preflop => class_index(hole[0], hole[1]) as u16,
            _ => 0,
        }
    }
}

/// Paramètres de construction des tables.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbstractionConfig {
    pub flop: u16,
    pub turn: u16,
    pub river: u16,
    /// Cases des histogrammes d'EHS (turn et flop).
    pub bins: usize,
    pub seed: u64,
    pub kmeans_iters: usize,
}

/// `crates/engine/data/abstraction.json` : identifiant attendu des tables et configuration.
#[derive(Deserialize)]
struct Expected {
    id: String,
    #[serde(flatten)]
    config: AbstractionConfig,
}

fn expected() -> &'static Expected {
    static E: OnceLock<Expected> = OnceLock::new();
    E.get_or_init(|| {
        serde_json::from_str(include_str!("../data/abstraction.json"))
            .expect("data/abstraction.json illisible")
    })
}

impl AbstractionConfig {
    /// Configuration attendue (`data/abstraction.json`).
    pub fn expected() -> AbstractionConfig {
        expected().config.clone()
    }

    /// Identifiant attendu des tables : `"unbuilt"` tant qu'elles n'ont pas été construites, puis
    /// leur identifiant (16 hex, inscrit dans `data/abstraction.json` par la campagne).
    pub fn expected_id() -> &'static str {
        &expected().id
    }

    /// Bornes imposées par le format des tables (u8 à la turn et à la river, u16 au flop).
    pub(crate) fn validate(&self) -> io::Result<()> {
        let ok = self.flop >= 1
            && (1..=256).contains(&self.turn)
            && (1..=256).contains(&self.river)
            && self.bins >= 1
            && self.kmeans_iters >= 1;
        if ok {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("configuration d'abstraction invalide : {self:?}"),
            ))
        }
    }
}

/// Applique `f` à chaque élément sur `threads` fils (distribution dynamique) ; résultats dans
/// l'ordre des éléments.
pub(crate) fn par_map<T: Send, R: Send>(
    items: Vec<T>,
    threads: usize,
    f: impl Fn(T) -> R + Sync,
) -> Vec<R> {
    let n = items.len();
    let threads = threads.clamp(1, n.max(1));
    if threads == 1 {
        return items.into_iter().map(f).collect();
    }
    let queue = Mutex::new(items.into_iter().enumerate());
    let mut out: Vec<Option<R>> = (0..n).map(|_| None).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let next = queue.lock().expect("file de travail").next();
                        let Some((i, item)) = next else { break };
                        done.push((i, f(item)));
                    }
                    done
                })
            })
            .collect();
        for h in handles {
            for (i, r) in h.join().expect("fil de calcul") {
                out[i] = Some(r);
            }
        }
    });
    out.into_iter()
        .map(|r| r.expect("résultat manquant"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Card {
        Card::parse(s).unwrap()
    }

    #[test]
    fn expected_config() {
        let cfg = AbstractionConfig::expected();
        assert_eq!(
            (cfg.flop, cfg.turn, cfg.river, cfg.bins),
            (1024, 256, 256, 50)
        );
        assert!(cfg.kmeans_iters > 0);
        assert!(cfg.validate().is_ok());
        // `unbuilt` avant la première construction, puis l'identifiant des tables (16 hex
        // minuscules, `tables::table_id`) : inscrire le vrai identifiant ne demande aucune
        // modification de ce test.
        let id = AbstractionConfig::expected_id();
        assert!(
            id == "unbuilt" || is_table_id(id),
            "identifiant attendu {id:?}"
        );
        assert!(is_table_id("0123456789abcdef"));
        for bad in [
            "",
            "trivial",
            "0123456789ABCDEF",
            "0123456789abcde",
            "0123456789abcdefa",
        ] {
            assert!(!is_table_id(bad), "{bad:?}");
        }
    }

    /// Format des identifiants de `TableAbstraction` : 16 chiffres hexadécimaux minuscules.
    fn is_table_id(id: &str) -> bool {
        id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }

    #[test]
    fn trivial_is_single_bucket() {
        let t = TrivialAbstraction;
        assert_eq!(t.id(), "trivial");
        assert_eq!(t.n_buckets(Street::Preflop), 169);
        for s in [Street::Flop, Street::Turn, Street::River] {
            assert_eq!(t.n_buckets(s), 1);
        }
        let hole = [c("As"), c("Kd")];
        let board = [c("2c"), c("7h"), c("Qs"), c("Td"), c("3c")];
        assert_eq!(
            t.bucket(Street::Preflop, hole, &[]),
            class_index(hole[0], hole[1]) as u16
        );
        assert_eq!(t.bucket(Street::Flop, hole, &board[..3]), 0);
        assert_eq!(t.bucket(Street::Turn, hole, &board[..4]), 0);
        assert_eq!(t.bucket(Street::River, hole, &board), 0);
        // Utilisable derrière un pointeur partagé entre fils.
        let shared: std::sync::Arc<dyn Bucketer> = std::sync::Arc::new(t);
        assert_eq!(shared.n_buckets(Street::River), 1);
    }

    #[test]
    fn invalid_configs_are_refused() {
        let base = AbstractionConfig::expected();
        for cfg in [
            AbstractionConfig {
                river: 257,
                ..base.clone()
            },
            AbstractionConfig {
                turn: 0,
                ..base.clone()
            },
            AbstractionConfig {
                flop: 0,
                ..base.clone()
            },
            AbstractionConfig {
                bins: 0,
                ..base.clone()
            },
            // Sans itération, `kmeans_rows` laisserait des étiquettes à `u16::MAX`.
            AbstractionConfig {
                kmeans_iters: 0,
                ..base
            },
        ] {
            assert!(cfg.validate().is_err(), "{cfg:?}");
        }
    }
}
