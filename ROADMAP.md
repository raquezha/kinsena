# Kinsena roadmap

Keep the payday checklist useful on its own. Recording an expense should never mark a bill paid implicitly.

## Implemented

- Payday planning, reusable defaults, calendar (`Pay schedule`), history, and bill decisions.
- Optional Spending, payday budgets, refunds, recap, carryover, and recorded expense review (Phases 1 to 4).
- Persisted `payment_method` (`0018_transaction_payment_method`), detached expense provenance (`0019_detached_expense_provenance`), and linked budgeted expense support (`0020_allow_linked_budget_membership`).
- Optional expense quantity details (`quantity_scaled` in integer thousandths, `unit`, `billing_period_start`, and `billing_period_end`, migration `0021_expense_quantity_details`).
- Shared backend financial calculations (`domain/paydays.rs`, `domain/budgets.rs`, `domain/history.rs`, `domain/currency.rs`, `domain/money.rs`, `domain/dates.rs`) and acyclic service modules.
- Currency isolation with nullable legacy `spending_budgets.currency` (`0022_budget_currency`) and `paydays.currency` (`0023_payday_currency`), explicit one time confirmation UI, mixed currency History reporting, and separated destination opening balances.
- Contract verification against live `/openapi.json` (`backend/tests/batch6_contracts.rs`).
- Private and temporary demo workspaces, admin management, user ban/unban, and SQLite online backups covering main and workspace databases.
- Next.js 16 static web export and native Rune desktop client (`desktop-rune/`) with verified Linux runtime and physical iPhone acceptance.
- Usability and UI/UX polish across Web and Rune (discrete stacked trend bars, shared year dropdowns, compact Defaults, Settings `Pay schedule`, keyboard reorder, and `CategoryReviewSheet` focus restoration).

## Remaining limitations and future verification

1. **Legacy destination opening balance currency:** Nonzero `opening_balance` values on Destinations are preserved separately without a currency symbol because no `destinations.currency` column exists yet. A future additive migration (`0024_destination_currency`) can lock opening balances to a currency if needed.
2. **Mac notarization and code signing custody:** macOS release builds require configured signing certificates and notarization credentials for zero warning Gatekeeper launches; GitHub Actions macOS arm64 runners can also hit temporary capacity limits.
3. **Native parity polish:** Complete native Rune parity for configurable session limits and offline/connection loss diagnostics.
4. **Mobile assistive technology checks:** Continue checking mobile Safari and Android Chrome with large text sizes and screen readers.
5. **Local `desktop-rune` builds on machines without the Rune git cache:** Building `desktop-rune/` offline requires the cached `anomalyco/rune` dependency (Linux CI and release runners have it).

## Later

Prepare the populated public demo and finish the Kinsena and Blood articles. Keep Blood in the experiment until a small pilot demonstrates a benefit. Evaluate opt in AI separately, with fictional records first. Experiment with encryption at rest (for example per user SQLCipher workspace keys) on a separate branch before touching `main`.

The Electron prototype is superseded by Rune. Public registration remains closed.
