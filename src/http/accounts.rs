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

use super::{
    error::ApiError,
    page::{Page, PageQuery},
    validate,
};
use crate::{
    db::{account, transfer},
    domain::money::format_cents,
};

#[derive(Deserialize)]
pub struct CreateAccount {
    name: String,
    currency: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deposit {
    amount: String,
    idempotency_key: Option<String>,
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
    let name = validate::name(&input.name)?;
    let currency = validate::currency(&input.currency)?;

    let account = account::create(&db, name, currency).await?;
    Ok((StatusCode::CREATED, Json(account.into())))
}

/// `GET /accounts/{id}`
pub async fn get_one(
    State(db): State<DatabaseConnection>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<AccountResponse>, ApiError> {
    let Path(id) = id?;
    let account = account::get(&db, id).await?;
    Ok(Json(account.into()))
}

/// `GET /accounts?limit=20&offset=0`
pub async fn list(
    State(db): State<DatabaseConnection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<AccountResponse>>, ApiError> {
    let Query(page) = page?;
    let (limit, offset) = page.check()?;

    let accounts = account::list(&db, limit, offset).await?;
    Ok(Json(Page {
        items: accounts.into_iter().map(Into::into).collect(),
        limit,
        offset,
    }))
}

/// `POST /accounts/{id}/deposit`: returns the account with its new balance.
pub async fn deposit(
    State(db): State<DatabaseConnection>,
    id: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<Deposit>, JsonRejection>,
) -> Result<Json<AccountResponse>, ApiError> {
    let Path(id) = id?;
    let Json(input) = body?;
    let amount = validate::amount(&input.amount)?;
    let key = input
        .idempotency_key
        .as_deref()
        .map(validate::idempotency_key)
        .transpose()?;

    let account = transfer::deposit(&db, id, amount, key).await?;
    Ok(Json(account.into()))
}
