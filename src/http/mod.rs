//! HTTP layer: routes and handlers.

mod accounts;
mod auth;
mod error;
mod health;

use std::sync::Arc;

use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use sea_orm::DatabaseConnection;

pub fn router(db: DatabaseConnection, api_keys: Vec<String>) -> Router {
    let api_keys: Arc<[String]> = api_keys.into();

    // Every route in here needs an API key.
    let protected = Router::new()
        .route("/accounts", get(accounts::list).post(accounts::create))
        .route("/accounts/{id}", get(accounts::get_one))
        .route("/accounts/{id}/deposit", post(accounts::deposit))
        .route_layer(middleware::from_fn_with_state(
            api_keys,
            auth::require_api_key,
        ));

    Router::new()
        .route("/health", get(health::health))
        .merge(protected)
        .with_state(db)
}
