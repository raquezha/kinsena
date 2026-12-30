# Phase 2 Linux Acceptance Gate (Authenticated Rune)

- **Base commit evaluated:** `70da391` (`feat/phase2-reuse-spending`, PR #10)
- **Environment:** [environment.txt](environment.txt) (`Linux 7.2.11-arch1-1 x86_64`, `rustc 1.99.1`, `cargo 1.99.1`, `node v22.22.3`, `tesseract 5.5.6`, `Xvfb :97`)

## Confirmed Defect Found & Fixed

- **Rune `link_transaction` omitted optimistic concurrency revisions** (`desktop-rune/src/api.rs`, `desktop-rune/src/main.rs`):
  - `SpendingEntry` and `ExpenseRow` now retain `revision: i64`.
  - `LinkTransactionBody` and `link_expense_to_bill` now send both `expectedRevision` (route item) and `expectedTxRevision` (transaction), and guard against stale `selected_bill_revision` before issuing `POST /api/v1/items/{id}/link-transaction`.
  - Added unit test `api::link_transaction_body_serializes_expected_revisions`.

## Automated & Build Gates

| Component | Command | Result |
|---|---|---|
| Backend tests | `cargo test --manifest-path backend/Cargo.toml --locked` | **PASS** (68 passed, 0 failed) |
| Rune tests | `cargo test --manifest-path desktop-rune/Cargo.toml --locked` | **PASS** (39 passed, 0 failed) |
| Release builds | `cargo build --manifest-path backend/Cargo.toml --release --locked` & `cargo build --manifest-path desktop-rune/Cargo.toml --release --locked` | **PASS** |

## Authenticated Rune Runtime Verification (`Xvfb :97`, Disposable DB)

Driver: [rune-runtime.py](rune-runtime.py) against [fixture.py](fixture.py) with an HTTP proxy recording `POST /api/v1/items/{id}/link-transaction` payloads ([link-trace.json](rune-run/link-trace.json)) and before/after backend snapshots ([rune-results.json](rune-run/rune-results.json)).

| Scenario | Result | Before -> After Backend State |
|---|---|---|
| 1. One-tap Payday check-off (`Water bill`) | **PASS** | `isDone: true`, `linkedTransactionId: null`, `transactions: 3 -> 3`, `netSpent: 24000 -> 24000` |
| 2. Optional expense capture after check-off (`32.50`, `GCash`) | **PASS** | `fullAmount: 2500`, `actualPaidAmount: 3250`, `paymentMethod: "GCash"`, `budgetId: null`, `transactions: 3 -> 4`, `netSpent: 24000 -> 24000` |
| 3a. Link existing expense (`Keep Coffee`, Keep budget) | **PASS** | `routeItemId: 4`, `budgetId: 1`, `paymentMethod: "Visa"`, `expectedRevision: 0`, `expectedTxRevision: 0` (`200`), `netSpent: 24000 -> 24000` |
| 3b. Link existing expense (`Exclude Lunch`, Exclude budget) | **PASS** | `routeItemId: 5`, `budgetId: null`, `paymentMethod: "Debit"`, `expectedRevision: 0`, `expectedTxRevision: 0` (`200`), `netSpent: 24000 -> 16000` (`-8000`) |
| 4a-4d. Pay (`65.00`, `Maya`) -> Detach Keep -> Recheck (no dup) -> Reuse detached | **PASS** | Detached `detachedFromRouteItemId: 6`; recheck keeps `transactions: 5 -> 5`; relink sends `expectedRevision: 3`, `expectedTxRevision: 1` (`200`), `detachedFromRouteItemId: null`, `paymentMethod: "Maya"` |
| 5a-5b. Stale revision handling on link (`Snack stale` + `Stale Snack`) | **PASS** | Stale link sent `expectedRevision: 0`, `expectedTxRevision: 0` -> `409 Conflict`, unlinked state preserved; after Refresh, retry sent `expectedRevision: 0`, `expectedTxRevision: 1` -> `200` |
| 6a. Edit linked expense (`Water bill`: `32.50 -> 35.00`) | **PASS** | Link preserved (`routeItemId: 3`), `fullAmount: 2500` vs `actualPaidAmount: 3500`, `paymentMethod: "GCash"` |
| 6b. Record refund (`Phase2 Refund`, `15.00`, `BPI`, `This budget`) & Spending visibility | **PASS** | `type: "REFUND"`, `amount: 1500`, `paymentMethod: "BPI"`, `transactions: 5 -> 6`, `netSpent: 16200 -> 14700` (`-1500`), `₱353.00` left (`₱147.00 spent of ₱500.00`) |
| 7a-7c. Finish -> Reopen -> Finish Payday without duplication | **PASS** | `isClosed: false -> true -> false -> true`, `transactions: 6 -> 6 -> 6 -> 6`, `linkedTransactionId`s preserved |

## Evidence & Checksums

- Runtime assertions & wire trace: [rune-results.json](rune-run/rune-results.json), [link-trace.json](rune-run/link-trace.json)
- Screenshots: [rune-run/](rune-run/) (`7` PNGs)
- Logs: [logs/](logs/) (`backend-tests.log`, `rune-tests.log`, `rune-runtime.log`, `backend.log`)
- Checksums: [SHA256SUMS.txt](SHA256SUMS.txt)
