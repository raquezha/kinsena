# Batch 6: Shared Contracts, Currency Authority, and Final Integration

- Worktree: `/Users/raquezha/RQZ/personal/kinsena-batch-6`
- Branch: `refactor/batch-6-shared-contracts` (stacked draft PR targeting PR #17, `0ecc87f`)
- Baseline: PR #17 (`refactor/batch-5-ui-ux-polish`, personally approved)
- Database migrations added: **None** (schema stays at v23; existing nullable `paydays.currency` and `spending_budgets.currency` columns are reused)
- Approved Batch 5 UI layouts, all 42 palettes, Admin, and Login: **preserved**

## Final Verdict

**Accepted with explicitly documented release gates.**

All P0 and P1 currency-authority, destination-balance, History aggregation, and API contract verification items are implemented and verified across the Rust backend, Web TypeScript client, and Rune desktop client. Three external verification gates remain before final release:

1. **Physical-device mobile touch drag (Web):** Synthetic CDP touch events do not reliably reproduce native iOS Safari / Android Chrome `motion/react` `Reorder.Item` pointer capture. Full keyboard reorder (`ArrowUp` / `ArrowDown`) is verified.
2. **Authenticated native Linux Rune runtime verification:** Carried forward from Batch 4 as a release gate under `Xvfb` against disposable SQLite databases.
3. **Optional future opening-balance currency migration:** If users need to lock an account's legacy `opening_balance` to a specific currency independently of transactions, add a separate additive nullable column (`0024_destination_currency`) in a future release.

## 1. Architecture and Ownership Boundaries

```mermaid
flowchart LR
  subgraph Backend["Rust Backend (authoritative)"]
    API["api/ (axum + utoipa /openapi.json)"]
    SVC["services/ (SQLite IMMEDIATE tx)"]
    DOM["domain/ (pure math: paydays, history, budgets, spending, currency)"]
    DB["db/migrations.rs (SQLite v23, FK enforced)"]
    API --> SVC
    SVC --> DOM
    SVC --> DB
  end

  subgraph Clients["Clients (coordinated upgrade)"]
    WEB["web/ (Next.js 16 static export, types.ts)"]
    RUNE["desktop-rune/ (Rust + Rune, api.rs)"]
  end

  WEB -->|"JSON + Bearer/Cookie"| API
  RUNE -->|"JSON + Bearer"| API
```

- **Backend `domain/`:** Sole owner of financial calculation rules (allocation math, payday summary currency checks, history currency separation, budget variance, measurement parsing).
- **Backend `services/`:** Enforces atomic SQLite transactions (`BEGIN IMMEDIATE`), revision checks, currency inheritance, and cross-currency link rejection.
- **API contract ownership:** `utoipa` generates `/openapi.json` from the live Rust DTOs. `backend/tests/batch6_contracts.rs` verifies actual serialized HTTP responses and error bodies against `/openapi.json`. Neither Web nor Rune uses generated client code.
- **Client responsibilities:** Both clients mirror only the fields they consume (Rune is intentionally not forced to declare unused backend fields). Presentation formatting lives in Web `web/src/lib/` and Rune `desktop-rune/src/format.rs`.

## 2. Financial Correctness Fixes Implemented

1. **Parent Payday currency is authoritative (`pay_and_check_item`):**
   - Replaced `SELECT currency FROM settings LIMIT 1` in `backend/src/services/transactions.rs` with parent `paydays.currency` lookup inside the `BEGIN IMMEDIATE` transaction.
   - Changing `settings.currency` after creating a payday no longer corrupts linked payments.
   - Legacy `currency: NULL` paydays reject payment recording with HTTP 400 (`Confirm this payday's currency before recording payments.`).
2. **Cross-currency expense link rejection (`link_transaction_to_item`):**
   - Loads both `transactions.currency` and `paydays.currency` atomically.
   - Rejects linking against an unconfirmed (`NULL`) payday with HTTP 400.
   - Rejects linking mismatched currencies with HTTP 400 (`Expense currency does not match this payday's currency.`).
3. **Payday summary currency safety (`compute_payday_summary`):**
   - Added `actual_paid_currency` to `RouteItem` and `PaydayItemSummaryInput`.
   - `PaydaySummary.actual_paid_total` is now `Option<i64>`: returns `None` when linked payments exist and either `payday.currency` is unknown or any linked payment uses a different currency.
   - Added `mismatched_payment_count` for explicit UI diagnostics.
4. **Destination opening balance separation (`list_destinations`):**
   - Preserves legacy `opening_balance` separately with `opening_balance_currency_known: false`.
   - Sets `current_balance: None` so unknown-currency opening balances are never blended with confirmed transactions.
   - Added `balances_by_currency: Vec<DestinationCurrencyBalance>` computed strictly from non-deleted transactions grouped by normalized currency.
5. **History aggregation currency safety (`compute_history_summary`):**
   - Added optional `currency` query filter on `GET /api/v1/history/summary`.
   - Added `available_currencies`, `has_mixed_currencies`, `unknown_currency_count`, and per-currency `currency_totals`.
   - Top-level `received_total`, `checked_allocation_total`, `actual_paid_total`, `average_received`, `free_total`, `average_free`, `is_over_allocated`, and `free_rate_pct` become `None` whenever currencies are mixed or unknown.
   - Clears `destination_ranking` and `cutoff_comparison` on mixed/unknown sets to prevent cross-currency ratios or rankings, while preserving all nonmonetary counts (`finished_count`, `open_with_activity_count`, `coverage`).

## 3. OpenAPI and Client Contract Alignment

- **Decision:** Skip `openapi-typescript` code generation and keep hand-written `web/src/lib/types.ts` and `desktop-rune/src/api.rs`.
- **Verification:** Added `backend/tests/batch6_contracts.rs` covering:
  - Live `/openapi.json` schema properties for `Payday`, `PaydaySummary`, `Destination`, and `HistorySummary`.
  - Error body shape (`{ "error": "..." }`) on HTTP 401/400.
  - Settings currency change after Payday creation.
  - Legacy `NULL` payday rejection before confirmation and mismatch rejection after confirmation.
  - Destination opening balance isolation with mixed PHP and USD transactions.
  - Mixed and unknown-currency History summary behavior with per-currency totals and nonmonetary counts preserved.
- **Web (`web/`):** Added `Payday.currency`, `DestinationCurrencyBalance`, nullable `PaydaySummary.actualPaidTotal`, nullable `HistorySummary` scalar totals, and inline mixed-currency summary text under `TOTAL RECEIVED` in `history/page.tsx`.
- **Rune (`desktop-rune/`):** Added `Payday.currency`, `HistoryCurrencyTotal`, nullable `HistorySummary` totals, and nullable `Destination.current_balance`. Handled `None` honestly (`"Mixed"` / `"Unconfirmed"`) in `views/history.rs` and `views/settings.rs`.

## 4. Coordinated Upgrade Notes

- Backend, Web static export, and Rune desktop client must be upgraded together because `HistorySummary` totals, `PaydaySummary.actualPaidTotal`, and `Destination.currentBalance` are now nullable when currency cannot be verified.
- No database migration runs between v23 (Batch 5) and Batch 6. Legacy `NULL` currency rows remain untouched until explicitly confirmed by the user.

## 5. Verification Results

| Check | Result |
|---|---|
| `cargo clippy --manifest-path backend/Cargo.toml --locked --offline --all-targets -- -D warnings` | **PASS** (0 warnings) |
| `cargo test --manifest-path backend/Cargo.toml --locked --offline` | **PASS** (including 5/5 in `batch6_contracts`) |
| `cargo build --manifest-path backend/Cargo.toml --release --locked --offline` | **PASS** |
| `npx --prefix web tsc -p web/tsconfig.json --noEmit` | **PASS** (0 errors) |
| `npm --prefix web run test:unit` | **PASS** (215/215 passed) |
| `npm --prefix web run lint` | **PASS** (0 errors, 2 pre-existing warnings) |
| `npm --prefix web run build:export` | **PASS** (11/11 static pages exported) |
| `cargo +1.99.1 clippy --manifest-path desktop-rune/Cargo.toml --locked --offline --all-targets -- -D warnings` | **PASS** (0 warnings) |
| `cargo +1.99.1 test --manifest-path desktop-rune/Cargo.toml --locked --offline` | **PASS** (45/45 passed) |
| `cargo +1.99.1 build --manifest-path desktop-rune/Cargo.toml --release --locked --offline` | **PASS** |
| Authenticated Web runtime checks (PHP records under USD settings, mixed 2027 History, zero & nonzero opening balance Destinations) | **PASS** (6/6 assertions, 4 checksummed screenshots in `docs/architecture/batch-6-evidence/SHA256SUMS.txt`) |

## 6. Post-Review Corrections (PR #18)

- **Authoritative currency presentation (Web & Rune):** Derived `historyCurrency` from the active year's confirmed records instead of global `settings.currency`. Verified `2026` PHP records show `₱50,000.00` / `₱50k` across KPI, `PaydayTrendChart`, `DivergingVarianceChart`, and `ExpectedVarianceCard` even after switching settings to `USD`.
- **No blended History nested aggregates:** Cleared `monthly_totals` and `yearly_totals` on mixed/unknown sets in `backend/src/domain/history.rs`. Web pauses Insights charts and displays per-currency totals instead of blending.
- **Usable Destination balances:** Zero opening balance accounts with one confirmed currency return exact `current_balance` and `current_balance_currency`. Nonzero opening balance accounts preserve `opening_balance` separately (`unconfirmed`, no false symbol) alongside `balances_by_currency` in both Web and Rune.
- **Dead-code suppression cleanup:** Removed the newly introduced `#[allow(dead_code)]` on `HistoryCurrencyTotal` and the existing `#[allow(dead_code)]` on `DestinationRow.opening_balance` in Rune now that both are actively rendered.
- **Legacy Payday currency confirmation UI (Web & Rune):** Added reusable `web/src/components/payday-currency-confirm.tsx` (wired into active Payday, History detail sheet, and Calendar detail sheet) and Rune `confirm_payday_currency` banner on `views/payday.rs`. Never preselects `settings.currency`, warns confirmation is permanent, supports explicit cancel without mutation, and refreshes data after confirmation.
- **Detail-view currency formatting:** Added shared `formatMoneyOrUnconfirmed` in `web/src/lib/currency.ts` and updated active Payday, Calendar preview/sheet, and History detail sheet to use `detail.payday.currency` (plain amounts with `(unconfirmed)` when `null`, preserving masking). Verified 7/7 end-to-end checks including recording a PHP payment after confirming a legacy payday while global settings are `USD`.

## 7. Coordinated Release Order

1. Verify staging copy of a legacy database (confirm legacy `currency: NULL` paydays/budgets, verify PHP history keeps `₱` after switching settings to `USD`, run `PRAGMA integrity_check` and `PRAGMA foreign_key_check`) **before** production deployment.
2. Complete authenticated native Linux Rune runtime test (Linux machine) and physical mobile touch drag test (iPhone 12).
3. Merge PRs #12 through #18 in dependency order preserving commit ancestry.
4. Back up production `kinsena.db` and `kinsena.workspaces/`, then deploy backend, Web static export, and matching Rune release together.

## 6. Remaining Technical Debt and Deferred Items

- Existing `destinations` table has no `currency` column for `opening_balance`. Deferring `0024_destination_currency` keeps Batch 6 migration-free while eliminating silent blending.
- Rune retains intentional `#[allow(dead_code)]` annotations on deserialized response structs where only a subset of fields is displayed; this is not contract drift.
- Web still has minor client-side helper reuse (`effectiveItemAmount` for single-row display and legacy fallback charts when `HistorySummary` is absent); safe to consolidate gradually without changing behavior.
- Physical-device mobile touch drag verification and authenticated native Linux Rune `Xvfb` runtime checks remain open external release gates.
