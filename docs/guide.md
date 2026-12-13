# User Guide

## Workflow

1. **Set up Defaults:** Add destinations (accounts and billers) and recurring items under **Defaults**. Leave the amount blank when it varies. Choose how each item is funded: **Split monthly** (`EVERY`, monthly total split evenly across mid-month and month-end), mid-month, month-end, or **Before due date** (`BEFORE_DUE`). Pause any recurring item to skip future paydays, or attach a fixed-N installment plan. Icons stay **Auto** (server-side brand/keyword matching) or can be overridden in the sheet.
2. **Plan upcoming paydays:** Kinsena creates the next mid-month and month-end paydays automatically. Add one-off items, use **Update payday** on Defaults to sync template changes, or create a custom one-off payday date.
3. **Record money in:** When salary, 13th month, or other income arrives, record it with **Add money in**. Any entry switches the payday to routing mode. Choose **Full**, **Min**, **Custom**, or **Skip** (optionally moving skipped items to the next payday). Drag the grip on open rows to reorder priority, tick items to mark them routed (with **Undo**), or swipe left on mobile to delete.
4. **Totals and rounding:** Amounts are stored as integer centavos, and math expressions like `10,538.91 + 3403` round half-up. Blank amounts are skipped in totals and counted in a warning note.
5. **History and Activity:** Finish a payday to archive it as a read-only record in **History**, alongside a newest-first **Activity** feed (decide, skip, add item, remove item, finish, toggle done). You can reopen the most recent finished payday if needed.

## Keyboard Shortcuts

Outside text fields:

- `1` to `4`: switch main tabs
- `n`: add an item
- `i`: open **Add money in**
- `c`: open salary, note, and finish sheet
- `Esc`: close the active sheet
- `Ctrl+Z` / `Cmd+Z`: undo the last undoable action
- Inside an item sheet: `F` (Full), `M` (Min), `U` (Custom), `S` (Skip)

## Install on a Phone

Kinsena includes a web app manifest and app icons. Use **Add to Home Screen** in Safari or your browser's install menu (HTTPS required for remote hosts). There is no offline cache so payment state is never stale.

## Private Access

- Single built-in passphrase login compared in constant time (never stored in SQLite or Git).
- HTTP-only, SameSite Strict session cookies (`Secure` on HTTPS; plain HTTP allowed on loopback and `100.64.0.0/10` CGNAT private VPN ranges).
- Sessions persist for 7 days in SQLite; 10 failed sign-ins within a minute trigger a temporary rate limit.
