//! Turns every error into the same JSON shape:
//! `{"error": {"code": "...", "message": "..."}}`

use axum::{
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use sea_orm::DbErr;
use serde_json::json;
use thiserror::Error;

use crate::domain::error::LedgerError;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("{0}")]
    Validation(String),
    #[error("API key is missing or invalid")]
    Unauthorized,
    #[error("no such route")]
    RouteNotFound,
    #[error("method not allowed on this route")]
    MethodNotAllowed,
    #[error(transparent)]
    Ledger(#[from] LedgerError),
}

impl ApiError {
    fn status_and_code(&self) -> (StatusCode, &'static str) {
        use LedgerError as L;

        match self {
            Self::Validation(_) => (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            Self::RouteNotFound => (StatusCode::NOT_FOUND, "ROUTE_NOT_FOUND"),
            Self::MethodNotAllowed => (StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED"),
            Self::Ledger(err) => match err {
                L::AccountNotFound => (StatusCode::NOT_FOUND, "ACCOUNT_NOT_FOUND"),
                L::TransferNotFound => (StatusCode::NOT_FOUND, "TRANSFER_NOT_FOUND"),
                L::SameAccount => (StatusCode::BAD_REQUEST, "SAME_ACCOUNT"),
                L::SystemAccount => (StatusCode::BAD_REQUEST, "SYSTEM_ACCOUNT"),
                L::CurrencyMismatch => (StatusCode::BAD_REQUEST, "CURRENCY_MISMATCH"),
                L::BalanceTooLarge => (StatusCode::BAD_REQUEST, "BALANCE_TOO_LARGE"),
                L::InsufficientFunds => (StatusCode::CONFLICT, "INSUFFICIENT_FUNDS"),
                L::IdempotencyConflict => (StatusCode::CONFLICT, "IDEMPOTENCY_CONFLICT"),
                L::Database(_) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR"),
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // The client only sees "something went wrong". The details go to the log.
        if let Self::Ledger(LedgerError::Database(err)) = &self {
            eprintln!("database error: {err}");
        }

        let (status, code) = self.status_and_code();
        let body = json!({ "error": { "code": code, "message": self.to_string() } });
        (status, Json(body)).into_response()
    }
}

impl From<DbErr> for ApiError {
    fn from(err: DbErr) -> Self {
        Self::Ledger(err.into())
    }
}

// What axum gives us when the body, path or query can't be read.

impl From<JsonRejection> for ApiError {
    fn from(err: JsonRejection) -> Self {
        Self::Validation(err.body_text())
    }
}

impl From<PathRejection> for ApiError {
    fn from(err: PathRejection) -> Self {
        Self::Validation(err.body_text())
    }
}

impl From<QueryRejection> for ApiError {
    fn from(err: QueryRejection) -> Self {
        Self::Validation(err.body_text())
    }
}
