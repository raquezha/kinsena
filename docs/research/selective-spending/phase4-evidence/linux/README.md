# Phase 4 Final Linux Acceptance Gate

- **Audited code commit evaluated:** `ef76afaf4041abc1376a3d6fb1dcaa0e3bdcc76c` (`feat/phase4-review-and-history-labels`, PR #12; lint cleanup at `4b84b35`, UI subtitle fix at `ef76afa`)
- **Environment:** [environment.txt](environment.txt) (`Linux 7.2.11-arch1-1 x86_64`, `rustc 1.99.1`, `cargo 1.99.1`, `node v22.22.3`, `tesseract 5.5.6`, `Python 3.14.10`, `Xvfb :97`)

## Confirmed Defects Found & Fixed

- **Rune `update_expense` data loss on untouched `note`, `destinationId`, and `toDestinationId`** (`backend/src/domain/spending.rs`, `backend/src/services/spending.rs`, `web/src/lib/types.ts`, `desktop-rune/src/api.rs`, `desktop-rune/src/main.rs`):
  - `desktop-rune/src/api.rs::update_expense` previously hardcoded `note: ""` and omitted `destinationId` / `toDestinationId`, while `backend/src/domain/spending.rs::ReviewEntry` omitted `destinationId` / `toDestinationId`. Editing an existing expense from Rune `Entries` or `Review` wiped `note`, `destinationId`, and `toDestinationId`.
  - Preserved `note`, `destinationId`, and `toDestinationId` across `ReviewTransactionInput`, `ReviewEntry`, `SpendingEntry`, `ExpenseRow`, `EditExpenseMeta`, `start_edit_expense`, `add_expense`, `UpdateEntryBody`, and `update_expense`.
  - Added save-level HTTP regression test `tests::editing_review_expense_saves_untouched_note_destination_and_meta` in `desktop-rune/src/main.rs`.
- **Rune strict Clippy & Web `History` hook lint (`4b84b35`):**
  - Resolved all 31 strict Clippy findings across `desktop-rune/src/` (0 `#[allow(...)]`, 0 lint-config weakenings) and removed unused `summaryRowById` from `detailsFor` `useCallback` dependencies in `web/src/app/(app)/history/page.tsx`.
- **Rune `Spending review` subtitle clipping at `900x720` (`ef76afa`):**
  - Wrapped the `Spending review` subtitle into two concise lines in `desktop-rune/src/views/spending.rs` so narrow `900x720` windows display the full copy without clipping.

## Automated & Build Gates

| Component | Command | Result |
|---|---|---|
| Backend tests | `cargo test --manifest-path backend/Cargo.toml --locked` | **PASS** (85 passed, 0 failed) — [backend-tests.log](logs/backend-tests.log) |
| Backend strict Clippy | `cargo clippy --manifest-path backend/Cargo.toml --locked --all-targets -- -D warnings` | **PASS** (0 warnings) — [backend-clippy.log](logs/backend-clippy.log) |
| Rune tests | `cargo test --manifest-path desktop-rune/Cargo.toml --locked` | **PASS** (43 passed, 0 failed) — [rune-tests.log](logs/rune-tests.log) |
| Rune strict Clippy | `cargo clippy --manifest-path desktop-rune/Cargo.toml --locked --all-targets -- -D warnings` | **PASS** (0 errors, 0 warnings) — [rune-clippy.log](logs/rune-clippy.log) |
| Web unit tests | `npm --prefix web run test:unit` | **PASS** (213 passed, 0 failed) — [web-tests.log](logs/web-tests.log) |
| Web TypeScript & ESLint | `cd web && npx tsc --noEmit && npm run lint` | **PASS** (`tsc`: 0 errors; `eslint`: 0 errors, 2 pre-existing warnings) — [web-eslint.log](logs/web-eslint.log) |
| Web static export | `npm --prefix web run build:export` | **PASS** — [web-build.log](logs/web-build.log) |
| Release builds | `cargo build --manifest-path backend/Cargo.toml --release --locked` & `cargo build --manifest-path desktop-rune/Cargo.toml --release --locked` | **PASS** |

## Runtime Verification (`Xvfb :97` & Playwright, Disposable SQLite)

- **Web Playwright ([web-runtime.cjs](web-runtime.cjs)):** Authenticated mobile (`390x844`), tablet (`820x1024`), and desktop (`1440x1000`) verification of `Spending` -> `Review`, `Budget spending` vs `Recorded expenses`, `PHP`/`USD` mixed-currency selector, `Electricity` category filter + `ResponsiveSheet` drill-down (`6 records`, `₱1,265.00`, `851 kWh`), real dark-mode toggle via `Settings -> Dark` (`PaletteProvider` tokens), `History` `Insights` labels, and two-user session isolation (`phase4a` -> `phase4b`). Results: [web-results.json](web-run/web-results.json), [web-http-trace.json](web-run/web-http-trace.json).
- **Linux Rune ([rune-runtime.py](rune-runtime.py)):** Authenticated native Rune binary on `Xvfb :97` verifying:
  - `History` `Insights` 26+ paydays chart layout at `1280x900` and `900x720` without overflow.
  - `Spending` -> `Review` comparison strip, compatible unit totals (`993.75 kWh · -0.625 kg · 0 m³`), cost-only vs measured counts (`9 of 11 measured · 2 cost-only`), multi-month excluded notice, `PHP`/`USD` switcher, `Electricity` monthly series with `Not recorded` / `Unknown` gaps, and `From`/`To`/`Apply` date filter.
  - Editing historical-budget `Old Utility` (`180.00 -> 195.00`) from `Review`: `PUT /api/v1/transactions/2` ([http-trace.json](rune-run/http-trace.json)) preserved `note: "Keep untouched memo"`, `destinationId: 1`, `toDestinationId: 2`, `currency: "PHP"`, `budgetId: 1`, `occurredOn: "2026-06-15"`, `routeItemId: null`, `revision: 0 -> 1`, `95.5 kWh`, `2026-06-01..2026-06-30`.
  - Two-user session isolation (`phase4a` -> `Logout` -> `phase4b`: `UserB Secret` visible, zero `phase4a` leakage).

## Evidence & Checksums

- **Previous macOS evidence preserved:** `docs/research/selective-spending/phase4-evidence/macos/` (verified via `sha256sum -c SHA256SUMS.txt`).
- **Linux evidence checksums:** [SHA256SUMS.txt](SHA256SUMS.txt)
