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
    db::transfer::{self, Posted},
    domain::{money::format_cents, transfer::NewTransfer},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTransfer {
    from_account_id: Uuid,
    to_account_id: Uuid,
    amount: String,
    currency: String,
    idempotency_key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferResponse {
    id: Uuid,
    from_account_id: Uuid,
    to_account_id: Uuid,
    amount: String,
    currency: String,
    status: String,
    idempotency_key: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<transfer::Model> for TransferResponse {
    fn from(t: transfer::Model) -> Self {
        Self {
            id: t.id,
            from_account_id: t.from_account_id,
            to_account_id: t.to_account_id,
            amount: format_cents(t.amount),
            currency: t.currency,
            status: t.status,
            idempotency_key: t.idempotency_key,
            created_at: t.created_at,
        }
    }
}

/// `POST /transfers`: `201` when money moved, `200` when it was a retry.
pub async fn create(
    State(db): State<DatabaseConnection>,
    body: Result<Json<CreateTransfer>, JsonRejection>,
) -> Result<(StatusCode, Json<TransferResponse>), ApiError> {
    let Json(input) = body?;
    let new = NewTransfer {
        from_account_id: input.from_account_id,
        to_account_id: input.to_account_id,
        amount: validate::amount(&input.amount)?,
        currency: validate::currency(&input.currency)?,
        idempotency_key: Some(validate::idempotency_key(&input.idempotency_key)?),
    };

    let (status, transfer) = match transfer::post(&db, new).await? {
        Posted::New(transfer) => (StatusCode::CREATED, transfer),
        Posted::Retry(transfer) => (StatusCode::OK, transfer),
    };
    Ok((status, Json(transfer.into())))
}

/// `GET /transfers/{id}`
pub async fn get_one(
    State(db): State<DatabaseConnection>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<TransferResponse>, ApiError> {
    let Path(id) = id?;
    let transfer = transfer::get(&db, id).await?;
    Ok(Json(transfer.into()))
}

/// `GET /accounts/{id}/transfers?limit=20&offset=0`
pub async fn list_for_account(
    State(db): State<DatabaseConnection>,
    id: Result<Path<Uuid>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<TransferResponse>>, ApiError> {
    let Path(account_id) = id?;
    let Query(page) = page?;
    let (limit, offset) = page.check()?;

    let transfers = transfer::list_for_account(&db, account_id, limit, offset).await?;
    Ok(Json(Page {
        items: transfers.into_iter().map(Into::into).collect(),
        limit,
        offset,
    }))
}
