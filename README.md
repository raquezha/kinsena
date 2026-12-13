# Kinsena

**Kinsenas na. Sahod na. Saan mapupunta ang pera?**

A self-hosted payday routing checklist for bills, statements, and transfers. It is not a bank integration or an expense tracker. Before payday you record incoming bills and the date you will pay them. When salary arrives you go item by item and decide where that money goes — a biller, an account, or left unrouted.

Color, type, and motion live in one token file so a later look can be a token swap.

## Screenshots

Example data only (no personal records). Regenerated with `npm run screenshots`.

| Mobile                                                   | Tablet                                                   | Desktop (web)                                              |
| -------------------------------------------------------- | -------------------------------------------------------- | ---------------------------------------------------------- |
| ![Mobile Active](docs/screenshots/mobile-checklist.png)  | ![Tablet Active](docs/screenshots/tablet-checklist.png)  | ![Desktop Active](docs/screenshots/desktop-checklist.png)  |
| ![Mobile Defaults](docs/screenshots/mobile-defaults.png) | ![Tablet Defaults](docs/screenshots/tablet-defaults.png) | ![Desktop Defaults](docs/screenshots/desktop-defaults.png) |
| ![Mobile History](docs/screenshots/mobile-history.png)   | ![Tablet History](docs/screenshots/tablet-history.png)   | ![Desktop History](docs/screenshots/desktop-history.png)   |
| ![Mobile editor](docs/screenshots/mobile-editor.png)     | ![Tablet editor](docs/screenshots/tablet-editor.png)     | ![Desktop editor](docs/screenshots/desktop-editor.png)     |

![Mobile sign-in](docs/screenshots/mobile-login.png)

Kinsena adapts to three layouts:

- **Mobile** (under 640 px): bottom navigation, floating add button, and a draggable bottom sheet editor.
- **Tablet** (640–1100 px): a slim icon rail, roomier content, and a centered dialog editor.
- **Desktop** (1100 px and wider): a full sidebar, side-panel editors, and keyboard shortcuts. Active payday uses a top Expected Salary hero above a Planned grid (1 / 2 / 3 columns by viewport).

## Before you upgrade: back up your database

**Back up `data/kinsena.db` before the first run of a new version.** Kinsena upgrades databases from earlier releases in place (including the old REAL/DOUBLE peso columns, which become integer centavos once). Copy the file somewhere safe first, or use `deploy/backup.sh`:

```bash
cp data/kinsena.db "data/kinsena-$(date +%Y%m%d).db.bak"
```

## Run locally

Requires Rust (stable) and Node.js 22.17 or newer (see `.nvmrc`). Kinsena needs one passphrase of **at least 16 characters** in a private text file, outside this repository and outside synced notes. Create it with your password manager or a private editor, make it readable only by you, and never commit it. Kinsena refuses to start without it.

```bash
npm ci
npm run build
cd backend
KINSENA_PASSWORD_FILE="$HOME/kinsena-deploy/credentials/password" STATIC_DIR=../build cargo run --release
```

Open http://127.0.0.1:8080 (API docs at `/docs`, OpenAPI 3.1 JSON at `/openapi.json`). The server listens on loopback by default. Settings:

| Variable                | Default           | Purpose                                          |
| ----------------------- | ----------------- | ------------------------------------------------ |
| `KINSENA_PASSWORD_FILE` | (required)        | Path to the passphrase file                      |
| `DB_PATH`               | `data/kinsena.db` | SQLite database file (directory is created)      |
| `HOST`                  | `127.0.0.1`       | Address to listen on                             |
| `PORT`                  | `8080`            | Port to listen on                                |
| `STATIC_DIR`            | `build`           | Directory containing the built static SPA bundle |

Never set `HOST=0.0.0.0` on a machine reachable from a shared network. To reach Kinsena from your phone, bind to a private VPN/mesh interface, or put an authenticated HTTPS reverse proxy in front of loopback.

For Docker:

```bash
docker build -t kinsena .
docker run -d -p 127.0.0.1:8080:8080 \
  -v "$(pwd)/data:/app/data" \
  -v "$HOME/kinsena-deploy/credentials/password:/run/secrets/kinsena_password:ro" \
  -e KINSENA_PASSWORD_FILE=/run/secrets/kinsena_password \
  kinsena
```

The image runs as the unprivileged `node` user (UID 1000) and checks `/login` for health. Records live in `data/kinsena.db`; keep the volume shown above. If an earlier image created `data/` as root, run `sudo chown -R 1000:1000 data` once before starting the new one.

## Use

