# Batch 5 Acceptance Report: Usability and UI/UX Polish

- Worktree: `/Users/raquezha/RQZ/personal/kinsena-batch-5`
- Branch: `refactor/batch-5-ui-ux-polish` (stacked draft PR #17 targeting PR #16, `33f8f264d32bed4b2caff7d154dbbbec5d6b580a`)
- Reviewed code base: `adbb1a0` plus final polish commit (semantic `--danger` token on `Remove item`, `Accounts vs billers` copy alignment, refreshed evidence)
- Evidence manifest: `docs/architecture/batch-5-evidence/SHA256SUMS.txt` (**77 checksummed screenshots**, preserving `web-before/` and `rune-before/` baselines)
- Backend, database migrations, all 42 palettes, Admin, and Login: **unchanged**

## Final Verdict

**Accepted with explicitly documented release gates.**

All confirmed functional defects, typography inconsistencies, empty-state gaps, duplicate filter controls, and layout alignment issues are resolved and verified against the final build. Three explicit gates remain outside this automated environment before merge/release:

1. **Physical-device mobile touch drag test (Web):** Synthetic CDP touch events did not reorder `motion/react` `Reorder.Item` on `390x844`. Full keyboard reorder (`ArrowUp` / `ArrowDown`) is verified as an accessible alternative, and real iOS Safari / Android Chrome drag verification is required on a physical phone.
2. **Authenticated native Linux Rune runtime verification:** Carried forward from Batch 4 as a release gate under `Xvfb` against disposable SQLite databases.
3. **Historical multi-currency follow-ups:** Scoped out of Batch 5 (multi-currency History aggregation, Payday detail `actualPaidTotal`, linked payment currency mismatch) remain tracked separately.

## 1. User-Reported Usability Findings Checklist

| Finding | Status | Verification |
|---|---|---|
| Scalable year selectors without duplicate filter controls | Done | Replaced crowded year pills with shared `<Select>` dropdown in History Overview and Insights; removed duplicate year selector inside `YearInReview`. |
| Shared authoritative History year state | Done | Single `insightYear` / `setInsightYearPick` state drives History KPIs, toolbar, charts, and `YearInReview`. |
| Responsive filter toolbar alignment | Done | Combined Insights pills (`Trends`, `Bills`, `Income`, `Goals`, `All`) and year `<Select>` into one non-stretching responsive toolbar. |
| Consistent typography across equivalent card titles, subtitles, metrics, legends, and metadata | Done | Standardized 21 ordinary History Insights card titles to `text-[15px] font-semibold leading-snug text-[var(--ink)]` sentence case; aligned `Accounts vs billers` copy to `routed to accounts`. |
| No wrapped count badges or unnecessarily truncated values | Done | Stacked `Income allocation` and `Routing destinations` headers; removed wrapping `4 of 7` pill; switched `YearInReview` KPI grid to `grid-cols-1 sm:grid-cols-2` with `truncate` and `title`. |
| No internal event identifiers exposed to users | Done | Replaced `toggle_done` / `finish` pills in `Recent activity` with Lucide icons and human-readable event text. |
| Consistent History list headers, row spacing, and footer actions | Done | Aligned `Finished paydays` and `Recent activity` headings (`h-8`), equal columns (`lg:grid-cols-2 items-start`), row heights (`min-h-[58px]`), summary dividers, unified `Show all` footers, and hid redundant `Paid <date>` when matching `scheduledDate`. |
| Compact, aligned Defaults layout without equal-height whitespace | Done | Converted 2-column card grid to compact `surface-card divide-y` list with slim inline installment bar and theme-aware `--accent` switches; guarded `balanceUpdatedAt` against raw numeric epochs. |
| Settings progressive disclosure and consistent selection controls | Done | Renamed `Pay rule` to `Pay schedule` on Web and Rune; converted holiday pills to Radix `Switch` rows; collapsed `Add holiday` behind `+ Add holiday`; updated weekday buttons to `--accent` / `--accent-ink`. |
| Calendar summary hierarchy, status colors, legends, and year navigation | Done | Removed redundant pill timeline bar and repeated `View list` text on Web; removed unlabeled 24-pill strip on Rune. |
| Contextual empty states instead of silently blank sections | Done | Added reusable `web/src/components/empty-state.tsx`; income-only years (2020 to 2024) show `No routing records for 2024` in History `Bills`. Rune already renders `No routed history yet.` / `Historical ranking unavailable.` in `Destination ranking`. |
| Accurate financial terminology and clearly identified data scopes | Done | Hero labels updated to `LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS`; History KPIs scoped as `TOTAL RECEIVED · <YEAR>`, `FINISHED · <YEAR>`, `TOTAL ACTIVITY · ALL TIME`; `Income allocation`, `Unallocated`, `Routing destinations`, `Payment decisions`. |
| Consistent focus indicators and accessible keyboard interactions | Done | `CategoryReviewSheet` restores focus to `BUTTON data-review-category="Electricity"` on desktop, tablet, and mobile. Keyboard reorder verified (`ArrowDown` moves row and persists). |

## 2. Core Batch 5 Changes (D1 to D8, U1 to U6, Polish)

| ID | Platform | Summary |
|---|---|---|
| D1 | Web, Rune | Keep `Spending` accessible during Payday overage; keep `Set budget` gated on positive unallocated funds. |
| D2 | Web | Enlarged `DraggableItemRow` grip handle (`40x44px`, `touch-action: none`), removed `e.preventDefault()` on `onPointerDown`, added `ArrowUp` / `ArrowDown` reorder. |
| D3 | Web | Hidden duplicate mobile header `+ Add expense` button (`hidden md:inline-flex`). |
| D4 | Web | Fixed `CategoryReviewSheet` focus restoration across desktop, tablet, and mobile viewports. |
| D5 | Web | Scoped History `Total received` and `Finished` KPIs to active year filter; labeled `Total activity · All time`. |
| D6 | Web | Replaced bezier spline in `PaydayTrendChart` with discrete stacked bars matching Rune. |
| D7 | Rune | Fixed `Additional details` `+` icon overflow in Payday payment sheet. |
| D8 | Rune | Fixed x-axis label collisions on 26+ paydays and added 2-digit year labels in `Monthly totals`. |
| U1 | Web, Rune | Replaced redundant Review comparison card with one-line scope note; trimmed repeated text from Rune Recap. |
| U2 | Rune | Replaced unlabeled currency cycle button with `Confirm <CODE>` and `Change (i/19)`. |
| U3 | Web | Replaced `window.confirm` deletes on Spending with inline two-step confirms. |
| U4 | Rune | Added `Finish` label next to Payday header checkmark icon. |
| U5 | Web, Rune | Auto-show `Custom amount` when `Custom` is selected (preserving value on edit); added 1-line budget mode helper on Rune Spending. |
| U6 | Web, Rune | Updated hero labels to `LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS`. |
| Polish | Web, Rune | Progress bar in `ExpectedVsActual`; cleaned Calendar summaries; softened `Remove item` button using `var(--danger)`; ISO payday tabs formatted as short dates (`Jan 15`). |

## 3. Cross-Platform Parity Matrix (Web vs Rune)

| Area / Feature | Web | Rune | Classification |
|---|---|---|---|
| Payday overage keeps `Spending` accessible | Accessible button | Accessible button | Equivalent |
| Payday hero labels (`LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS`) | Updated | Updated | Equivalent |
| Short payday tab titles (`Jan 15`) | Formatted | Formatted | Equivalent |
| Payday item sheet progressive disclosure | `Custom amount` shown when `Custom` selected; `Remove item` softened with `var(--danger)` | `Additional details` `+` overflow fixed; `Finish` labeled | Equivalent (platform sheet layout) |
| Payday reordering | Pointer drag (physical device gate) + keyboard `ArrowUp`/`ArrowDown` | Desktop row actions | Intentional platform-specific adaptation |
| Spending mobile Add action | Single FAB (`hidden md:inline-flex` header button) | Desktop window toolbar button | Intentional platform-specific adaptation |
| Spending Review / Recap deduplication | One-line scope note | Trimmed repeated spent/remaining text | Equivalent |
| Spending currency confirmation | Inline selector | `Confirm <CODE>` + `Change (i/19)` | Intentional platform-specific adaptation |
| Spending delete confirmation | Inline two-step confirm | Native dialog/sheet confirm | Equivalent |
| History discrete trend bars | Discrete stacked bars (`routed` + `free`) | Discrete stacked bars | Equivalent |
| History year selector | Shared `<Select>` dropdown across Overview & Insights | Desktop year switcher | Equivalent |
| History `Bills` empty state | Reusable `EmptyState` (`No routing records for <year>`) | `No routed history yet.` / `Historical ranking unavailable.` | Equivalent |
| Defaults layout | Compact `surface-card divide-y` list with inline installment bar & empty state | Desktop list with empty state | Equivalent |
| Calendar summary | Removed pill timeline & repeated `View list` text | Removed unlabeled 24-pill strip | Equivalent |
| Settings `Pay schedule` | Renamed from `Pay rule`; Radix switches; collapsed `Add holiday` | Renamed from `Pay rule` | Intentional platform-specific adaptation (Web mobile-first progressive disclosure) |
| Category review focus restoration | Fixed & verified 3/3 viewports (`BUTTON data-review-category="Electricity"`) | Desktop window focus model | Intentional platform-specific adaptation |

No unresolved cross-platform parity defects were found within Batch 5 scope.

## 4. Architecture Quality Check

- **Reuse:** Reused shared `<EmptyState>` (`web/src/components/empty-state.tsx`) and shared `<Select>` primitive across History Overview and Insights.
- **Warning suppressions:** One intentional `#[allow(dead_code)]` on `BudgetRecap.budget_amount` (`desktop-rune/src/api.rs:1133`) to preserve backend JSON deserialization after trimming redundant recap copy.
- **Hardcoded colors:** Removed the last hardcoded `text-[#b91c1c]` on `Remove item` in `web/src/app/(app)/page.tsx` in favor of `text-[var(--danger)]`.
- **Minor follow-up note:** The base `<Select>` wrapper keeps `focus:ring-2 focus:ring-[var(--ink)]` alongside `focus-visible:ring-2 focus-visible:ring-[var(--accent)]` passed from callers; left unchanged to avoid altering shared primitive behavior outside this pass.
- **Dependencies & boundaries:** Zero new npm or Cargo dependencies. Zero backend API or SQLite migration changes. All 42 palettes preserved.

## 5. Automated Verification Results

| Check | Result |
|---|---|
| `npx --prefix web tsc -p web/tsconfig.json --noEmit` | **PASS** (0 errors) |
| `npm --prefix web run test:unit` | **PASS** (215/215 passed) |
| `npm --prefix web run lint` | **PASS** (0 errors, 2 pre-existing warnings) |
| `npm --prefix web run build:export` | **PASS** (11/11 static pages exported) |
| `cargo +1.99.1 clippy --manifest-path desktop-rune/Cargo.toml --locked --offline --all-targets -- -D warnings` | **PASS** (0 warnings, 0 errors) |
| `cargo +1.99.1 test --manifest-path desktop-rune/Cargo.toml --locked --offline` | **PASS** (45/45 passed) |
| `cargo +1.99.1 build --manifest-path desktop-rune/Cargo.toml --release --locked --offline` | **PASS** |
| `cargo +1.99.1 build --manifest-path desktop-rune/Cargo.toml --features tooling --locked --offline` | **PASS** |
| `CategoryReviewSheet` focus restore (desktop `1280x800`, tablet `820x1180`, mobile `390x844`) | **PASS** (`BUTTON data-review-category="Electricity"` on all 3 viewports) |
| Keyboard reorder (`ArrowDown`) | **PASS** (`["Alpha","Beta","Gamma"]` to `["Beta","Alpha","Gamma"]`) |
| Fresh screenshot capture | **PASS** (29 Web `web-after` + 10 Rune `rune-after`, 77 total files in `SHA256SUMS.txt`) |

## 6. Key Evidence Highlights

### Web History `Bills` Empty State (`2024`, income-only year)
![Web History 2024 Bills empty state](batch-5-evidence/screenshots/web-after/history-insights-2024-bills-empty-desktop.png)

### Web History `Trends` (`2025`, discrete stacked bars)
![Web History 2025 Trends](batch-5-evidence/screenshots/web-after/history-insights-2025-desktop.png)

### Web Defaults (compact aligned list)
![Web Defaults list](batch-5-evidence/screenshots/web-after/defaults-desktop.png)

### Web Settings `Pay schedule`
![Web Settings Pay schedule](batch-5-evidence/screenshots/web-after/settings-pay-schedule-desktop.png)

### Baseline Before / After Comparison
````carousel
![Before: Web Payday overage](batch-5-evidence/screenshots/web-before/payday-overage-desktop.png)
<!-- slide -->
![After: Web Payday overage](batch-5-evidence/screenshots/web-after/payday-overage-desktop.png)
<!-- slide -->
![Before: Web History Insights](batch-5-evidence/screenshots/web-before/history-insights-2026-desktop.png)
<!-- slide -->
![After: Web History Insights](batch-5-evidence/screenshots/web-after/history-insights-2026-desktop.png)
<!-- slide -->
![Before: Rune Payday sheet](batch-5-evidence/screenshots/rune-before/payday-sheet-1280x800-dark.png)
<!-- slide -->
![After: Rune Payday sheet](batch-5-evidence/screenshots/rune-after/payday-sheet-1280x800-dark.png)
<!-- slide -->
![Before: Rune History Insights](batch-5-evidence/screenshots/rune-before/history-insights-1280x800-dark.png)
<!-- slide -->
![After: Rune History Insights](batch-5-evidence/screenshots/rune-after/history-insights-1280x800-dark.png)
````
