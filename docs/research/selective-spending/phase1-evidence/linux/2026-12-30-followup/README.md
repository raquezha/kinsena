# Linux follow-up: incomplete

Source tested: commit `0bd7af7`. All financial data and screenshots came from disposable synthetic fixtures. This evidence does not approve Phase 1.

## Corrections and verification

- Ordinary checks with Spending enabled now save in one tap without creating an expense. Web retains the existing optional payment flow in item details. Rune retains it in the item panel.
- Rune now shows linked-expense choices when the checked item's details panel is already open.
- Rune: 38 tests passed and the pinned Rust 1.99.1 release build passed. Web: 211 tests, type check, lint, and production export passed. Web lint reports three warnings. The backend was unchanged; previous fresh backend evidence remains in `../logs`.
- `web-run/web-results.json` records actual Web one-tap and optional payment checks on three layouts. Linked-expense cancel, remove, and keep/recheck were split across those layouts.
- `rune-run/rune-results.json` records an authenticated native run of cancel, keep, remove, recheck, finish, reopen, add/check forgotten item, finish again, and delayed year switching. Some linked expenses were seeded through the API, not the Rune payment form.
- `rune-run/spending-at-driver-failure.png` shows the actual authenticated Spending window. The driver failed because it searched for a budget name not shown on that screen. This is a driver failure, not evidence of a product defect. The screen shows 413.00 remaining and 87.00 spent of 500.00. The synthetic API states are in `financial-api.json`.
- Logs normalize local paths and trailing whitespace. These scripts and results are not a complete acceptance run.

## Remaining work

Complete native Spending entry, budget, payment-method, enabled/disabled and theme checks. Run the full lifecycle and linked-expense choices on each Web layout and Rune using equivalent restored synthetic snapshots. Verify installments, all financial values, responsive interactions and approved designs. Complete the PASS/FAIL/NOT RUN matrix and independent checksum review. Review the fixes and evidence independently before owner approval. Do not substitute API mutations for required UI interactions.

The scripts are work in progress. Follow the isolation instructions in `../README.md`. The native driver requires X11 and a fresh disposable fixture. Never point it at personal data.
