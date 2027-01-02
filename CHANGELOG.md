# Changelog

All notable changes are recorded here.

## Unreleased

### Readable Dates and Spending Review Follow-ups (Issue #19)

- Replaced raw ISO dates and en dash ranges across Web and Desktop Rune Spending review, billing periods, budget selectors, recap sheets, and Payday due labels with readable calendar dates and collapsed ranges (`January 1, 2027`, `Dec 1 to 31, 2026`, `Nov 28, 2026 to Jan 5, 2027`). Stored dates, API serialization, and native date inputs remain ISO `YYYY-MM-DD`.
- Made Spending review summary cards and the CategoryReviewSheet summary stack vertically on narrow phone layouts while preserving side by side layout on tablet and desktop, with wrapping for large amounts and multiple unit totals.
- Added Spending review date presets (`Today`, `This week`, `This month`, `Custom`) on Web and Desktop Rune, defaulting to `Today` and revealing `From` and `To` only when `Custom` is selected. Weeks start on Monday (ISO 8601).
- Added optional validated custom measurement units (up to 24 characters, trimmed with collapsed whitespace, no control characters) alongside presets (`kWh`, `m³`, `kg`, `L`) across backend validation, Web and Rune Spending and Payday entry/edit flows, and review aggregation. Equivalent unit labels group case insensitively without inferring conversions.

### Selective Spending (Phases 1 to 4)

- **Phase 1 (financial correctness):** Centralized History summary aggregation on the backend (`/api/v1/history/summary`), restored persisted `payment_method` on `transactions` (`0018_transaction_payment_method`), added linked expense uncheck choices (keep expense, remove expense, or cancel), preserved one tap payday checks, and fixed Rune payday reopening.
- **Phase 2 (reuse Spending from Payday):** Added `detached_from_route_item_id` provenance (`0019_detached_expense_provenance`) so rechecking a kept expense never silently duplicates it, allowed linking existing budgeted standalone expenses to Payday items without clearing budget membership (`0020_allow_linked_budget_membership`), and enforced link concurrency revisions across Web and Rune.
- **Phase 3 (optional expense quantity details):** Added optional nullable `quantity_scaled` (integer thousandths, supporting explicit `0`), `unit`, `billing_period_start`, and `billing_period_end` columns (`0021_expense_quantity_details`) across backend, Web, and Rune.
- **Phase 4 (recorded expense review):** Added recorded expense review flows and category drill down sheets, enforced linked expense invariants when editing non active expenses, preserved note and destination fields on Rune edit, and fixed Rune chart overflow and subtitle wrapping.

### Architecture, Currency Isolation, and Polish (Batches 0 to 6)

- **Batches 0 and 1 (budget domain and currency):** Extracted pure domain modules (`dates.rs`, `money.rs`, `currency.rs`, `budgets.rs`), moved budget SQL into `services/budgets.rs`, added nullable `spending_budgets.currency` (`0022_budget_currency`) with one time confirmation (`POST /api/v1/spending/budgets/{id}/confirm-currency`), and added nullable `paydays.currency` (`0023_payday_currency`). Switched `autoBudget` to three state `Option<bool>` semantics.
- **Batch 2 (backend service decomposition):** Split `backend/src/services/mod.rs` into cohesive modules (`paydays`, `route_items`, `defaults`, `destinations`, `settings`, `activity`, `common`) with acyclic downward dependencies and pure `domain/paydays.rs` math.
- **Batch 3 (Web architecture):** Extracted shared `web/src/lib/currency.ts`, `web/src/lib/dates.ts`, `FormField`, `MeasurementFields`, `history-data.ts`, grouped History chart modules, Spending recap and category review sheets, and Payday item rows.
- **Batch 4 (Rune architecture):** Extracted `format.rs`, `prefs.rs`, typed mode enums (`types.rs`), composed state structs (`state.rs`), typed API request structs (`api.rs`), and feature action modules (`features/*_actions.rs`) with delegated `WorkerEvent` handlers.
- **Batch 5 (usability and UI/UX polish):** Added scalable year `<Select>` filters in History, discrete stacked trend bars, compact Defaults list with inline installment progress and empty state, Settings renamed from `Pay rule` to `Pay schedule` with Radix switches, short ISO payday tab titles, CategoryReviewSheet focus restoration, keyboard reorder (`ArrowUp` and `ArrowDown`), and soft `--danger` remove actions.
- **Batch 6 (shared contracts and currency authority):** Made parent `paydays.currency` authoritative for linked payments, rejected cross currency expense linking, made `PaydaySummary.actualPaidTotal`, `Destination.currentBalance`, and mixed currency `HistorySummary` scalar totals nullable, separated legacy opening balances from transaction totals, added legacy payday currency confirmation UI across Web and Rune, and added `backend/tests/batch6_contracts.rs` verifying live HTTP responses against `/openapi.json`.

### Accounts, Admin, and Icons

- Default fresh server admin login is `admin` / `admin` with a startup warning and Admin banner until changed in **Admin > Security** (Argon2 hash). `KINSENA_PASSWORD_FILE` is now deprecated and optional.
- Redesigned Admin console across Web (232px sidebar on desktop and tablet, icons only floating dock on mobile) and Rune, with `Payday` removed from Admin on every platform.
- Added **Admin > Settings** on Web and Rune with Theme (`System`, `Light`, `Dark`), the 42 palette picker, and version/update checks.
- Added user ban/unban (`0016_user_ban`) with optional reason and immediate session revocation, plus a server side `403` guard blocking `admin` from all financial routes.
- Bundled all 38 exact `lucide-react@1.94.0` SVG paths into `backend/assets/lucide-icons.json` (`scripts/sync-lucide-icons.mjs`), synced to `desktop-rune/src/icons.rs` with a byte for byte parity test.
- Upgraded demo seeding to 3 full years of semi monthly paydays with salary progression, payslip breakdowns, lateness deductions, 13th month pay, routed items, and everyday spending.
- Daily spending excludes transfers, income, and linked bills. Editing an expense keeps its account assignment.
