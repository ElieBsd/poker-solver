use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use server::{AppState, AuthMode, Config, SolverCache, build_app, open_db};
use std::sync::Arc;
use tower::ServiceExt;

pub struct TestApp {
    app: axum::Router,
}

pub async fn spawn(auth: AuthMode, allowed: &[&str]) -> TestApp {
    let config = Config {
        database_url: "sqlite::memory:".into(),
        bind: "127.0.0.1:0".into(),
        web_dir: "does-not-exist".into(),
        auth_mode: auth,
        allowed_logins: allowed.iter().map(|s| s.to_string()).collect(),
    };
    let db = open_db(&config.database_url).await.expect("open db");
    let state = AppState {
        db,
        config: Arc::new(config),
        solver: Arc::new(SolverCache::new()),
    };
    TestApp {
        app: build_app(state),
    }
}

#[allow(dead_code)]
impl TestApp {
    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<serde_json::Value>,
        login: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        let mut req = Request::builder().method(method).uri(path);
        if let Some(l) = login {
            req = req.header("Tailscale-User-Login", l);
        }
        let body = match body {
            Some(b) => {
                req = req.header("content-type", "application/json");
                Body::from(b.to_string())
            }
            None => Body::empty(),
        };
        let resp = self
            .app
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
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
}
