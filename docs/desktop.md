# Desktop Client (Rune)

Kinsena ships a native desktop client in `desktop-rune/` built with [Rune](https://github.com/anomalyco/rune). It connects to the same `/api/v1/*` server as the web app and includes an offline demo mode using the fictional Mika scenario.

## Architecture

Rune uses an immediate mode Elm / MVU architecture in Rust:

- **One state struct**: all app state lives in `struct State`. Views are pure functions `(&State, &KinsenaTheme) -> El`.
- **Direct updates**: button and input callbacks mutate `&mut State` directly and Rune repaints only the changed regions.
- **Explicit concurrency**: network requests run on `thread::spawn`, send `WorkerEvent` values over an `mpsc` channel, call `waker()`, and apply updates in `poll()`.
- **Explicit theming**: every view receives `t: &KinsenaTheme` instead of implicit global context.

If you come from Android, Jetpack Compose, or KMP:

| KMP / Jetpack Compose | Rune (`desktop-rune`) |
| --- | --- |
| `@Composable` screen function | `fn view_*(s: &State, t: &KinsenaTheme) -> El` |
| `ViewModel` + `StateFlow` | `struct State` |
| `Modifier` chain | Builder methods on `El` |
| `MaterialTheme.colorScheme` | `KinsenaTheme` resolved from `palettes.rs` |
| `isSystemInDarkTheme()` | `cx.system_dark()` |
| `res/font/*.ttf` | `include_bytes!` in `AppSpec::fonts` |
| `remember { ... }` | `OnceLock` static caches |
| Paparazzi / Roborazzi + Semantics tree | `--snap out.png` + `--tree out.json` |

## Shared tokens and bundled assets

- **Palettes**: run `node scripts/gen-rune-palettes.mjs` to regenerate all 42 light and dark palettes from `web/src/lib/palettes.ts` into `desktop-rune/src/palettes.rs`.
- **Fonts**: `GoogleSansFlex.ttf` is bundled in `desktop-rune/assets/fonts/` and assigned explicitly in `desktop-rune/src/theme.rs` with tuned tracking and tabular numerals (`'tnum' 1`).
- **Icons**: `desktop-rune/src/icons.rs` embeds `backend/assets/brands.json` for brand SVGs and monograms, and syncs all 38 UI icons from `backend/assets/lucide-icons.json` (extracted from `web/node_modules/lucide-react` via `scripts/sync-lucide-icons.mjs`). A unit test verifies every icon matches the bundle byte for byte.
- **Toby companion**: `desktop-rune/assets/toby-rest.rgba` (`96x104`) renders the resting cat in the sidebar with click quips and a Settings toggle.

## Testing and verification

```bash
cd desktop-rune
cargo test --locked
cargo build --features tooling --locked
./target/debug/kinsena-rune --scene payday-sheet --tree /tmp/payday-sheet.json --snap /tmp/payday-sheet.png
```

Use `--tree` to inspect exact element bounds, text families, tracking values, and margins without opening a window. Release builds omit the `tooling` feature to stay small (`cargo build --release --locked`).

## Security and release signing

- Remote server URLs require `https://`; plain `http://` is limited to loopback (`localhost`, `127.0.0.1`, `[::1]`).
- Session tokens stay in memory only and clear on logout.
- Release archives for Linux x64, macOS arm64, and macOS x64 are signed and verified with Ed25519 via `desktop-rune/updates/cli.mjs` (zero external dependencies). Publishing signed releases is manual and requires `DESKTOP_SIGNING_PRIVATE_KEY` in repository secrets before pushing a `desktop-v*` tag.
