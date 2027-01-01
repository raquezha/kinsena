# API & Architecture

Kinsena compiles to one Rust binary (`kinsena-server`) that serves:

- `/api/v1/*`: Authenticated REST API (`axum` + `rusqlite`)
- `/docs`: Interactive Scalar OpenAPI 3.1 explorer
- `/openapi.json`: OpenAPI 3.1 JSON specification generated via `utoipa`
- `/`: Static Next.js 16 export (`web/out`)

Backend, Web, and Rune desktop clients are upgraded together as a coordinated release. `backend/tests/batch6_contracts.rs` validates serialized HTTP responses and error payloads directly against the live `/openapi.json` schema.

## Shared Financial Calculations and Currency Authority

All authoritative financial rules live in pure modules under `backend/src/domain/`:

- `domain/paydays.rs`: `effective_allocation_amount`, `compute_payday_summary` (with nullable `actual_paid_total` and `mismatched_payment_count`), `compute_available_balance`, and payday slot scheduling.
- `domain/budgets.rs`: `compute_budget_totals`, `compute_payday_variance`, top categories, `LEGACY_UNKNOWN` vs `CONFIRMED` status, and three state `resolve_budget_participation`.
- `domain/history.rs`: `compute_history_summary` with optional `currency` filter, `available_currencies`, `has_mixed_currencies`, `unknown_currency_count`, and per currency `currency_totals`. Scalar totals and nested aggregates clear to `None` / empty when currencies are mixed or unconfirmed.
- `domain/currency.rs`, `domain/money.rs`, `domain/dates.rs`, `domain/measurements.rs`: ISO 4217 validation, `MAX_AMOUNT_CENTS`, canonical `YYYY-MM-DD` validation, and exact thousandths quantity parsing.

## AI-Readable Documentation

- **API spec:** Point tools to `/openapi.json` on your running server.
- **Human & agent docs:** Point tools to [`llms.txt`](llms.txt) (concise index) or [`llms-full.txt`](llms-full.txt) (full markdown context).

## Key Frontend Views

- **Payday (`/`)**: Checklist routing, money in, segmented hero progress bar (`LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS`), drag and keyboard reorder, legacy payday currency confirmation, and optional linked Spending flows.
- **Spending (`/spending`)**: Optional tracker with `Entries`, `Categories`, and `Review` tabs, `RecapSheet`, `CategoryReviewSheet` (with focus restoration), payment method, quantity/unit/billing period fields, and legacy budget currency confirmation.
- **History & Insights (`/history`)**:
  - `Overview`: Finished payday snapshots, activity log (human readable labels), and reopen latest payday.
  - `Insights`: Server summarized charts (`PaydayTrendChart` discrete stacked bars, `FreeRateChart`, `MonthlyTotals`, `DivergingVarianceChart`, `ExpectedVarianceCard`, `AllocationChart`, `DestinationRankingChart`, and `InstallmentProgressCard`) driven by shared year `<Select>` state and authoritative currency.
- **Defaults (`/defaults`)**: Compact aligned list of recurring templates with inline installment progress bars, destination creation/editing, empty state, and diff preview sync into open paydays.
- **Calendar (`/calendar`)**: Year schedule with weekend/holiday shifts and one line payday summaries using record currency.
- **Settings (`/settings`)**: Four tabs (`Appearance`, `Pay schedule`, `Destinations`, `Account`) covering theme, 42 light/dark palettes, Spending/Toby toggles, holiday switches, destinations with separated legacy opening balances, updates, profile, and logout.
- **Admin (`/admin`)**: Five tabs (`Users`, `Security`, `Server`, `Backups`, `Settings`). Admin sessions receive `403 Forbidden` on all financial routes.
- **Desktop (`desktop-rune/`)**: Native Rust client sharing the same `/api/v1/*` endpoints, `backend/assets/brands.json`, `backend/assets/lucide-icons.json`, and generated palettes. See [Desktop (Rune)](desktop.md).

## Codebase Map

```text
backend/
  src/api/            Axum v1 handlers, utoipa schemas, Scalar /docs
  src/auth/           default admin/admin bootstrap, Argon2 hashes, sessions, rate limit, 3-year demo seed
  assets/             brands.json and lucide-icons.json (single source of truth for Web and Rune)
  src/db/             SQLite pool, idempotent migrations (v1 to v23), self-healing column repair
  src/domain/         pure paydays, budgets, history, spending, currency, money, dates, measurements
  src/icons/          server-side brand and category icon lookup
  src/services/       acyclic modules: paydays, route_items, defaults, destinations, budgets, transactions, history, settings, activity, common
  tests/              migration (including 0022 and 0023), batch6_contracts, phase 1 to 4, and isolation tests
web/
  src/app/            Next.js 16 App Router static pages
  src/features/       payday/, spending/, and history/ feature modules and grouped charts
  src/components/     UI shell, ResponsiveSheet, FormField, MeasurementFields, EmptyState, PaydayCurrencyConfirm
  src/lib/            API client, currency.ts, dates.ts, 42 color palettes, live SSE sync, types.ts
  scripts/            build-export.mjs static export helper
desktop-rune/
  src/                main.rs, state.rs, api.rs, format.rs, prefs.rs, types.rs, features/, views/, icons.rs, theme.rs, palettes.rs
  assets/             Bundled Google Sans Flex variable font and resting Toby RGBA sprite
  updates/            Zero-dependency Ed25519 sign/verify CLI for desktop releases
docs/                 Zensical docs site, historical architecture records, research, and evidence
deploy/               Compose file, systemd units, backup.sh, restore.py, SSH deploy gates
```
