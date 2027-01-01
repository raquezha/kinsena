# Batch 3: Web Architecture Refactoring

This document records the extracted modules, removed duplication, intentional remaining duplication, dependency direction, and verification results for Batch 3 (stacked on PR #14 `763f136`).

## Dependency Direction

```mermaid
flowchart TD
    AppPages["app/(app)/**/page.tsx (composition and route state)"]
    Features["features/{payday,spending,history}/*"]
    SharedUI["components/* (ResponsiveSheet, FormField, MeasurementFields, IconPicker)"]
    Lib["lib/* (api, currency, dates, spending, phase1-rules, types)"]

    AppPages --> Features
    AppPages --> SharedUI
    AppPages --> Lib
    Features --> SharedUI
    Features --> Lib
    SharedUI --> Lib
```

No feature imports from another feature. No feature imports from `app/`. No global state library was added, and no backend files or migrations were modified.

## Reuse Inventory and Removed Duplication

| Area | Change |
| :--- | :--- |
| Currency helpers | Added `web/src/lib/currency.ts` with `CURRENCY_SYMBOLS`, `currencySymbol`, `formatMoney`, `formatCentsInput`, `SETTINGS_CURRENCIES` (8 codes), and `BUDGET_CURRENCIES` (19 codes). Removed duplicate symbol maps from `api.ts`, `scaling-money-input.tsx`, and the split History charts, and replaced inline currency arrays in `settings/page.tsx`, `admin/page.tsx`, and `spending/page.tsx`. |
| Local calendar dates | Added `web/src/lib/dates.ts` with `localTodayIso` and `formatShortDate` explicitly scoped to local calendar dates, plus timezone and month-boundary tests in `web/src/lib/dates.test.ts`. Replaced local `todayIso`/`localDate` helpers in `calendar/page.tsx` and `spending/page.tsx`. |
| Form field wrapper | Added `web/src/components/form-field.tsx` (`Field`), replacing identical local definitions in `page.tsx` and `defaults/page.tsx`. |
| Measurement fields | Added `web/src/components/measurement-fields.tsx` (`MeasurementFields`), replacing duplicate quantity, unit, and billing period inputs in `spending/page.tsx` and `page.tsx` while preserving explicit `"0"` quantities and optional/empty values. |
| History bootstrap | Added `web/src/features/history/history-data.ts` (`fetchHistoryBootstrap`), removing the duplicate 6-call `Promise.allSettled` block between `load()` and the mount effect in `history/page.tsx`. |
| History charts | Replaced the 3,535-line `components/history-charts.tsx` with 4 grouped modules under `web/src/features/history/charts/`: `chart-shared.tsx`, `core-charts.tsx`, `planning-cards.tsx`, and `income-cards.tsx`. |
| Spending sheets | Extracted `RecapSheet` and `CategoryReviewSheet` under `web/src/features/spending/`. |
| Payday item rows | Extracted `DraggableItemRow` and `ItemRow` under `web/src/features/payday/item-row.tsx`. |

## Intentional Remaining Duplication

| Area | Reason |
| :--- | :--- |
| Payday and Spending form sheets | Kept stateful form sheets (`EntryFormSheet`, `BudgetFormSheet`, Payday item/income/payment sheets) co-located with their owning page state rather than splitting them into components with dozens of setter props. |
| Supported currency lists | `SETTINGS_CURRENCIES` (8 codes) and `BUDGET_CURRENCIES` (19 codes) intentionally stay distinct inside `web/src/lib/currency.ts`. |
| History detail fallback | `effectivePaydayReceived` and `effectiveItemAmount` remain in `history/page.tsx` where `/api/v1/history/summary` does not include full line-item details for expanded Payday details and Insights cards. |
| Static palette data | `web/src/lib/palettes.ts` (42 palettes) stays untouched. |
| Admin and Login | Only the duplicated `CURRENCIES` array in `admin/page.tsx` was replaced; layouts and flows stay unchanged. |

## Historical Currency Follow-Ups (Scoped Out of Batch 3)

1. Linked bill payment currency mismatch against parent `paydays.currency` or legacy `NULL`.
2. Payday detail `actualPaidTotal` summing linked expenses without isolating mixed currencies.
3. History aggregation (`/api/v1/history/summary`) summing across paydays without grouping by `paydays.currency`.

## Verification Summary

- `npx tsc --noEmit`: PASS (0 errors).
- `npm run test:unit`: PASS (215/215, including new `src/lib/dates.test.ts`).
- `npm run lint`: PASS (0 errors, 2 existing warnings matching baseline).
- `npm run build:export`: PASS (11/11 static pages, dev API route restored).
- Backend regression suites (9 targeted suites): PASS.
- Authenticated Playwright (`1280x800`, `820x1180`, `390x844` across 6 routes): 18/18 screenshots captured, 0 console errors, 15/18 byte-for-byte identical, 3 History screenshots differ only in the live activity timestamp (`4:52 AM` vs `4:56 AM`).
- API request counts: 16/18 exact match; `desktop:payday` and `tablet:payday` dropped from 20 to 19 requests.

## Acceptance Gap Closure Evidence

- **Gap 1 (`CategoryReviewSheet`):** Opened via the actual `Food` category row under the Spending Review tab across desktop (`1280x800`), tablet (`820x1180`), and mobile (`390x844`). Verified title `Food`, merchant `Corner Cafe`, amount `₱450.00`, quantity `2.5 L`, and closing via Escape (desktop/tablet) and Close button (mobile). Screenshots saved under `docs/architecture/batch-3-evidence/screenshots/category-review-sheet-{desktop,tablet,mobile}.png` (and `spending-category-review-sheet.png` replaced with the desktop open drawer). Focus returning to `BODY` on close across all 3 viewports is classified **PRE-EXISTING** (`diag-baseline-vs-current.json` shows identical `BUTTON` to `BODY` results on both `763f136` and `767b050`, and `responsive-sheet.tsx` has 0 lines of diff). Tracked as a Batch 5 accessibility fix.
- **Gap 2 (Drag-and-drop reorder):** Desktop (`1280x800`) and mobile viewport (`390x844`) mouse/pointer drag moved `Alpha Bill` past `Gamma Bill` (`["Alpha Bill","Beta Bill","Gamma Bill"]` to `["Beta Bill","Gamma Bill","Alpha Bill"]`), fired `POST /api/v1/paydays/1/reorder` (`{"itemIds":[2,3,1]}` -> `204`), persisted in SQLite `route_items.sort_order`, survived reload, and left `summary` and `installments_completed` unchanged. CDP `Input.dispatchTouchEvent` dispatched `pointerdown` and `pointermove` with `pointerType: "touch"` on the handle (`touch-action: none`) yet produced no reorder on **both** `763f136` and `767b050` (`diag-baseline-vs-current.json` is identical before and after). Classified **PRE-EXISTING** (not a Batch 3 regression; `DraggableItemRow` has no logic, CSS, or event changes vs `763f136`). Manual physical-device touch verification steps are included in the PR report.
- **Gap 3 (Before vs after 16-mutation and SQLite diff):** Compared `763f136` against current PR #15 using equivalent disposable SQLite databases. Result: **0 bytes diff** (`mutation-snapshot.diff` empty) across all HTTP methods, endpoints, request payloads, status codes, response bodies, and all 9 SQLite tables. Only nondeterministic fields were normalized (`createdAt`, `updatedAt`, `created_at`, `updated_at`, `deleted_at`, `at`, `timestamp`, `serverTime` to `<TS>`, and `token` to `<TOKEN>`).
