use axum::{
    extract::{rejection::JsonRejection, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::error::ApiError;
use crate::{db::account, domain::money::format_cents};

#[derive(Deserialize)]
pub struct CreateAccount {
    name: String,
    currency: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountResponse {
    id: Uuid,
    name: String,
    currency: String,
    balance: String,
    created_at: DateTime<Utc>,
}

impl From<account::Model> for AccountResponse {
    fn from(a: account::Model) -> Self {
        Self {
            id: a.id,
            name: a.name,
            currency: a.currency,
            balance: format_cents(a.balance),
            created_at: a.created_at,
        }
    }
}

/// `POST /accounts`
pub async fn create(
    State(db): State<DatabaseConnection>,
    body: Result<Json<CreateAccount>, JsonRejection>,
) -> Result<(StatusCode, Json<AccountResponse>), ApiError> {
    let Json(input) = body?;

    let name = input.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(ApiError::Validation(
            "name must be 1 to 100 characters".into(),
        ));
    }

    let currency = input.currency;
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ApiError::Validation(
            "currency must be 3 capital letters, like USD".into(),
        ));
    }

    let account = account::create(&db, name, currency).await?;
    Ok((StatusCode::CREATED, Json(account.into())))
}
