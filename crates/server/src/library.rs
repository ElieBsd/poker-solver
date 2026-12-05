//! Bibliothèque préflop en mémoire (spec 1.2 § 8.3) : pour la `solver_key` courante, la dernière
//! solution lisible de chaque profondeur. Chargée au démarrage (`load_all`), complétée à chaque
//! solution acceptée (`LibraryState::offer`) ; l'analyse et `GET /api/preflop/node` lisent un
//! instantané `Arc<Library>` remplacé d'un bloc.

use engine::preflop::{Library, PreflopSolution, sha256_hex};
use sqlx::Row;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

/// Solution chargée et id de sa ligne `solutions` (ordre de réception).
pub type Loaded = (i64, Arc<PreflopSolution>);

/// Clé de profondeur, comme celle de `Library` (centièmes de bb).
fn depth_key(depth_bb: f64) -> i64 {
    (depth_bb * 100.0).round() as i64
}

pub struct LibraryState {
    current: RwLock<Arc<Library>>,
    /// Profondeur → solution retenue (la plus récente lisible) ; source de `current`.
    by_depth: Mutex<BTreeMap<i64, Loaded>>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryState {
    /// Bibliothèque vide.
    pub fn new() -> Self {
        LibraryState {
            current: RwLock::new(Arc::new(Library::new(Vec::new()))),
            by_depth: Mutex::new(BTreeMap::new()),
        }
    }

    /// Instantané courant (ne change plus une fois obtenu).
    pub fn get(&self) -> Arc<Library> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn publish(&self, by_depth: &BTreeMap<i64, Loaded>) {
        let lib = Library::new(by_depth.values().map(|(_, s)| s.clone()).collect());
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(lib);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<i64, Loaded>> {
        self.by_depth.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remplace tout (au démarrage).
    pub fn replace(&self, loaded: Vec<Loaded>) {
        let mut by_depth = self.lock();
        by_depth.clear();
        for (id, s) in loaded {
            offer_in(&mut by_depth, id, s);
        }
        self.publish(&by_depth);
    }

    /// Ajoute un dossier relu (après réécriture d'un fichier perdu) sans rien retirer : une
    /// solution acceptée par `offer` entre la lecture du dossier et cet appel reste retenue
    /// (la plus récente de chaque profondeur gagne, comme dans `offer`).
    pub fn merge(&self, loaded: Vec<Loaded>) {
        let mut by_depth = self.lock();
        for (id, s) in loaded {
            offer_in(&mut by_depth, id, s);
        }
        self.publish(&by_depth);
    }

    /// Solution validée qui vient d'être acceptée (ligne `id`) : retenue si sa profondeur n'a pas
    /// de solution plus récente (id plus grand). Renvoie `true` si la bibliothèque a changé.
    pub fn offer(&self, id: i64, solution: Arc<PreflopSolution>) -> bool {
        let mut by_depth = self.lock();
        let changed = offer_in(&mut by_depth, id, solution);
        if changed {
            self.publish(&by_depth);
        }
        changed
    }

    /// Taille estimée en mémoire des solutions retenues (octets ; tableaux, chaînes, structures).
    pub fn approx_bytes(&self) -> usize {
        self.lock().values().map(|(_, s)| solution_bytes(s)).sum()
    }
}

fn offer_in(by_depth: &mut BTreeMap<i64, Loaded>, id: i64, s: Arc<PreflopSolution>) -> bool {
    let k = depth_key(s.header.depth_bb);
    if by_depth.get(&k).is_some_and(|(old, _)| *old >= id) {
        return false;
    }
    by_depth.insert(k, (id, s));
    true
}

/// Estimation de la mémoire d'une solution décodée.
pub fn solution_bytes(s: &PreflopSolution) -> usize {
    use std::mem::size_of;
    let h = &s.header;
    let header = size_of::<PreflopSolution>()
        + h.solver_key.len()
        + h.worker.len()
        + h.abstraction_id.len()
        + 1024; // configuration d'arbre (quelques vecteurs courts)
    let nodes: usize = s
        .nodes
        .iter()
        .map(|n| {
            size_of::<engine::preflop::NodeEval>()
                + n.path.len()
                + n.actions
                    .iter()
                    .map(|a| size_of::<String>() + a.len())
                    .sum::<usize>()
                + 4 * (n.freq.len() + n.ev.len() + n.reach[0].len() + n.reach[1].len())
        })
        .sum();
    header + nodes
}

/// Lit, vérifie et décode un fichier de solution : SHA-256 du nom, format, sens de l'en-tête,
/// `solver_key` et profondeur de la ligne.
fn read_one(
    dir: &Path,
    path: &str,
    sha256: &str,
    solver_key: &str,
    depth_bb: f64,
) -> Result<PreflopSolution, String> {
    let bytes = std::fs::read(dir.join(path)).map_err(|e| format!("lecture : {e}"))?;
    if sha256_hex(&bytes) != sha256 {
        return Err("SHA-256 différent de celui du manifeste".into());
    }
    let s = PreflopSolution::decode(&bytes).map_err(|e| e.to_string())?;
    s.validate().map_err(|e| e.to_string())?;
    if s.header.solver_key != solver_key {
        return Err(format!("solver_key {} dans l'en-tête", s.header.solver_key));
    }
    if depth_key(s.header.depth_bb) != depth_key(depth_bb) {
        return Err(format!("profondeur {} dans l'en-tête", s.header.depth_bb));
    }
    Ok(s)
}

/// Solutions à charger pour `solver_key` : par profondeur, la plus récente (`created_at`, puis
/// id) dont le fichier se lit et se valide ; un fichier manquant ou invalide est signalé sur la
/// sortie d'erreur et la solution précédente de la même profondeur est essayée. Ne fait jamais
/// échouer le démarrage (base illisible : bibliothèque vide, signalée).
pub async fn load_all(db: &sqlx::SqlitePool, dir: &Path, solver_key: &str) -> Vec<Loaded> {
    let rows = sqlx::query(
        "SELECT id, sha256, depth_bb, path FROM solutions \
         WHERE solver_key = ? AND kind = 'preflop' ORDER BY created_at, id",
    )
    .bind(solver_key)
    .fetch_all(db)
    .await;
    let rows: Vec<(i64, String, f64, String)> = match rows {
        Ok(rows) => rows
            .iter()
            .map(|r| {
                (
                    r.get("id"),
                    r.get("sha256"),
                    r.get("depth_bb"),
                    r.get("path"),
                )
            })
            .collect(),
        Err(e) => {
            eprintln!("bibliothèque préflop : manifeste illisible ({e}), bibliothèque vide");
            return Vec::new();
        }
    };
    let (dir, key) = (dir.to_path_buf(), solver_key.to_string());
    let loaded = tokio::task::spawn_blocking(move || {
        let mut by_depth: BTreeMap<i64, Vec<(i64, String, f64, String)>> = BTreeMap::new();
        for row in rows {
            by_depth.entry(depth_key(row.2)).or_default().push(row);
        }
        let mut out = Vec::new();
        for candidates in by_depth.into_values() {
            // De la plus récente à la plus ancienne : la première lisible gagne.
            for (id, sha, depth, path) in candidates.into_iter().rev() {
                match read_one(&dir, &path, &sha, &key, depth) {
                    Ok(s) => {
                        out.push((id, Arc::new(s)));
                        break;
                    }
                    Err(e) => eprintln!(
                        "bibliothèque préflop : solution {id} ({depth} bb, {path}) ignorée : {e}"
                    ),
                }
            }
        }
        out
    })
    .await;
    match loaded {
        Ok(v) => v,
        Err(e) => {
            eprintln!("bibliothèque préflop : chargement interrompu ({e}), bibliothèque vide");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::preflop::TreeConfig;

    fn marked(depth: f64, mark: f32) -> Arc<PreflopSolution> {
        let mut s = PreflopSolution::uniform(depth, &TreeConfig::v1(), "trivial");
        s.nodes[0].ev[0] = mark;
        Arc::new(s)
    }

    /// Deux téléversements simultanés de la même profondeur : la ligne la plus récente gagne,
    /// quel que soit l'ordre d'arrivée dans la bibliothèque.
    #[test]
    fn newest_row_wins_whatever_the_order() {
        let lib = LibraryState::new();
        assert!(lib.offer(7, marked(20.0, 2.0)));
        assert!(!lib.offer(5, marked(20.0, 1.0)));
        assert_eq!(lib.get().node(20.0, "").unwrap().ev[0], 2.0);
        assert!(lib.offer(9, marked(13.0, 3.0)));
        assert_eq!(lib.get().depths(), vec![13.0, 20.0]);
        lib.replace(vec![(1, marked(30.0, 4.0)), (2, marked(30.0, 5.0))]);
        assert_eq!(lib.get().depths(), vec![30.0]);
        assert_eq!(lib.get().node(30.0, "").unwrap().ev[0], 5.0);
        assert!(lib.approx_bytes() > 169 * 4);
    }

    /// Relecture du dossier après un fichier perdu, concurrente d'un nouveau téléversement : la
    /// solution offerte entre la lecture et la fusion reste (elle était perdue avec `replace`).
    #[test]
    fn merge_keeps_a_concurrent_offer() {
        let lib = LibraryState::new();
        lib.replace(vec![(1, marked(20.0, 1.0))]);
        // Dossier relu ici (lignes 1 et 2) ; pendant ce temps, la ligne 3 est acceptée.
        let reread = vec![(1, marked(20.0, 1.0)), (2, marked(13.0, 2.0))];
        assert!(lib.offer(3, marked(20.0, 3.0)));
        lib.merge(reread);
        assert_eq!(lib.get().depths(), vec![13.0, 20.0]);
        assert_eq!(lib.get().node(20.0, "").unwrap().ev[0], 3.0);
        assert_eq!(lib.get().node(13.0, "").unwrap().ev[0], 2.0);
    }
}
