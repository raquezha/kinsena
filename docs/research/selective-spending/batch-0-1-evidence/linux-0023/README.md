# Migration `0023_payday_currency` & Payday Currency Ownership Evidence (PR #13)

- **PR:** https://github.com/raquezha/kinsena/pull/13
- **Prior Linux acceptance evidence:** [../linux/README.md](../linux/README.md) (`c80f6dd`, preserved intact)
- **Branch:** `refactor/batch-0-1-budget-domain`

## Summary of Correction

1. **Additive Migration `0023_payday_currency`:** [backend/src/db/migrations.rs](../../../../backend/src/db/migrations.rs) adds nullable `currency TEXT` to `paydays`.
   - New paydays persist their explicit currency (or configured `settings.currency` validated via `domain::currency::parse_currency`).
   - Existing pre-0023 paydays remain `currency = NULL` (never guessed from `settings.currency` or transactions).
   - `POST /api/v1/paydays/{id}/confirm-currency` enables optional one-time confirmation of legacy `NULL` paydays without blocking normal Payday workflows.
   - `reopen_payday`, `finish_payday`, and `update_payday` preserve `paydays.currency`.
2. **Authoritative Variance Isolation:** [backend/src/domain/budgets.rs](../../../../backend/src/domain/budgets.rs) (`compute_payday_variance`) now accepts `payday_currency: Option<&str>` and computes planned-vs-actual variance only when `budget_currency`, `payday_currency`, and `actual_currency` are all known and compatible. Otherwise, `plannedTotal`, `actualTotal`, `variance`, and per-bill `variance` return `None`.
3. **Cross-Platform UI Parity:** Both Web ([spending/page.tsx](../../../../web/src/app/(app)/spending/page.tsx)) and Rune ([views/spending.rs](../../../../desktop-rune/src/views/spending.rs)) format planned bill amounts using `paydayCurrency` when known (showing `"plan unavailable"` when `NULL`), and display `"Currency mismatch"` / `"Variance unavailable"` when variance is `None`.
4. **Rune DTO Cleanup:** Removed the unused `BudgetRecap.recorded_by_currency` field (and `#[expect(dead_code)]`) from [desktop-rune/src/api.rs](../../../../desktop-rune/src/api.rs) and [desktop-rune/src/main.rs](../../../../desktop-rune/src/main.rs).

## Verification Results

- **Backend tests (`cargo test --locked`):** PASS across all unit and integration suites, including [migration_0023_payday_currency.rs](../../../../backend/tests/migration_0023_payday_currency.rs) (PHP Payday + USD budget + USD expense, legacy v22->v23 upgrade, backup preservation, finish/reopen, settings changes, and one-time confirmation).
- **Rune strict Clippy (`--locked --all-targets -- -D warnings`) & unit tests:** PASS (0 warnings/errors, 44/44 unit tests).
- **Web unit tests, ESLint, `build:export`:** PASS (213/213 unit tests, 0 ESLint errors).
- **Authenticated Web Playwright & Rune Xvfb (`verify-0023.py`):** PASS — verified pre-0022/0023 upgrade, existing budget confirmation persistence, and cross-currency PHP Payday + USD budget Recap rendering (`web-cross-currency-recap-unavailable.png`, `rune-cross-currency-recap-unavailable.png`).

## Broader Historical Currency Observations (Out of Scope)

- `payday_incomes`, `route_items`, and `history` summaries (`backend/src/services/history.rs`) do not yet carry per-income or per-item currency columns; when `paydays.currency` is `NULL` on pre-0023 rows, history totals remain un-converted legacy aggregates. Deferred outside this batch.

## Final Verdict

**PASS** — All Batch 0 & 1 budget currency isolation, Payday currency ownership (`0023_payday_currency`), cross-platform parity, strict Clippy, migration integrity, and authenticated runtime checks pass.
