use sea_orm::{
    entity::prelude::*, ActiveValue::Set, Condition, DatabaseConnection, DatabaseTransaction,
    QueryOrder, QuerySelect, SqlErr, TransactionTrait,
};

use super::account;
use crate::domain::{
    error::LedgerError,
    transfer::{move_money, NewTransfer},
};

const STATUS_POSTED: &str = "posted";

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "transfers")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    /// Money in cents.
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub created_at: DateTimeUtc,
    pub idempotency_key: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

pub enum Posted {
    /// Money moved just now.
    New(Model),
    /// A retry: money moved earlier, and this is that transfer.
    Retry(Model),
}

/// Moves money between two normal accounts.
pub async fn post(db: &DatabaseConnection, new: NewTransfer) -> Result<Posted, LedgerError> {
    let system_id = account::system_id(&new.currency);
    if new.from_account_id == system_id || new.to_account_id == system_id {
        return Err(LedgerError::SystemAccount);
    }
    save(db, new).await
}

/// Moves money from the system account into `account_id`.
/// Returns the account with its new balance.
pub async fn deposit(
    db: &DatabaseConnection,
    account_id: Uuid,
    amount: i64,
    idempotency_key: Option<String>,
) -> Result<account::Model, LedgerError> {
    let currency = account::get(db, account_id).await?.currency;
    let system_id = account::system_id(&currency);
    if account_id == system_id {
        return Err(LedgerError::SystemAccount);
    }
    account::ensure_system(db, &currency).await?;

    let new = NewTransfer {
        from_account_id: system_id,
        to_account_id: account_id,
        amount,
        currency,
        idempotency_key,
    };
    save(db, new).await?;
    account::get(db, account_id).await
}

/// The heart of the app. It all happens in one DB transaction: every step is
/// saved, or none is. Returning early with an error undoes everything.
async fn save(db: &DatabaseConnection, new: NewTransfer) -> Result<Posted, LedgerError> {
    if new.from_account_id == new.to_account_id {
        return Err(LedgerError::SameAccount);
    }
    let tx = db.begin().await?;

    // 1. Is this a retry? Then give back the first transfer.
    if let Some(old) = find_retry(&tx, &new).await? {
        return Ok(Posted::Retry(old));
    }

    // 2. Lock both accounts. Others who want them now have to wait.
    let (from, to) = account::lock_both(&tx, new.from_account_id, new.to_account_id).await?;

    // 3. Look again: the same request may have finished while we waited.
    if let Some(old) = find_retry(&tx, &new).await? {
        return Ok(Posted::Retry(old));
    }

    // 4. Check the rules and work out the new balances.
    if from.currency != new.currency || to.currency != new.currency {
        return Err(LedgerError::CurrencyMismatch);
    }
    let from_is_system = from.id == account::system_id(&new.currency);
    let (from_balance, to_balance) =
        move_money(from.balance, to.balance, new.amount, from_is_system)?;

    // 5. Save both balances and the record of the transfer.
    account::set_balance(&tx, from, from_balance).await?;
    account::set_balance(&tx, to, to_balance).await?;
    let transfer = insert(&tx, new).await?;

    tx.commit().await?;
    Ok(Posted::New(transfer))
}

/// Finds the transfer already saved with this key, if there is one.
/// The same key with different data is an error.
async fn find_retry(
    tx: &DatabaseTransaction,
    new: &NewTransfer,
) -> Result<Option<Model>, LedgerError> {
    let Some(key) = &new.idempotency_key else {
        return Ok(None);
    };
    let Some(old) = Entity::find()
        .filter(Column::IdempotencyKey.eq(key.as_str()))
        .one(tx)
        .await?
    else {
        return Ok(None);
    };

    let same_data = old.from_account_id == new.from_account_id
        && old.to_account_id == new.to_account_id
        && old.amount == new.amount
        && old.currency == new.currency;
    if !same_data {
        return Err(LedgerError::IdempotencyConflict);
    }
    Ok(Some(old))
}

async fn insert(tx: &DatabaseTransaction, new: NewTransfer) -> Result<Model, LedgerError> {
    ActiveModel {
        id: Set(Uuid::new_v4()),
        from_account_id: Set(new.from_account_id),
        to_account_id: Set(new.to_account_id),
        amount: Set(new.amount),
        currency: Set(new.currency),
        status: Set(STATUS_POSTED.to_string()),
        created_at: Set(chrono::Utc::now()),
        idempotency_key: Set(new.idempotency_key),
    }
    .insert(tx)
    .await
    .map_err(|err| match err.sql_err() {
        // Same key, sent at the same moment for other accounts. The same data
        // can't get here: it waits for the same locks and is found in step 3.
        Some(SqlErr::UniqueConstraintViolation(_)) => LedgerError::IdempotencyConflict,
        _ => LedgerError::Database(err),
    })
}

pub async fn get(db: &DatabaseConnection, id: Uuid) -> Result<Model, LedgerError> {
    Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(LedgerError::TransferNotFound)
}

/// Money in and money out of one account, newest first.
pub async fn list_for_account(
    db: &DatabaseConnection,
    account_id: Uuid,
    limit: u32,
    offset: u32,
) -> Result<Vec<Model>, LedgerError> {
    account::get(db, account_id).await?; // 404 if there is no such account

    let transfers = Entity::find()
        .filter(
            Condition::any()
                .add(Column::FromAccountId.eq(account_id))
                .add(Column::ToAccountId.eq(account_id)),
        )
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(u64::from(limit))
        .offset(u64::from(offset))
        .all(db)
        .await?;
    Ok(transfers)
}
