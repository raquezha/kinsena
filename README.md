<div align="center">
  <img src="docs/assets/logo.png" width="80" height="80" alt="Kinsena logo" />
  <h1>Kinsena</h1>
  <p>A self hosted payday checklist for planning bills, recording income, and routing money twice a month.</p>
  <p>
    <a href="https://github.com/raquezha/kinsena/actions/workflows/publish.yml"><img src="https://github.com/raquezha/kinsena/actions/workflows/publish.yml/badge.svg" alt="Build" /></a>
    <a href="https://github.com/raquezha/kinsena/releases"><img src="https://img.shields.io/github/v/release/raquezha/kinsena?color=11221B" alt="Latest release" /></a>
    <img src="https://img.shields.io/badge/rust-axum%20%2B%20sqlite-dea584?logo=rust" alt="Rust and SQLite" />
    <img src="https://img.shields.io/badge/next.js-16-11221B?logo=nextdotjs" alt="Next.js 16" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License" /></a>
  </p>
  <p>
    <a href="#quick-start">Quick start</a>
    &middot;
    <a href="#features">Features</a>
    &middot;
    <a href="https://raquezha.github.io/kinsena/">Docs</a>
    &middot;
    <a href="https://raquezha.github.io/kinsena/api/">API</a>
    &middot;
    <a href="https://github.com/raquezha/kinsena/releases">Releases</a>
  </p>
</div>

<div align="center">
  <img src="docs/screenshots/showcase.gif" alt="Kinsena on desktop, tablet, and mobile" width="100%" />
</div>

Kinsena answers one question every payday: *where does this paycheck go?*

Instead of connecting bank accounts or categorizing every receipt after the fact, you keep a reusable checklist of bills and transfers, record money in, decide how much to send to each destination, and check items off as you pay them.

## Quick start

Run the container with a persistent data volume:

```bash
docker run -d \
  --name kinsena \
  -p 127.0.0.1:8080:8080 \
  -v "$(pwd)/data:/app/data" \
  ghcr.io/raquezha/kinsena:stable
```

Once it starts, open:

- `http://127.0.0.1:8080` for the web app
- `http://127.0.0.1:8080/docs` for interactive Scalar API docs
- `http://127.0.0.1:8080/openapi.json` for the OpenAPI 3.1 schema

### First login

There is no public signup. On a fresh server:

1. Sign in with username `admin` and password `admin`.
2. Go to **Admin > Security** and change the default password right away (minimum 8 characters, stored as an Argon2 hash).
3. Go to **Admin > Users** to create private user accounts (minimum 16 characters) or demo accounts.
4. Sign in as a regular user to use Payday, Spending, History, Calendar, and Defaults. The `admin` account only manages server settings and cannot access any financial data.

## Features

- Plan upcoming paydays ahead of time with recurring Defaults, **Split monthly** (`EVERY`), and **Before due date** (`BEFORE_DUE`) rules.
- Route each bill as Full, Min, Custom, or Skip, and drag open items into the order you pay them.
- Track installments by month or per payday, and preview diffs before updating open paydays from Defaults.
- Review your routing habits in **History (Insights tab)** with calm, animated charts: payday trend (received, routed, and kept free), kept free rate curve, tonal allocation breakdown, top destinations ranking, and installment payoff progress.
- View pay dates, a clickable year timeline strip, and one line payday summaries on the Calendar, with weekend shifts, built in Philippine national holidays, and custom local holidays.
- Store money as integer centavos and enter inline sums like `10,538.91 + 3403`.
- Switch between 42 light and dark color palettes, with theme matched icon tiles and server resolved brand marks (`POST /api/v1/icons/resolve`).
- Sync open tabs and devices in real time over Server Sent Events (`/api/v1/sync/events`), pull to refresh on mobile, and install as a PWA on iOS, Android, and desktop.
- Run everything from a single Rust binary backed by SQLite, owner passphrase and user logins, HTTP only sessions, and idempotent migrations that repair missing columns on startup.

## Spending

Use **Settings → Appearance → Spending** to switch the tracker off for your account. This hides its navigation and payday actions, disables its API, and keeps your budgets and entries for when you turn it back on. Demo preferences last for the session.

On an open payday with money left after bills, choose **Set budget** to turn part of that amount into a budget. The form shows the buffer you leave unassigned. It suggests the payday through the day before the next open pay date, or 15 days if no later date is available. You can adjust both dates before saving.

Each payday can start one budget. Choose **Spending** on the payday to open its budget. Creating a budget makes no transfer or expense. The server checks the available amount when you create it. Later edits, bill confirmations, closing and reopening the payday leave the budget unchanged. Adjust it separately in Spending if plans change.

Open Spending to record expenses and refunds, with an optional merchant, payment method and note. Create an optional spending budget for a date range to see how much remains, category totals and a suggested daily amount. Budget periods cannot overlap. Select a row to edit or delete an entry. Entries can be recorded without a budget or payday, and deleting a budget keeps its entries.

