pub mod export;
pub mod hands;
pub mod jobs;
pub mod preflop;
pub mod pushfold;
pub mod sessions;
pub mod status;
pub mod worker;

use crate::error::ApiError;
use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, FromRequestParts, Path, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Comme `Json`, mais un corps invalide donne un 422 `{"error": …}`.
pub struct ApiJson<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(v)) => Ok(ApiJson(v)),
            Err(e) => Err(json_rejection(e)),
        }
    }
}

fn json_rejection(e: JsonRejection) -> ApiError {
    let status = match e {
        JsonRejection::MissingJsonContentType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    ApiError::new(status, "Corps JSON invalide.")
}

/// Comme `Path`, mais un identifiant invalide donne un 400 `{"error": …}`.
pub struct ApiPath<T>(pub T);

impl<T: DeserializeOwned + Send, S: Send + Sync> FromRequestParts<S> for ApiPath<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(v)) => Ok(ApiPath(v)),
            Err(_) => Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "Identifiant invalide.",
            )),
        }
    }
}

pub(crate) fn invalid(message: &str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, message)
}

pub(crate) fn internal(e: impl std::fmt::Display) -> ApiError {
    eprintln!("erreur interne : {e}");
    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne.")
}

pub(crate) fn to_json<T: Serialize>(v: &T) -> Result<String, ApiError> {
    serde_json::to_string(v).map_err(internal)
}

pub(crate) fn from_json<T: DeserializeOwned>(s: &str) -> Result<T, ApiError> {
    serde_json::from_str(s).map_err(internal)
}

/// Nom serde d'une variante d'énumération (`"SbOpen"`, `"ApproxModel"`, `"Preflop"`).
pub(crate) fn enum_name<T: Serialize>(v: &T) -> Result<String, ApiError> {
    match serde_json::to_value(v).map_err(internal)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(internal(format!("variante non textuelle : {other}"))),
    }
}

pub(crate) fn enum_from_name<T: DeserializeOwned>(s: &str) -> Result<T, ApiError> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).map_err(internal)
}
