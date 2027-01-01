# Deployment

## Back up your database and workspaces first

Always back up **both** the primary database (`data/kinsena.db`) and every private user workspace database (`data/kinsena.workspaces/*.db`) before upgrading.

Using SQLite's online backup API (matches `deploy/backup.sh`):

```bash
ts="$(date -u +%Y%m%dT%H%M%SZ)"
dest="backups/kinsena-pre-upgrade-${ts}"
mkdir -p "$dest/workspaces"
sqlite3 -readonly data/kinsena.db ".backup '$dest/kinsena.db'"
sqlite3 -readonly "$dest/kinsena.db" "PRAGMA quick_check;"
for src in data/kinsena.workspaces/*.db; do
  [ -f "$src" ] || continue
  base="$(basename "$src")"
  sqlite3 -readonly "$src" ".backup '$dest/workspaces/$base'"
  sqlite3 -readonly "$dest/workspaces/$base" "PRAGMA quick_check;"
done
```

!!! note "Automatic in place migrations"
    `backend/src/db/migrations.rs` runs additive, idempotent SQLite migrations on startup (currently schema v23). Never delete `./data` to fix migrations. Test upgrades against disposable copies of your backups first, and verify `PRAGMA quick_check;` and `PRAGMA foreign_key_check;`.

## Option A: Docker Compose + Auto-Updates

Use this if you run Kinsena on a Linux server or home box with Docker and systemd:

1. Copy `deploy/compose.yaml` and `deploy/backup.sh` into `~/kinsena-deploy/`.
2. Copy the four systemd user units (`deploy/kinsena-update.{service,timer}` and `deploy/kinsena-backup.{service,timer}`) into `~/.config/systemd/user/`.
3. Configure your bind address in `~/kinsena-deploy/compose.yaml` or `.env` (container port `8080` maps to host port `6123` by default on loopback; put HTTPS termination in front of it).
4. Enable the timers:

```bash
systemctl --user daemon-reload
systemctl --user enable --now kinsena-update.timer kinsena-backup.timer
systemctl --user start kinsena-update.service kinsena-backup.service
```

`deploy/backup.sh` uses SQLite's online `.backup` plus `PRAGMA quick_check`, backs up each private user database into the matching `.db.workspaces` directory, and keeps the 14 most recent snapshots. Demo data is temporary and is not backed up.

If you need to roll back a Docker deployment, keep the previous image digest and restore the matching pre upgrade backup directory (`kinsena.db` and `kinsena.workspaces/` together) if migrations wrote new schema state.

## Option B: Standalone Binary + Static SPA over SSH

You can run the compiled `kinsena-server` binary directly on any Linux host without Docker:

1. Download `kinsena-server-linux-x86_64` from GitHub Releases (statically linked with musl, so it runs on any Linux distro).
2. Build the static frontend with `npm --prefix web run build:export` and upload `web/out/` atomically.
3. Use `deploy/gate-ssh.sh` as a forced command SSH gate in `~/.ssh/authorized_keys` (`restrict,command="$HOME/kinsena-deploy-gate.sh"`) for automated backup, update, binary install, static upload, and restart steps.

## Offline Recovery

To verify or recover from a snapshot created by `deploy/backup.sh`:

```bash
python3 deploy/restore.py backups/kinsena-TIMESTAMP.db recovered
```

This checks integrity and foreign keys, restores initialized private workspaces, and discards old sessions. Always keep the previous binary and data directory together until verification succeeds.

## Automated CI & Release Workflows

GitHub Actions handles verification, container publishing, releases, and desktop signing:

- **`.github/workflows/publish.yml`** (runs on `main` pushes, `v*` tags, and PRs):
  1. `verify`: checks `package.json` version matches `v*` tags, then runs `npm --prefix web ci`, `npx tsc --noEmit`, `npm --prefix web run test:unit`, `npm --prefix web run lint`, `npm --prefix web run build:export`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build`.
  2. `publish`: builds and pushes Docker images to `ghcr.io/<owner>/kinsena` (`main`, `sha-*`, semver tags, plus `stable` and `latest` on `v*` tags).
  3. `release` (on `v*` tags): builds static `kinsena-server-linux-x86_64` (musl) and creates the GitHub Release.
  4. `deploy-ssh` (optional, when `DEPLOY_SSH_HOST` is set): backs up, updates repo, installs release binary, uploads `web/out/`, restarts, and checks `/api/v1/health`.
     - **Variables:** `DEPLOY_SSH_HOST`, `DEPLOY_HEALTH_URL`
     - **Secrets:** `DEPLOY_SSH_KEY`, `DEPLOY_KNOWN_HOSTS`
- **`.github/workflows/desktop-release.yml`** (runs on `desktop-v*` tags): builds and tests `desktop-rune/` on Linux x64, macOS arm64, macOS x64, and Windows x64, signs archives with Ed25519 (`DESKTOP_SIGNING_PRIVATE_KEY` verified against `KINSENA_UPDATE_PUBLIC_KEY`), generates `SHA256SUMS.txt`, and publishes the GitHub Release.
- **`.github/workflows/docs.yml`**: builds and deploys the Zensical documentation site to GitHub Pages.
