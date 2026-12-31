# Phase 3 Final Linux Acceptance Gate (Authenticated Rune)

- **Commit evaluated:** `871b86e42b0fbeb5c4a82ddbe99c3f7facac2bc9` (`feat/phase3-expense-quantity-details`, PR #11)
- **Environment:** [environment.txt](environment.txt) (`Linux 7.2.11-arch1-1 x86_64`, `rustc 1.99.1`, `cargo 1.99.1`, `node v22.22.3`, `tesseract 5.5.6`, `Python 3.14.10`, `Xvfb :97`)

## Automated & Build Gates

| Component | Command | Result |
|---|---|---|
| Backend tests | `cargo test --manifest-path backend/Cargo.toml --locked` | **PASS** (78 passed, 0 failed) |
| Rune tests | `cargo test --manifest-path desktop-rune/Cargo.toml --locked` | **PASS** (40 passed, 0 failed) |
| Release builds | `cargo build --manifest-path backend/Cargo.toml --release --locked` & `cargo build --manifest-path desktop-rune/Cargo.toml --release --locked` | **PASS** |

## Authenticated Rune Runtime Verification (`Xvfb :97`, Disposable DB)

Driver: [rune-runtime.py](rune-runtime.py) against [fixture.py](fixture.py) with an HTTP proxy recording mutating API payloads ([http-trace.json](rune-run/http-trace.json)) and before/after backend snapshots ([rune-results.json](rune-run/rune-results.json)).

| Requirement | Scenario | Result | Verified Backend & UI State |
|---|---|---|---|
| 1 | Ordinary expense without measurement details (`Ordinary Coffee`, `120.00`) | **PASS** | `quantity: null`, `unit: null`, `billingPeriodStart: null`, `billingPeriodEnd: null` |
| 2 | Collapsed `Additional details` & optional blank fields (`Optional Blank`, `55.00`) | **PASS** | Collapsed by default; toggles `Additional details` <-> `Hide details`; blank submit persists `null` for all 4 optional fields |
| 3 & 4 | Electricity, water, pet food, fuel; exact decimals, explicit `0`, missing | **PASS** | `Electricity` (`185.5 kWh`), `Water` (`0.000` -> `"0" m³`), `Pet` (`2.375 kg`), `Fuel` (`32.5 L`) persisted with exact values |
| 5 | Billing period creation, editing, and removal (`Period Cycle`, `75 kWh`) | **PASS** | Created `2026-12-01..2026-12-31`, edited to `2026-12-05..2026-12-28`, cleared to `null..null` while preserving `75 kWh` |
| 6 | One-tap Payday check-off (`Water bill`) & optional Payday capture (`Electricity bill`) | **PASS** | One-tap check-off creates no transaction (`linkedTransactionId: null`); Payday capture persists `142.75 kWh`, `2026-11-01..2026-11-30`, `GCash` |
| 7 | Edit linked expense without changing planned allocation (`Electricity bill`) | **PASS** | Actual `25000 -> 26000`, `142.75 -> 150.25 kWh`, `routeItemId: 4` preserved, `fullAmount: 25000` unchanged |
| 8 | Preservation of legacy categories (`Legacy Solar`, `Utilities Legacy`) | **PASS** | Editing `Legacy Solar` preserves `category: "Utilities Legacy"` and `10.5 kWh` |
| 9 | Invalid quantity, unit, and billing period validation | **PASS** | Missing unit (`12.5` + No unit), >3 decimals (`1.2345 kWh`), reversed period (`2026-12-31..2026-12-01`) all rejected (`400`), zero invalid rows persisted |
| 10 | Stale expense edit (`409`) & concurrent write revision guard (`Stale Target`) | **PASS** | Stale Rune edit sent `expectedRevision: 0` -> `409 Conflict` without overwriting newer `99.5 kg` (`revision: 1`); concurrent `PUT` race returned `[200, 409]` |
| 11 | Financial refund vs explicit quantity return | **PASS** | `Cashback Refund` (`REFUND`, `1500`, `quantity: null`); `Kibble Return` (`REFUND`, `3000`, `2.5 kg`) |
| 12 | Unlink, relink, finish, reopen, finish Payday (`Electricity bill`) | **PASS** | Unlink (`detachedFromRouteItemId: 4`), relink (`routeItemId: 4`), finish -> reopen -> finish all preserve `150.25 kWh` and `2026-11-01..2026-11-30` |
| 13 | Responsive Rune layout (`1280x900` & `900x720` with expanded details) | **PASS** | Expanded fields and entries remain accessible without clipped controls or broken overflow |

## Evidence & Checksums

- Runtime assertions & wire trace: [rune-results.json](rune-run/rune-results.json), [http-trace.json](rune-run/http-trace.json), [seed.json](rune-run/seed.json)
- Screenshots: [rune-run/](rune-run/) (`7` PNGs)
- Logs: [logs/](logs/) (`backend-tests.log`, `rune-tests.log`, `rune-runtime.log`, `backend.log`)
- Checksums: [SHA256SUMS.txt](SHA256SUMS.txt)
