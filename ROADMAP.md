# Kinsena roadmap

Keep the payday checklist useful on its own. Recording an expense should never mark a bill paid implicitly.

## Implemented

- Payday planning, reusable defaults, calendar, history and bill decisions.
- Optional Spending, payday budgets, refunds, recap and carryover.
- Transactions, account balances, transfers and explicit bill payments.
- Private and temporary demo workspaces, admin management and database snapshots.
- Web export and native Rune clients for Linux and macOS.

## Next verification work

1. Check mobile Safari and Android Chrome with real keyboards, safe areas, large text and screen readers. Review the same flow in Rune on both Mac architectures and Linux.
2. Complete native parity for configurable session limits, currency and server diagnostics. Confirm behavior during connection loss and session expiry.
3. Resolve the free-text payment method in the web expense form. The current transaction API has account identifiers and no free-text payment-method field. Avoid promising persistence for that field.
4. Rehearse full recovery with private workspaces, then test upgrades from the previous server release.
5. Validate desktop artifacts, signing custody, Mac notarization and update recovery before public distribution.

## Later

Prepare the populated public demo and finish the Kinsena and Blood articles. Keep Blood in the experiment until a small pilot demonstrates a benefit. Evaluate opt-in AI separately, with fictional records first. Experiment with encryption at rest (for example Turso's pure Rust engine or per-user SQLCipher workspace keys) on a separate branch before touching `main`.

The Electron prototype is superseded by Rune. Public registration remains closed.
