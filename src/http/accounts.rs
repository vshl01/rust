use axum::{
    extract::{
        rejection::{JsonRejection, PathRejection, QueryRejection},
        Path, Query, State,
    },
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::error::ApiError;
use crate::{db::account, domain::money::format_cents};

const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 100;

#[derive(Deserialize)]
pub struct CreateAccount {
    name: String,
    currency: String,
}

#[derive(Deserialize)]
pub struct PageQuery {
    limit: Option<u32>,
    offset: Option<u32>,
}

#[derive(Serialize)]
pub struct AccountList {
    items: Vec<AccountResponse>,
    limit: u32,
    offset: u32,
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

/// `GET /accounts/{id}`
pub async fn get_one(
    State(db): State<DatabaseConnection>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<AccountResponse>, ApiError> {
    let Path(id) = id?;
    let account = account::find(&db, id)
        .await?
        .ok_or(ApiError::AccountNotFound)?;
    Ok(Json(account.into()))
}

/// `GET /accounts?limit=20&offset=0`
pub async fn list(
    State(db): State<DatabaseConnection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<AccountList>, ApiError> {
    let Query(page) = page?;
    let limit = page.limit.unwrap_or(DEFAULT_LIMIT);
    let offset = page.offset.unwrap_or(0);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(ApiError::Validation(format!(
            "limit must be 1 to {MAX_LIMIT}"
        )));
    }

    let accounts = account::list(&db, limit, offset).await?;
    Ok(Json(AccountList {
        items: accounts.into_iter().map(Into::into).collect(),
        limit,
        offset,
    }))
}
