//! `GET /api/preflop/node?stack_bb=&sb_post=&path=` : nœud de la bibliothèque préflop (grille de
//! l'écran de résultat) ; `POST /api/reanalyze` : ré-analyse de toutes les mains (page « État »).

use super::invalid;
use crate::app::AppState;
use crate::error::ApiError;
use crate::models::PreflopNodeView;
use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use engine::analysis::{TREE_MAX_BB, TREE_MIN_BB};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct NodeQuery {
    pub stack_bb: f64,
    /// Accepté pour la symétrie avec `/api/pushfold` ; les arbres sont calculés à 0,5 bb.
    #[serde(default = "default_sb_post")]
    pub sb_post: f64,
    /// Chemin du nœud (`tree_path` d'une décision) ; vide : racine.
    #[serde(default)]
    pub path: String,
}

fn default_sb_post() -> f64 {
    0.5
}

/// Lecture comme l'analyse (spec § 9.2) : tapis effectif ramené dans [5, 150] bb, puis
/// `Library::node` (lecture directe ou interpolation). 404 JSON si le nœud n'est pas dans la
/// bibliothèque ; 422 si les paramètres sont illisibles.
pub async fn node(
    State(state): State<AppState>,
    query: Result<Query<NodeQuery>, QueryRejection>,
) -> Result<Json<PreflopNodeView>, ApiError> {
    let bad = || {
        invalid(
            "Paramètres invalides : stack_bb (nombre positif, requis), sb_post (nombre positif, \
             0,5 par défaut) et path (chemin du nœud, vide pour la racine).",
        )
    };
    let Query(q) = query.map_err(|_| bad())?;
    let positive = |x: f64| x.is_finite() && x > 0.0;
    if !positive(q.stack_bb) || !positive(q.sb_post) {
        return Err(bad());
    }
    let depth = q.stack_bb.clamp(TREE_MIN_BB, TREE_MAX_BB);
    let n =
        state.library.get().node(depth, &q.path).ok_or_else(|| {
            ApiError::new(StatusCode::NOT_FOUND, "Nœud absent de la bibliothèque.")
        })?;
    let k = n.actions.len();
    let rows = |v: &[f64]| -> Vec<Vec<f64>> { v.chunks(k.max(1)).map(<[f64]>::to_vec).collect() };
    let [reach_sb, reach_bb] = n.reach;
    Ok(Json(PreflopNodeView {
        kind: n.kind,
        actor: n.actor,
        freq: rows(&n.freq),
        ev: rows(&n.ev),
        actions: n.actions,
        reach_sb,
        reach_bb,
        depths: std::iter::once(n.depths.0).chain(n.depths.1).collect(),
        interpolated: n.interpolated,
        stability_bb: n.stability_bb.is_finite().then_some(n.stability_bb),
    }))
}

/// `POST /api/reanalyze` : passage demandé (regroupé avec un passage en attente) ; 202.
pub async fn reanalyze(State(state): State<AppState>) -> StatusCode {
    state.reanalysis.request();
    StatusCode::ACCEPTED
}
