//! API key check for protected routes.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header::AUTHORIZATION, HeaderMap},
    middleware::Next,
    response::Response,
};

use super::error::ApiError;

/// Lets the request through only if it carries a known API key.
pub async fn require_api_key(
    State(api_keys): State<Arc<[String]>>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let key = find_key(request.headers()).ok_or(ApiError::Unauthorized)?;

    if !api_keys.iter().any(|known| same_key(known, key)) {
        return Err(ApiError::Unauthorized);
    }

    Ok(next.run(request).await)
}

/// Reads `Authorization: Bearer <key>`, or else `X-Api-Key: <key>`.
fn find_key(headers: &HeaderMap) -> Option<&str> {
    let bearer = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, key)| key.trim());

    bearer.or_else(|| headers.get("x-api-key")?.to_str().ok())
}

/// Checks every byte, so the response time doesn't hint how much of a key was right.
fn same_key(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |diff, (x, y)| diff | (x ^ y))
            == 0
}
