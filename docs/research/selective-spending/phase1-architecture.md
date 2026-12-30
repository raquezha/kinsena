# Phase 1 Financial Architecture Migration Inventory

This document records the authoritative ownership of financial rules after completing the Phase 1 migration on `feat/phase1-financial-correctness` (PR #9).

## Architecture before and after

Before:
- **Rust backend** exposed individual paydays and transactions, plus a partial `GET /api/v1/history/summary`.
- **Web** downloaded up to `600` individual payday details on `/history` load and computed totals, monthly totals, and year summaries locally.
- **Rune** downloaded up to `120` individual payday details plus one summary request per available year on workspace init, and computed monthly totals via a local `BTreeMap`, local free rates, and local destination fallback from `s.defaults`.

After:
- **Pure domain layer** (`backend/src/domain/history.rs`): zero SQLite, HTTP, or UI dependencies. Owns `effective_allocation_amount`, `classify_routing_status`, `month_short_label`, and `compute_history_summary`. Unit tested directly.
- **Application / data layer** (`backend/src/services/history.rs`, `backend/src/services/transactions.rs`): thin SQLite loaders and transactional use cases (`record_bill_payment`, `undo_bill_payment`, `update_transaction`).
- **API layer** (`GET /api/v1/history/summary?year=<optional>`): serves typed, documented financial results consumed by both Web and Rune.
- **Web** (`web/src/app/(app)/history/page.tsx`): loads `GET /api/v1/history/summary` on Overview load (zero bulk payday-detail requests on Overview). Individual payday details load on demand when opening a drill-down sheet or switching to Insights.
- **Rune** (`desktop-rune/src/api.rs`, `main.rs`, `views/history.rs`, `views/spending.rs`): makes **1** `GET /api/v1/history/summary` request on workspace init (zero bulk payday-detail requests and zero eager per-year summary fetches). Renders `Monthly totals`, `Total received`, `Finished`, `Free rate`, `Destination ranking`, and `Cutoff compare` directly from the authoritative backend summary.

## Financial rule ownership inventory

| Rule / Metric | Authoritative Location | Web Consumption | Rune Consumption | Status |
| --- | --- | --- | --- | --- |
| Received income | `backend/src/domain/history.rs` | `historySummary.receivedTotal` | `active_summary.received_total` | Migrated |
| Checked allocations | `backend/src/domain/history.rs` | `historySummary.checkedAllocationTotal` | `active_summary.checked_allocation_total` | Migrated |
| Actual payments | `backend/src/services/mod.rs` / `domain/history.rs` | `RouteItem.actualPaidAmount`, `historySummary.actualPaidTotal` | `BillRow.actual_paid_amount`, `active_summary.actual_paid_total` | Migrated |
| Free amount & over-allocation | `backend/src/domain/history.rs` | `Option<number>` (`null` when missing) | `Option<i64>` (`None` when missing) | Migrated |
| Free rate (%) | `backend/src/domain/history.rs` | `historySummary.freeRatePct` | `active_summary.free_rate_pct` | Migrated |
| Monthly totals (`YYYY-MM`) | `backend/src/domain/history.rs` | `historySummary.monthlyTotals` / chronological | `active_summary.monthly_totals` (no local `BTreeMap` in Live mode) | Migrated |
| Yearly totals (`YYYY`) | `backend/src/domain/history.rs` | `historySummary.yearlyTotals` | `active_summary.yearly_totals` / `fetch_history_summary(Some(y))` | Migrated |
| Historical destination ranking | `backend/src/domain/history.rs` | `historySummary.destinationRanking` | `active_summary.destination_ranking` (no `s.defaults` fallback) | Migrated |
| Cutoff comparisons | `backend/src/domain/history.rs` | By `cadence` | `active_summary.cutoff_comparison` (by `cadence`, never title) | Migrated |
| Expected vs actual metadata | `backend/src/domain/history.rs` | `HistoryPaydayRow.expectedAmount`, `scheduledDate` | `HistoryPaydayRow.expected_amount`, `scheduled_date` | Migrated |
| Income-only vs missing details | `backend/src/domain/history.rs::classify_routing_status` | Stable across reopen | Stable across reopen | Migrated |
| Tri-state budget participation | `backend/src/services/transactions.rs` | `Budget` selector (`Automatic`, `Excluded`, specific budget) + `autoBudget` on edit | `cycle-budget-mode` pill (`Auto budget`, `Excluded`, `This budget`) | Migrated |
| Payment-method persistence | Migration `0018_transaction_payment_method` + `transactions.rs` | Entry sheet input + wire round-trip | Entry bar input + wire round-trip + undo panel display | Migrated |
| Linked-expense keep/remove/cancel | Migration `0019_detached_expense_provenance` + `transactions.rs` | `ResponsiveSheet` (desktop side panel, tablet dialog, mobile bottom sheet) | Native side panel (`Uncheck only (keep expense)`, `Uncheck and remove expense`, `Cancel`) | Migrated |
| Duplicate guard on keep+recheck | `backend/src/services/transactions.rs` | `shouldDefaultRecordTransaction` + `409` guard | `!has_kept_expense && !is_account` + `409` guard | Migrated |
| 13th-month & payslip breakdown forecasts | `web/src/lib/thirteenth-forecast.ts` | Lazy-loaded on Insights tab | Not yet implemented on Rune | Documented limitation (requires full payslip lines) |

## Removed redundant code paths

- Removed eager `fetchDetailsMap(...)` bulk payday-detail downloads on Web History Overview load (previously up to `600` HTTP requests).
- Removed bulk `paydays/{id}` loop in Rune `fetch_workspace_for` (previously up to `120` HTTP requests).
- Removed eager per-year `GET /api/v1/history/summary?year={y}` loop in Rune `fetch_workspace_for`.
- Removed Rune local `BTreeMap` monthly aggregation in Live mode (`desktop-rune/src/views/history.rs`).
- Removed Rune fallback to `s.defaults` for historical destination rankings.
- Removed unconditional `undo_pay_item(..., true)` deletion in Rune `set_bill_checked`.
- Removed `is_closed`-coupled `INCOME_ONLY` classification so reopening an income-only payday preserves its financial meaning.

## Request count impact (synthetic fixture: 2 paydays)

- **Web History Overview**:
  - Before: `5` base requests + `N` payday detail requests (up to `605` on large histories).
  - After: `5` base requests + `0` payday detail requests on Overview load.
- **Rune workspace init**:
  - Before: base requests + up to `120` payday detail requests + `Y` per-year summary requests.
  - After: base requests + `1` `GET /api/v1/history/summary` request (`0` payday detail requests, `0` extra per-year summary requests).

## Remaining uncertainties and limitations

- Web `Insights` cards that require individual payslip lines (`IncomeMixCard`, `ThirteenthMonthCard`, `TopBillVolatilityCard`) still lazy-load details when switching to the Insights tab. Migrating full payslip-line forecast logic to the backend is intentionally documented here rather than claimed complete.
- Rune `Payday trend` chart overflow and visual polish remain deferred to Phase 4 (#8).
- Verification ran on macOS 27.3 arm64; Linux native execution and authenticated live Rune desktop window rendering were not executed in this environment.
