use sea_orm::{entity::prelude::*, ActiveValue::Set, DatabaseConnection, TransactionTrait};

use super::account;
use crate::domain::error::LedgerError;

pub const STATUS_POSTED: &str = "posted";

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
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

/// Moves `amount` cents from the system account into `account_id`.
/// It all happens in one DB transaction: every step is saved, or none is.
pub async fn deposit(
    db: &DatabaseConnection,
    account_id: Uuid,
    amount: i64,
) -> Result<account::Model, LedgerError> {
    let tx = db.begin().await?;

    let currency = account::Entity::find_by_id(account_id)
        .one(&tx)
        .await?
        .ok_or(LedgerError::AccountNotFound)?
        .currency;
    let system_id = account::system_id(&currency);
    if account_id == system_id {
        return Err(LedgerError::SystemAccount);
    }
    account::ensure_system(&tx, &currency).await?;

    // Lock both rows, so two deposits at once can't overwrite each other.
    let system = account::lock(&tx, system_id).await?;
    let account = account::lock(&tx, account_id).await?;

    let system_balance = system
        .balance
        .checked_sub(amount)
        .ok_or(LedgerError::BalanceTooLarge)?;
    let account_balance = account
        .balance
        .checked_add(amount)
        .ok_or(LedgerError::BalanceTooLarge)?;

    account::set_balance(&tx, system, system_balance).await?;
    let account = account::set_balance(&tx, account, account_balance).await?;

    ActiveModel {
        id: Set(Uuid::new_v4()),
        from_account_id: Set(system_id),
        to_account_id: Set(account_id),
        amount: Set(amount),
        currency: Set(currency),
        status: Set(STATUS_POSTED.to_string()),
        created_at: Set(chrono::Utc::now()),
    }
    .insert(&tx)
    .await?;

    tx.commit().await?;
    Ok(account)
}
