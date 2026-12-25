# Kinsena desktop client

Run Node 24, `npm ci`, `npm test`, then `npm start`. Package with
`npm run package -- linux x64`, `darwin arm64`, or `darwin x64`.
Optionally set `ELECTRON_ZIP_DIR` to a directory of verified Electron archives.
The output in `dist` is unsigned. Build on macOS, sign, notarize, and test on
real hardware before public distribution. Do not disable platform security protections.

Enter the HTTPS origin of your trusted Kinsena server. HTTP is limited to
loopback development. Use the same sign in for private or demo access.
Only the address persists in launcher storage. Closing the server window
returns to the launcher and a new connection uses a new in memory session.
Log out to invalidate your server session. Downloads and popups are disabled.

Open Kinsena then Server and updates (`Ctrl/Cmd + comma`). Check for updates
queries public GitHub releases for stable `desktop-vX.Y.Z` tags. Releases opens
the project page in the system browser. The signed installer below runs separately
outside the sandboxed Electron runtime. Check web and server versions inside Settings.

## Native verification

After packaging for the current host, run `npm run smoke` from this directory.
It launches the packaged executable with a disposable profile and a temporary
loopback debugging port. The test opens a local fixture twice, checks launcher
version and renderer isolation, and checks that cookies and local storage
start empty on reconnect. It never needs an account or a live server.
On Linux without a display, the test uses Electron's headless window backend.

The Desktop verification workflow runs these checks on Linux x64, Apple
Silicon, and Intel macOS for desktop changes. Mac runners use an ad hoc test
signature unless Developer ID secrets are configured.

## Signed desktop updates and releases

This is a standalone Node 24 tool for a private, user owned installation on
Linux x64 or macOS ARM64/x64. It never updates the server or the database.
Use a trusted checkout of the installer. Close Kinsena before upgrading or rolling back.
The launcher's GitHub tag check is informational and cannot authorize an installation.

### Key generation and release signing

Keep the Ed25519 private key outside the source, staging, and output trees.
Generate a new Ed25519 keypair once:

```sh
mkdir -p "$HOME/.kinsena-keys" && chmod 700 "$HOME/.kinsena-keys"
node updates/cli.mjs keygen "$HOME/.kinsena-keys/desktop.key" "$HOME/.kinsena-keys/desktop.pub.pem"
```

Sign and verify a packaged build manually (for example, from `desktop/` on Linux):

```sh
version=$(node -p "require('./package.json').version")
out=$(mktemp -d)
COPYFILE_DISABLE=1 tar -czf "$out/Kinsena-linux-x64.tar.gz" -C dist/Kinsena-linux-x64 .
node updates/cli.mjs sign "$out/Kinsena-linux-x64.tar.gz" "$version" linux-x64 "$HOME/.kinsena-keys/desktop.key"
node updates/cli.mjs verify "$out/Kinsena-linux-x64.tar.gz" "$HOME/.kinsena-keys/desktop.pub.pem" linux-x64
```

To publish automated signed desktop releases on GitHub Releases:

1. Store the contents of `desktop.key` in the repository secret `DESKTOP_SIGNING_PRIVATE_KEY`.
2. Optionally configure `MACOS_CERT_P12`, `MACOS_CERT_PASSWORD`, `MACOS_SIGN_IDENTITY`, `APPLE_API_KEY`, `APPLE_API_KEY_ID`, and `APPLE_API_ISSUER` for macOS Developer ID signing and notarization.
3. Bump `desktop/package.json` `version` (for example `0.1.0`), commit to `main`, and push the matching tag `desktop-v0.1.0`.

The `Desktop release` workflow packages and smoke tests all three platforms, signs and verifies each `.tar.gz` archive, and publishes `desktop-vX.Y.Z` with `--latest=false` so server release checks stay separate.

### Install, remote upgrade, and rollback

Obtain the trusted Ed25519 public key (`desktop.pub.pem`) separately and verify its identity
with the release owner before initialization. No production key is bundled in the repository.
Choose a **new** private directory on a local filesystem. Never run as root.

Initialize once, then pull and verify the newest signed release for your platform:

```sh
root="$HOME/.kinsena-desktop"
node updates/cli.mjs init "$root" "$TRUSTED_PUBLIC_KEY_FILE"
node updates/cli.mjs upgrade "$root"
```

You can also install a local downloaded archive directly (with its adjacent `.sig` file):

```sh
node updates/cli.mjs install "$root" "$ARCHIVE_FILE"
```

Launch `"$root/current/app/Kinsena"` on Linux or `open "$root/current/app/Kinsena.app"` on macOS.
Repeat `node updates/cli.mjs upgrade "$root"` (after closing Kinsena) for later releases.

Every install or upgrade copies the archive and signature into private staging, verifies the Ed25519 signature and SHA-256 digest before extraction, checks `codesign` on macOS, and runs the isolated startup and reconnect smoke checks before switching the `current` symlink atomically. A failed candidate leaves the active installation unchanged.

If a working update later causes problems, quit Kinsena and run:

```sh
node updates/cli.mjs rollback "$root"
```

This rechecks the previous signed archive and its saved hash, then stages and tests it again. One rollback is available per successful upgrade. The next upgrade must exceed the highest version installed, even after rollback.

### Disposable verification

After packaging and applying any required platform test signature, run
`npm run test:updates`. The native workflow generates an ephemeral keypair,
packages a second version, and tests installation, rejection, and rollback.
No test key or signed test archive is published.
