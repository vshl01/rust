//! HTTP layer: routes and handlers.

mod accounts;
mod auth;
mod error;
mod health;
mod page;
mod transfers;
mod validate;

use std::sync::Arc;

use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use sea_orm::DatabaseConnection;

use error::ApiError;

pub fn router(db: DatabaseConnection, api_keys: Vec<String>) -> Router {
    let api_keys: Arc<[String]> = api_keys.into();

    // Every route in here needs an API key. Keep `route_layer` last.
    let protected = Router::new()
        .route("/accounts", get(accounts::list).post(accounts::create))
        .route("/accounts/{id}", get(accounts::get_one))
        .route("/accounts/{id}/deposit", post(accounts::deposit))
        .route("/accounts/{id}/transfers", get(transfers::list_for_account))
        .route("/transfers", post(transfers::create))
        .route("/transfers/{id}", get(transfers::get_one))
        .route_layer(middleware::from_fn_with_state(
            api_keys,
            auth::require_api_key,
        ));

    Router::new()
        .route("/health", get(health::health))
        .merge(protected)
        .fallback(|| async { ApiError::RouteNotFound })
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .with_state(db)
}
