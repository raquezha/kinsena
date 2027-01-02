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
  <img src="docs/screenshots/showcase.gif" alt="Kinsena Payday, Spending, and History across desktop, tablet, and mobile" width="100%" />
  <p><sub><a href="docs/screenshots/showcase.mp4">Watch the 60 fps MP4 (1.6 MB)</a></sub></p>
</div>

Kinsena answers one question every payday: *where does this paycheck go?*

Instead of connecting bank accounts or categorizing every receipt after the fact, you keep a reusable checklist of bills and transfers, record money in, decide how much to send to each destination, and check items off as you pay them. When you want more detail, optional Spending tracking lets you record expenses, refunds, payment methods, quantities, and billing periods without turning the payday checklist into a ledger.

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
4. Sign in as a regular user to use Payday, Spending, History, Calendar, and Defaults. The `admin` account only manages server settings and cannot access any financial data (`403 Forbidden`).

## Features

- Plan upcoming paydays ahead of time with recurring Defaults, **Split monthly** (`EVERY`), and **Before due date** (`BEFORE_DUE`) rules.
- Route each bill as Full, Min, Custom, or Skip, and drag open items (or use keyboard `ArrowUp` and `ArrowDown`) into the order you pay them.
- Track installments by month or per payday, and preview diffs before updating open paydays from Defaults.
- Review your routing habits in **History (Insights tab)** using backend calculated summaries (`/api/v1/history/summary`): discrete stacked payday trend bars, unallocated rate curve, monthly totals, expected versus actual variance, allocation breakdown, top destinations ranking, and installment payoff progress.
- Keep currencies honest and isolated: each payday, budget, and transaction carries its own authoritative currency. Legacy records with unknown (`NULL`) currency stay marked unconfirmed until explicitly confirmed and are never silently mixed across currencies.
- View pay dates and one line payday summaries on the Calendar, with **Pay schedule** weekend shifts, built in Philippine national holidays, and custom local holidays.
- Store money as exact integer centavos and enter inline expressions like `10,538.91 + 3403` or `500 - 80` using the dedicated amount editor across Web and Desktop Rune (no system keyboard on mobile or tablet).
- Switch between 42 light and dark color palettes, with theme matched icon tiles and server resolved brand marks (`POST /api/v1/icons/resolve`).
- Sync open tabs and devices in real time over Server Sent Events (`/api/v1/sync/events`), pull to refresh on mobile, and install as a PWA on iOS, Android, and desktop.
- Run everything from a single Rust binary backed by SQLite, with additive idempotent migrations (currently schema v24), HTTP only sessions, and rate limited logins.

## Spending and optional expense tracking

Use **Settings > Appearance > Spending** to turn the tracker off for your account. This hides its navigation and payday actions, disables its API, and keeps your budgets and entries for when you turn it back on. Demo preferences last for the session.

On an open payday with money left after bills, choose **Set budget** to turn part of that amount into a budget. Even during an overage, **Spending** stays accessible so you can review existing budgets and entries. Creating a budget makes no transfer or expense, and later payday edits leave the budget unchanged.

Open Spending to record single or grouped purchases and refunds, with optional:

- merchant, payment method history (with suggestion retirement that preserves historical labels and stays separate from Payday destinations), and note
- grouped purchases (`0024_purchase_groups_and_payment_methods`) sharing one date, payment method, note, optional non counted checkout total, and optional private receipt attachment (JPEG, PNG, WebP, or PDF up to 5 MB inside your SQLite database, with no OCR), while each tracked item keeps its own category, amount, measurement, and budget membership
- safe category rename (collision checked) and explicit category merge across active Spending entries, plus autocomplete from categories and items you have actually used before
- quantity (exact integer thousandths, including explicit `0`), unit, and billing period start and end dates (`0021_expense_quantity_details`)
- optional budget membership (with explicit three state `autoBudget` handling)

Reusing Spending from Payday keeps routing and spending separate:

- Checking off a bill creates a linked expense only when you choose to record payment details.
- Unchecking an item with a linked expense lets you keep the expense (`detached_from_route_item_id` prevents silent duplication on recheck), remove the mistaken expense, or cancel.
- Linking an existing budgeted standalone expense to a Payday item preserves its budget membership (`0020_allow_linked_budget_membership`) as long as its currency matches the parent payday.
- Recorded expenses can be filtered by date preset, searchable category, and payment method under **Spending > Review** and **Categories** (including category drill down drawers).
- Budget periods cannot overlap. Totals describe the recorded spending budget, not an account balance.

