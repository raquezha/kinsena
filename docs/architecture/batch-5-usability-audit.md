# Batch 5 Pre-implementation Usability and UI/UX Audit

- Worktree: `/Users/raquezha/RQZ/personal/kinsena-batch-5`
- Branch: `refactor/batch-5-ui-ux-polish` (stacked on PR #16, `33f8f264d32bed4b2caff7d154dbbbec5d6b580a`)
- Source code modified: **none** (pre-implementation review only)
- Disposable test data: 27 closed paydays across 2025 and 2026, 1 open payday with overage (`₱19,000.00` planned vs `₱15,000.00` received), 1 Spending budget (`₱12,000.00`), 3 measured Electricity bills (`kWh`), 2 budget entries, and 1 refund.

> [!NOTE]
> Web screenshots were captured against a freshly seeded disposable SQLite database using `kinsena-server` (Batch 2 release binary) and `web/out` (Batch 3 static export, unchanged in Batch 4). Rune screenshots were rendered from the Batch 4 tooling binary (`33f8f26`) using headless demo scenes. Full authenticated native Linux Rune runtime verification carries forward from Batch 4 as a release gate.

---

## 1. Confirmed Functional and Usability Defects (Fix First)

These are objective bugs or broken interactions reproduced directly from the running app and source code. They do not change financial rules, database schemas, or architecture boundaries.

### D1. Spending CTA disappears on Payday overage (Rune) and when no budget exists (Web)
- **Screen and workflow:** Payday hero card, navigating to Spending while planning a payday whose allocations exceed recorded income.
- **Current behavior:** In Rune (`desktop-rune/src/views/payday.rs:103`), the entire `Spending` button is gated on `free > 0 && s.has_money_in && unknown_count == 0 && !masked`. When planned items exceed income, the button disappears completely. On Web (`web/src/app/(app)/page.tsx:1154-1166`), the `Spending` link appears only if `detail.spendingBudgetId` already exists; if no budget exists yet, no `Spending` link is shown inside the hero card during overage.
- **User friction:** Users planning a tight payday must leave the hero card context and hunt for the sidebar or bottom nav to open Spending.
- **Screenshot evidence:**
  - Rune normal: `payday-1280x800-dark.png` shows the button.
  - Rune overage: `payday-overage-1280x800-dark.png` drops it completely.
  - Web overage: `payday-overage-desktop.png` shows no Spending link in the hero card.
- **Proposed improvement:** Always keep a secondary `Spending` link visible when `spendingEnabled` is true, even when `free <= 0`, `unknown_count > 0`, or no money in is recorded yet. Keep `Set budget` gated on positive unallocated funds so we do not suggest creating a negative budget.
- **Expected benefit:** Users can always open Spending without implying they have unallocated money to budget.
- **Priority:** P0 (blocker for overage workflow parity)
- **Product owner approval needed:** No (explicitly requested in scope).

![Rune Payday overage missing Spending button](batch-5-evidence/screenshots/rune-before/payday-overage-1280x800-dark.png)

![Web Payday overage hero card](batch-5-evidence/screenshots/web-before/payday-overage-desktop.png)

---

### D2. Mobile touch drag and drop fails on Payday items (Web)
- **Screen and workflow:** Payday checklist reordering on touch devices.
- **Current behavior:** Reproduced in Playwright mobile (`390x844`) with CDP touch events (`mobile_drag_handle_count: 1`, `mobile_touch_drag_changed: false`). The grip button in `web/src/features/payday/item-row.tsx:58-66` is only 16px wide (`w-4`), far below the 44px touch target minimum, and triggers `controls.start(e)` via `onPointerDown` on a `motion/react` `Reorder.Item` with `dragListener={false}`.
- **User friction:** Touch users cannot reorder items reliably on phones.
- **Proposed improvement:** Expand the drag handle hit area to at least 40px by 44px (keeping the visual grip compact), ensure `touch-action: none` and `select-none`, prevent scroll contention while dragging, and add an accessible keyboard/button fallback (move up/down in item sheet or via ArrowUp/ArrowDown on the focused handle). Verify on both real mobile touch and CDP touch emulation.
- **Expected benefit:** Reliable one-thumb reordering on mobile and full keyboard reorderability.
- **Priority:** P0
- **Product owner approval needed:** No.

---

### D3. Redundant Add actions on mobile Spending (Web)
- **Screen and workflow:** Spending Entries on mobile (`390x844`).
- **Current behavior:** Confirmed live (`mobile_spending_visible_add_count: 2`). The top right header renders a dark `+ Add expense` pill button AND the floating bottom bar renders a yellow circular `+` FAB right next to the nav tabs.
- **User friction:** Two competing primary Add buttons on the same small screen cause hesitation about which one does what.
- **Screenshot evidence:** `spending-entries-mobile.png`
- **Proposed improvement:** Hide the redundant header `+ Add expense` button on mobile viewports where the bottom `+` FAB is already shown (keep the header button on desktop and tablet where there is no bottom FAB). Keep the `Budget` button clearly secondary.
- **Expected benefit:** One obvious primary Add action per viewport.
- **Priority:** P1
- **Product owner approval needed:** No.

![Web mobile Spending duplicate Add buttons](batch-5-evidence/screenshots/web-before/spending-entries-mobile.png)

---

### D4. CategoryReviewSheet drops focus to BODY on close (Web)
- **Screen and workflow:** Spending Review, opening a category drill-down sheet and pressing Escape or Close.
- **Current behavior:** Confirmed live on all 3 viewports: `category_review_focus_after_close_{desktop,tablet,mobile}` all return `{ tag: "BODY" }`. Root cause: `ResponsiveSheet` (`web/src/components/responsive-sheet.tsx:68-93`) tracks `opener` in React state and runs `restoreFocus` inside `requestAnimationFrame` only when `onCloseAutoFocus` fires, and `CategoryReviewSheet` can lose the captured opener ref during rapid open/unmount cycles.
- **User friction:** Keyboard and screen reader users lose their place in the category list every time they close a review sheet.
- **Proposed improvement:** Store the opener element in a `useRef` (updated synchronously when `open` transitions from `false` to `true`) and restore focus to it cleanly inside `onCloseAutoFocus` and on unmount fallback if still connected.
- **Expected benefit:** Predictable keyboard navigation across every `ResponsiveSheet` in the app.
- **Priority:** P1
- **Product owner approval needed:** No.

---

### D5. History KPI strip ignores selected year filter and mismatches activity count (Web)
- **Screen and workflow:** History Overview and Insights when filtering by year (`2026` or `2025`).
- **Current behavior:** Confirmed live:
  - `history_kpi_all`: `Total received ₱1,308,000.00`
  - `history_kpi_2026`: `Total received ₱1,308,000.00`
  - `history_kpi_2025`: `Total received ₱1,308,000.00`
  - Even with `2026` selected (only 3 finished paydays, `₱156k in` shown in charts below), the top KPI bar still reads `TOTAL RECEIVED ₱1,308,000.00 | FINISHED 27 | ACTIVITY 100`.
  - In `history-overview-desktop.png`, the KPI says `ACTIVITY 100` right above a `Recent activity` card capped at `8 of 40`.
- **User friction:** Users cannot tell whether the top totals reflect the selected year or all time, and `100` vs `40` looks like missing records.
- **Screenshot evidence:** `history-insights-2026-desktop.png`, `history-overview-desktop.png`
- **Proposed improvement:** Scope `Total received` and `Finished` KPIs to the active year filter (with clear subtitle like `All time` or `2026`), and label the activity count accurately (for example, `100 total` in KPI and `Showing latest 8 of 40 loaded` in the feed).
- **Expected benefit:** Numbers at the top match the filtered charts and rows directly underneath.
- **Priority:** P0
- **Product owner approval needed:** No.

![Web History Insights with 2026 selected showing all-time KPI](batch-5-evidence/screenshots/web-before/history-insights-2026-desktop.png)

![Web History Overview activity count mismatch](batch-5-evidence/screenshots/web-before/history-overview-desktop.png)

---

### D6. Misleading smooth spline curve on discrete payday trend chart (Web)
- **Screen and workflow:** History Insights, Trends tab.
- **Current behavior:** In `web/src/features/history/charts/core-charts.tsx`, the main payday trend chart draws a smooth bezier curve between discrete payday points (`Jan 15`, `Jan 30`, `Feb 15`, `Feb 28`). The curve dips **below** the `Feb 28` data point and implies continuous cash flow between paydays.
- **User friction:** Smooth interpolation exaggerates drops and invents intermediate values that never happened.
- **Screenshot evidence:** `history-insights-2026-desktop.png`
- **Proposed improvement:** Replace the bezier spline with discrete bars (matching Rune) or crisp straight line segments with clear point markers and zero overshoot. Keep the dashed average line and click-to-open payday summary interaction.
- **Expected benefit:** Honest visual representation of discrete payday amounts.
- **Priority:** P1
- **Product owner approval needed:** Confirm preferred style: **discrete stacked bars** (matches Rune) vs **straight point-to-point line**.

---

### D7. Rune `Additional details` `+` icon overflows outside its button (Rune)
- **Screen and workflow:** Payday item payment sheet (`desktop-rune/src/views/payday.rs:968-976`).
- **Current behavior:** The subtitle `"Optional quantity and billing period"` pushes the `+` icon past the right border of the button box inside the narrow side panel.
- **Screenshot evidence:** `payday-sheet-1280x800-dark.png`
- **Proposed improvement:** Add `overflow_hidden` / proper shrink wrapping on the label column and shorten subtitle to `"Quantity and billing period"` so the `+` icon sits comfortably inside the button border with consistent padding.
- **Expected benefit:** Clean, unclipped toggle button at every window width.
- **Priority:** P1
- **Product owner approval needed:** No.

![Rune Payday sheet plus icon overflow](batch-5-evidence/screenshots/rune-before/payday-sheet-1280x800-dark.png)

---

### D8. Rune History chart x-axis label collisions and ambiguous month labels (Rune)
- **Screen and workflow:** History Insights with 26+ paydays (`desktop-rune/src/views/history.rs:429, 509-514`).
- **Current behavior:**
  - `let show_lbl = pos % label_step == 0 || pos + 1 == total_bars;` prints both the second-to-last and last bar labels right next to each other (`12-15` and `12-30` on `Payday trend`; `32%` and `29%` on `Unallocated routing rate`).
  - `Monthly totals` shows two separate rows both labeled `Dec` (Dec 2025 at top, Dec 2026 at bottom) with no year indicator.
- **Screenshot evidence:** `history-insights-1280x800-dark.png`
- **Proposed improvement:** Skip the penultimate label when it sits within `label_step / 2` of the final bar, and include the 2-digit year (`Dec 25`, `Dec 26`) in `Monthly totals` whenever data spans multiple years.
- **Expected benefit:** Readable, unambiguous axis labels at 26+ paydays.
- **Priority:** P1
- **Product owner approval needed:** No.

![Rune History Insights colliding labels and ambiguous Dec](batch-5-evidence/screenshots/rune-before/history-insights-1280x800-dark.png)

---

### D9. Compact Rune window clipping (Rune)
- **Screen and workflow:** Rune at compact sizes (`900x640` and smaller).
- **Current behavior:** In `payday-900x640-compact-dark.png` and `payday-overage-900x640-light.png`, the `Checked off` section is clipped at the fold with no compact summary spacing cue; also `payday-overage-900x640-light.png` ignored `--theme light` in the scene preset.
- **Proposed improvement:** Tighten vertical padding on the Payday hero card at compact heights, ensure scrollable regions always expose a clear bottom edge and scrollbar, and fix the `payday-overage` tooling scene to respect `--theme`.
- **Expected benefit:** Better vertical density on laptops and small windows.
- **Priority:** P1
- **Product owner approval needed:** No.

---

## 2. Workflow, Action, and Input Usability Improvements

### U1. Redundant summary totals in Spending Review (Web) and Recap (Rune)
- **Screen and workflow:** Spending Review (Web) and Spending Recap (Rune).
- **Current behavior:**
  - In Web (`spending-review-desktop.png`), `₱7,350.00` appears three times in stacked cards (`Recorded expenses`, `Recorded cost`, `By category: Electricity`), and `Budget spending ₱0.00` repeats the hero card right above it.
  - In Rune (`spending-recap-1280x800-dark.png`), `Spending recap` repeats `₱4,849.00 spent of ₱12,000.00` and `₱7,151.00 remaining` right beneath the hero card.
- **Proposed improvement:** Collapse the comparison header into a single compact row on Review (keeping the clear note that Budget spending and Recorded review answer different questions), move category and date filters into a compact horizontal bar above the KPIs, and let Rune's Recap focus on `Top categories` and carryover variance instead of repeating the hero totals.
- **Expected benefit:** Less scrolling to reach actual records and usage trends.
- **Priority:** P1
- **Product owner approval needed:** No.

![Web Spending Review redundant summary totals](batch-5-evidence/screenshots/web-before/spending-review-desktop.png)

![Rune Spending Recap repeating hero totals](batch-5-evidence/screenshots/rune-before/spending-recap-1280x800-dark.png)

---

### U2. Currency confirmation cycle button requires up to 19 clicks (Rune)
- **Screen and workflow:** Spending, confirming a legacy budget whose currency is unknown (`desktop-rune/src/views/spending.rs:60-66`).
- **Current behavior:** Users must click `cycle-confirm-currency` repeatedly to step through 19 currencies one by one with no list, search, or count indicator.
- **Proposed improvement:** Show the workspace default currency as the pre-selected primary confirmation button (`Confirm PHP`), plus a compact expandable list/grid of the other supported currencies for one-click selection.
- **Expected benefit:** 1 click instead of up to 19 clicks for the common case; 2 clicks for any other currency.
- **Priority:** P1
- **Product owner approval needed:** No.

---

### U3. Replace native `window.confirm` dialogs on Web Spending deletes (Web)
- **Screen and workflow:** Deleting an expense, refund, or budget (`web/src/app/(app)/spending/page.tsx:405-417`).
- **Current behavior:** Uses browser `window.confirm("Delete this entry?")` and `window.confirm("Delete this budget?...")`.
- **User friction:** Inconsistent visual language, blocks keyboard flow on some mobile browsers, and does not match the inline confirmation pattern used elsewhere in Kinsena.
- **Proposed improvement:** Replace with a simple two-step inline confirmation button inside the edit sheet (tap `Delete` once to reveal `Confirm delete` and `Cancel`).
- **Expected benefit:** Faster, calmer, accessible deletion with zero modal popups.
- **Priority:** P2
- **Product owner approval needed:** No.

---

### U4. Clarify Payday header icon buttons (Rune)
- **Screen and workflow:** Payday header actions (`desktop-rune/src/views/payday.rs`, seen in `payday-finish-confirm-1280x800-dark.png`).
- **Current behavior:** The top right bar has two unlabeled circular icon buttons: a checkmark (Finish payday) and refresh arrows (Sync defaults).
- **User friction:** First-time users have to guess which circle closes the payday vs pulls new defaults.
- **Proposed improvement:** Add concise tooltips/hover labels and consider labeling Finish payday (`Finish`) when horizontal space allows, keeping the compact icon-only fallback at narrow widths.
- **Expected benefit:** Clearer distinction between finishing a payday and syncing defaults.
- **Priority:** P2
- **Product owner approval needed:** No.

---

### U5. Budget participation wording and progressive disclosure in forms (Web and Rune)
- **Screen and workflow:** Adding or editing an expense/refund, or recording a payment from Payday.
- **Current behavior:**
  - Rune's `Auto budget` cycle button toggles `Auto budget` / `This budget` / `Excluded` with no one-line explanation of what happens to the active budget.
  - Web's Payday item sheet (`payday-sheet-mobile.png`) permanently shows the `Custom amount` input box right above `Edit item details`, even when most users just want to check off or record payment.
- **Proposed improvement:**
  - Show a one-line live helper beneath the budget participation control (for example, `"Counts toward Feb Spending"`, `"Automatic by date"`, or `"Tracked separately, not in any budget"`).
  - Keep `Route full` as the one-tap primary action, keep `Record payment` directly accessible, and collapse `Custom amount` behind a compact toggle or inside `Edit item details` if product owner agrees.
- **Expected benefit:** Fewer decisions and clearer mental model for selective spending.
- **Priority:** P2
- **Product owner approval needed:** **Yes** for collapsing `Custom amount` on the Payday item sheet (some power users may prefer it always expanded).

---

### U6. Unify Payday summary label when items include savings/transfers (Web and Rune)
- **Screen and workflow:** Payday hero card (`payday-overage-desktop.png`, `payday-1280x800-dark.png`).
- **Current behavior:** Hero says `PLANNED BILLS` or `LEFT AFTER BILLS` even when items include `Savings transfer`, `Emergency savings`, or `Credit card`.
- **Proposed improvement:** Use neutral routing wording such as `LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS` (or keep `Planned` / `Unallocated`) so it accurately describes bills, transfers, and savings together.
- **Expected benefit:** Reinforces Kinsena's core model (routing money, not just paying bills).
- **Priority:** P2
- **Product owner approval needed:** **Yes** (copy change on the primary hero card).

---

## 3. Interaction Step Comparisons

| Workflow | Current | Proposed |
|---|---|---|
| Open Spending from overage Payday (Rune) | Leave hero card, scan sidebar, click Spending (or scroll) | Click `Spending` directly in hero card (1 click) |
| Confirm legacy budget currency (Rune) | Click cycle button up to 19 times, then Confirm | Click `Confirm PHP` (1 click) or pick from grid (2 clicks) |
| Reorder Payday items on mobile (Web) | 16px grip handle often fails touch drag | 40x44px touch handle or keyboard ArrowUp/ArrowDown |
| Review Spending category & return (Web) | Click category, press Escape, focus lost to `BODY` (tab from top) | Click category, press Escape, focus returns to category row |
| Check 2026 totals in History (Web) | Click `2026`, mentally subtract 2025 from all-time KPI | Click `2026`, top KPI immediately shows 2026 total |
| Delete a Spending entry (Web) | Edit sheet, Delete, dismiss native browser alert dialog | Edit sheet, Delete, inline Confirm delete |

---

## 4. Subjective Visual Polish (Separated from Functional Defects)

These are optional visual refinements that can be applied or skipped based on preference:

- **History `EXPECTED VS ACTUAL` card height (Web):** Has a large blank vertical gap in the middle (`history-insights-2026-desktop.png`). Compacting the card padding or showing a slim expected vs actual comparison bar would balance the two-column grid.
- **Calendar summary pill bar (Rune):** The 24 yellow horizontal pills under `Paydays / Shifted / Holidays` (`calendar-1280x800-dark.png`) have no month labels. Either remove the decorative bar or add subtle month ticks.
- **Payday sheet button emphasis (Web):** `Remove item` uses a full-width pink danger pill at the bottom of the sheet (`payday-sheet-mobile.png`), which visually competes with `Route full`. A quieter text/icon danger button reduces visual noise.

---

## 5. Motion, Optimistic UI, and Other Screens

### Motion design audit (no new dependencies)
- **Already implemented:**
  - Web uses `web/src/lib/use-motion-timing.ts` (`useReducedMotion()` from `motion/react`) with three consistent tokens: `selection` (0.16s easeOut), `fade` (0.12s easeOut), and `progress` (0.2s easeOut).
  - Web `globals.css:345` enforces `@media (prefers-reduced-motion: reduce)` globally, and `confetti.ts` checks `prefers-reduced-motion`.
  - Rune uses native `rune::tok::motion::SNAPPY` on progress segments, tab switches, and toggles across `payday.rs`, `spending.rs`, `history.rs`, and `settings.rs`.
- **Where to apply carefully (no decorative animation):**
  - Expanding sections (`Additional details`, `Edit item details`): reuse `timing.selection` ease-out on Web; instant or `SNAPPY` on Rune.
  - Tab and view switches (`Entries` / `Categories` / `Review`, `Overview` / `Insights`): subtle crossfade with `timing.fade` (Web) and existing `SNAPPY` (Rune).
  - Sheets and dialogs: existing Radix/Vaul transitions on Web; do not delay routine opening or closing.
- **What to skip:** shared element transitions (high layout complexity inside `ResponsiveSheet` / Vaul portals with low payoff), stagger on long lists, scroll reveals, marquee, parallax, and bouncy springs.

### Optimistic UI boundary
| Interaction | Optimistic UI? | Why |
|---|---|---|
| Payday item reordering | **Yes** | Reversible visual order change; revert on API error and show inline notice. |
| Hide money toggle / theme / appearance prefs | **Yes** | Local reversible preference; zero financial impact. |
| Payday check-off / undo / pay / expense save / refund | **No (pending feedback only)** | Backend enforces revision checks (`409`), currency isolation, and authoritative totals. Show immediate disabled/pending button state and update balances only after server confirmation. |

### Other screens consistency check
- **Defaults (`defaults-1280x800-dark.png`):** Clean row density showing funding cadence (`Split monthly`, `Before due date`), due dates, balance snapshots, and installment counts (`4/12 paid`). No layout change needed.
- **Settings (`settings-1280x800-dark.png`):** Clear segmented tabs (`Appearance`, `Pay rule`, `Destinations`, `Account`) and clean toggles for Spending and Toby companion. No layout change needed.
- **Calendar (`calendar-1280x800-dark.png`):** Balanced 12-month grid. Optional cleanup: add subtle month ticks or remove the unlabeled 24-pill bar under the summary cards.
- **Admin and Login:** Preserved untouched as approved.

---

## 6. Reference Alignment & Proposal Matrix

The 9 uploaded reference images were reviewed as inspiration, not as a target specification. Kinsena preserves its existing identity, navigation, and all 42 color palettes.

| Reference element | Classification | Reason |
|---|---|---|
| Calm `Planned overage` callout keeping `Spending` accessible | **Adopt** | Matches D1 directly without implying insolvency. |
| Discrete stacked bars for History Trends | **Adopt (approved D6)** | Replaces misleading bezier spline on Web and matches Rune. |
| Compact Spending Review category bars + single total | **Adopt** | Matches U1 and cuts repeated totals. |
| Essential fields first + collapsed `Additional details` | **Already Implemented / Adapt** | Already collapsed; fixed Rune `+` icon overflow (D7) and added helper copy (U5). |
| `Custom amount` shown when `Custom` is selected | **Adopt (approved U5)** | No extra toggle; keeps existing value when editing. |
| Primary action + secondary actions hierarchy | **Adapt** | Keeps Payday's one-tap check-off circle; quiets `Remove item` button instead of hiding behind extra clicks. |
| Responsive overlays (bottom sheet / centered dialog / side drawer) | **Already Implemented** | `ResponsiveSheet` already implements all three patterns. |
| Ease-out / subtle spring / crossfade motion with reduced-motion | **Already Implemented** | `useMotionTiming()` + `globals.css` (Web) and `motion::SNAPPY` (Rune). |
| Segmented controls & searchable/compact selectors for long lists | **Adopt (U2)** | Replaces 19-click currency cycle with pre-selected `Confirm <default>` + picker. |
| Mockup green palette & hardcoded colors | **Reject** | Must preserve all 42 palettes and existing semantic theme tokens. |
| Separate top-level `Review` nav tab | **Reject** | Review belongs inside Spending to preserve Kinsena's navigation model. |
| Splitting Payday into `Items / Allocations / Income` tabs | **Reject** | Adds unnecessary clicks to the one-tap Payday workflow. |
| Marquee, parallax, scroll reveal, heavy stagger, shared element transitions | **Reject** | Zero benefit for a fast personal finance utility. |

### Recorded user decisions
- **D6:** Discrete stacked bars for Web History Trends (matching Rune).
- **U5:** Show `Custom amount` automatically when `Custom` is selected; preserve existing values on edit; no extra toggle.
- **U6:** Verified both Web and Rune sum all active route items (bills, savings, transfers, credit card payments). Update labels to `LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS`.
- **Section 4 polish:** Included (`Expected vs Actual` compact height, Calendar pill bar cleanup, quieter `Remove item` button).

| Proposal | Classification | Reason |
|---|---|---|
| 42 palettes, light/dark mode, semantic tokens | **Already Implemented** | `palettes.rs` and `web/src/lib/palettes.ts` remain untouched. |
| Responsive sheet patterns (mobile bottom sheet, tablet dialog, desktop side panel) | **Already Implemented** | `ResponsiveSheet` already implements all three modes cleanly. |
| Shared motion tokens + reduced-motion support | **Already Implemented** | `useMotionTiming()` + `globals.css` (Web) and `motion::SNAPPY` (Rune). |
| Optional measurement details collapsed by default | **Already Implemented** | `MeasurementFields` / `Additional details` already collapse behind a toggle. |
| Keep `Spending` accessible during Payday overage (D1) | **Adopt** | Fixes a real dead-end on Rune and improves Web parity without suggesting negative budgets. |
| Fix mobile touch drag-and-drop + keyboard fallback (D2) | **Adopt** | Confirmed broken on `390x844`; 16px handle is too small for touch. |
| Remove duplicate mobile Add button on Spending (D3) | **Adopt** | Confirmed 2 visible Add buttons on mobile (`+ Add expense` + FAB). |
| Fix `CategoryReviewSheet` focus restoration (D4) | **Adopt** | Confirmed focus drops to `BODY` on desktop, tablet, and mobile. |
| Scope History KPIs to selected year + clarify activity count (D5) | **Adopt** | Confirmed `Total received` ignores year pill and `100` vs `40` looks inconsistent. |
| Replace smooth spline curve on Web Trends chart (D6) | **Adopt** | Bezier spline overshoots below `Feb 28` and invents intermediate values. |
| Fix Rune `Additional details` `+` overflow (D7) | **Adopt** | Confirmed pixel clipping inside the narrow side panel. |
| Fix Rune History x-axis collisions + ambiguous `Dec` (D8) | **Adopt** | Confirmed `12-15`/`12-30`, `32%`/`29%`, and duplicate `Dec` labels. |
| Tighten compact Rune window padding + fix `--theme` preset (D9) | **Adopt** | Reduces clipping at `900x640` and fixes misleading light-mode capture. |
| Collapse redundant Spending Review / Recap totals (U1) | **Adapt** | Keeps the budget vs recorded distinction note while cutting repeated numbers. |
| Replace 19-click currency cycle with pre-selected confirm + grid (U2) | **Adopt** | Drops common case from up to 19 clicks to 1 click. |
| Replace native `window.confirm` deletes with inline two-step confirm (U3) | **Adopt** | Consistent, non-blocking, keyboard-friendly deletion. |
| Add clear labels/tooltips to Rune Payday header icons (U4) | **Adapt** | Label `Finish` when space allows; keep icon + tooltip at compact widths. |
| One-line budget participation helper + collapsible `Custom amount` (U5) | **Adapt** | Always add the one-line helper; wait for approval before collapsing `Custom amount`. |
| Neutral `ALLOCATIONS` hero label (U6) | **Adapt** | Wait for approval before changing headline wording on the primary card. |
| Shared element transitions, stagger, scroll reveals, new animation library | **Reject** | Unnecessary complexity and motion overhead for a fast financial utility. |
| Separate Bills/Consumption modules or backend schema migrations | **Reject** | Explicitly out of scope; preserves selective spending and DB compatibility. |

---

## 7. Risks & Ordered Implementation Sequence

### Risks
- **Optimistic reorder rollback:** Rapid drags or concurrent refreshes must not overwrite server order with stale IDs; guard with request sequence or ignore stale responses.
- **Focus restoration timing:** `ResponsiveSheet` is shared across Payday, Spending, and Defaults. Verify closing stacked sheets (for example `CategoryReviewSheet` opening `EntryFormSheet`) does not steal focus back to the wrong button.
- **Separate financial correctness follow-ups:** Historical multi-currency aggregation in `services/history.rs`, mixed-currency `actualPaidTotal` on Payday detail, and linked payment currency validation remain documented in Batches 2 to 4 and are **not** disguised as UI fixes here.

### Implementation sequence (after approval)
1. **Batch 5a (P0 functional fixes):** D1 (Payday overage Spending link on Web + Rune), D2 (mobile touch drag handle + keyboard reorder), D5 (History KPI year scoping + activity count clarity).
2. **Batch 5b (P1 layout & interaction fixes):** D3 (duplicate mobile Add button), D4 (`ResponsiveSheet` focus restoration), D6 (History Trends chart), D7 (Rune `+` overflow), D8 (Rune x-axis + `Dec` year labels), D9 (compact Rune padding + scene theme).
3. **Batch 5c (Usability polish):** U1 (redundant Review/Recap totals), U2 (currency confirmation UX), U3 (inline delete confirm), U4 (Rune header labels), plus approved items from U5, U6, and Section 4.
4. **Verification:** Unit tests, lint, typecheck, `build:export`, Rune `clippy` + `test` + `build --release`, before/after screenshots (desktop, tablet, mobile, dark/light, representative palettes, reduced-motion), and note the carry-forward native Linux Rune runtime gate.

---

## 8. Preserved Constraints & Out of Scope

- Approved **Admin** and **Login** designs stay untouched.
- All **42 color palettes**, light mode, and dark mode stay untouched.
- Platform-specific layout patterns stay intact: mobile bottom sheets, tablet dialogs, desktop side panels.
- **Zero** backend changes, database migrations, speculative features, merges, releases, deployments, or production DB touches.
- **Carry-forward gate:** Full authenticated native Linux Rune runtime verification under `Xvfb` against disposable SQLite DBs remains required before final release.

---

## 9. Decisions Needed Before Coding

1. **Reference images:** Please attach the reference images if you want specific mockup elements reviewed and classified against the current screens.
2. **D6 (History chart style):** Switch Web's main Trends chart to **discrete stacked bars** (matching Rune) or **straight point-to-point line segments**?
3. **U5 (Payday item sheet):** Keep `Custom amount` always visible, or collapse it behind a toggle to reduce sheet height?
4. **U6 (Hero label copy):** Keep `LEFT AFTER BILLS` / `PLANNED BILLS`, or switch to `LEFT AFTER ALLOCATIONS` / `PLANNED ALLOCATIONS`?
5. **Section 4 (Optional polish):** Include the `EXPECTED VS ACTUAL` height tweak, Calendar pill bar cleanup, and quieter `Remove item` button, or stick strictly to Sections 1 and 2?

Once you confirm these decisions, I will implement the approved fixes on `refactor/batch-5-ui-ux-polish`, run all checks, capture before/after screenshots with equivalent data, and report back before pushing or opening a draft PR.
