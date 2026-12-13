# Deployment

## Back up before upgrading

Always back up `data/kinsena.db` before upgrading:

```bash
cp data/kinsena.db "data/kinsena-$(date +%Y%m%d).db.bak"
```

Database migrations in `backend/src/db/migrations.rs` run automatically in place and are additive and idempotent. Never delete `./data` to troubleshoot migrations.

## Docker Compose with automatic updates

1. Copy `deploy/compose.yaml` and `deploy/backup.sh` into `~/kinsena-deploy/`, and place your passphrase file at `~/kinsena-deploy/credentials/password`.
2. Copy the four systemd user units (`deploy/kinsena-update.{service,timer}` and `deploy/kinsena-backup.{service,timer}`) to `~/.config/systemd/user/`.
3. Set `HOST_BIND` in `~/kinsena-deploy/.env` to your private VPN or LAN IPv4 (avoid `0.0.0.0` on shared networks).
4. Enable the timers:

```bash
systemctl --user daemon-reload
systemctl --user enable --now kinsena-update.timer kinsena-backup.timer
systemctl --user start kinsena-update.service kinsena-backup.service
```

Compose maps container port `8080` to host port `6123`. Daily backups run SQLite's online `.backup` with `PRAGMA quick_check` and retain the 14 most recent copies.

## Hardened CLI and GitHub Actions SSH deploy

`npm run deploy` runs `deploy/deploy.sh` to cut a semver tag, push `main` + the tag, wait for GitHub Actions release artifacts, and deploy to any configured SSH binary host (`--target ssh`) or Docker Compose host (`--target docker`):

1. Copy `.env.deploy.example` to `.env.deploy` (`chmod 600 .env.deploy`) and fill in your targets.
2. Create a dedicated deploy SSH key (`~/.ssh/id_kinsena_deploy`) and lock it in each server's `~/.ssh/authorized_keys` using `restrict,command="..."` pointing to `deploy/gate-ssh.sh` or `deploy/gate-docker.sh`.
3. Run `npm run deploy` (or `npm run deploy -- --dry-run` to preview).

To trigger SSH binary + static bundle deploys directly from GitHub Actions on every `v*` tag push (`deploy-ssh` in `.github/workflows/publish.yml`), configure:

- Repository **Variables**: `DEPLOY_SSH_HOST`, `DEPLOY_HEALTH_URL`
- Repository **Secrets**: `DEPLOY_SSH_KEY`, `DEPLOY_KNOWN_HOSTS`
