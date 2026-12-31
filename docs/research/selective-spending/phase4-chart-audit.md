# Phase 4 Chart Audit and Linked-Expense Write-Path Review

Audited revision: `9f623a8` (`feat/phase4-review-and-history-labels`).

## 1. Linked-Expense Write-Path Audit

| Check | Status | Evidence |
|---|---|---|
| `POST /api/v1/transactions` accepts non-`EXPENSE` with `routeItemId` | **CONFIRMED** | `backend/src/services/transactions.rs:263-320` (`validate_tx`) never rejects `route_item_id.is_some()` when `type != "EXPENSE"`. |
| `PUT /api/v1/transactions/{id}` can convert a linked `EXPENSE` to `REFUND`, `INCOME`, or `TRANSFER` while keeping `route_item_id` | **CONFIRMED** | `backend/src/services/transactions.rs:556` preserves `prev.route_item_id` regardless of `input.tx_type`. |
| `services/history.rs` sums `t.amount` into `actual_paid` without checking `t.type = 'EXPENSE'` | **CONFIRMED** | `backend/src/services/history.rs:55-60` joins active transactions on `route_item_id` with no `t.type` filter. |
| `budget_recap` (`payday_variance`) sums `t.amount` without checking `t.type = 'EXPENSE'` | **CONFIRMED** | `backend/src/api/spending.rs:326-329` joins active transactions on `route_item_id` with no `t.type` filter. |
| `POST /api/v1/items/{id}/pay` rejects non-`EXPENSE` linked rows | **RULED OUT** | `backend/src/services/transactions.rs:683-690` rejects `tx_type != "EXPENSE"` and hardcodes `'EXPENSE'` in `INSERT`. |
| `POST /api/v1/items/{id}/link-transaction` rejects non-`EXPENSE` linked rows | **RULED OUT** | `backend/src/services/transactions.rs:980-982` returns `NOT_EXPENSE` when `tx_type != "EXPENSE"`. |
| `LEFT JOIN` in `services/history.rs` duplicates `route_items` | **RULED OUT** | `transactions_route_item_active_idx` (`backend/src/db/migrations.rs:682-684`, `953-955`) enforces at most one active transaction per `route_item_id`. |
| SQLite `CHECK (route_item_id IS NULL OR type = 'EXPENSE')` constraint | **SOURCE ONLY** | Not present in `migrations.rs`. Enforced at the write paths and read queries instead of adding a destructive migration against existing databases. |

## 2. Complete Chart Inventory (Web and Rune)

No existing charts are removed in Phase 4. Specialized forecasting migration remains deferred unless a specific correctness defect requires it.

