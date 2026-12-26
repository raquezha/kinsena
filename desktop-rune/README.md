# Kinsena Desktop (Rune)

Native desktop client for Kinsena built in Rust with [Rune](https://github.com/anomalyco/rune).
Replaces the earlier Electron preview with a single stripped native binary targeting macOS and Linux.

## Architecture (for KMP / Jetpack Compose developers)

Rune uses an immediate mode Elm / MVU architecture in Rust:

| KMP / Jetpack Compose | Rune (`desktop-rune`) |
| --- | --- |
| `@Composable fun Screen(state: UiState, onEvent: (Event) -> Unit)` | `fn view_payday(s: &State, t: &KinsenaTheme) -> El` |
| `ViewModel` + `StateFlow<UiState>` | Plain `struct State` owned by Rune's runtime |
| `onClick = { viewModel.toggle(id) }` | `.on_press(move \|s: &mut State\| s.toggle_bill(id))` |
| `viewModelScope.launch` + `Dispatchers.IO` | `thread::spawn` + `mpsc` channel + `waker()` + `poll()` |
| Recomposition | Retained layout tree + partial damage repaint |
| `CompositionLocal` (`MaterialTheme.colorScheme`) | Explicit `t: &KinsenaTheme` parameter on every view |
| `Modifier` chain | Builder methods on `El` (`col().px(24.0).radius(22.0)`) |
| `remember { ... }` | `OnceLock` for static assets (`toby_pixels()`, `brands.json`) |
| `isSystemInDarkTheme()` | `cx.system_dark()` (`ThemePref::System`) |
| `@Preview` + Paparazzi / Roborazzi | `scenes` + `--snap out.png` + `--tree out.json` |

## Bundled assets & single source of truth

- **Color palettes**: `scripts/gen-rune-palettes.mjs` generates all 42 light and dark palettes from `web/src/lib/palettes.ts` into `src/palettes.rs`.
- **Fonts**: `assets/fonts/GoogleSansFlex.ttf` (single-family variable font for headings, display numbers, the `15 / 30` logo badge, UI copy, and labels), loaded via `AppSpec::fonts` and explicit `Family::Named("Google Sans Flex")` styles with tabular numerals (`'tnum' 1`).
- **Brand & UI icons**: `src/icons.rs` embeds `backend/assets/brands.json` for brand SVGs and monograms, and syncs all 38 UI icons from `backend/assets/lucide-icons.json` (generated from `web/node_modules/lucide-react` via `scripts/sync-lucide-icons.mjs`). `icons::tests::all_icons_match_bundled_lucide_source` checks parity on every test run.
- **Toby companion**: `assets/toby-rest.rgba` (`96x104`, `39K` raw RGBA) extracted from `web/public/toby-sheet.webp` and uploaded once via `rune::Pixels::from_rgba`.

## Prerequisites

- Rust `1.99.1` (pinned in `rust-toolchain.toml` so `backend/` stays on `stable`).
- On Linux: `pkg-config`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxcb-render0-dev`, `libxkbcommon-dev`, and a Vulkan loader/driver.
- On macOS: Xcode Command Line Tools (renders natively on Metal).

## Development & checks

```bash
# Run unit and headless UI interaction tests
cargo test --locked

# Render headless screenshots and inspect exact layout bounds without a window
cargo build --features tooling --locked
./target/debug/kinsena-rune --scene payday --snap /tmp/payday.png
./target/debug/kinsena-rune --scene payday-sheet --tree /tmp/payday-sheet.json --snap /tmp/payday-sheet.png
./target/debug/kinsena-rune --scene spending --snap /tmp/spending.png
./target/debug/kinsena-rune --scene history-insights --snap /tmp/insights.png
./target/debug/kinsena-rune --scene calendar --snap /tmp/calendar.png
./target/debug/kinsena-rune --scene settings-account --snap /tmp/settings-account.png
./target/debug/kinsena-rune --scene admin --snap /tmp/admin.png
./target/debug/kinsena-rune --scene admin-settings --snap /tmp/admin-settings.png
./target/debug/kinsena-rune --scene login --snap /tmp/login.png

# Build the lean release binary (omits headless tooling)
cargo build --release --locked
```

## Signing keys (Ed25519)

Generate a release signing keypair with zero external dependencies (Node.js built in `node:crypto`):

```bash
node updates/cli.mjs keygen private.key public.pem
node updates/cli.mjs sign archive.tar.gz 0.1.0 darwin-arm64 private.key
node updates/cli.mjs verify archive.tar.gz public.pem darwin-arm64
```

Store `private.key` in your repository secret `DESKTOP_SIGNING_PRIVATE_KEY` before pushing a `desktop-v*` tag. Never commit private keys.

## Live connection rules

- Enforces `https://` for remote servers; plain `http://` is permitted only for loopback hosts (`localhost`, `127.0.0.1`, `[::1]`).
- Session tokens live in memory only and are cleared on logout.
- Demo mode runs completely offline with the fictional Mika scenario.
