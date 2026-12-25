# Kinsena Desktop (Rune)

Native desktop client for Kinsena built in Rust with [Rune](https://github.com/anomalyco/rune).
Replaces the earlier Electron preview with a single stripped native binary targeting macOS and Linux.

## Prerequisites

- Rust `1.99.1` (pinned in `rust-toolchain.toml` so `backend/` stays on `stable`).
- On Linux: `pkg-config`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxcb-render0-dev`, `libxkbcommon-dev`, and a Vulkan loader/driver.
- On macOS: Xcode Command Line Tools (renders natively on Metal).

## Development & checks

```bash
# Run unit and headless UI interaction tests
cargo test

# Render headless screenshots without opening a window
cargo build --features tooling
./target/debug/kinsena-rune --snap /tmp/payday.png --scene payday
./target/debug/kinsena-rune --snap /tmp/spending.png --scene spending
./target/debug/kinsena-rune --snap /tmp/login.png --scene login

# Build the lean release binary (omits headless tooling)
cargo build --release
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
