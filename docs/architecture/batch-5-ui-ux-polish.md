# Batch 5 Acceptance Report: Usability and UI/UX Polish

- Worktree: `/Users/raquezha/RQZ/personal/kinsena-batch-5`
- Branch: `refactor/batch-5-ui-ux-polish` (stacked on PR #16, `33f8f264d32bed4b2caff7d154dbbbec5d6b580a`)
- Scope: **11 files changed, +293 / -243 lines** (Web and Rune only)
- Backend, migrations, 42 palettes, Admin, and Login: **unchanged**

## 1. Summary of Changes

| ID | Platform | Change | Status |
|---|---|---|---|
| D1 | Web, Rune | Keep `Spending` link/button accessible on Payday hero card even during overage, unknown amounts, or missing income. Keep `Set budget` gated on positive unallocated funds. | Done, verified visually |
| D2 | Web | Enlarged `DraggableItemRow` grip handle hit area (`40x44px`, `touch-action: none`, `select-none`), removed `e.preventDefault()` on `onPointerDown` so touch pointer events flow cleanly, and added keyboard `ArrowUp` / `ArrowDown` reorder wired to `commitReorder`. | Keyboard verified (`["Alpha","Beta","Gamma"]` to `["Beta","Alpha","Gamma"]`); physical-device touch test required |
| D3 | Web | Hidden duplicate mobile header `+ Add expense` button (`hidden md:inline-flex`) so only the bottom `+` FAB appears on mobile Spending. | Done, verified live (`2` down to `1`) |
| D4 | Web | Fixed `CategoryReviewSheet` focus restoration: excluded overlay controls from `lastFocusedElement`, captured opener in `useLayoutEffect` only when outside `[role="dialog"]`, and restored focus to the remounted `[data-review-category]` row button on close. | **Fixed & verified (3/3 viewports return focus to `BUTTON Electricity`)** |
| D5 | Web | Scoped History `Total received` and `Finished` KPIs to active year filter (`2026`, `2025`, or `All time`), and labeled `Total activity`. | Done, verified live |
| D6 | Web | Replaced bezier spline curve in `PaydayTrendChart` with discrete stacked bars (`routed` + `free`), keeping dashed average line, legend, click-to-open payday summary, and selected-year filtering. | Done, verified visually |
| D7 | Rune | Fixed `Additional details` `+` icon overflow in Payday payment sheet (`min_w(0.0)` and shorter subtitle). | Done, verified visually |
| D8 | Rune | Prevented right-edge x-axis label collisions on 26+ paydays (`12-15` / `12-30` and `31%` / `29%`) and added 2-digit year labels (`Dec 25` to `Dec 26`) in `Monthly totals`. | Done, verified visually |
| U1 | Web, Rune | Replaced redundant stacked Review comparison card on Web with a clear one-line scope note; trimmed repeated spent/remaining text from Rune Recap. | Done, verified visually |
| U2 | Rune | Replaced unlabeled currency cycle button with explicit `Confirm <CODE>` primary button plus `Change (i/19)` secondary button. | Done, compiled and tested |
| U3 | Web | Replaced native `window.confirm` deletes on Spending entries and budgets with inline two-step confirm buttons. | Done |
| U4 | Rune | Added `Finish` text label next to the Payday header checkmark icon. | Done, verified visually |
| U5 | Web, Rune | Show `Custom amount` on Web Payday item sheet when `Custom` is selected (preserving existing values on edit, no extra toggle); added 1-line helper explaining budget participation mode on Rune Spending. | Done, verified visually |
| U6 | Web, Rune | Updated Payday hero card labels to `LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS` (verified both clients sum all route items, not bills only). | Done, verified visually |
| Polish | Web, Rune | Added expected-vs-actual progress bar to `ExpectedVsActual` (eliminating empty vertical gap), removed unlabeled 24-pill strip from Rune Calendar summary card, and softened Web `Remove item` button to quiet text/icon style. | Done, verified visually |

## 2. Before / After Visual Verification

### Web Payday Overage (`1280x800`)
````carousel
![Before: Web Payday overage](batch-5-evidence/screenshots/web-before/payday-overage-desktop.png)
<!-- slide -->
![After: Web Payday overage](batch-5-evidence/screenshots/web-after/payday-overage-desktop.png)
````

### Web Mobile Spending (`390x844`)
````carousel
![Before: Web mobile Spending (2 Add buttons)](batch-5-evidence/screenshots/web-before/spending-entries-mobile.png)
<!-- slide -->
![After: Web mobile Spending (1 Add button)](batch-5-evidence/screenshots/web-after/spending-entries-mobile.png)
````

### Web History Insights (`2026` selected)
````carousel
![Before: Web History Insights](batch-5-evidence/screenshots/web-before/history-insights-2026-desktop.png)
<!-- slide -->
![After: Web History Insights](batch-5-evidence/screenshots/web-after/history-insights-2026-desktop.png)
````

### Web Mobile Payday Item Sheet (`390x844`)
````carousel
![Before: Web Payday item sheet](batch-5-evidence/screenshots/web-before/payday-sheet-mobile.png)
<!-- slide -->
![After: Web Payday item sheet](batch-5-evidence/screenshots/web-after/payday-sheet-mobile.png)
````

### Rune Payday Overage & Payment Sheet (`1280x800`)
````carousel
![Before: Rune Payday overage](batch-5-evidence/screenshots/rune-before/payday-overage-1280x800-dark.png)
<!-- slide -->
![After: Rune Payday overage](batch-5-evidence/screenshots/rune-after/payday-overage-1280x800-dark.png)
<!-- slide -->
![Before: Rune Payday sheet (+ overflow)](batch-5-evidence/screenshots/rune-before/payday-sheet-1280x800-dark.png)
<!-- slide -->
![After: Rune Payday sheet (+ contained)](batch-5-evidence/screenshots/rune-after/payday-sheet-1280x800-dark.png)
````

### Rune History Insights (26+ paydays) & Spending Recap
````carousel
![Before: Rune History Insights](batch-5-evidence/screenshots/rune-before/history-insights-1280x800-dark.png)
<!-- slide -->
![After: Rune History Insights](batch-5-evidence/screenshots/rune-after/history-insights-1280x800-dark.png)
<!-- slide -->
![Before: Rune Spending Recap](batch-5-evidence/screenshots/rune-before/spending-recap-1280x800-dark.png)
<!-- slide -->
![After: Rune Spending Recap](batch-5-evidence/screenshots/rune-after/spending-recap-1280x800-dark.png)
````

## 3. Automated Checks

| Check | Result |
|---|---|
| `npx --prefix web tsc -p web/tsconfig.json --noEmit` | **PASS** (0 errors) |
| `npm --prefix web run test:unit` | **PASS** (215/215 passed) |
| `npm --prefix web run lint` | **PASS** (0 errors, 2 pre-existing warnings) |
| `npm --prefix web run build:export` | **PASS** (11/11 static pages exported) |
| `cargo +1.99.1 clippy --manifest-path desktop-rune/Cargo.toml --locked --offline --all-targets -- -D warnings` | **PASS** (0 warnings, 0 errors) |
| `cargo +1.99.1 test --manifest-path desktop-rune/Cargo.toml --locked --offline` | **PASS** (45/45 passed) |
| `cargo +1.99.1 build --manifest-path desktop-rune/Cargo.toml --release --locked --offline` | **PASS** (0 errors) |
| `cargo +1.99.1 build --manifest-path desktop-rune/Cargo.toml --features tooling --locked --offline` | **PASS** (0 errors) |
| `CategoryReviewSheet` focus restoration probe (desktop, tablet, mobile) | **PASS** (`BUTTON data-review-category="Electricity"` on all 3 viewports) |
| Keyboard reorder probe (`ArrowDown` on `Alpha` handle) | **PASS** (`["Alpha","Beta","Gamma"]` to `["Beta","Alpha","Gamma"]`) |
| Authenticated Playwright Web run (desktop, tablet, mobile) | **PASS** (0 console errors) |

## 4. Remaining Limitations & Carry-Forward Gates

- **Mobile touch drag (physical-device check required):** Synthetic CDP `Input.dispatchTouchEvent` did not reorder `motion/react` `Reorder.Item` on `390x844` even after enlarging the grip handle to `40x44px` and removing `e.preventDefault()` on `onPointerDown`. Because CDP synthetic touch does not always match native iOS Safari / Android Chrome pointer capture for `motion/react`, do **not** consider touch drag fixed until tested on a physical phone. Full keyboard reordering (`ArrowUp` / `ArrowDown`) is verified as an accessible alternative.
  - **Physical-device steps:** Open the LAN review URL on a phone, sign in, press and hold the grip icon on `Electricity`, drag above `Credit card`, release, verify order updates, reload the page, and confirm the new order persists.
- **Native Linux Rune runtime verification:** Carries forward from Batch 4 as a release gate under `Xvfb` against disposable SQLite databases.
- **Historical currency follow-ups:** Scoped out of Batch 5 (multi-currency History aggregation, Payday detail `actualPaidTotal`, linked payment currency mismatch) remain tracked separately.
- **Stacked draft PR:** Targets `refactor/batch-4-rune-architecture` (PR #16). Waiting for product-owner UI/UX review before merge.
