use sea_orm::DbErr;
use thiserror::Error;

/// What can go wrong when money moves.
#[derive(Debug, Error)]
pub enum LedgerError {
    #[error("account not found")]
    AccountNotFound,
    #[error("transfer not found")]
    TransferNotFound,
    #[error("from and to must be different accounts")]
    SameAccount,
    #[error("system accounts cannot be used here")]
    SystemAccount,
    #[error("both accounts must use the currency of the transfer")]
    CurrencyMismatch,
    #[error("not enough money in the account")]
    InsufficientFunds,
    #[error("balance would be too large")]
    BalanceTooLarge,
    #[error("this idempotency key was already used with different data")]
    IdempotencyConflict,
    #[error("something went wrong")]
    Database(#[from] DbErr),
}
