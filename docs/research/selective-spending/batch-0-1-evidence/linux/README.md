# Batch 0 & 1 Linux Acceptance Evidence (PR #13)

- **PR:** https://github.com/raquezha/kinsena/pull/13
- **Evaluated base commit:** `92a44d43e3ab3ee316c3c6390f3655264197b785`
- **Branch:** `refactor/batch-0-1-budget-domain`
- **Fix applied during acceptance:** [desktop-rune/src/api.rs](../../../../desktop-rune/src/api.rs) (`#[expect(dead_code)]` on `BudgetRecap.recorded_by_currency` and removed needless borrow on `serde_json::json!` in `confirm_budget_currency`) so strict Rune Clippy passes.

## Required Verification Results

1. **Rune strict Clippy (`--locked --all-targets -- -D warnings`):** PASS (0 warnings, 0 errors).
2. **Backend test suite (`cargo test --locked`):** PASS (all unit and integration suites, including `migration_0022_budget_currency`).
3. **Web unit tests, ESLint, and static export (`test:unit`, `lint`, `build:export`):** PASS (213/213 unit tests, 0 ESLint errors).
4. **Authenticated Playwright tests (mobile `390x844`, tablet `820x1024`, desktop `1440x1000`):** PASS (`web-run/`).
5. **Authenticated Rune runtime tests on Linux (`xvfb-run` `1440x900x24`):** PASS (`rune-run/`).
6. **Pre-0022 database fixture & migration:** PASS (`fixture.py`, `run-acceptance.py`). Upgrading an actual v21 SQLite database preserved all historical transaction rows, kept `spending_budgets.currency = NULL` (`LEGACY_UNKNOWN`), and returned `null` for derived totals.
7. **Pre-confirmation Payday & independent expense recording:** PASS (`api-verification.json`). Ordinary Payday item completion and independent expenses (`autoBudget: false` and default `autoBudget` when only a legacy budget exists) succeeded; explicit attachment to an unconfirmed legacy budget was rejected with HTTP `400`.
8. **Persistence across backend & client restarts:** PASS. Confirming `PHP` persisted across backend restarts for both Playwright and a fresh Rune process.
9. **Mixed currencies, exclusions, edits, refunds, and historical preservation:** PASS (`api-verification.json`). Confirmed `PHP` budget excluded `USD` entries, `autoBudget: false` excluded `PHP` entries, edits preserved `budgetId` and rejected currency changes (`400`), refunds never auto-matched while explicit `budgetId` refunds reduced `netSpent`, and historical rows remained untouched.

## Targeted Financial Verification (`compute_payday_variance`)

- **Inspection:** `backend/src/domain/budgets.rs::compute_payday_variance` receives `budget_currency: Option<&str>` and `actual_currency` per bill, but receives **no planned currency**. In `backend/src/db/migrations.rs`, neither `paydays` nor `route_items` stores a `currency` column. Therefore, `compute_payday_variance` **assumes** `planned_amount` is denominated in `budget_currency`.
- **Reproduction (`api-verification.json`):** A Payday planned in `PHP` (`300000` centavos) was linked to a `USD` budget (`currency = "USD"`) with a `USD` actual expense (`5000` cents). `GET /api/v1/spending/budgets/{id}/recap` returned `isCurrencyMismatch: false` and `variance: -295000` (`5000 - 300000`), subtracting PHP centavos from USD cents.
- **Limitation & Proposed Safe Treatment (no unapproved migration):** Historical `paydays` and `route_items` lack persisted currency, and guessing from `settings.currency` is unsafe because workspace currency is mutable. In a follow-up approved batch:
  1. Add an additive nullable `currency TEXT` column on `paydays` (leaving legacy rows `NULL`).
  2. Pass `payday_currency: Option<&str>` into `compute_payday_variance`.
  3. Return `None` for `planned_total`, `actual_total`, `variance`, and per-bill `variance` whenever `payday_currency` is `None` or mismatches `budget_currency` or `actual_currency`, displaying `"Variance unavailable"` in Web and Rune.

## Verdict

- **Batch 0 & 1 acceptance:** **CONDITIONAL PASS** — All migration `0022_budget_currency`, legacy budget confirmation, persistence, mixed-currency isolation, Web Playwright (mobile/tablet/desktop), Rune Xvfb, and strict Clippy checks pass. **One confirmed domain limitation remains open for follow-up approval:** `compute_payday_variance` assumes planned Payday amounts share the linked budget's currency because `paydays` has no `currency` column yet.
