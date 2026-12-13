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
- Drag the grip handle on open cards to set your priority order.
- Check off routed items as you pay them (with an **Undo** toast and `Ctrl+Z` / `Cmd+Z`).
- On mobile, swipe left on an item to delete it with undo.

!!! tip "Built-in math"
You can type quick sums like `10,538.91 + 3403` directly into amount fields. All money values are stored as exact integer centavos and rounded half-up.

## 4. Finish into History

Once you're done, finish the payday to archive a read-only snapshot in **History**. The **Activity** feed logs key actions (decide, skip, add, remove, finish, toggle done). Finished one too early? You can reopen the most recent finished payday.

## Keyboard Shortcuts

Works anywhere outside text fields:

| Key                | Action                                                 |
| ------------------ | ------------------------------------------------------ |
| `1` to `4`         | Switch main tabs (Active, History, Defaults, Settings) |
| `n`                | Add a new item                                         |
| `i`                | Open **Add money in**                                  |
| `c`                | Open salary, note, and finish sheet                    |
| `Esc`              | Close the open sheet                                   |
| `Ctrl+Z` / `Cmd+Z` | Undo the last action                                   |
| `F`, `M`, `U`, `S` | Inside an item sheet: Full, Min, Custom, Skip          |

## Phone Install & Privacy

- **Installable PWA:** Use **Add to Home Screen** on iOS or Android (requires HTTPS for remote hosts). Kinsena never caches stale payment state offline.
- **Single-user auth:** Passphrases are checked in constant time and never stored in SQLite or Git. Sessions last 7 days in SQLite using HTTP-only, SameSite Strict cookies, with automatic rate limiting after 10 failed attempts in a minute.
