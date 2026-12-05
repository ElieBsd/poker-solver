//! Client HTTP bloquant des routes `/api/worker/…` (spec 1.2 § 10.3), jeton porteur.
//!
//! Les corps sont les types de `server::models` (`WorkerHello`, `ClaimedJob`, `Heartbeat`,
//! `HeartbeatReply`, `CompleteBody`, `FailBody`, `UploadReply`), recopiés ici avec les seuls
//! champs utiles : l'ouvrier ne dépend pas du serveur (axum, sqlx). Les tests d'intégration les
//! confrontent au vrai serveur.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::time::Duration;

/// Plafond de la revendication : elle attend jusqu'à `CLAIM_WAIT_S` (30 s) côté serveur.
const CLAIM_TIMEOUT: Duration = Duration::from_secs(120);
/// Plafond des autres requêtes (heartbeat, téléversement d'une solution de moins de 1 Mo, fin) :
/// un serveur muet est vite remarqué, Ctrl+C et la fin du calcul aussi.
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, Serialize)]
pub struct WorkerHello {
    pub name: String,
    pub ram_mb: u32,
    pub threads: u32,
    pub arch: String,
    pub solver_key: String,
    pub kinds: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ClaimedJob {
    pub id: i64,
    pub key: String,
    pub kind: String,
    pub spec: Value,
}

#[derive(Deserialize)]
struct HeartbeatReply {
    action: String,
}

/// Réponse de `PUT /api/worker/solutions/{sha256}`.
#[derive(Clone, Debug, Deserialize)]
pub struct UploadReply {
    pub id: i64,
    pub created: bool,
}

#[derive(Debug)]
pub enum HttpError {
    /// Serveur injoignable, délai dépassé, réponse illisible.
    Transport(String),
    /// Réponse d'erreur du serveur : statut et message (`{"error": …}`).
    Status(u16, String),
}

impl HttpError {
    pub fn status(&self) -> Option<u16> {
        match self {
            HttpError::Status(s, _) => Some(*s),
            HttpError::Transport(_) => None,
        }
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::Transport(e) => write!(f, "serveur injoignable ({e})"),
            HttpError::Status(s, m) => write!(f, "réponse {s} du serveur : {m}"),
        }
    }
}

pub struct Client {
    base: String,
    auth: String,
    agent: ureq::Agent,
}

type Resp = ureq::http::Response<ureq::Body>;

impl Client {
    /// `server` : `https://…` (tailnet) ou `http://127.0.0.1:…` (local).
    pub fn new(server: &str, token: &str) -> Client {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        Client {
            base: server.trim_end_matches('/').to_string(),
            auth: format!("Bearer {token}"),
            agent,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/worker{path}", self.base)
    }

    /// Statut 2xx : la réponse ; sinon `HttpError::Status` avec le message du serveur.
    fn check(r: Result<Resp, ureq::Error>) -> Result<Resp, HttpError> {
        let mut resp = r.map_err(|e| HttpError::Transport(e.to_string()))?;
        let status = resp.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(resp);
        }
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        let message = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_string))
            .unwrap_or(body);
        Err(HttpError::Status(status, message))
    }

    fn post(&self, path: &str, body: &impl Serialize) -> Result<Resp, HttpError> {
        self.post_within(path, body, TIMEOUT)
    }

    fn post_within(
        &self,
        path: &str,
        body: &impl Serialize,
        timeout: Duration,
    ) -> Result<Resp, HttpError> {
        Self::check(
            self.agent
                .post(self.url(path))
                .config()
                .timeout_global(Some(timeout))
                .build()
                .header("Authorization", &self.auth)
                .send_json(body),
        )
    }

    fn json<T: for<'de> Deserialize<'de>>(mut resp: Resp) -> Result<T, HttpError> {
        resp.body_mut()
            .read_json()
            .map_err(|e| HttpError::Transport(format!("réponse illisible : {e}")))
    }

    /// Revendication (long-polling côté serveur) : `None` si aucun job (204).
    pub fn claim(&self, hello: &WorkerHello) -> Result<Option<ClaimedJob>, HttpError> {
        let resp = self.post_within("/claim", hello, CLAIM_TIMEOUT)?;
        if resp.status().as_u16() == 204 {
            return Ok(None);
        }
        Self::json(resp).map(Some)
    }

    /// Heartbeat : `true` pour continuer, `false` si le serveur demande l'arrêt (`cancel`).
    pub fn heartbeat(&self, id: i64, progress: &Value) -> Result<bool, HttpError> {
        let body = serde_json::json!({ "progress": progress });
        let reply: HeartbeatReply =
            Self::json(self.post(&format!("/jobs/{id}/heartbeat"), &body)?)?;
        Ok(reply.action != "cancel")
    }

    pub fn upload(&self, sha256: &str, bytes: &[u8]) -> Result<UploadReply, HttpError> {
        let resp = Self::check(
            self.agent
                .put(self.url(&format!("/solutions/{sha256}")))
                .header("Authorization", &self.auth)
                .content_type("application/octet-stream")
                .send(bytes),
        )?;
        Self::json(resp)
    }

    /// Fin d'un job `preflop` (`sha256`) ou `selftest` (`result`).
    pub fn complete(
        &self,
        id: i64,
        sha256: Option<&str>,
        result: Option<&Value>,
    ) -> Result<(), HttpError> {
        let body = serde_json::json!({ "sha256": sha256, "result": result });
        self.post(&format!("/jobs/{id}/complete"), &body).map(drop)
    }

    pub fn fail(&self, id: i64, error: &str) -> Result<(), HttpError> {
        let body = serde_json::json!({ "error": error });
        self.post(&format!("/jobs/{id}/fail"), &body).map(drop)
    }

    pub fn release(&self, id: i64) -> Result<(), HttpError> {
        Self::check(
            self.agent
                .post(self.url(&format!("/jobs/{id}/release")))
                .header("Authorization", &self.auth)
                .send_empty(),
        )
        .map(drop)
    }
}
