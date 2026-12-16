use sea_orm::DbErr;
use thiserror::Error;

/// What can go wrong when money moves.
#[derive(Debug, Error)]
pub enum LedgerError {
    #[error("account not found")]
    AccountNotFound,
    #[error("cannot deposit into a system account")]
    SystemAccount,
    #[error("balance would be too large")]
    BalanceTooLarge,
    #[error(transparent)]
    Database(#[from] DbErr),
}
