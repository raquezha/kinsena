# Batch 0 and 1: Budget Domain, Currency Isolation, and Migration 0022

This document records the architecture changes, reuse inventory, migration safety rules, and client compatibility notes for Batch 0 and Batch 1 (stacked on `0b749ef`, PR #12).

## Summary of Changes

- Added pure domain modules with zero SQLite, HTTP, or UI dependencies:
  - `backend/src/domain/dates.rs`: strict canonical `YYYY-MM-DD` validation (`parse_iso_date`, `is_valid_iso_date`).
  - `backend/src/domain/money.rs`: shared transaction and budget limit (`MAX_AMOUNT_CENTS = 1_000_000_000_000`).
  - `backend/src/domain/currency.rs`: ISO 4217 code validation (`parse_currency`), normalization (`normalize_currency`), and matching (`currencies_match`).
  - `backend/src/domain/budgets.rs`: authoritative budget totals, top categories, currency status (`CONFIRMED` / `LEGACY_UNKNOWN`), and three state budget participation precedence (`resolve_budget_participation`).
- Added `backend/src/services/budgets.rs` and moved all budget SQL out of `backend/src/api/spending.rs`.
- Added migration `0022_budget_currency` (additive nullable `currency TEXT` on `spending_budgets`).
- Updated `backend/src/services/transactions.rs`:
  - `auto_budget` changed from `bool` to `Option<bool>` so omitted and explicit `false` are distinct.
  - Enforced currency match on auto match and explicit `budgetId`.
  - Rejected attaching new transactions to unconfirmed legacy (`currency: null`) budgets with an actionable error.
  - Rejected attempted transaction currency changes on `PUT /api/v1/transactions/{id}`.
  - Preserved historical `budget_id` associations on unrelated edits.
- Added `POST /api/v1/spending/budgets/{id}/confirm-currency` for one time confirmation of legacy budgets. Confirmed budget currencies are immutable.
- Updated Web (`web/src/app/(app)/spending/page.tsx`) and Rune (`desktop-rune/src/api.rs`, `main.rs`, `views/spending.rs`) to preserve transaction and budget currency, format entries with `tx.currency`, and show `"Unavailable"` with the one time confirmation control for legacy budgets.

## Reuse and Redundancy Inventory

| Concept | Previous Duplicate Locations | Authoritative Implementation | Migrated Consumers | Remaining Duplication |
| :--- | :--- | :--- | :--- | :--- |
| Strict ISO date validation | `api/spending.rs`, `services/transactions.rs`, `domain/measurements.rs` | `domain/dates.rs` (`is_valid_iso_date`) | `api/spending.rs`, `services/transactions.rs`, `domain/measurements.rs` | `domain::parse_iso_date` trims whitespace and returns `Result<NaiveDate, String>` for Payday/holiday dates (intentionally different contract) |
| Transaction/budget max amount | `api/spending.rs`, `services/transactions.rs` | `domain/money.rs` (`MAX_AMOUNT_CENTS`) | `services/budgets.rs`, `services/transactions.rs` | `domain::MAX_CENTS` stays separate for Payday amount expressions |
| Currency validation and matching | `services/transactions.rs`, `api/users.rs`, `services/mod.rs`, `domain/spending.rs` | `domain/currency.rs` (`parse_currency`, `normalize_currency`, `currencies_match`) | All 4 backend callers plus `domain/budgets.rs` and `services/budgets.rs` | None in backend |
| Budget `net_spent` aggregation | 3 inline SQL `SUM(CASE ...)` queries in `api/spending.rs` | `domain/budgets.rs` (`compute_budget_totals`) | `services/budgets.rs` (`list_budgets`, `get_budget_recap`, `carryover_budget`) | None |
| Budget participation precedence | Split across `services/transactions.rs` create/update | `domain/budgets.rs` (`resolve_budget_participation`) | `services/transactions.rs` create and update | `web/src/lib/phase1-rules.ts` serializes user intent only |
| Row currency formatting | Hardcoded workspace currency in Web and Rune Spending Entries | API returns authoritative `currency` on every transaction and budget | Web and Rune format each row with `tx.currency` | `formatMoney` (TS) and `format_money` (Rust) remain client specific presentation helpers |

## Migration `0022_budget_currency` and Data Safety

- **Additive column only:** `ALTER TABLE spending_budgets ADD COLUMN currency TEXT` executed inside the migration runner's `BEGIN IMMEDIATE` / `COMMIT` transaction.
- **No guessing:** Pre-0022 budgets stay `currency = NULL` (`LEGACY_UNKNOWN`). Migration never infers historical budget currency from current `settings.currency` or from attached transactions.
- **No mutation of historical transactions:** All existing `transactions` rows keep their primary keys, amounts, currencies, `budget_id`, revisions, timestamps, payment methods, measurement columns, and provenance untouched.
- **Legacy budget behavior:** Remaining balance, percent used, overspending, daily allowance, top categories, and carryover return `null` / unavailable until the user confirms the budget currency. Per currency recorded totals remain visible separately under `recordedByCurrency`.
- **Backup and rollback:** Take a consistent SQLite backup before upgrading. Older backend binaries expect numeric `netSpent` (not `null`), so if a pre-upgrade binary reads a database containing an unconfirmed legacy budget from the upgraded API contract, response deserialization can fail. To roll back safely after writes, restore the pre-upgrade backup.

## Older Client Compatibility Note

- **Confirmed budgets (`currency` set):** `netSpent` and `remaining` remain numeric JSON values.
- **Unconfirmed legacy budgets (`currency: null`):** `netSpent`, `remaining`, `percentUsed`, and `isOverspent` are returned as `null` instead of fabricating `0`. Older Web or Rune clients that assume non-null `netSpent: i64` are **not** compatible with unconfirmed legacy budgets until updated. Clients must upgrade alongside the backend.
- **Transaction requests:** Older clients that omit `autoBudget` and `budgetId` on create keep auto matching for `EXPENSE` (now restricted to matching confirmed currency budgets) and keep preserving `budget_id` on update. Older clients that send `{ budgetId: 7, autoBudget: false }` keep working (explicit `budgetId` takes precedence over `autoBudget: false`).

## Known Limitations (Deferred to Later Batches)

- `desktop-rune/src/api.rs` still has long parameter lists (`create_expense`, `update_expense`), scheduled for Batch 4 (Rune structural refactor).
- `backend/src/services/mod.rs` remains unsplit, scheduled for Batch 2.
- `services/budgets.rs` still computes Payday available balance with a focused SQL query inside `create_budget`, to be reused with the Payday service module during Batch 2.
- Local macOS environment cannot fetch the private/unvendored `anomalyco/rune` git crate for `desktop-rune` compilation/testing; Rune tests and Clippy must be verified on CI or Linux where that dependency cache is present.
