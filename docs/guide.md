# User Guide

## 1. Set up your Defaults

Open **Defaults** to add your accounts/billers (**Destinations**) and recurring items:

- **Variable bills:** Leave the amount blank if an electric or credit card bill changes each month.
- **Funding timing:**
  - **Split monthly** (`EVERY`): Enter the monthly total; Kinsena splits it evenly across mid-month and month-end.
  - **Before due date** (`BEFORE_DUE`): Picks the payday right before the item's due day.
  - **Mid-month** / **Month-end**: Always lands on that half of the month.
- **Pause or installments:** Pause any template to skip upcoming paydays, or set a fixed number of installments so it stops automatically when finished.
- **Auto icons:** Keep icons on **Auto** for automatic brand/category matching, or pick a custom icon in the sheet.

## 2. Plan before payday

Kinsena automatically prepares the next mid-month and month-end paydays. You can add one-off items, change expected salary, or click **Update payday** on Defaults to sync template edits into your open payday.

## 3. Route when money arrives

When salary, a bonus, or side income arrives, tap **Add money in**. Recording your first entry switches the payday into routing mode:

- Pick **Full**, **Min**, **Custom**, or **Skip** (with an option to move skipped items to the next payday).
- Drag the grip handle on open cards (or press `ArrowUp` / `ArrowDown` when focused) to set your priority order.
- Check off routed items as you pay them (with an **Undo** toast and `Ctrl+Z` / `Cmd+Z`).
- On mobile, swipe left on an item to delete it with undo.

!!! tip "Dedicated amount editor"
    Tapping any money field opens the dedicated amount editor keypad (no system keyboard on mobile or tablet). You can enter sums and differences like `10,538.91 + 3403` or `500 - 80` with the keypad or physical keys on desktop. All money values are stored as exact integer centavos and rounded half up.

## 4. Optional Spending and measurements

Enable or disable **Spending** under **Settings > Appearance**. When enabled:

- Record single or **grouped purchases** and refunds. Grouped purchases share one date, payment method, note, optional non counted checkout total, and optional private receipt (JPEG, PNG, WebP, or PDF up to 5 MB inside your SQLite database, with no OCR), while each item keeps its own category, amount, measurement, and budget inclusion.
- Reuse previously entered categories, items, and payment methods from your own history. Manage recorded categories with safe **Rename** and explicit **Merge**, and retire old payment method suggestions without deleting past labels.
- Add optional measurement details: **quantity** (supports decimals and explicit `0`), **unit**, and **billing period start and end**.
- Assign entries to a non overlapping budget period or leave them standalone. Budget participation supports explicit opt in and opt out (`autoBudget`).
- Review recorded expenses under **Spending > Categories** and **Review** with date presets (`Today`, `This week`, `This month`, `Custom`), a searchable category selector, a payment method filter, and drill down sheets that restore keyboard focus on close.
- When unchecking a Payday item that has a linked expense, choose **Uncheck only (keep expense)**, **Uncheck and remove expense**, or **Cancel**. Kept expenses remember their provenance so rechecking never duplicates them.

## 5. Currency isolation and legacy records

Each payday, budget, and transaction stores its own authoritative currency:

- Changing your display currency in **Settings > Pay schedule** does not rewrite historical records.
- Legacy paydays or budgets created before schema v22/v23 have unknown (`NULL`) currency until you explicitly confirm them using the one time confirmation prompt.
- History separates currencies cleanly instead of summing mismatched amounts. When a year contains mixed or unconfirmed currencies, scalar totals show as unavailable and per currency totals are listed instead.
- Destination opening balances without a confirmed currency stay separated from transaction totals.

## 6. Finish into History

Once you are done, finish the payday to archive a snapshot in **History**. The **Activity** feed logs key actions (decide, skip, add item, remove item, finish, toggle done). Finished one too early? Reopen the most recent finished payday without reversing payments or recorded expenses.

## Keyboard Shortcuts

Works anywhere outside text fields:

| Key                | Action                                                 |
| ------------------ | ------------------------------------------------------ |
| `1` to `4`         | Switch main tabs (Payday, History, Defaults, Settings) |
| `n`                | Add a new item                                         |
| `i`                | Open **Add money in**                                  |
| `c`                | Open salary, note, and finish sheet                    |
| `Esc`              | Close the open sheet                                   |
| `ArrowUp` / `ArrowDown` | Reorder focused open checklist item               |
| `Ctrl+Z` / `Cmd+Z` | Undo the last action                                   |
| `F`, `M`, `U`, `S` | Inside an item sheet: Full, Min, Custom, Skip          |

## Phone Install, Multi-User Accounts & Security

- **Installable PWA:** Use **Add to Home Screen** on iOS or Android (requires HTTPS for remote hosts). Kinsena never caches stale payment state offline.
- **Multi-user workspaces:** Each private user gets an independent SQLite database under `kinsena.workspaces/`. The `admin` account manages users, security limits, server settings, and backups, and receives `403 Forbidden` on all financial endpoints.
- **Sessions & rate limits:** Passwords are verified with Argon2 (constant time). Sessions are stored in SQLite using HTTP only, SameSite Strict cookies (and Bearer tokens for Rune), with configurable expiry and automatic rate limiting after repeated failed attempts.
