use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use server::{AppState, AuthMode, Config, build_app, open_db, prepare_solutions_dir};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use tower::ServiceExt;

pub struct TestApp {
    app: axum::Router,
    #[allow(dead_code)]
    pub state: AppState,
    /// Dossier des solutions propre au test, effacé à la fin.
    pub solutions_dir: PathBuf,
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.solutions_dir);
    }
}

/// Configuration de test : base en mémoire, dossier de solutions temporaire et vide, abstraction
/// triviale, aucun jeton d'ouvrier.
pub fn test_config(auth: AuthMode, allowed: &[&str]) -> Config {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "server-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    Config {
        database_url: "sqlite::memory:".into(),
        bind: "127.0.0.1:0".into(),
        web_dir: "does-not-exist".into(),
        auth_mode: auth,
        allowed_logins: allowed.iter().map(|s| s.to_string()).collect(),
        worker_tokens: Vec::new(),
        solutions_dir: dir,
        solver_abstraction: "trivial".into(),
        lease_s: 120.0,
        claim_wait_s: 30.0,
    }
}

#[allow(dead_code)]
pub async fn spawn(auth: AuthMode, allowed: &[&str]) -> TestApp {
    spawn_with(test_config(auth, allowed)).await
}

#[allow(dead_code)]
pub async fn spawn_with(config: Config) -> TestApp {
    let db = open_db(&config.database_url).await.expect("open db");
    spawn_on(db, config).await
}

/// Démarre l'application sur une base déjà ouverte (`AppState::start` : bibliothèque chargée,
/// ré-analyse de fond lancée).
#[allow(dead_code)]
pub async fn spawn_on(db: sqlx::SqlitePool, config: Config) -> TestApp {
    prepare_solutions_dir(&config.solutions_dir).expect("dossier des solutions");
    let solutions_dir = config.solutions_dir.clone();
    let state = AppState::start(db, config).await;
    TestApp {
        app: build_app(state.clone()),
        state,
        solutions_dir,
    }
}

#[allow(dead_code)]
impl TestApp {
    /// Attend la fin des ré-analyses demandées (5 s au plus).
    pub async fn wait_reanalysis(&self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !self.state.reanalysis.is_idle() {
            assert!(
                std::time::Instant::now() < deadline,
                "ré-analyse non terminée après 5 s"
            );
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }

    /// Téléverse une solution comme l'ouvrier `token` ; renvoie le statut.
    pub async fn upload_solution(
        &self,
        token: &str,
        solution: &engine::preflop::PreflopSolution,
    ) -> StatusCode {
        let bytes = solution.encode();
        let sha = engine::preflop::sha256_hex(&bytes);
        let (st, body) = self
            .worker_put_bytes(&format!("/api/worker/solutions/{sha}"), Some(token), bytes)
            .await;
        assert!(st.is_success(), "{st} {body}");
        st
    }

    /// Requête quelconque ; corps de réponse brut.
    pub async fn request(
        &self,
        method: Method,
        path: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> (StatusCode, Vec<u8>) {
        let mut req = Request::builder().method(method).uri(path);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let resp = self
            .app
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (status, bytes.to_vec())
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<serde_json::Value>,
        login: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        let mut headers = Vec::new();
        if let Some(l) = login {
            headers.push(("Tailscale-User-Login", l));
        }
        let body = match body {
            Some(b) => {
                headers.push(("content-type", "application/json"));
                Body::from(b.to_string())
            }
            None => Body::empty(),
        };
        let (status, bytes) = self.request(method, path, &headers, body).await;
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }

    pub async fn get(&self, path: &str, login: Option<&str>) -> (StatusCode, serde_json::Value) {
        self.call(Method::GET, path, None, login).await
    }
    pub async fn post(
        &self,
        path: &str,
        body: serde_json::Value,
        login: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        self.call(Method::POST, path, Some(body), login).await
    }
    pub async fn put(
        &self,
        path: &str,
        body: serde_json::Value,
        login: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        self.call(Method::PUT, path, Some(body), login).await
    }
    pub async fn patch(
        &self,
        path: &str,
        body: serde_json::Value,
        login: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        self.call(Method::PATCH, path, Some(body), login).await
    }
    pub async fn delete(&self, path: &str, login: Option<&str>) -> (StatusCode, serde_json::Value) {
        self.call(Method::DELETE, path, None, login).await
    }

    /// `POST` JSON d'un ouvrier (`Authorization: Bearer`, sans en-tête Tailscale).
    pub async fn worker_post(
        &self,
        path: &str,
        token: Option<&str>,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        let auth = token.map(|t| format!("Bearer {t}"));
        let mut headers = vec![("content-type", "application/json")];
        if let Some(a) = &auth {
            headers.push(("authorization", a.as_str()));
        }
        let (status, bytes) = self
            .request(Method::POST, path, &headers, Body::from(body.to_string()))
            .await;
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }

    /// `PUT` d'octets bruts par un ouvrier.
    pub async fn worker_put_bytes(
        &self,
        path: &str,
        token: Option<&str>,
        bytes: Vec<u8>,
    ) -> (StatusCode, serde_json::Value) {
        let auth = token.map(|t| format!("Bearer {t}"));
        let mut headers = vec![("content-type", "application/octet-stream")];
        if let Some(a) = &auth {
            headers.push(("authorization", a.as_str()));
        }
        let (status, bytes) = self
            .request(Method::PUT, path, &headers, Body::from(bytes))
            .await;
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }
}
