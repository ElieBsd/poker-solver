use engine::analysis::{DecisionAnalysis, Quality};
use engine::notation::{Diagnostic, HandRecord, Level, SessionCtx};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NewSession {
    pub name: String,
    pub players: Vec<String>,
    pub hero_index: usize,
    pub start_stack: u32,
    pub levels: Vec<Level>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct SessionPatch {
    pub name: Option<String>,
    pub level_index: Option<usize>,
    pub stacks: Option<Vec<u32>>,
    pub levels: Option<Vec<Level>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionListItem {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub hand_count: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DecisionHeadline {
    pub best: Vec<String>,
    pub ev_loss_bb: Option<f64>,
    pub quality: Quality,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HandSummary {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub seq: u32,
    pub canonical: String,
    pub is_draft: bool,
    pub headline: Option<DecisionHeadline>,
}

/// `ctx` est le contexte à passer à `parse_line` pour la prochaine main
/// (`default_button` = bouton suivant). `hands` : du plus récent au plus ancien. `ended` : raison
/// pour laquelle aucune nouvelle main (hors brouillon) n'est acceptée (héros éliminé, un seul
/// joueur restant), sinon nul.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionView {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub ctx: SessionCtx,
    pub stacks_estimated: Vec<bool>,
    pub hands: Vec<HandSummary>,
    pub hand_count: u32,
    pub flops_3way: u32,
    pub ended: Option<String>,
}

/// Corps de `POST /api/sessions/{id}/hands` et `PUT /api/hands/{id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HandInput {
    pub line: String,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
    pub draft: bool,
}

/// Une main et ses décisions. `ctx` : contexte de la main (`ctx_json`), celui avec lequel elle se
/// relit et se modifie. `prev_id` / `next_id` : mains voisines dans la session, par `seq`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HandView {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub session_id: i64,
    pub seq: u32,
    pub created_at: String,
    pub notation: String,
    pub canonical: String,
    pub ctx: SessionCtx,
    pub is_draft: bool,
    pub record: Option<HandRecord>,
    pub decisions: Vec<DecisionAnalysis>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub prev_id: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub next_id: Option<i64>,
}

/// Corps du 422 d'une ligne non enregistrable (hors brouillon).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InvalidLine {
    pub diagnostics: Vec<Diagnostic>,
}

/// `GET /api/export` : tout le contenu de la base, sources de vérité comprises (`notation`,
/// `ctx` de chaque main).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Export {
    pub engine_version: String,
    pub sessions: Vec<ExportSession>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ExportSession {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub ctx: SessionCtx,
    pub stacks_estimated: Vec<bool>,
    /// Par `seq` croissant.
    pub hands: Vec<ExportHand>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ExportHand {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub seq: u32,
    pub created_at: String,
    pub notation: String,
    pub canonical: String,
    pub ctx: SessionCtx,
    pub is_draft: bool,
    pub record: Option<HandRecord>,
    pub engine_version: String,
    pub decisions: Vec<DecisionAnalysis>,
}
