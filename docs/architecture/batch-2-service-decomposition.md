# Batch 2: Backend Service Decomposition

This document records the module boundaries, consolidated shared logic, acyclic dependency direction, and historical currency follow-ups for Batch 2 (PR #14, stacked on PR #13 `e0058f5`).

## Module Boundaries

`backend/src/services/mod.rs` (previously ~2,366 lines) is a facade re-exporting cohesive service modules:

| Module | Responsibility |
| :--- | :--- |
| `domain/paydays.rs` | Pure `effective_allocation_amount`, `compute_payday_summary`, `compute_available_balance`, `clamp_day`, and `next_scheduled_slot`. No SQLite, HTTP, or UI dependencies. |
| `services/paydays.rs` | Payday lifecycle (`create`, `update`, `delete`, `finish`, `reopen`, `confirm_payday_currency`), `sync_defaults_to_payday` wrapper, upcoming slot provisioning, and `payday_incomes` management. |
| `services/route_items.rs` | Route item CRUD, allocation decisions (`decide_route_item`, move to next), checklist transitions (`apply_item_done_transition`), installment counters, and reordering. |
| `services/defaults.rs` | Default recurring templates (`template_items`) and `sync_templates_into_payday`. |
| `services/destinations.rs` | Destination account/wallet CRUD and balance aggregation. |
| `services/settings.rs` | Workspace settings, holidays, and pay date overrides. |
| `services/activity.rs` | Activity event recording and feed queries. |
| `services/common.rs` | Shared SQLite projections (`PAYDAY_COLUMNS`, `ITEM_BY_ID`), row mappers (`row_to_payday`, `row_to_item`), open-payday guards (`ensure_payday_is_open`, `open_payday_cadence`), `list_open_payday_ids`, `open_payday_available_balance`, and centralized `map_service_err`. |

Existing domain modules (`domain/currency.rs`, `domain/money.rs`, `domain/dates.rs`, `domain/budgets.rs`, `domain/spending.rs`, `domain/history.rs`, `domain/measurements.rs`) and sibling services (`services/budgets.rs`, `services/transactions.rs`, `services/history.rs`, `services/spending.rs`) remain the authoritative owners of their respective domains.

## Dependency Direction

Circular imports between `paydays`, `defaults`, and `route_items` are removed. Every service edge now points downward without cycles, and no DI framework or repository trait layer was added.

```mermaid
flowchart TD
    API["HTTP API handlers"]
    Paydays["services::paydays"]
    Defaults["services::defaults"]
    RouteItems["services::route_items"]
    Transactions["services::transactions"]
    Budgets["services::budgets"]
    Settings["services::settings"]
    Activity["services::activity"]
    Destinations["services::destinations"]
    HistorySvc["services::history"]
    Common["services::common (SQLite helpers and error mapping)"]
    Domain["domain::* (paydays, history, budgets, currency, money, dates)"]

    API --> Paydays
    API --> Defaults
    API --> RouteItems
    API --> Transactions
    API --> Budgets
    API --> Settings
    API --> Activity
    API --> Destinations
    API --> HistorySvc

    Paydays --> Defaults
    Paydays --> RouteItems
    Paydays --> Settings
    Paydays --> Activity
    Paydays --> Common
    Paydays --> Domain

    Defaults --> Common
    Defaults --> Domain

    RouteItems --> Settings
    RouteItems --> Activity
    RouteItems --> Common
    RouteItems --> Domain

    Transactions --> RouteItems
    Transactions --> Common
    Transactions --> Domain

    Budgets --> Common
    Budgets --> Domain

    Destinations --> Common
    Settings --> Common
    Settings --> Domain
    Activity --> Common
    HistorySvc --> Domain
    Common --> Domain
```

## Consolidated Shared Logic

| Area | Change |
| :--- | :--- |
| Allocation rule | Removed `route_items::effective_item_amount` and promoted `domain::paydays::effective_allocation_amount` as the single authoritative definition, re-exported from `domain` and `domain::history`. |
| Payday summary and available balance | Extracted pure `domain::paydays::compute_payday_summary` and `compute_available_balance`. `services/paydays.rs` uses `compute_payday_summary` for Payday detail totals. `services/budgets.rs` replaces its duplicate SQL available balance subquery with `services/common::open_payday_available_balance`, keeping the existing `TransactionBehavior::Immediate` boundary and semantics. |
| Payday slot scheduling | Moved pure `clamp_day` and `next_scheduled_slot` into `domain::paydays`, removing the `route_items` import of `paydays`. |
| Default syncing | `defaults::sync_templates_into_payday` uses `common::list_open_payday_ids` and no longer imports `paydays`. `paydays::sync_defaults_to_payday` wraps it and returns `PaydayDetail`, preserving the public `services::sync_defaults_to_payday` signature. |
| Error mapping | Centralized `NOT_FOUND`, `CLOSED`, `NOT_LATEST_CLOSED`, `HAS_PAID_BILLS`, `IMMUTABLE_CURRENCY`, and `STALE_REVISION` mapping in `common::map_service_err`. Fixed `TEMPLATE_NOT_FOUND` to return `"Template not found"`, matching pre Batch 2 behavior and sibling handlers. |
| SQL projections and helpers | Consolidated `PAYDAY_COLUMNS`, `row_to_payday`, `TEMPLATE_COLUMNS`, `row_to_template`, `paydays::clean_breakdown_json`, and `defaults::normalize_installments`. |
| Shared transitions | Kept `route_items::apply_item_done_transition` and `completion_counted` intact for both `/done` and `/pay` transaction flows. |

## Historical Currency Follow-Ups (Scoped Out of Batch 2)

No multicurrency redesign is performed in this batch. The following items are recorded for a dedicated follow-up before release:

1. **Linked bill payments:** Confirm how `transactions.currency` should be validated or surfaced when linked to a Payday route item whose parent `paydays.currency` differs or is legacy `NULL`.
2. **Payday detail:** Pre-0023 paydays carry `currency = NULL`, so child `payday_incomes` and planned `route_items` inherit unknown currency until confirmed via `POST /api/v1/paydays/{id}/confirm-currency`. Linked payment totals (`actual_paid_total`) on Payday detail do not yet isolate or flag mixed-currency `transactions.currency` rows.
3. **History aggregation (`services/history.rs`):** `get_history_summary` currently sums `payday_incomes.amount`, `route_items`, and linked `transactions.amount` across all paydays without grouping by `paydays.currency` or checking `transactions.currency` against `paydays.currency`. Multi-currency workspaces need currency-isolated History totals or explicit unavailable states in a dedicated follow-up batch.
