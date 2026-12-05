use engine::analysis::{DecisionAnalysis, NodeKind, Quality};
use engine::notation::{Diagnostic, HandRecord, Level, SessionCtx};
use engine::preflop::Seat;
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

// --- File de jobs et ouvriers (spec 1.2 § 10) ---

/// Corps de `POST /api/worker/claim` : ce que l'ouvrier sait faire. `name` doit être le nom
/// associé à son jeton dans `WORKER_TOKENS`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkerHello {
    pub name: String,
    pub ram_mb: u32,
    pub threads: u32,
    pub arch: String,
    pub solver_key: String,
    /// Types de jobs acceptés (`preflop`, `selftest`).
    pub kinds: Vec<String>,
}

/// Job revendiqué. `spec` : `SolveSpec` sérialisée pour un job `preflop`, `{}` pour un
/// `selftest`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ClaimedJob {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub key: String,
    pub kind: String,
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub spec: serde_json::Value,
}

/// Corps d'un heartbeat : progression libre (itérations, stabilité, temps restant estimé).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Heartbeat {
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub progress: serde_json::Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum JobAction {
    Continue,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HeartbeatReply {
    pub action: JobAction,
}

/// Fin d'un job : `sha256` d'une solution déjà téléversée (`preflop`) ou rapport (`selftest`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct CompleteBody {
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
    pub result: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FailBody {
    pub error: String,
}

/// Corps de `POST /api/jobs` : `{kind: "preflop", depths?}` (46 profondeurs par défaut) ou
/// `{kind: "selftest"}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct NewJobs {
    pub kind: String,
    #[serde(default)]
    pub depths: Option<Vec<f64>>,
}

/// Réponse de `PUT /api/worker/solutions/{sha256}` (201 si la ligne est nouvelle, 200 sinon).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UploadReply {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub sha256: String,
    pub created: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

/// Un job vu par la page « État ». `depth_bb` : profondeur d'un job `preflop`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct JobView {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub key: String,
    pub kind: String,
    pub priority: u32,
    pub state: JobState,
    pub attempts: u32,
    pub min_ram_mb: u32,
    pub worker: Option<String>,
    pub depth_bb: Option<f64>,
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub progress: Option<serde_json::Value>,
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub solution_id: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

/// Un ouvrier connu. `seen_ago_s` : secondes depuis sa dernière requête (horloge du serveur).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkerView {
    pub name: String,
    pub ram_mb: u32,
    pub threads: u32,
    pub arch: String,
    pub solver_key: String,
    pub last_seen: String,
    pub seen_ago_s: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum DepthState {
    Computed,
    Running,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DepthView {
    pub depth_bb: f64,
    pub state: DepthState,
}

/// `GET /api/status`. `jobs` : en cours, puis en file (ordre de revendication), puis les 20
/// derniers finis. `depths` : les 46 profondeurs de la bibliothèque pour la `solver_key` courante.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatusView {
    pub solver_key: String,
    pub workers: Vec<WorkerView>,
    pub jobs: Vec<JobView>,
    pub depths: Vec<DepthView>,
    pub last_selftest: Option<JobView>,
}

/// `GET /api/preflop/node` : un nœud de la bibliothèque à un tapis effectif donné (spec 1.2 § 9.4).
/// `freq` et `ev` : 169 lignes (classes, ordre de `engine::classes`) × une colonne par action ;
/// `reach_sb` / `reach_bb` : poids d'atteinte de chaque classe ; `depths` : profondeur lue, ou
/// les deux profondeurs interpolées ; `stability_bb` : nul si la stabilité n'a pas été mesurée.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PreflopNodeView {
    pub kind: NodeKind,
    pub actor: Seat,
    pub actions: Vec<String>,
    pub freq: Vec<Vec<f64>>,
    pub ev: Vec<Vec<f64>>,
    pub reach_sb: Vec<f64>,
    pub reach_bb: Vec<f64>,
    pub depths: Vec<f64>,
    pub interpolated: bool,
    pub stability_bb: Option<f64>,
}
