//! MCCFR à échantillonnage externe (spec § 7.2, § 7.3), plusieurs fils sur des tables partagées.
//!
//! Itération `t` (numérotée à partir de 1) : un parcours par siège, dans l'ordre 0, 1, … ; le
//! siège qui parcourt explore toutes ses actions, les autres sièges tirent une action selon
//! leur stratégie courante et le hasard tire une issue (`Game::sample_chance`), indépendamment à
//! chaque parcours. Regrets mis à jour aux nœuds du siège qui parcourt, sommes de stratégie aux
//! nœuds des autres sièges ; avec `linear`, les deux incréments sont multipliés par `t` (LCFR).
//!
//! Fils : `std::thread::scope`, le fil `i` tire avec `Rng::seeded(seed + i)` ; chaque fil prend
//! la prochaine itération d'un compteur partagé jusqu'à la fin ou au drapeau d'arrêt. Avec un
//! seul fil, le calcul est déterministe, et une reprise depuis un point de contrôle aussi ; les
//! additions y sont de simples lectures-écritures (mêmes bits que la comparaison-échange).

use super::checkpoint::{self, Header};
use super::game::{Game, MAX_SEATS, NodeType};
use super::rng::Rng;
use super::tables::{self, AtomicTables};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Réglages d'un calcul.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MccfrOptions {
    /// Nombre de fils (au moins 1).
    pub threads: usize,
    pub seed: u64,
    /// Pondération linéaire (incréments × `t`).
    pub linear: bool,
}

/// Calcul MCCFR en cours sur `game`.
pub struct Mccfr<'g, G: Game> {
    game: &'g G,
    opts: MccfrOptions,
    tables: AtomicTables,
    /// Itérations terminées.
    iteration: u64,
    /// Générateur de chaque fil.
    rngs: Vec<Rng>,
}

impl<'g, G: Game> Mccfr<'g, G> {
    pub fn new(game: &'g G, opts: MccfrOptions) -> Self {
        assert!(opts.threads >= 1, "au moins un fil");
        assert!(
            (2..=MAX_SEATS).contains(&game.num_players()),
            "2 ou 3 sièges"
        );
        let rngs = (0..opts.threads as u64)
            .map(|i| Rng::seeded(opts.seed.wrapping_add(i)))
            .collect();
        Mccfr {
            game,
            opts,
            tables: AtomicTables::new(game.layout()),
            iteration: 0,
            rngs,
        }
    }

    /// Fait `iterations` itérations de plus ; si `stop` est levé, s'arrête au plus tard à la fin
    /// des itérations en cours (`iteration()` compte alors exactement celles qui sont finies).
    pub fn run(&mut self, iterations: u64, stop: &AtomicBool) {
        let end = self.iteration.saturating_add(iterations);
        let next = AtomicU64::new(self.iteration);
        let (game, tables, linear) = (self.game, &self.tables, self.opts.linear);
        let exclusive = self.rngs.len() == 1;
        let next_ref = &next;
        std::thread::scope(|scope| {
            for rng in &mut self.rngs {
                scope.spawn(move || {
                    let mut walker = Walker {
                        game,
                        tables,
                        rng,
                        exclusive,
                        scratch: Vec::new(),
                    };
                    let root = game.root();
                    while !stop.load(Ordering::Relaxed) {
                        let done = next_ref.fetch_add(1, Ordering::Relaxed);
                        if done >= end {
                            break;
                        }
                        let t = done + 1;
                        let weight = if linear { t as f64 } else { 1.0 };
                        for seat in 0..game.num_players() {
                            walker.traverse(&root, seat, weight);
                        }
                    }
                });
            }
        });
        // Chaque itération prise sur le compteur est finie ; le compteur peut dépasser `end`.
        self.iteration = next.into_inner().min(end);
    }

    /// Itérations terminées.
    pub fn iteration(&self) -> u64 {
        self.iteration
    }

    pub fn tables(&self) -> &AtomicTables {
        &self.tables
    }

    /// Écrit itération, générateurs et tables (fichier temporaire puis renommage).
    pub fn save_checkpoint(&self, path: &Path) -> io::Result<()> {
        self.save_checkpoint_with(path, &[])
    }

    /// Comme `save_checkpoint`, avec des octets de l'appelant (état de sa boucle de calcul) rendus
    /// tels quels par `load_checkpoint_with`.
    pub fn save_checkpoint_with(&self, path: &Path, extra: &[u8]) -> io::Result<()> {
        let header = Header {
            iteration: self.iteration,
            seed: self.opts.seed,
            linear: self.opts.linear,
            fingerprint: self.game.fingerprint(),
            extra: extra.to_vec(),
            rngs: self.rngs.clone(),
        };
        checkpoint::write(path, &header, self.game.layout(), &self.tables)
    }

