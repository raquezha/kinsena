# Phase 1 Linux Complete Runtime Verification

- **Tested commit:** `9cc318e46f89852d0dd529fdaef78708b5f84b1a` (`9cc318e` on `feat/phase1-financial-correctness`, PR #9)
- **Environment:** [environment.txt](environment.txt) (pinned Rust `1.99.1`, Node `v22.22.3`, Playwright `1.66.1`, `Xvfb`, `xdotool`, `tesseract 5.5.6`)
- **Historical evidence:** All 124 historical artifacts and [../SHA256SUMS.txt](../SHA256SUMS.txt) are preserved unchanged.

## Automated & Build Gates

| Component | Command | Result |
|---|---|---|
| Backend tests | `cargo test --manifest-path backend/Cargo.toml --locked` | **PASS** (61 passed, 0 failed; includes 7 migration tests) |
| Backend Clippy & release | `cargo clippy --locked --all-targets` & `cargo build --release --locked` (`1.99.1`) | **PASS** |
| Web tests, typecheck, lint, export | `npm --prefix web run test:unit`, `tsc --noEmit`, `npm --prefix web run lint`, `npm --prefix web run build:export` | **PASS** (0 errors, 3 existing lint warnings) |
| Rune tests, Clippy & release | `cargo test --locked`, `cargo clippy --locked --all-targets`, `cargo build --release --locked` (`1.99.1`) | **PASS** (38 passed, 0 failed) |

## Cross-Platform Acceptance Matrix (Disposable Synthetic Snapshots)

Each platform (`mobile` `390x844`, `tablet` `820x1024`, `desktop` `1440x1000`, and authenticated Rune `1280x900` on `Xvfb`) ran against a fresh, equivalent disposable workspace seeded by [fixture.py](fixture.py).

| Scenario | Web Mobile | Web Tablet | Web Desktop | Authenticated Rune | Expected vs Actual Financial Result |
|---|---|---|---|---|---|
| One-tap check (Spending enabled) | **PASS** | **PASS** | **PASS** | **PASS** | `Fixture ordinary` (`2500` centavos) marked done in 1 tap; `transactions.length` unchanged (no expense created). |
| Optional payment recording via UI | **PASS** | **PASS** | **PASS** | **PASS** | Item sheet payment (`4300` centavos) creates linked `EXPENSE` (`linkedTransactionId != null`). |
| Linked-expense undo: Cancel | **PASS** | **PASS** | **PASS** | **PASS** | ResponsiveSheet geometry verified (mobile drawer, tablet dialog, desktop/Rune side panel); item stays done and linked tx intact. |
| Linked-expense undo: Keep + Recheck | **PASS** | **PASS** | **PASS** | **PASS** | Tx detached (`routeItemId: null`), `hasKeptExpense: true`; recheck completes in 1 tap with `transactions.length` unchanged (no duplicate). |
| Linked-expense undo: Remove + Check | **PASS** | **PASS** | **PASS** | **PASS** | Linked tx removed from `/transactions`; recheck marks item done without creating a tx. |
| Installment advancement & reversal | **PASS** | **PASS** | **PASS** | **PASS** | `Fixture installment` (`installmentCount: 3`) advances `0 -> 1`, reverses `1 -> 0` on uncheck, advances `0 -> 1` on recheck. |
| Lifecycle: Finish, Reopen, Add forgotten, Reclose | **PASS** | **PASS** | **PASS** | **PASS** | Reopen preserves `receivedTotal` and `checkedAllocationTotal`; adding & checking `Fixture forgotten` (`2500` centavos) and finishing updates totals cleanly. |
| History year switch, stale response, unknown/zero/negative | **PASS** | **PASS** | **PASS** | **PASS** | Prior year displays `-₱200 free` (`-20000`) and `₱0 free` (`0`); delayed stale responses (Web detail fetch & Rune prior-year summary) do not overwrite newer state. |
| Spending entry, payment method & tri-state budget | **PASS** | **PASS** | **PASS** | **PASS** | Auto (`12000`, `Visa`) + Specific (`8000`, `Debit`) increase `netSpent` by `20000` (`₱300.00` remaining of `₱500.00`); Excluded (`5000`, `Cash`) sets `budgetId: null` and leaves `netSpent` unchanged. |
| Spending disabled / re-enabled + one-tap disabled | **PASS** | **PASS** | **PASS** | **PASS** | Disabling hides Spending nav/entry; `Fixture disabled check` (`1500`) checks off in 1 tap; re-enabling restores Spending. |
| Light & Dark theme + 42 palettes | **PASS** | **PASS** | **PASS** | **PASS** | All 42 palettes verified in both `light` and `dark` modes across all 4 clients. |

## Driver Fixes (No Application Defects Found)

All issues encountered during runtime execution were test-driver selector/OCR issues, not application defects:

- `rune-runtime.py`: Updated Spending detection from `Fixture budget` to `BUDGET LEFT`, used UI item creation (`ui_add_item`), anchored `Confirm payment` / `Cancel` / `Keep` / `Remove` / `Finish` / `Reopen payday` relative to visible OCR text, clicked the center of the `Auto budget` / `Excluded` / `This budget` pill (`bx + 35`), and matched `Page 1` for Tesseract OCR.
- `web-runtime.cjs`: Anchored item row clicks with `^Optional payment` / `^Remove payment`, handled mobile's `Quick add item` dock button, used `Confirm and finish` and `Save item` labels, waited for `POST /paydays/{id}/reopen`, and named the disabled-check payday `Fixture disabled` (mobile strips trailing ` payday` from pill labels).

## Evidence Paths

- Drivers & fixture: [fixture.py](fixture.py), [web-runtime.cjs](web-runtime.cjs), [rune-runtime.py](rune-runtime.py)
- Web results & screenshots: [web-run/](web-run/) (`web-mobile-results.json`, `web-tablet-results.json`, `web-desktop-results.json`, and 30 PNGs)
- Rune results & screenshots: [rune-run/](rune-run/) (`rune-results.json`, `rune-window.log`, and 11 PNGs)
- Logs & checksums: [logs/](logs/), [SHA256SUMS.txt](SHA256SUMS.txt)

## Reproduce

```bash
# 1. Build release binaries & Web static export
cargo build --manifest-path backend/Cargo.toml --release --locked
cargo build --manifest-path desktop-rune/Cargo.toml --release --locked
npm --prefix web run build:export

# 2. Run Web verification (repeat per platform: mobile, tablet, desktop)
#    Start fixture.py, run web-runtime.cjs with PLAYWRIGHT_MODULE set, then stop fixture.py.

# 3. Run authenticated Rune verification on isolated Xvfb
#    Start Xvfb :98 -screen 0 1280x900x24, start fixture.py, run rune-runtime.py with DISPLAY=:98.

# 4. Verify checksums
(cd docs/research/selective-spending/phase1-evidence/linux && sha256sum -c SHA256SUMS.txt --quiet)
(cd docs/research/selective-spending/phase1-evidence/linux/2026-12-30-complete && sha256sum -c SHA256SUMS.txt --quiet)
```
