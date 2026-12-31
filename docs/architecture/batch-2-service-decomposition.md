# Batch 2: Backend Service Decomposition

This document records the module boundaries, consolidated redundancies, dependency direction, and scoped historical currency follow-up for Batch 2 (stacked on `e0058f5`, PR #13).

## Module Boundaries

`backend/src/services/mod.rs` (previously ~2,366 lines) is now a 40-line facade re-exporting cohesive, single-responsibility service modules:

| Module | Responsibility |
| :--- | :--- |
| `services/paydays.rs` | Payday lifecycle (`create`, `update`, `delete`, `finish`, `reopen`, `confirm_payday_currency`), upcoming slot scheduling, summary computation, and `payday_incomes` management. |
| `services/route_items.rs` | Route item CRUD, allocation decisions (`decide_route_item`, move-to-next), checklist transitions (`apply_item_done_transition`), installment counters, and reordering. |
| `services/defaults.rs` | Default recurring templates (`template_items`) and syncing defaults into open paydays (`sync_defaults_to_payday`). |
| `services/destinations.rs` | Destination account/wallet CRUD and balance aggregation. |
| `services/settings.rs` | Workspace settings, holidays, and pay-date overrides. |
| `services/activity.rs` | Activity event recording and feed queries. |
| `services/common.rs` | Shared Payday/item SQLite projections (`PAYDAY_COLUMNS`, `ITEM_BY_ID`), row mappers (`row_to_payday`, `row_to_item`), open-payday guards, and centralized `map_service_err` translation. |

Existing domain modules (`domain/currency.rs`, `domain/money.rs`, `domain/dates.rs`, `domain/budgets.rs`, `domain/spending.rs`, `domain/history.rs`, `domain/measurements.rs`) and sibling services (`services/budgets.rs`, `services/transactions.rs`, `services/history.rs`, `services/spending.rs`) remain the authoritative owners of their respective domains.

## Redundancy Eliminated

- **Error translation:** Replaced ~10 copy-pasted `NOT_FOUND` / `CLOSED` / `STALE` match blocks (including copy-pasted `"Payday not found"` errors in `create_destination` and `add_holiday`) with `common::map_service_err`.
- **SQL projections & mappers:** Consolidated 6 copies of `SELECT ... FROM paydays` into `common::PAYDAY_COLUMNS` + `common::row_to_payday`, and 2 copies of `template_items` queries/mappers into `defaults::TEMPLATE_COLUMNS` + `defaults::row_to_template`.
- **Payslip breakdown sanitization:** Extracted `paydays::clean_breakdown_json` shared by `add_income` and `update_income_breakdown`.
- **Installment normalization:** Extracted `defaults::normalize_installments` shared by `create_template` and `update_template`.
- **Currency validation:** Reuses `domain::currency::parse_currency` and `currencies_match` exclusively.

## Historical Currency Observation (Scoped Follow-Up Before Release)

- **Can `payday_incomes` and `route_items` inherit their parent Payday's currency?**
  - **Yes for planned/income amounts:** `payday_incomes.payday_id` (`NOT NULL REFERENCES paydays(id)`) and `route_items.payday_id` (`REFERENCES paydays(id)`) both belong to a parent `paydays` row, which now owns `paydays.currency` (migration `0023_payday_currency`). Incomes and planned route item amounts do **not** need redundant `currency` columns on `payday_incomes` or `route_items` when they are denominated in the parent Payday's currency.
  - **Remaining gaps to address in a scoped follow-up before release:**
    1. **Legacy `NULL` Paydays:** Pre-0023 `paydays` have `currency = NULL`, so their child `payday_incomes` and `route_items` inherit unknown (`NULL`) currency unless confirmed via `POST /api/v1/paydays/{id}/confirm-currency`.
    2. **History aggregation (`services/history.rs`):** `get_history_summary` currently sums `payday_incomes.amount`, `route_items`, and linked `transactions.amount` across all paydays without grouping by `paydays.currency` or checking `transactions.currency` against `paydays.currency`. Multi-currency workspaces with both PHP and USD paydays need currency-isolated History aggregation (e.g., per-currency totals or explicit unavailable state when mixed/unknown) in a dedicated follow-up batch.