1. Add destinations (accounts and billers) and recurring items under **Defaults**. Leave the amount blank when it varies. Pick when each is funded: **Split monthly** (every payday), mid-month, month-end, or **Before due date**. Pause a recurring item so future paydays skip it. Optional fixed-N installment plans stop spawning after N completed payments. Icons can stay **Auto** (keyword/brand match from the name) or be overridden in the item sheet.
2. Kinsena creates the next 15th and month-end paydays automatically. In plan mode, add statements and bills to an upcoming payday, or **Add missing defaults** for templates that are not already on that payday. You can also add a payday on any other date.
3. When any money arrives — salary, 13th month, gig or sales — record it with **Add money in**. Pick **Salary**, or **Other** and type what it was (for example 13th month). The first entry switches the payday to routing mode, even before salary arrives; the card then shows **Money in** by source and **Salary pending** with the expected salary. Remove entries one at a time in the same sheet; removing the last one puts the payday back to Upcoming. For each item choose Full, Min, Custom, or Skip (optionally move it to the next payday). Drag the grip on open rows to reorder priority. Tick a routed item to mark it done; an **Undo** toast appears. Tap the row to edit it. On a phone you can also swipe a row left to delete it, with undo. Sums like `10,538.91 + 3403` work.
4. **Salary**, **Planned** (minimum through full), **Routed**, and **Left to route** skip blank amounts, and a warning counts them. An explicit `0` is different from blank.
5. Finish the payday to keep a read-only record in **History**. **History** also shows a newest-first **Activity** feed for decide, skip, add, remove, finish, and toggle-done. Finished one by mistake? Reopen the most recent finished payday.

Amounts are stored as integer centavos, and values with more than two decimals round half-up. **Settings** changes the currency symbol only; it does not convert amounts. Default mid-month and month-end salaries live in Settings too.

Keyboard shortcuts (outside text fields): `1`–`4` switch tabs, `n` adds an item, `i` opens Add money in, `c` opens salary, note and finish, `Esc` closes the editor. In an item sheet, `F`, `M`, `U`, and `S` choose Full, Min, Custom, and Skip.

## Install on a phone

Kinsena ships its four-block K icon, a maskable variant, Apple touch icon, and a web manifest. Use **Add to Home Screen** in Safari, or the install action in other browsers; remote installs need HTTPS. **Online only:** there is no offline cache, so it never shows a stale payment state.

## Private access

There is one built-in login, with no registration or extra accounts. The passphrase never goes in the database or Git and is compared in constant time. Session cookies hold random tokens and are HTTP-only, SameSite Strict, and Secure except on loopback and CGNAT (`100.64.0.0/10`) private VPN addresses. Sessions last seven days and are stored in SQLite so a restart keeps you signed in; logging out revokes the session. Changing the passphrase requires a restart. Ten failed sign-ins within a minute block further attempts until that minute passes. Cross-site form posts are rejected.

## Automatic home-server updates (Linux + Docker Compose)

A push to `main` runs [the publish workflow](.github/workflows/publish.yml): lint, type check, unit tests with coverage, end-to-end tests in three viewports, and a production build. Only then does it publish `ghcr.io/raquezha/kinsena:main` and `:sha-<commit>`. A matching semver tag (for example `v0.4.0`) also publishes `:0.4.0`, `:0.4`, `:stable`, and `:latest`, then opens a GitHub Release with generated notes. Verify always gates publishing and the release. The home server follows `:stable` and checks for a new image every five minutes and on startup, with no inbound SSH or self-hosted runner.

`package.json` is the version source of truth. To release, bump `version`, commit, and push the matching tag. The workflow fails when the tag and `package.json` disagree.

Setup on the server:

1. Make sure the GHCR package is **public**, Docker with the Compose plugin is installed, and `sqlite3` is available for backups. Docker access is host-level; keep that account secure.
2. `mkdir -p ~/kinsena-deploy/credentials ~/.config/systemd/user`, then put the passphrase file at `~/kinsena-deploy/credentials/password` **before** enabling updates.
3. Copy `deploy/compose.yaml` and `deploy/backup.sh` to `~/kinsena-deploy/`, and the four `deploy/kinsena-*.service` / `.timer` files to `~/.config/systemd/user/`.
4. If you already have records, **stop the old container, back up, and move the database to `~/kinsena-deploy/data/kinsena.db` before the first start.** Never overwrite an existing database.
5. Enable the timers:

```bash
systemctl --user daemon-reload
systemctl --user enable --now kinsena-update.timer kinsena-backup.timer
systemctl --user start kinsena-update.service kinsena-backup.service
systemctl --user status kinsena-update.service kinsena-backup.service
```

