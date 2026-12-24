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
the project page in the system browser. No auto-install or signature verifier
is included in this preview. Check web and server versions inside Settings.
