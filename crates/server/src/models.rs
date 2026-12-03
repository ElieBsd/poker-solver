use engine::analysis::Quality;
use engine::notation::{Level, SessionCtx};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewSession {
    pub name: String,
    pub players: Vec<String>,
    pub hero_index: usize,
    pub start_stack: u32,
    pub levels: Vec<Level>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionPatch {
    pub name: Option<String>,
    pub level_index: Option<usize>,
    pub stacks: Option<Vec<u32>>,
    pub levels: Option<Vec<Level>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionListItem {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub hand_count: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecisionHeadline {
    pub best: Vec<String>,
    pub ev_loss_bb: Option<f64>,
    pub quality: Quality,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HandSummary {
    pub id: i64,
    pub seq: u32,
    pub canonical: String,
    pub is_draft: bool,
    pub headline: Option<DecisionHeadline>,
}

/// `ctx` est le contexte à passer à `parse_line` pour la prochaine main
/// (`default_button` = bouton suivant). `hands` : du plus récent au plus ancien.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionView {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub ctx: SessionCtx,
    pub stacks_estimated: Vec<bool>,
    pub hands: Vec<HandSummary>,
    pub hand_count: u32,
    pub flops_3way: u32,
}
