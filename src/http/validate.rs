//! Checks on what the client sent. Each one returns the clean value or a `400`.

use super::error::ApiError;
use crate::domain::money::parse_cents;

pub fn name(text: &str) -> Result<String, ApiError> {
    short_text("name", text.trim(), 100)
}

pub fn idempotency_key(text: &str) -> Result<String, ApiError> {
    short_text("idempotencyKey", text, 255)
}

pub fn currency(text: &str) -> Result<String, ApiError> {
    if text.len() != 3 || !text.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ApiError::Validation(
            "currency must be 3 capital letters, like USD".into(),
        ));
    }
    Ok(text.to_string())
}

/// "10.50" -> 1050 cents
pub fn amount(text: &str) -> Result<i64, ApiError> {
    parse_cents(text).ok_or_else(|| {
        ApiError::Validation("amount must be above 0 with at most 2 decimals, like 10.50".into())
    })
}

fn short_text(field: &str, text: &str, max: usize) -> Result<String, ApiError> {
    let length = text.chars().count();
    if length == 0 || length > max || text.chars().any(char::is_control) {
        return Err(ApiError::Validation(format!(
            "{field} must be 1 to {max} normal characters"
        )));
    }
    Ok(text.to_string())
}
