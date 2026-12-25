# Kinsena desktop preview

Run Node 24, `npm ci`, `npm test`, then `npm start`. Package with
`npm run package -- linux x64`, `darwin arm64` or `darwin x64`.
Optionally set ELECTRON_ZIP_DIR to a directory of verified Electron archives.
The output in dist is unsigned. Build on macOS, sign, notarize and test on
real hardware before distribution. Do not disable platform security protections.

Enter the HTTPS origin of your trusted Kinsena server. HTTP is limited to
loopback development. Use the same sign-in for private or demo access.
Only the address persists in launcher storage. Closing the server window
returns to the launcher and a new connection uses a new in-memory session.
Log out to invalidate your server session. Downloads and popups are disabled.

Open Kinsena → Server and updates (Ctrl/Cmd + comma). Check for updates
queries public GitHub releases for stable desktop-vX.Y.Z tags. Releases opens
the project page in the system browser. The signed installer below runs separately. No auto-install
is included in this preview. Check web and server versions inside Settings.

## Native verification

After packaging for the current host, run `npm run smoke` from this directory.
It launches the packaged executable with a disposable profile and a temporary
loopback debugging port. The test opens a local fixture twice, checks launcher
version and renderer isolation, and checks that cookies and local storage
start empty on reconnect. It never needs an account or a live server.
On Linux without a display, the test uses Electron's headless window backend.

The Desktop verification workflow runs these checks on Linux x64, Apple
Silicon and Intel macOS for desktop changes. Mac runners use an ad hoc test
signature. Distribution still requires Developer ID signing and notarization.
The workflow does not upload packages, create releases or deploy.

## Manual signed updates (preview)

This is a standalone Node 24 tool for a private, user-owned installation on
Linux x64 or macOS ARM64/x64. It never updates the server or the database.
Use a trusted checkout of the installer. Close Kinsena first. The launcher's
GitHub tag check is informational and cannot authorize an installation.

### Release preparation

Keep the Ed25519 private key outside the source, staging and output trees.
The signer is trusted to supply a safe archive of the complete application.
Sign only reviewed builds. For example, from `desktop/` on Linux:

```sh
version=$(node -p "require('./package.json').version")
out=$(mktemp -d)
tar -czf "$out/Kinsena-linux-x64.tar.gz" -C dist/Kinsena-linux-x64 .
node updates/cli.mjs sign "$out/Kinsena-linux-x64.tar.gz" "$version" linux-x64 "$PRIVATE_KEY_FILE"
```

Use a private temporary directory in shared environments. Distribute the
archive and its adjacent `.sig` together. The signature covers the app ID,
stable version, OS, architecture and SHA-256 of the exact archive. For
`darwin-arm64` or `darwin-x64`, package the matching directory with
`Kinsena.app` at archive root. Complete Developer ID signing, notarization
and stapling before archiving for distribution. The installer also checks
bundle integrity with codesign. Ad hoc CI signatures only test the mechanism.

### Install and recover

Obtain the trusted Ed25519 public key separately and verify its identity
with the release owner before initialization. No production key is bundled.
Choose a **new** private directory on a local filesystem. Never run as root.

```sh
root="$HOME/.kinsena-desktop"
node updates/cli.mjs init "$root" "$TRUSTED_PUBLIC_KEY_FILE"
node updates/cli.mjs install "$root" "$ARCHIVE_FILE"
```

Initialize once. Repeat only the install command for later releases.
Launch `"$root/current/app/Kinsena"` on Linux or
`open "$root/current/app/Kinsena.app"` on macOS. Older preview archives
without a matching signature are ineligible. A fresh installation needs
a trusted current baseline, since it has no prior version history.

Every install copies the archive into private staging, verifies it before
extraction and runs the isolated launch and reconnect checks before switching
the `current` symlink atomically. A failed candidate leaves the active
installation unchanged. If a working update later causes problems, quit it
and run `node updates/cli.mjs rollback "$root"`. This rechecks the previous
signed archive and its saved hash, then stages and tests it again. One rollback
is available per successful upgrade. The next upgrade must exceed the highest
version installed, even after rollback.

Build directories are retained for recovery. Keep the active directory and
the previous directory recorded in `current/state.json`. After a forced
interruption, confirm no installer remains active before clearing a stale
`.updating` lock. Do not remove the pinned key or edit the state file.

### Disposable verification

After packaging and applying any required platform test signature, run
`npm run test:updates`. The native workflow generates an ephemeral keypair,
packages a second version and tests installation, rejection and rollback.
No test key or signed test archive is published.
