# Batch 6 Final Linux Acceptance Gate (Authenticated Rune)

- **Base commit evaluated:** `a0a7910` (`refactor/batch-6-shared-contracts`, PR #18)
- **Environment:** [environment.txt](environment.txt) (`Xvfb :97`, disposable SQLite DB)

## Confirmed Defect Found & Fixed

- **Spending Review `availableCategories` case-sensitive duplication** (`backend/src/domain/spending.rs`):
  - `compute_spending_review` previously collected `available_categories` in a case-sensitive `BTreeSet<String>` while grouping `categories` case-insensitively (`to_ascii_lowercase()`).
  - Transactions with `"Electricity"`, `"electricity"`, and `"ELECTRICITY"` produced three duplicate filter chips (`ELECTRICITY`, `Electricity`, `electricity`) in Rune and Web Spending Review.
  - Replaced `category_set: BTreeSet<String>` with `category_map: BTreeMap<String, String>` keyed by `cat.to_ascii_lowercase()`, and extended `domain::spending::tests::category_grouping_is_case_insensitive_like_filtering` to assert `r.available_categories.len() == 1`.
  - Verified `cargo test --manifest-path backend/Cargo.toml --locked --lib domain::spending` (5/5 passed).

## Authenticated Rune Runtime Verification (`Xvfb :97`, Disposable DB)

Driver: [rune-runtime.py](rune-runtime.py) against [fixture.py](fixture.py) with an HTTP proxy recording API payloads ([http-trace.json](rune-run/http-trace.json)) and before/after snapshots ([rune-results.json](rune-run/rune-results.json)).

| Scenario | Result | Verification Summary |
|---|---|---|
| 1. Login and navigation | **PASS** | Signed in to `kinsena-server` via HTTP proxy; navigated Payday, Spending, History, Settings |
| 2. Legacy unknown currency handling | **PASS** | `Legacy Unconfirmed` (`currency: NULL`) displayed banner; `Cancel` preserved `NULL`; `Confirm PHP` persisted `PHP` and removed banner |
| 3. Payday one-tap check, finish, reopen | **PASS** | One-tap `Water bill` (`isDone: true`, no duplicate tx); `Finish` (`isClosed: true`) and `Reopen` (`isClosed: false`) preserved linked `Coffee bill` tx |
| 4. Linked expense preservation & editing | **PASS** | Edited `Coffee bill` (`120.00` -> `135.00`); preserved `note`, `destinationId`, `paymentMethod: "Visa"`, `routeItemId`, `currency: "PHP"` |
| 5. Spending Review, category filter, refunds, measurements & case-insensitive grouping | **PASS** | Grouped `Electricity` / `electricity` / `ELECTRICITY` into one chip & category (`3` records, `475.00` PHP, `305.5 kWh`), Pet `-0.625 kg`, `Cashback Refund` |
| 6. Currency isolation & Destinations | **PASS** | Review `USD` isolated `Cloud Hosting` (`$50.00`); `Legacy Bank` showed `Opening 1500.00 · unconfirmed` + separated `PHP`/`USD` balances; `2026` History stayed `PHP` under `USD` settings |
| 7. History financial accuracy & chart overflow | **PASS** | `Overview` KPIs matched backend `history/summary` (`₱101,250.00`, `26` finished, `67%` free); `Insights` rendered 26+ paydays without overflow |
| 8. Window resizing & Light/Dark appearance | **PASS** | Resized `1280x900` <-> `900x720` (`History Insights`) and `1280x1150`; toggled Settings `Dark` -> `Light` -> `Dark` |

## Evidence & Checksums

- Runtime assertions & wire trace: [rune-results.json](rune-run/rune-results.json), [http-trace.json](rune-run/http-trace.json)
- Screenshots: [rune-run/](rune-run/) (`15` PNGs)
- Logs: [logs/](logs/) (`backend.log`, `rune-runtime.log`, `rune-window.log`)
- Checksums: [SHA256SUMS.txt](SHA256SUMS.txt)
