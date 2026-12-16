//! The rules for moving money. No HTTP and no SQL in here.

use uuid::Uuid;

use super::error::LedgerError;

/// A transfer someone asked for, not saved yet.
pub struct NewTransfer {
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    /// Money in cents, always above 0.
    pub amount: i64,
    pub currency: String,
    pub idempotency_key: Option<String>,
}

/// Returns both balances after the move, or why it can't happen.
/// Only system accounts may go below 0.
pub fn move_money(
    from_balance: i64,
    to_balance: i64,
    amount: i64,
    from_is_system: bool,
) -> Result<(i64, i64), LedgerError> {
    if from_balance < amount && !from_is_system {
        return Err(LedgerError::InsufficientFunds);
    }

    let from_balance = from_balance
        .checked_sub(amount)
        .ok_or(LedgerError::BalanceTooLarge)?;
    let to_balance = to_balance
        .checked_add(amount)
        .ok_or(LedgerError::BalanceTooLarge)?;
    Ok((from_balance, to_balance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_money_and_keeps_the_total() {
        assert_eq!(move_money(1000, 200, 300, false).unwrap(), (700, 500));
        assert_eq!(move_money(1000, 0, 1000, false).unwrap(), (0, 1000));
    }

    #[test]
    fn only_system_accounts_go_negative() {
        assert!(matches!(
            move_money(99, 0, 100, false),
            Err(LedgerError::InsufficientFunds)
        ));
        assert_eq!(move_money(0, 0, 100, true).unwrap(), (-100, 100));
    }

    #[test]
    fn refuses_a_balance_that_does_not_fit() {
        assert!(matches!(
            move_money(1, i64::MAX, 1, false),
            Err(LedgerError::BalanceTooLarge)
        ));
    }
}