Totals use entries dated within the period. A refund reduces spending for its entered date. These amounts describe the recorded spending budget, not an account balance. Payday allocations and bill checkmarks do not automatically create expenses. The demo account includes fictional spending and a budget.

## User accounts and demo

On a fresh server, sign in with `admin` / `admin`, change the password under **Admin > Security**, and create private or demo accounts under **Admin > Users**. Public registration is closed. Regular user passwords require at least 16 characters.

The `admin` account manages users, security limits, server settings, backups, appearance, and updates. It cannot read or modify any user's financial data (`403 Forbidden` on all financial endpoints). Admin can also ban or unban accounts, which revokes active sessions immediately.

`KINSENA_PASSWORD_FILE` is deprecated and optional. It still overrides the default `admin` / `admin` login on first boot if set, but once you change the password in **Admin > Security**, the saved Argon2 hash takes precedence.

See the [audit](AUDIT.md), [roadmap](ROADMAP.md) and [unreleased changes](CHANGELOG.md).

Private users have independent financial data. Each demo sign-in starts a separate temporary session seeded with 3 years of fictional data: semi-monthly paydays, salary progression, payslip breakdowns, lateness deductions, 13th month pay, routed bills, and everyday spending. Demo changes are discarded when the session ends or the server restarts. Demo users cannot manage accounts.

Private user databases live next to the main database in `kinsena.workspaces/`. Include this directory when backing up or moving your installation. See [Deployment](docs/deployment.md) for backup and restore details.

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `KINSENA_PASSWORD_FILE` | deprecated (optional) | Legacy bootstrap passphrase file (16 or more characters). Overrides default `admin` / `admin` until a password is saved in Admin. |
| `HOST` | `0.0.0.0` | Interface the server binds to. |
| `PORT` | `8080` | HTTP port. |
| `DB_PATH` | `/app/data/kinsena.db` | SQLite database file path. |
| `STATIC_DIR` | `/app/static` | Directory containing the exported frontend bundle. |

See [Getting Started](docs/getting-started.md) and [Deployment](docs/deployment.md) for backups, Docker Compose, and reverse proxy setup.

## Project structure

```text
web/           Next.js 16 static frontend (React, TypeScript, Tailwind CSS)
backend/       Rust server (axum, rusqlite, utoipa OpenAPI 3.1, Scalar UI)
desktop-rune/  Native Rust desktop client (Rune, offline demo, live HTTPS API)
docs/          Zensical documentation site and API reference
deploy/        Release and deployment scripts
```

## Development

Prerequisites: Node.js 24 or newer and Rust stable.

```bash
# Frontend (web/)
cd web && npm install
KINSENA_API_URL=http://127.0.0.1:8080 npm run dev

# Backend (backend/)
cd backend && cargo test
```

Root helper scripts:

```bash
npm run check     # TypeScript strict check for web/
npm run lint      # ESLint for web/
npm run build     # Static export to web/out
npm run deploy    # Version bump, tag, push, and deploy
```

## Documentation

Full guides live at [raquezha.github.io/kinsena](https://raquezha.github.io/kinsena/):

- [Getting Started](docs/getting-started.md)
- [User Guide](docs/guide.md)
- [Deployment](docs/deployment.md)
- [API and Architecture](docs/api.md)
- [AI ready docs (`llms.txt`)](docs/llms.txt)

## About

I build Android apps for a living and wrote Kinsena as a personal, AI assisted project I actually use every payday. It is also where I experiment with Rust, `axum`, `rusqlite`, `utoipa`, Next.js, and self hosted Docker workflows.

## Contributing and security

- See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines before opening a pull request.
- See [SECURITY.md](SECURITY.md) for reporting vulnerabilities and handling credentials.

## License

MIT. See [LICENSE](LICENSE).

### Checking for updates

In a static export, Settings → Updates compares the open app with the server's
`/build.json`. Reloading requires confirmation and discards unsaved edits.
For the owner, Check for updates also queries GitHub's public latest release
API without credentials or a referrer. Server installation stays with the host
administrator. A failed check leaves the current app running.

### Offline recovery

Use a trusted snapshot from deploy/backup.sh and keep its matching
`.db.workspaces` directory beside it. Pause writes during a planned backup
because SQLite snapshots are consistent per database, taken in sequence.
Run `python3 deploy/restore.py backups/kinsena-TIMESTAMP.db recovered` with a
new destination. This requires the multi-user schema. It checks database
integrity and foreign keys, restores initialized private workspaces and
discards sessions. Demo sessions are temporary. Keep the owner passphrase
file separately. Test the matching server version against the recovered
directory offline before switching. Stop the server and retain the previous
data directory and binary together for rollback. Never mix snapshots.
