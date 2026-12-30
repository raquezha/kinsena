# Kinsena product-model audit evidence

Audit date: 2026-12-30 (Asia/Manila). This is a read-only investigation; no project files or PRs were changed.

## Revision and test scope
GitHub compare returned main identical to 73ba65b00d6b8e87bd7e001feabb4169492dd444 (the previous research revision). Git clone/fetch via direct HTTPS could not complete due to TLS trust failure. The checkout had a known main ancestor, 58117a525e67d15f424394f7309c70b5810b0eec. GitHub compare confirmed exactly three commits and five modified paths. I reconstructed a disposable source snapshot from git archive of that ancestor and the five latest GitHub connector blobs; all five git hash-object values matched the connector's SHA. The existing working tree remains on integrate-main 0cc81d15fb9ad703ba610f89406c0bc1a098bc60 (clean).

Web unit suite and web production export were run from the reconstructed source: 208/208; build successful (font fallback warning). The original dependency symlink attempt failed Turbopack module resolution; copying the already-installed dependencies to the disposable workspace resolved it.

Cargo/rustc were absent in this execution environment. The preserved server and test binaries were used, not rebuilt. The cached backend implementation is corroborated by the source diff: 2583555 to 58117a5 changes only Cargo version/lock and bundled icons in backend, and 58117a5 to 73ba65b changes no backend files. Binary build provenance cannot be proven from timestamps alone. The older Rune executable reports v0.1.0; the latest source is v0.1.1 with further changes. Rune tests/headless image are older-binary evidence only. Browser Playwright was attempted using the new static build and preserved server; Chromium launcher existed but the binary was missing at /usr/lib/chromium/chromium. No browser/UI assertions ran. The static mockups are proposed examples, not screenshots of implemented functionality.

## Reproduce
Use a local clone checked out at pinned main, with rust/cargo and web dependencies installed:
    cargo build --manifest-path backend/Cargo.toml
    cargo test --manifest-path backend/Cargo.toml --test transactions_v2 --test spending --test payday_lifecycle_regressions
    python3 api-fixture.py "$(pwd)/backend/target/debug/kinsena-server"
    python3 migration-fixture.py "$(pwd)/backend/target/debug/kinsena-server"
    npm --prefix web run test:unit
    npm --prefix web run build:export
    cargo test --manifest-path desktop-rune/Cargo.toml
    cargo build --manifest-path desktop-rune/Cargo.toml --features tooling
    desktop-rune/target/debug/kinsena-rune --scene spending --snap /tmp/rune-spending.png --size 1280x800 --scale 1 --theme dark --settle

The Python fixtures create disposable databases, issue requests to a loopback server, assert observed behavior and remove their databases. No real financial data is used. A passing fixture means the current behavior was reproduced, not that the behavior is desired. All raw money amounts in API logs are in centavos.

To try the browser fixture with a locally installed Playwright Chromium, update the import path and executablePath to your environment, then run node browser-fixture.mjs <server-binary> <web/out> <screenshot-output-directory>. Browser test could not execute past launch in this session.

## Source anchors (all on pinned main)
- backend/src/services/transactions.rs:17–79 input/output/record types; 122–190 validation and budget assignment; 208–317 creation; 319–385 update/delete; 387–495 record payment; 497–546 undo.
- backend/src/db/migrations.rs:594–617 legacy spending entries; 620–717 unified transactions, active route uniqueness, FK and legacy backfill.
- backend/src/services/mod.rs:285–340 delete custom payday; 715–785 checklist/instalment transition; 859–900 generic done path; 928–955 remove item; 1235–1276 derived account balances; 1552–1579 reopen.
- backend/src/api/spending.rs:24–35 Spending enabled gate; 83–104 budgets; 107–172 budget create/edit; 273–379 recap.
- web/src/app/(app)/page.tsx:357–443 check and payment requests; 1763–1840 payment sheet.
- web/src/app/(app)/spending/page.tsx:39–45 mapper; 127–149 filtered load; 201–240 editing and save; 630–645 payment input; 690–705 row display.
- web/src/lib/spending.ts:58–61 daily filter.
- web/src/app/(app)/history/page.tsx:180–193 data sources; 281–302 planned checked routing; 644–669 Bills insights.
- web/src/components/history-charts.tsx:1932–1968 variable bill amounts grouped by name, not consumption.
- desktop-rune/src/api.rs:199–209 SpendingEntry; 554–603 bill payment/undo; 1156–1186 create/delete only; 1464–1487 filter and test.
- desktop-rune/src/main.rs:1102–1216 check/pay/undo, default record checkbox; 1032–1050 mapped spending.
- desktop-rune/src/views/spending.rs:213–255 add expense row, 295–330 delete-only list.
- backend/tests/transactions_v2.rs:12–40 migration, 148–259 payment and undo, 559–611 plan vs actual separation, 614–693 installment progress, 799–838 deletion preserves evidence.
- docs/agents/product-rules.md, README.md: core routing and optional Spending.

The evidence pack contains raw assertion outputs, exact relevant cached Rust test logs, fresh web tests/build logs, comparison metadata, and older Rune demo screenshot. These are investigation artifacts, not code intended for the project.
