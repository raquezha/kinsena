# Product rules

Condensed durable behavior. Prefer these over session notes.

## Checklist & planning

- Manual `sortOrder` ranks open items (lower = higher priority).
- Auto-plan salary cuts keep higher-rank items after due-after-next hard skips; due date is not the cut key among opens.
- Drag the grip to reorder open items only; done/skipped rows are not reorder targets.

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

## History activity

- Newest-first Activity section on `/history`.
- Logged actions only: decide, skip, add item, remove item, finish, toggle done.
- Quiet actions (receive, reorder, approve, restore/reopen, notes, template archive) emit nothing.
- The header Refresh button appears only on the Active (home) screen; other pages rely on pull-to-refresh and navigation.
