# Deployment

## Back up your database first

For a single-owner installation, stop the server and copy `data/kinsena.db` before upgrading. For installations with additional users, back up the whole data directory as described below:

```bash
cp data/kinsena.db "data/kinsena-$(date +%Y%m%d).db.bak"
```

!!! note "Automatic in-place migrations"
`backend/src/db/migrations.rs` runs additive, idempotent SQLite migrations on startup. Never delete `./data` to fix migrations.

## Option A: Docker Compose + Auto-Updates

Use this if you run Kinsena on a Linux server or home box with Docker and systemd:

1. Copy `deploy/compose.yaml` and `deploy/backup.sh` into `~/kinsena-deploy/`, and put your passphrase at `~/kinsena-deploy/credentials/password`.
2. Copy the four systemd user units (`deploy/kinsena-update.{service,timer}` and `deploy/kinsena-backup.{service,timer}`) into `~/.config/systemd/user/`.
3. Set `HOST_BIND` in `~/kinsena-deploy/.env` to your private VPN or LAN IPv4 (container port `8080` maps to host port `6123`).
4. Enable the timers:

```bash
systemctl --user daemon-reload
systemctl --user enable --now kinsena-update.timer kinsena-backup.timer
systemctl --user start kinsena-update.service kinsena-backup.service
```

The backup script uses SQLite's online `.backup` plus `PRAGMA quick_check` and keeps the 14 most recent snapshots. It also backs up each private user's database into the matching `.db.workspaces` directory. Back up and restore the primary database and its corresponding workspace directory together. Stop Kinsena while taking a fully consistent backup across users, since online snapshots are taken one database at a time. Demo data is temporary and is not backed up.

For manual backups with multiple users, stop the server and copy the whole data directory, including `kinsena.db`, any SQLite WAL files and `kinsena.workspaces/`. To restore, stop the server and replace both the primary database and workspace directory from the same backup. Store backups securely.

## Option B: Standalone Binary + Static SPA over SSH

You can run the compiled `kinsena-server` binary directly on any Linux host without Docker:

1. Grab `kinsena-server-linux-x86_64` from GitHub Releases (statically linked with musl, so it runs on any Linux distro) and build `build/` with `npm run build`.
2. Use `deploy/gate-ssh.sh` as a forced-command SSH gate in `~/.ssh/authorized_keys` (`restrict,command="$HOME/kinsena-deploy-gate.sh"`) for safe automated deploys.

## Automated Releases (`npm run deploy` & GitHub Actions)

`npm run deploy` (`deploy/deploy.sh`) runs a **fast local gate** (lint, `svelte-check`, Vitest, `cargo build` + `cargo test`), bumps the version in `package.json` and `backend/Cargo.toml`, tags `vX.Y.Z`, and pushes to GitHub. Playwright e2e is skipped locally by default (it still runs on GitHub Actions); set `DEPLOY_RUN_E2E=1` to force a full local e2e pass before tagging.

GitHub Actions ([`.github/workflows/publish.yml`](https://github.com/raquezha/kinsena/blob/main/.github/workflows/publish.yml)) then:

1. Runs lint, `svelte-check`, Vitest coverage, `cargo test`, and Playwright E2E (`verify`).
2. Publishes the Docker image to GHCR (`publish`).
3. Builds `kinsena-server-linux-x86_64` and creates the GitHub Release (`release`).
4. Optionally runs `deploy-ssh` if you configure these repository settings:
   - **Variables:** `DEPLOY_SSH_HOST`, `DEPLOY_HEALTH_URL`
   - **Secrets:** `DEPLOY_SSH_KEY`, `DEPLOY_KNOWN_HOSTS`
