# Product rules

Condensed durable behavior. Prefer these over session notes.

## Checklist & planning

- Manual `sortOrder` ranks open items (lower = higher priority).
- Auto-plan salary cuts keep higher-rank items after due-after-next hard skips; due date is not the cut key among opens.
- Drag the grip to reorder open items only; done/skipped rows are not reorder targets.

## Defaults

- Recurring templates can be paused (`isActive = false`); paused templates do not spawn into new paydays.
- `EVERY` (non-installment): `defaultAmount` / `minimumAmount` are monthly totals, split evenly onto mid-month and month-end (shares always sum to the monthly cents). Migration `0011_every_monthly_amounts` doubles older per-payday EVERY amounts once and reseeds open PENDING spawned rows.
- Defaults UI for `EVERY` (non-installment): the amount and minimum are entered **per payday** (default) or **per month**; the form posts `amountBasis` and the server stores the monthly total (per payday X = 2X). A missing `amountBasis` means per month. Edit opens per payday only when every set amount splits evenly, otherwise per month so no cent is lost. A live preview shows mid-month, month-end and monthly totals; the list row shows the per-payday amount with the monthly total as secondary text.
- Fixed-N installments: X = default amount; stop when completed reaches N; `EVERY` spawns at most once per calendar month per template (full X, not split).
- “Add missing defaults” applies templates to the current open payday with existing gates (`hasTemplate`, fund-from fit, installment remaining).

## Icons & brands

- Auto mode resolves brand from the item/destination name on the server, then falls back to keyword category icons.
- Destination cards show brand badges (SVG or monogram) plus live template usage counts (active and paused).
- Client never bundles `simple-icons`; use `/api/brand-icon` and `/api/icon-search` when the UI needs live lookup.

## History activity

- Newest-first Activity section on `/history`.
- Logged actions only: decide, skip, add item, remove item, finish, toggle done.
- Quiet actions (receive, reorder, approve, restore/reopen, notes, template archive) emit nothing.