    /// Reprend un calcul ; le point de contrôle doit avoir été écrit pour la même disposition, la
    /// même empreinte de jeu et les mêmes options (nombre de fils, graine, pondération), sinon
    /// `InvalidData`.
    pub fn load_checkpoint(game: &'g G, opts: MccfrOptions, path: &Path) -> io::Result<Self> {
        Ok(Self::load_checkpoint_with(game, opts, path)?.0)
    }

    /// Comme `load_checkpoint`, et rend les octets de l'appelant écrits avec le point de contrôle.
    pub fn load_checkpoint_with(
        game: &'g G,
        opts: MccfrOptions,
        path: &Path,
    ) -> io::Result<(Self, Vec<u8>)> {
        let (header, tables) = checkpoint::read(path, game.layout())?;
        if header.fingerprint != game.fingerprint() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "point de contrôle écrit pour le jeu {:?}, demandé {:?}",
                    header.fingerprint,
                    game.fingerprint()
                ),
            ));
        }
        let saved = MccfrOptions {
            threads: header.rngs.len(),
            seed: header.seed,
            linear: header.linear,
        };
        if saved != opts {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("point de contrôle écrit avec {saved:?}, demandé {opts:?}"),
            ));
        }
        // Structure construite directement (pas par `new`) : une seconde paire de tables, mise à
        // zéro puis jetée, doublerait le pic de mémoire à la reprise.
        assert!(
            (2..=MAX_SEATS).contains(&game.num_players()),
            "2 ou 3 sièges"
        );
        Ok((
            Mccfr {
                game,
                opts,
                tables,
                iteration: header.iteration,
                rngs: header.rngs,
            },
            header.extra,
        ))
    }
}

/// Parcours d'un fil.
struct Walker<'a, G: Game> {
    game: &'a G,
    tables: &'a AtomicTables,
    rng: &'a mut Rng,
    /// Seul fil à écrire dans les tables.
    exclusive: bool,
    /// Pile partagée par la récursion : stratégie courante puis valeurs d'action de chaque nœud.
    scratch: Vec<f64>,
}