| Visualization | Platform | User question | Data source | Correctness notes | Verdict |
|---|---|---|---|---|---|
| `PaydayTrendChart` | Web, Rune | How much money came in, was checked off, and remained unallocated per payday? | `historySummary.paydays` (Web); Rune currently uses local `s.history` | Rune bars overflow past container width at 26+ paydays (`w(22.0)` + `gap(8.0)`). Rune matches `live_rows` by array index. | **IMPROVE** |
| `FreeRateChart` | Web, Rune | What share of received money stayed unallocated across paydays? | `historySummary.paydays` (Web); Rune uses local `s.history` | Rune bars overflow at 26+ paydays (`w(18.0)` + `gap(6.0)`). Label should clarify unallocated routing share, not savings. | **IMPROVE** |
| `MonthlyTotalsCard` | Web, Rune | How do monthly money in and checked-off allocations compare chronologically? | `historySummary.monthlyTotals` | Chronological `YYYY-MM` order fixed in Phase 1. Rune uses hardcoded `320.0` width multiplier. | **IMPROVE** |
| `DestinationRankingChart` | Web, Rune | Which destinations received the most checked-off allocations? | `historySummary.destinationRanking` | Historical routing ranking fixed in Phase 1. | **KEEP** |
| `CutoffCompareCard` | Web, Rune | How do mid-month and month-end paydays compare? | `historySummary.cutoffComparison` | Uses backend cadence buckets in Live mode. | **KEEP** |
| `BillVolatilityChart` (`Variable bill swings`) | Web | How much do checked-off Payday item amounts vary across paydays? | `route_items` via `PaydayDetail` | Uses routed Payday amounts, not actual Spending expenses or metered usage. Subtitle must state this clearly. | **IMPROVE** |
| `AllocationChart` | Web | How was the selected payday split between destinations and unallocated money? | `PaydayDetail` | Routing view only; distinct from Spending. | **KEEP** |
| `AccountsVsBillersCard` | Web | How much routed money went to accounts versus billers? | `PaydayDetail` + `destinations.kind` | Routing view only. | **KEEP** |
| `UpcomingReliefCard` | Web | Which installment ends soonest and how much routing frees up? | `defaults` templates | Forward routing plan. | **KEEP** |
| `InstallmentProgressCard` | Web, Rune | How many fixed-N payments are done? | `defaults` templates | Rune progress bar uses fixed `ratio * 420.0` width inside `w_full()`. | **IMPROVE** |
| `BalanceSnapshotsCard` | Web, Rune | What balance snapshots did I manually save on templates? | `defaults` templates | Manual snapshots, not live bank balances. Label must stay explicit. | **KEEP** |
| `IncomeMixCard` | Web | How much income came from salary versus other entries? | `payday_incomes` | Income history only. | **KEEP** |
| `DecisionHabitsCard` | Web | How often did I choose Full, Min, Custom, or Skip? | `PaydayDetail` | Routing behavior only. | **KEEP** |
| `ExpectedVarianceCard` | Web | How did actual money in compare to expected pay? | `Payday` | Income history only. | **KEEP** |
| `RecurringVsOneOffCard` | Web | How much routed money is recurring versus hand-added? | `PaydayDetail` | Routing view only. | **KEEP** |
| `DivergingVarianceChart` | Web | How far above or below average was each payday's income? | `Payday` (Web); Rune uses local `avg_in` | Rune `Variance vs average` computes from local `s.history` instead of `active_summary`. | **IMPROVE** |
| `CashFlowForecastCard` | Web | What might upcoming paydays look like? | `defaults` + `Payday` | Specialized forecasting. | **DEFER** |
| `PunctualityCard` | Web | When did pay arrive relative to schedule? | `Payday` | Income history only. | **KEEP** |
| `IncomeHorizonCard` | Web | What are my monthly and yearly income totals? | `Payday` + `payday_incomes` | Income history only. | **KEEP** |
| `ThirteenthMonthCard` | Web, Rune | Rough estimate of 13th month pay? | Web: `thirteenth-forecast.ts`; Rune: `avg_in * 2` | Web uses payslip formula. Rune migration deferred unless defect requires it; label as estimate. | **DEFER** |
| `SalaryHealthCard` | Web, Rune | How do planned bills compare to average payday income? | Web: `PaydayDetail`; Rune: local `s.history` | Rune should frame as planned bills vs average recorded payday. | **IMPROVE** |
| `PayslipBreakdownCard` | Web | What earnings and deductions were on imported payslips? | `payday_incomes` | Income history only. | **KEEP** |
| `PayoffTimelineCard` | Web | When do active installments finish? | `defaults` templates | Forward routing plan. | **KEEP** |
| **New: Category usage trend (inside Spending review drill-down)** | Web, Rune | How does recorded usage vary across measured periods for one category? | `GET /api/v1/spending/review` | Shown only when at least **3 distinct measured periods** share one compatible unit. Missing periods render as gaps (`null`), never zero. | **ADD (MINIMAL)** |

## 3. Threshold Justification: 3 Measured Periods

A trend requires at least 3 distinct measured periods with the same compatible unit (`kWh`, `m³`, `kg`, or `L`) before rendering bars across time. One point has no direction. Two points can only show a single jump that overstates noise. Three distinct periods give a baseline, a comparison, and a third point to make direction visible while still staying small enough for a personal utility log. When fewer than 3 distinct measured periods exist, the review still shows the recorded total, coverage count, and chronological list without inventing a chart.
