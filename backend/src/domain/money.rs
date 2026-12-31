//! Shared monetary limits for transactions and budgets.
//!
//! Payday expression parsing uses `crate::domain::MAX_CENTS` (`9_999_999_999`).
//! Transactions and budgets share `MAX_AMOUNT_CENTS` (`1_000_000_000_000`).

pub const MAX_AMOUNT_CENTS: i64 = 1_000_000_000_000;
