use sea_orm::{
    entity::prelude::*, sea_query::OnConflict, ActiveValue::Set, DatabaseConnection,
    DatabaseTransaction, QueryOrder, QuerySelect,
};

use crate::domain::error::LedgerError;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "accounts")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub name: String,
    pub currency: String,
    /// Money in cents.
    pub balance: i64,
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

pub async fn create(
    db: &DatabaseConnection,
    name: String,
    currency: String,
) -> Result<Model, DbErr> {
    ActiveModel {
        id: Set(Uuid::new_v4()),
        name: Set(name),
        currency: Set(currency),
        balance: Set(0),
        created_at: Set(chrono::Utc::now()),
    }
    .insert(db)
    .await
}

pub async fn get(db: &DatabaseConnection, id: Uuid) -> Result<Model, LedgerError> {
    Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(LedgerError::AccountNotFound)
}

/// Newest first. `id` breaks ties so pages never overlap.
pub async fn list(db: &DatabaseConnection, limit: u32, offset: u32) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(u64::from(limit))
        .offset(u64::from(offset))
        .all(db)
        .await
}

/// Each currency has one system account, with a fixed id made from its letters.
/// Deposits come out of it, so it goes negative and all balances add up to 0.
pub fn system_id(currency: &str) -> Uuid {
    let code = currency
        .bytes()
        .fold(0, |code, byte| (code << 8) | u128::from(byte));
    Uuid::from_u128(code)
}

/// Creates the system account for a currency if it isn't there yet.
pub async fn ensure_system(db: &DatabaseConnection, currency: &str) -> Result<(), DbErr> {
    let system = ActiveModel {
        id: Set(system_id(currency)),
        name: Set(format!("system-{currency}")),
        currency: Set(currency.to_string()),
        balance: Set(0),
        created_at: Set(chrono::Utc::now()),
    };
    Entity::insert(system)
        .on_conflict(OnConflict::column(Column::Id).do_nothing().to_owned())
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Locks two accounts, always the smaller id first. Because everyone uses the
/// same order, A->B and B->A can't get stuck waiting for each other (deadlock).
pub async fn lock_both(
    tx: &DatabaseTransaction,
    from_id: Uuid,
    to_id: Uuid,
) -> Result<(Model, Model), LedgerError> {
    if from_id < to_id {
        let from = lock(tx, from_id).await?;
        let to = lock(tx, to_id).await?;
        Ok((from, to))
    } else {
        let to = lock(tx, to_id).await?;
        let from = lock(tx, from_id).await?;
        Ok((from, to))
    }
}

/// Reads an account and locks its row until the transaction ends.
async fn lock(tx: &DatabaseTransaction, id: Uuid) -> Result<Model, LedgerError> {
    Entity::find_by_id(id)
        .lock_exclusive()
        .one(tx)
        .await?
        .ok_or(LedgerError::AccountNotFound)
}

pub async fn set_balance(
    tx: &DatabaseTransaction,
    account: Model,
    balance: i64,
) -> Result<Model, DbErr> {
    let mut account: ActiveModel = account.into();
    account.balance = Set(balance);
    account.update(tx).await
}