The updater waits for the container health check and reports failure, but does not roll back on its own. The unit expects Docker at `/usr/bin/docker`. For checks after a reboot without logging in, enable lingering for that user (`loginctl enable-linger "$USER"`, which may need sudo). Compose publishes the container's port 8080 on **host 6123**, bound to loopback and to `HOST_BIND` (set `HOST_BIND` in `~/kinsena-deploy/.env` to your private VPN or LAN IPv4). That leaves a local dev server free on `:8080`. Do not set `HOST_BIND` to `0.0.0.0` on a shared LAN.

The daily backup uses SQLite's online backup and an integrity check, writing private timestamped files to `~/kinsena-deploy/backups/` and keeping the 14 most recent copies. **Those are on the same server and are not disaster recovery.** Copy them to another device and test restoring a copy. Run one manually with `sh ~/kinsena-deploy/backup.sh`.

To roll back, change the Compose image to a previous `:sha-<commit>` tag and run `systemctl --user start kinsena-update.service`. Restore a backup if a release changed stored data.

## Hardened CLI release and SSH deploy

`npm run deploy` runs `deploy/deploy.sh` to cut a release and update any configured SSH binary host (`--target ssh`) or Docker Compose host (`--target docker`) without storing hostnames, IPs, or SSH users in Git:

1. Copy `.env.deploy.example` to `.env.deploy` (gitignored), fill in your targets, and lock permissions with `chmod 600 .env.deploy`.
2. Protect your full-shell admin SSH keys with passphrases (`ssh-keygen -p`), create a separate dedicated deploy key (`~/.ssh/id_kinsena_deploy`), pin it for those hosts in `~/.ssh/config` with `IdentitiesOnly yes` and `ForwardAgent no`, and restrict that deploy key in each server's `~/.ssh/authorized_keys` with `restrict,command="..."` pointing to `deploy/gate-ssh.sh` or `deploy/gate-docker.sh`. Because the server-side gate rejects shells, port forwarding, and arbitrary commands, the deploy key can only trigger SQLite backups, tagged `git pull`, atomic `build/` uploads, and container/service restarts.
3. Run `npm run deploy` in your terminal (prompts for the new `vX.Y.Z` tag) or `npm run deploy -- --yes` for scripted/agent-assisted releases.

The script requires a clean tracked tree on `main` with at least one commit since the last `v*` tag, runs `lint`, `check`, and `test`, pushes `main` and the tag atomically, backs up SQLite on each enabled target before updating, and verifies `HTTP 200` on each target. Use `npm run deploy -- --dry-run` to preview without changing anything.

To let GitHub Actions deploy over SSH automatically on every `v*` tag push (`deploy-ssh` job in `.github/workflows/publish.yml`), add:

- Repository **Variables**: `DEPLOY_SSH_HOST` and `DEPLOY_HEALTH_URL`
- Repository **Secrets**: `DEPLOY_SSH_KEY` (the restricted `~/.ssh/id_kinsena_deploy` private key) and `DEPLOY_KNOWN_HOSTS` (`ssh-keyscan` line for the target SSH host)

## Development

```bash
npm run dev           # Vite dev server on 127.0.0.1:5173 (proxies /api/v1, /docs, /openapi.json to :8080)
npm run lint          # Prettier + ESLint
npm run check         # svelte-check (TypeScript strict)
npm test              # Vitest domain unit tests
npm run test:e2e      # build + Playwright against Rust kinsena-server in 3 viewports
npm run screenshots   # regenerate docs/screenshots with example data
npm run icons         # re-render PNG/ICO icons from static/*.svg
cd backend && cargo test  # Rust unit, migration, API workflow, and lifecycle regression tests
npm run deploy        # interactive semver release + hardened SSH deploy
```

Built with Rust (`axum`, `rusqlite`, `utoipa`, Scalar OpenAPI docs) on SQLite and a Svelte 5 (runes) + SvelteKit static SPA frontend. There is no UI library or third-party CDN.

```
backend/
  src/api/            REST v1 handlers + utoipa OpenAPI schemas & Scalar /docs
  src/auth/           passphrase file, constant-time check, sessions, rate limit
  src/db/             SQLite pool, idempotent migrations, legacy schema upgrades
  src/domain/         money, split math, pay-date shifting, expression parser
  src/icons/          server-side brand & category icon resolution
  src/services/       payday, item, template, destination, settings, activity use cases
  tests/              migration, OpenAPI/auth, workflow, and lifecycle regression tests
src/
  lib/domain/         pure rules: calendar, money, decisions, destinations, activity, icons
  lib/client/         /api/v1 client, form dispatchers, optimistic checklist, undo, shortcuts
  lib/ui/             tokens, layout, overlay sheet, checklist, brand, icons
  routes/             SvelteKit static SPA pages and client load modules
e2e/                  Playwright tests and screenshot capture
deploy/               Compose file, systemd units, backup script
```

## License

MIT. See [LICENSE](LICENSE).
