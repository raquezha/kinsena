# Desktop Client (Rune)

Kinsena ships a native desktop client in `desktop-rune/` built with [Rune](https://github.com/anomalyco/rune). It connects to the same `/api/v1/*` server as the web app and includes an offline demo mode using the fictional Mika scenario.

## Architecture

Rune uses an immediate mode Elm / MVU architecture in Rust:

- **Composed state structs (`src/state.rs`):** `SessionState`, `UpdaterState`, `ReviewState`, and `HistoryState` live inside root `State`. Views are pure functions `(&State, &KinsenaTheme) -> El`.
- **Feature action modules (`src/features/`):** Payday, Spending, and Admin mutations and delegated `WorkerEvent` handlers live in `payday_actions.rs`, `spending_actions.rs`, and `admin_actions.rs`.
- **Typed API requests (`src/api.rs`):** Request structs (`PayItemRequest`, `LinkTransactionRequest`, `CreateExpenseRequest`, `UpdateExpenseRequest`) preserve omitted vs `null` vs explicit `0` quantities and concurrency revisions.
- **Shared helpers:** `format.rs` (currency and funding labels), `prefs.rs` (local appearance persistence), and `types.rs` (`SpendingMode`, `BudgetParticipation`).
- **Explicit concurrency:** network requests run on `thread::spawn`, send `WorkerEvent` values over an `mpsc` channel, call `waker()`, and apply updates in `poll()`.

## Shared tokens and bundled assets

- **Palettes**: run `node scripts/gen-rune-palettes.mjs` to regenerate all 42 light and dark palettes from `web/src/lib/palettes.ts` into `desktop-rune/src/palettes.rs`.
- **Fonts**: `GoogleSansFlex.ttf` is bundled in `desktop-rune/assets/fonts/` and assigned explicitly in `desktop-rune/src/theme.rs` with tuned tracking and tabular numerals (`'tnum' 1`).
- **Icons**: `desktop-rune/src/icons.rs` embeds `backend/assets/brands.json` for brand SVGs and monograms, and syncs all 38 UI icons from `backend/assets/lucide-icons.json` (extracted from `web/node_modules/lucide-react` via `scripts/sync-lucide-icons.mjs`). A unit test verifies every icon matches the bundle byte for byte.
- **Toby companion**: `desktop-rune/assets/toby-rest.rgba` (`96x104`) renders the resting cat in the sidebar with click quips and a Settings toggle.

## Testing and verification

```bash
cd desktop-rune
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --features tooling --locked
./target/debug/kinsena-rune --scene payday-sheet --tree /tmp/payday-sheet.json --snap /tmp/payday-sheet.png
```

Use `--tree` to inspect exact element bounds, text families, tracking values, and margins without opening a window. Release builds omit the `tooling` feature to stay small (`cargo build --release --locked`).

## Security and signed releases

- Remote server URLs require `https://`; plain `http://` is limited to loopback (`localhost`, `127.0.0.1`, `[::1]`).
- Session tokens stay in memory only and clear on logout.
- Pushing a `desktop-v*` tag triggers `.github/workflows/desktop-release.yml`, which builds and tests Linux x64, macOS arm64, macOS x64, and Windows x64, signs archives with Ed25519 via `desktop-rune/updates/cli.mjs` (`DESKTOP_SIGNING_PRIVATE_KEY` verified against `KINSENA_UPDATE_PUBLIC_KEY`), generates `SHA256SUMS.txt`, and publishes the GitHub Release.
