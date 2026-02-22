// error.rs — Custom error types for the Rust engine.
// Using thiserror for ergonomic error definitions.
// AppError implements IntoResponse so Axum handlers can return Result<T, AppError>
// and the framework will automatically convert errors to HTTP error responses.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Invalid block: {0}")]
    InvalidBlock(String),

    #[error("Chain validation failed: {0}")]
    ChainValidationFailed(String),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("Cryptography error: {0}")]
    CryptoError(String),

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("VM execution error: {0}")]
    VmError(String),

    #[error("Contract not found: {0}")]
    ContractNotFound(String),
}

/// Convert AppError into an HTTP response.
///
/// All errors return JSON bodies with an "error" key so clients
/// can parse them uniformly regardless of status code.
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            AppError::InvalidBlock(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::ChainValidationFailed(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::SerializationError(e) => {
                (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
            }
            AppError::CryptoError(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::VmError(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::ContractNotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),
        };

        let body = Json(json!({ "error": message }));
        (status, body).into_response()
    }
}
