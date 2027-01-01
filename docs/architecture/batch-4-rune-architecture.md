# Batch 4: Rune Desktop Architecture Refactoring

This document records the extracted modules, composed state structs, typed API requests, `WorkerEvent` delegation, dependency direction, and verification results for Batch 4 (stacked on PR #15 `7f95a08`).

## Dependency Direction

```mermaid
flowchart TD
    Main["main.rs (State, setup, poll, view)"]
    StateMod["state.rs (SessionState, UpdaterState, ReviewState, HistoryState)"]
    Features["features/*_actions.rs (Payday, Spending, Admin actions and event handlers)"]
    Views["views/* (rendering only)"]
    Format["format.rs / prefs.rs / types.rs"]
    Api["api.rs (typed request structs and HTTP client)"]
    Assets["theme.rs / palettes.rs / icons.rs"]

    Main --> StateMod
    Main --> Features
    Main --> Views
    Main --> Format
    Main --> Api
    Features --> Api
    Features --> Format
    Features --> StateMod
    Views --> Format
    Views --> StateMod
    Views --> Assets
    Prefs["prefs.rs"] --> Assets
```

No feature module imports from `views/`. No global mutable state or new crates were introduced.

## Summary of Changes

| Area | Change |
| :--- | :--- |
| Formatting and prefs | Extracted `funding_label`, `currency_symbol`, `group_digits`, `format_money`, and `format_short_money` to `desktop-rune/src/format.rs`. Extracted local appearance JSON persistence to `desktop-rune/src/prefs.rs`. |
| Typed mode enums | Added `desktop-rune/src/types.rs` with `SpendingMode` and `BudgetParticipation`, replacing magic numeric `u8` fields (`spending_mode` and `exp_budget_mode`). |
| Composed state structs | Added `desktop-rune/src/state.rs` with `SessionState`, `UpdaterState` (`UpdateStage`), `ReviewState`, and `HistoryState`, composed inside root `State`. Feature drafts, selections, loading flags, error banners, and stale-response request IDs live on their owning struct. |
| Typed API request structs | Replaced 7 to 20 positional argument signatures in `desktop-rune/src/api.rs` with `PayItemRequest`, `LinkTransactionRequest`, `CreateExpenseRequest`, and `UpdateExpenseRequest`, backed by pure body builders and `typed_request_structs_preserve_omitted_null_zero_and_revisions`. |
| Feature action modules and `WorkerEvent` delegation | Extracted Payday, Spending, and Admin mutations into `desktop-rune/src/features/payday_actions.rs`, `spending_actions.rs`, and `admin_actions.rs`. Delegated `WorkerEvent::{SpendingReviewLoaded, Backups, ServerSettings, AdminResult}` handling from `main.rs` to `apply_spending_review_loaded`, `apply_admin_backups`, `apply_admin_server_settings`, and `apply_admin_result`. `HistoryYearLoaded` delegates to `apply_history_year_loaded`. |

## Intentional Remaining Structure and Limitations

- **Demo vs Live financial authority:** `views/spending.rs` keeps server-authoritative `budget_net_spent` / `budget_remaining` in Live mode and uses local `spent_cents()` / `spending_left_cents()` only for Demo mode. Local Payday summary helpers (`planned_cents`, `routed_cents`, `unpaid_cents`, `unallocated_cents`) remain for Demo mode and immediate UI feedback while refreshed server snapshots replace state in Live mode.
- **Historical currency follow-ups:** Linked bill payment currency mismatches, Payday detail `actual_paid_total` currency isolation, and History multi-currency aggregation remain recorded for their dedicated correctness batch before release.
- **Untouched modules:** `palettes.rs` (42 palettes, 0 diff lines), `icons.rs`, `theme.rs`, `updater.rs`, backend code, database migrations, and Web files were not changed.
- **Platform verification:** macOS headless tooling scenes, locked release builds, and live local API checks against a disposable SQLite database passed. Native Linux interactive runtime verification requires a Linux host or CI runner and was not run on this macOS machine.

## Verification Results

- `cargo clippy --locked --all-targets -- -D warnings`: PASS (0 warnings, 0 errors).
- `cargo test --locked`: PASS (45/45, including `typed_request_structs_preserve_omitted_null_zero_and_revisions`, `logout_and_reset_clear_spending_review_and_invalidate_inflight_requests`, `history_year_req_id_ignores_stale_overlapping_responses`, and `appearance_prefs_round_trip_and_fallback_unknown_palette`).
- `cargo build --release --locked`: PASS.
- `cargo build --features tooling --locked`: PASS.
- Headless scene comparison (`payday`, `payday-light`, `spending`, `history`, `settings`, `admin`): 6/6 byte-for-byte identical SHA-256 hashes before and after refactoring.
- Authenticated live API verification against the Batch 2 backend binary (`docs/architecture/batch-4-evidence/live-api-verification.json`): PASS for admin/user login, Payday pay with explicit `"0"` quantity, stale revision `409`, `undo-pay` (`204`), Spending expense create with explicit `"0"` then clear with `null`, refund create (`201`), History summary year `2026`, and logout session isolation (`401` on subsequent `/api/v1/paydays`).
