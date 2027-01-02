# Product rules

Condensed durable behavior. Prefer these over session notes.

## Checklist & planning

- Manual `sortOrder` ranks open items (lower = higher priority).
- Auto-plan salary cuts keep higher-rank items after due-after-next hard skips; due date is not the cut key among opens.
- Drag the grip to reorder open items only; done/skipped rows are not reorder targets.
- Confirm or undo routing with `PUT /api/v1/items/{id}/done`. Send the desired `isDone` and the item's last seen `revision` as `expectedRevision`. Retry with the same payload. A matching state on an open payday returns the item without changing installments or recording activity.
- If the state differs and the revision is stale, refresh on HTTP 409 and let the user decide again. Never automatically replay with a newer revision. The legacy `POST /toggle-done` action flips state on each call and is unsafe to retry.

## Money in

- `payday_incomes` (migration `0012_payday_incomes`, backfills one SALARY entry per already-received payday): `source` is `SALARY` or `OTHER`; OTHER requires a label in `note` (e.g. "13th month", "gig"). Paydays already received before 0012 become one SALARY entry with their full received amount.
- Any entry makes the payday received: `paydays.received_amount` = sum of entries, `received_at` = earliest entry date, so `isReceived` and every reader of those columns keep working. Removing the last entry returns the payday to Upcoming.
- One **Add money in** sheet replaces "Salary in" and "Add to this payday". Default source is Salary until a salary entry exists, then Other. Only Salary is prefilled, with the expected salary; Other never reuses it (no double count).
- Summary card chips: Salary total, then Other grouped by label (case-insensitive), plus "Salary pending" with the expected salary while no SALARY entry exists.
- Early-lock rules: the pay date can still move while only OTHER money is in; it is fixed once a SALARY entry exists or the payday is finished. Schedule syncs never move or prune a payday with money in. New or edited Defaults copy into open paydays without a SALARY entry; explicit "Add missing defaults" works on any open payday.

## Defaults

- Recurring templates can be paused (`isActive = false`); paused templates do not spawn into new paydays.
- `EVERY` (shown in UI as **Split monthly**; `BEFORE_DUE` is shown as **Before due date**): `defaultAmount` / `minimumAmount` are monthly totals, split evenly onto mid-month and month-end (shares always sum to the monthly cents). Migration `0011_every_monthly_amounts` doubles older per-payday EVERY amounts once and reseeds open PENDING spawned rows.
- Fixed-N installments: X = default amount; stop when completed reaches N. `EVERY` installments split like any `EVERY` item (X is the monthly payment, half on mid-month and half on month-end, remainder cent to month-end) and one payment counts per month: routing the month-end half completes it (the mid-month half does not count).
- Installment progress (total = X × N, paid, left, finish month) is computed, not stored; finish assumes one payment per month.
- “Update payday” (Defaults) previews then applies add/update/delete of the current open payday’s default-linked items (never routed/done or hand-added items); it supersedes manual “Add missing defaults”.
- “Add missing defaults” applies templates to the current open payday with existing gates (`hasTemplate`, fund-from fit, installment remaining).

## Icons & brands

- Auto mode resolves brand from the item/destination name on the server, then falls back to keyword category icons.
- Destination cards show brand badges (SVG or monogram) plus live template usage counts (active and paused).
- Client never bundles `simple-icons`; use `/api/v1/icons/resolve` and `/api/v1/icons/search` (backed by `backend/assets/brands.json`) when the UI needs live lookup.
- Interactive OpenAPI 3.1 docs are served at `/docs` (Scalar UI) and `/openapi.json`.

## Dates and Spending review

- Week start convention across Web and Desktop Rune: Monday (ISO 8601).
- Spending review starts on `Today` and offers `Today`, `This week`, `This month`, and `Custom`. Selecting `Custom` reveals the `From` and `To` date inputs. All presets use inclusive local calendar days via `GET /api/v1/spending/review`.
- User facing dates display as readable calendar dates (`January 1, 2027` or `Jan 1, 2027` in compact rows) and collapsed ranges (`Dec 1 to 31, 2026`, `Nov 28, 2026 to Jan 5, 2027`). Stored dates, API date fields, and native date inputs remain `YYYY-MM-DD`.
- Measurement units keep the four presets (`kWh`, `m³`, `kg`, `L`) and allow an optional custom label up to 24 characters (trimmed, collapsed whitespace, no control characters). Totals group only equivalent labels (case insensitive). Unlike units are never converted or added together.
- Spending review uses a compact searchable category selector and a payment method filter instead of an unbounded horizontal chip strip. Suggestions come only from recorded Spending entries (never unused default categories).
- Category management provides safe rename (HTTP 409 on collision, directing the user to Merge) and explicit merge across active `EXPENSE` and `REFUND` transactions in one SQLite transaction, preserving amounts, dates, units, budget links, and Payday links.
- Monetary inputs across Web and Desktop Rune open the dedicated Amount Editor keypad (`+`, `-`, decimals, backspace, AC, exact integer centavo math) instead of raising a system keyboard on mobile/tablet. Normal keyboards remain for text fields and search.
- Grouped purchases (`purchase_groups`, migration `0024_purchase_groups_and_payment_methods`) store shared date, payment method, optional note, optional non-counted `checkout_total`, and optional private receipt (JPEG, PNG, WebP, or PDF up to 5 MB inside the user's SQLite database; no OCR). Each tracked item is a regular `transactions` row with its own category, amount, measurement, and budget participation. `checkout_total` is context only and is never summed into totals.
- Payment method suggestions come from recorded history and can be retired without deleting or rewriting past transaction labels. Payment methods describe purchases and stay separate from Payday destinations.

## History activity

- Newest-first Activity section on `/history`.
- Logged actions only: decide, skip, add item, remove item, finish, toggle done.
- Quiet actions (receive, reorder, approve, restore/reopen, notes, template archive) emit nothing.
- The header Refresh button appears only on the Active (home) screen; other pages rely on pull-to-refresh and navigation.

## Insights charts

- X-axis labels are thinned to what fits (`web/src/lib/chart-labels.ts`); every bar stays tappable, the selected bar always keeps its label, and labels never overlap.
- Income by Month and Year use one horizontal row per bucket (stacked regular + 13th month); Payday keeps vertical bars.
- 13th month estimate (`web/src/lib/thirteenth-forecast.ts`, PD 851 / DOLE Labor Advisory 21 s. 2026): installment = basic pay actually earned in the period ÷ 12. Logged paydays since the last installment count at basic minus late/undertime/absences; the remaining paydays use the latest payslip's basic, so a raise moves the estimate on the next slip. The headline is gross; net uses the last slip's withholding rate, or is tax-free while 13th month and other bonuses stay within ₱90,000 a year (TRAIN Law, RA 10963). Copy always says "Est." and "at current basic".
- Run `npm --prefix web run test:unit` for the pure chart and 13th month logic (also runs in CI).
