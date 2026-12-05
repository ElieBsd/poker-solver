use crate::app::AppState;
use crate::config::AuthMode;
use crate::error::ApiError;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;

pub const LOGIN_HEADER: &str = "Tailscale-User-Login";

/// Exige l'en-tête posé par `tailscale serve` ; contrôle `ALLOWED_LOGINS` s'il est renseigné,
/// sans tenir compte de la casse (Tailscale garde celle du fournisseur d'identité).
pub async fn require_login(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if state.config.auth_mode == AuthMode::Dev {
        return Ok(next.run(req).await);
    }
    let login = req
        .headers()
        .get(LOGIN_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Connexion requise."))?;
    let allowed = &state.config.allowed_logins;
    if !allowed.is_empty() && !allowed.iter().any(|a| a.eq_ignore_ascii_case(login)) {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "Accès refusé."));
    }
    Ok(next.run(req).await)
}
