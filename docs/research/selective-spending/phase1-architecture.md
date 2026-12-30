# Phase 1 Financial Architecture Migration Inventory

This document records the exact ownership, client consumption, and remaining gaps for Phase 1 on `feat/phase1-financial-correctness` (PR #9).

## Architecture

- **Pure domain layer** (`backend/src/domain/history.rs`): deterministic financial calculations (`effective_allocation_amount`, `classify_routing_status`, `month_short_label`, `compute_history_summary`). Zero SQLite, HTTP, or UI dependencies. Directly unit tested.
- **Application / persistence layer** (`backend/src/services/history.rs`, `backend/src/services/transactions.rs`, `backend/src/db/migrations.rs`): SQLite loaders, migrations (`0018_transaction_payment_method`, `0019_detached_expense_provenance`), and transactional use cases (`record_bill_payment`, `undo_bill_payment`, `create_transaction`, `update_transaction`).
- **API layer** (`backend/src/api/paydays.rs`, `backend/src/api/transactions.rs`): typed endpoints including `GET /api/v1/history/summary?year=<optional>`, `POST /api/v1/items/{id}/pay`, and `POST /api/v1/items/{id}/undo-pay`.
- **Clients** (`web/`, `desktop-rune/`): presentation, navigation, formatting, and responsive interaction layers consuming authoritative backend summaries.

## Financial rule ownership inventory

| Metric / Rule | Backend Rule Implemented | Web Consuming Authoritative Result | Rune Consuming Authoritative Result | Runtime Parity Verified | Remaining Client-Side Calculations | Explicitly Approved Deferrals |
| --- | --- | --- | --- | --- | --- | --- |
| Received income | Yes (`domain/history.rs`) | Yes (`historySummary.receivedTotal`) | Yes (`active_summary.received_total`, on-demand year fetch) | Yes (macOS arm64; Web API + unit) | None for Overview | None |
| Checked allocations | Yes (`domain/history.rs`) | Yes (`historySummary.checkedAllocationTotal`) | Yes (`active_summary.checked_allocation_total`) | Yes | None for Overview | None |
| Actual paid amounts | Yes (`services/mod.rs`, `domain/history.rs`) | Yes (`RouteItem.actualPaidAmount`, `historySummary.actualPaidTotal`) | Yes (`BillRow.actual_paid_amount`, `active_summary.actual_paid_total`) | Yes | None | None |
| Free amount & over-allocation | Yes (`Option<i64>`, `domain/history.rs`) | Yes in `buildPoints` (`sr.free ?? 0` for chart coords) | Yes (`active_summary.free_total`) | Partial (`MISSING_DETAILS` tested in domain unit test) | Chart-level clamping for visual layout | None |
| Free rate (%) | Yes (`domain/history.rs`) | Partial (Overview uses summary; `FreeRateChart` still plots per-payday bars) | Yes (`active_summary.free_rate_pct`; `"Unavailable"` if fetch fails in Live mode) | Yes | Per-payday bar rendering in `FreeRateChart` | Chart visual polish deferred to Phase 4 (#8) |
| Monthly totals (`YYYY-MM`) | Yes (`domain/history.rs`) | Partial (Overview/points use `summaryRowById`; `MonthlyTotalsCard` groups passed points) | Yes (`active_summary.monthly_totals`; no local `BTreeMap` in Live mode) | Yes | Demo-only local grouping in Rune | None |
| Yearly totals (`YYYY`) | Yes (`domain/history.rs`) | Partial (`summarizeYear` / `summaryDeltas` still run when Insights details load) | Yes (`active_summary.yearly_totals` + on-demand `?year={y}`) | Partial | `summarizeYear` / `summaryDeltas` in Web `insights-year.ts` | Needs product-owner sign-off if deferred past Phase 1 |
| Historical destination ranking | Yes (`domain/history.rs`) | Partial (`buildAllocationSegments` still uses Insights details) | Yes (`active_summary.destination_ranking`; never falls back to `s.defaults`) | Partial | Web `buildAllocationSegments` in `history-charts.tsx` | None |
| Cutoff comparisons | Yes (`domain/history.rs`, by `cadence`) | Partial (`CutoffCompareCard` uses passed points) | Yes (`active_summary.cutoff_comparison`, by `cadence`) | Partial | Web `CutoffCompareCard` grouping | None |
| Expected vs actual income | Yes (`scheduledDate`, `expectedAmount` on `HistoryPaydayRow`) | Yes (preserves `scheduledDate` and `expectedAmount` from backend) | Metadata carried on DTO | Yes | None | None |
| Income-only vs missing details | Yes (`classify_routing_status`) | Yes (no longer conflates reopened income-only with missing) | Yes | Yes (reopened bonus stays `INCOME_ONLY`) | None | None |
| 13th-month & payslip forecasts | Not yet centralized | Local (`web/src/lib/thirteenth-forecast.ts`, lazy-loaded on Insights) | Not implemented | No | Full payslip breakdown forecast in Web | Requires raw payslip lines; proposed future backend endpoint |
| Linked-expense undo (keep/remove/cancel) | Yes (`undo_bill_payment`, migration `0019`) | Yes (`ResponsiveSheet`: desktop side panel, tablet dialog, mobile bottom sheet) | Yes (native side panel, independent of `spending_enabled`) | Yes (Web screenshots + backend tests) | None | None |
| Duplicate guard (keep + recheck) | Yes (`409 Conflict` unless `allowDuplicate: true`) | Yes (`shouldDefaultRecordTransaction`) | Yes (`!has_kept_expense && !is_account`) | Yes | None | None |
| Transaction classification | Yes (`txType: "EXPENSE"` enforced in `record_bill_payment`) | Yes (sends explicit `txType: "EXPENSE"`) | Yes (sends explicit `tx_type: Some("EXPENSE")`) | Yes | None | Full transfer/settlement UI stays Phase 2+ |
| Tri-state budget participation | Yes (`budget_id: Option<Option<i64>>`, `auto_budget: bool`) | Yes (`Automatic`, `Excluded`, specific budget selector) | Yes (`Auto budget`, `Excluded`, `This budget` cycle pill) | Yes | None | None |
| Payment-method persistence | Yes (migration `0018`, `payment_method`) | Yes (entry sheet + wire round-trip) | Yes (entry bar + wire round-trip + undo panel display) | Yes | None | None |

## Request counts (measured vs source limits)

- **Web `/history` Overview load (measured on 3-payday synthetic fixture via Playwright)**:
  - Measured `paydayDetailRequests`: **0** (`13` total `/api/v1/*` requests including auth, settings, sync, profile, feed, destinations, defaults, paydays, and `GET /api/v1/history/summary`).
  - Source-code upper limit before this refactor: up to `600` individual `GET /api/v1/paydays/{id}` requests on Overview load.
- **Rune workspace initialization (source-verified)**:
  - After this refactor: `1` `GET /api/v1/history/summary` request (`0` payday-detail requests, `0` eager per-year summary requests). Selecting a specific year pill fires `1` on-demand `GET /api/v1/history/summary?year={y}` request, cached until the next workspace refresh or financial mutation.
  - Source-code upper limit before this refactor: up to `120` individual `GET /api/v1/paydays/{id}` requests plus `Y` per-year summary requests on init.

## Approved deferrals (product owner sign-off, 2026-12-30)

- **Specialized payslip forecasting** (`IncomeMixCard`, `ThirteenthMonthCard`, `TopBillVolatilityCard`, `summarizeYear`, `summaryDeltas`, `buildAllocationSegments` requiring raw payslip lines): approved deferral past Phase 1. Web lazy-loads details when opening Insights with full cache invalidation on refresh, partial-failure error reporting, retry, and stale-response protection.
- **Visualization polish and chart layout improvements** (including Rune `Payday trend` bar overflow): approved deferral to Phase 4 (#8).

## Remaining environment limitations

- **Authenticated live Rune desktop window verification**: headless `--scene` renders demo state only; authenticated Rune runtime screenshots were not captured on this macOS 27.3 arm64 host.
- **Linux native build and runtime**: not executed on this macOS 27.3 arm64 host.
