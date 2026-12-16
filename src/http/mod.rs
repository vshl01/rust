//! HTTP layer: routes and handlers.

mod accounts;
mod error;
mod health;

use axum::{
    routing::{get, post},
    Router,
};
use sea_orm::DatabaseConnection;

pub fn router(db: DatabaseConnection) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .route("/accounts", post(accounts::create))
        .with_state(db)
}