## User accounts and demo

On a fresh server, sign in with `admin` / `admin`, change the password under **Admin > Security**, and create private or demo accounts under **Admin > Users**. Public registration is closed. Regular user passwords require at least 16 characters.

The `admin` account manages users, security limits, server settings, backups, appearance, and updates. It cannot read or modify any user's financial data (`403 Forbidden` on all financial endpoints). Admin can also ban or unban accounts, which revokes active sessions immediately.

`KINSENA_PASSWORD_FILE` is deprecated and optional. It still overrides the default `admin` / `admin` login on first boot if set, but once you change the password in **Admin > Security**, the saved Argon2 hash takes precedence.

Private users have independent SQLite databases in `kinsena.workspaces/` next to the main `kinsena.db`. Include `kinsena.workspaces/` whenever you back up or move your installation. Each demo sign in starts a separate temporary session seeded with 3 years of fictional data and discards changes on logout or restart.

See the [roadmap](ROADMAP.md), [changelog](CHANGELOG.md), and [deployment guide](docs/deployment.md).

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `KINSENA_PASSWORD_FILE` | deprecated (optional) | Legacy bootstrap passphrase file (16 or more characters). Overrides default `admin` / `admin` until a password is saved in Admin. |
| `HOST` | `0.0.0.0` (container) / `127.0.0.1` (binary) | Interface the server binds to. |
| `PORT` | `8080` | HTTP port. |
| `DB_PATH` | `/app/data/kinsena.db` (container) / `data/kinsena.db` (binary) | SQLite database file path. |
| `STATIC_DIR` | `/app/static` (container) / `build` (binary) | Directory containing the exported frontend bundle. |

See [Getting Started](docs/getting-started.md) and [Deployment](docs/deployment.md) for backups, Docker Compose, and standalone binary deployments.

## Project structure

```text
web/           Next.js 16 static frontend (React, TypeScript, Tailwind CSS)
backend/       Rust server (axum, rusqlite, utoipa OpenAPI 3.1, Scalar UI)
desktop-rune/  Native Rust desktop client (Rune, offline demo, live HTTPS API)
docs/          Zensical documentation site, architecture records, and evidence
deploy/        Release, backup, restore, and deployment scripts
```

## Development

Prerequisites: Node.js 24 or newer and Rust stable.

```bash
# Frontend (web/)
npm --prefix web ci
KINSENA_API_URL=http://127.0.0.1:8080 npm --prefix web run dev

# Backend (backend/)
cd backend && cargo test
```

Checks matching CI (`.github/workflows/publish.yml`):

```bash
cd web && npx tsc --noEmit
npm --prefix web run test:unit
npm --prefix web run lint
npm --prefix web run build:export
cd backend && cargo clippy --all-targets -- -D warnings && cargo test && cargo build
```

## Documentation

Full guides live at [raquezha.github.io/kinsena](https://raquezha.github.io/kinsena/):

- [Getting Started](docs/getting-started.md)
- [User Guide](docs/guide.md)
- [Deployment](docs/deployment.md)
- [API and Architecture](docs/api.md)
- [Desktop (Rune)](docs/desktop.md)
- [AI ready docs (`llms.txt`)](docs/llms.txt)

## About

I build Android apps for a living and wrote Kinsena as a personal, AI assisted project I actually use every payday. It is also where I experiment with Rust, `axum`, `rusqlite`, `utoipa`, Next.js, and self hosted Docker workflows.

## Contributing and security

- See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines before opening a pull request.
- See [SECURITY.md](SECURITY.md) for reporting vulnerabilities and handling credentials.

## License

MIT. See [LICENSE](LICENSE).

### Checking for updates

In a static export, **Settings > Updates** compares the open app with the server's `/build.json`. Reloading requires confirmation and discards unsaved edits. For the owner, **Check for updates** also queries GitHub's public latest release API without credentials or a referrer. Server installation stays with the host administrator. A failed check leaves the current app running.

### Offline recovery

Use a trusted snapshot from `deploy/backup.sh` and keep its matching `.db.workspaces` directory beside it. Pause writes during a planned backup because SQLite snapshots are consistent per database, taken in sequence. Run `python3 deploy/restore.py backups/kinsena-TIMESTAMP.db recovered` with a new destination. This checks database integrity and foreign keys, restores initialized private workspaces, and discards sessions. Demo sessions are temporary. Test the matching server version against the recovered directory offline before switching. Stop the server and retain the previous data directory and binary together for rollback. Never mix snapshots.