impl<G: Game> Walker<'_, G> {
    /// Valeur échantillonnée de `s` pour `seat`, qui parcourt ; `weight` multiplie les incréments.
    fn traverse(&mut self, s: &G::State, seat: usize, weight: f64) -> f64 {
        let g = self.game;
        match g.node_type(s) {
            NodeType::Terminal => g.payoff(s, seat),
            NodeType::Chance => {
                let child = g.sample_chance(s, self.rng);
                self.traverse(&child, seat, weight)
            }
            NodeType::Player(p) => {
                let range = g.layout().range(g.infoset(s));
                debug_assert_eq!(
                    range.len(),
                    g.num_actions(s),
                    "disposition et jeu divergent"
                );
                let k = range.len();
                let base = self.scratch.len();
                self.scratch.extend(
                    self.tables.regrets[range.clone()]
                        .iter()
                        .map(|r| tables::load(r).max(0.0)),
                );
                let total: f64 = self.scratch[base..].iter().sum();
                for x in &mut self.scratch[base..] {
                    *x = if total > 0.0 {
                        *x / total
                    } else {
                        1.0 / k as f64
                    };
                }
                let v = if p == seat {
                    let mut v = 0.0;
                    for a in 0..k {
                        let va = self.traverse(&g.next(s, a), seat, weight);
                        v += self.scratch[base + a] * va;
                        self.scratch.push(va);
                    }
                    for (a, cell) in self.tables.regrets[range].iter().enumerate() {
                        tables::add(
                            cell,
                            weight * (self.scratch[base + k + a] - v),
                            self.exclusive,
                        );
                    }
                    v
                } else {
                    for (a, cell) in self.tables.strategy_sum[range].iter().enumerate() {
                        tables::add_sum(cell, weight * self.scratch[base + a], self.exclusive);
                    }
                    let a = self.rng.pick(&self.scratch[base..base + k]);
                    self.scratch.truncate(base);
                    self.traverse(&g.next(s, a), seat, weight)
                };
                self.scratch.truncate(base);
                v
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfr::{deviation_gains, expected_values, exploitability};
    use crate::games::{Kuhn, Leduc};
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    fn opts(threads: usize, seed: u64) -> MccfrOptions {
        MccfrOptions {
            threads,
            seed,
            linear: true,
        }
    }

    /// Bits des deux tables.
    fn bits(t: &AtomicTables) -> (Vec<u32>, Vec<u64>) {
        (
            t.regrets
                .iter()
                .map(|x| x.load(Ordering::Relaxed))
                .collect(),
            t.strategy_sum
                .iter()
                .map(|x| x.load(Ordering::Relaxed))
                .collect(),
        )
    }

    fn solve<G: Game>(g: &G, o: MccfrOptions, iterations: u64) -> Mccfr<'_, G> {
        let mut m = Mccfr::new(g, o);
        m.run(iterations, &AtomicBool::new(false));
        assert_eq!(m.iteration(), iterations);
        m
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn kuhn2_mccfr() {
        let g = Kuhn::new(2);
        let start = Instant::now();
        let m = solve(&g, opts(1, 20261205), 1_000_000);
        let s = m.tables().average(g.layout());
        let u = expected_values(&g, &s);
        let e = exploitability(&g, &s);
        eprintln!(
            "kuhn2_mccfr : u₁ = {:.7}, exploitabilité {e:.3e}, {:?}",
            u[0],
            start.elapsed()
        );
        assert!((u[0] + 1.0 / 18.0).abs() <= 1e-3, "u₁ = {}", u[0]);
        assert!(e < 5e-3, "exploitabilité {e}");
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn kuhn3_mccfr() {
        let g = Kuhn::new(3);
        let start = Instant::now();
        let m = solve(&g, opts(1, 20261205), 1_000_000);
        let s = m.tables().average(g.layout());
        let u = expected_values(&g, &s);
        let gains = deviation_gains(&g, &s);
        eprintln!(
            "kuhn3_mccfr : u = {u:?}, gains {gains:?}, {:?}",
            start.elapsed()
        );
        assert!((u[1] + 1.0 / 48.0).abs() <= 2e-3, "u₂ = {}", u[1]);
        assert!(
            gains.iter().all(|&d| d < 1e-2),
            "gains de déviation {gains:?}"
        );
    }

    #[test]
    fn deterministic_single_thread() {
        let g = Leduc;
        let a = solve(&g, opts(1, 7), 5_000);
        let b = solve(&g, opts(1, 7), 5_000);
        assert_eq!(bits(a.tables()), bits(b.tables()));
        // Une autre graine donne d'autres tables.
        let c = solve(&g, opts(1, 8), 5_000);
        assert_ne!(bits(a.tables()), bits(c.tables()));
    }

    #[test]
    fn checkpoint_resume_is_bit_identical() {
        let g = Leduc;
        let dir = std::env::temp_dir().join(format!("mccfr-ck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("leduc.ck");
        let stop = AtomicBool::new(false);

        let straight = solve(&g, opts(1, 11), 20_000);

        let mut first = Mccfr::new(&g, opts(1, 11));
        first.run(10_000, &stop);
        first.save_checkpoint_with(&path, b"etat").unwrap();
        assert!(
            !dir.join("leduc.ck.tmp").exists(),
            "fichier temporaire restant"
        );
        drop(first);
        let (mut resumed, extra) = Mccfr::load_checkpoint_with(&g, opts(1, 11), &path).unwrap();
        assert_eq!(extra, b"etat");
        assert_eq!(resumed.iteration(), 10_000);
        resumed.run(10_000, &stop);
        assert_eq!(resumed.iteration(), 20_000);
        assert_eq!(bits(resumed.tables()), bits(straight.tables()));

        // Options différentes de celles du point de contrôle : refusé.
        for o in [
            opts(2, 11),
            opts(1, 12),
            MccfrOptions {
                linear: false,
                ..opts(1, 11)
            },
        ] {
            let err = Mccfr::load_checkpoint(&g, o, &path)
                .err()
                .expect("refus attendu");
            assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        }
        // Autre jeu (autre disposition) : refusé.
        let k = Kuhn::new(2);
        let err = Mccfr::load_checkpoint(&k, opts(1, 11), &path)
            .err()
            .expect("refus attendu");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        // Fichier tronqué : refusé.
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        let err = Mccfr::load_checkpoint(&g, opts(1, 11), &path)
            .err()
            .expect("refus attendu");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "release")]
    fn multithread_converges() {
        let g = Kuhn::new(2);
        let start = Instant::now();
        let m = solve(&g, opts(4, 20261205), 1_000_000);
        let e = exploitability(&g, &m.tables().average(g.layout()));
        eprintln!(
            "multithread_converges : exploitabilité {e:.3e}, {:?}",
            start.elapsed()
        );
        assert!(e < 1e-2, "exploitabilité {e}");
    }

    #[test]
    fn stop_flag() {
        let g = Leduc;
        // Drapeau déjà levé : aucune itération.
        let mut m = Mccfr::new(&g, opts(2, 3));
        m.run(1_000, &AtomicBool::new(true));
        assert_eq!(m.iteration(), 0);
        assert!(bits(m.tables()).0.iter().all(|&x| x == 0));

        // Drapeau levé en cours de route : `run` rend la main avant la fin, et les tables sont
        // exactement celles d'un calcul de `iteration()` itérations.
        let stop = AtomicBool::new(false);
        let mut m = Mccfr::new(&g, opts(1, 3));
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                stop.store(true, Ordering::Relaxed);
            });
            m.run(u64::MAX / 2, &stop);
        });
        let done = m.iteration();
        assert!(done > 0 && done < u64::MAX / 2, "{done}");
        let again = solve(&g, opts(1, 3), done);
        assert_eq!(bits(m.tables()), bits(again.tables()));
    }
}
