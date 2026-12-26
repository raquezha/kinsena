# API & Architecture

Kinsena compiles to one Rust binary (`kinsena-server`) that serves:

- `/api/v1/*`: Authenticated REST API (`axum` + `rusqlite`)
- `/docs`: Interactive Scalar OpenAPI 3.1 explorer
- `/openapi.json`: OpenAPI 3.1 JSON specification generated via `utoipa`
- `/`: Static Next.js 16 export (`web/out`)

## AI-Readable Documentation

If you are connecting an AI coding agent or LLM tool:

- **API spec:** Point it to `/openapi.json` on your running server.
- **Human & agent docs:** Point it to [`llms.txt`](llms.txt) (concise index) or [`llms-full.txt`](llms-full.txt) (full markdown context).

## Key Frontend Views

The static frontend in `web/` consumes `/api/v1/*` directly with no extra chart or analytics backend endpoints:

- **Active (`/`)**: Checklist routing, money in, segmented hero progress bar, drag reorder, inline edits.
- **History & Insights (`/history`)**:
  - `Overview`: Finished payday snapshots, activity log, and reopen latest payday.
  - `Insights`: Client-computed charts (`PaydayTrendChart`, `FreeRateChart`, `AllocationChart`, `DestinationRankingChart`, and `InstallmentProgressCard`) hydrated from `/api/v1/paydays?closed=true`, `/api/v1/paydays/{id}`, `/api/v1/destinations`, and `/api/v1/defaults`.
- **Defaults (`/defaults`)**: Recurring templates, installment rules, destination create/edit, and diff preview sync into open paydays.
- **Calendar (`/calendar`)**: Year schedule with clickable 24-payday timeline strip, weekend/holiday shifts, and one-line summaries.
- **Settings (`/settings`)**: Four tabs (`Appearance`, `Pay rule`, `Destinations`, `Account`) covering theme, 42 light/dark palettes, Spending/Toby toggles, pay rule, holidays, destinations, updates, profile, and logout.
- **Admin (`/admin`)**: Five tabs (`Users`, `Security`, `Server`, `Backups`, `Settings`) with a left sidebar on desktop and tablet and an icons-only floating dock on mobile. Supports user creation, ban/unban (`banned`, `banReason` on `PATCH /api/v1/users/{id}`), password rotation, server limits, snapshots, theme/palette, and update checks. Admin sessions receive `403 Forbidden` on all financial routes.
- **Desktop (`desktop-rune/`)**: Native Rust client sharing the same `/api/v1/*` endpoints, `backend/assets/brands.json`, `backend/assets/lucide-icons.json`, and generated palettes. See [Desktop (Rune)](desktop.md).

## Codebase Map

```text
backend/
  src/api/            Axum v1 handlers, utoipa schemas, Scalar /docs
  src/auth/           default admin/admin bootstrap (deprecated KINSENA_PASSWORD_FILE), Argon2 hashes, sessions, rate limit, 3-year demo seed
  assets/             brands.json and lucide-icons.json (single source of truth for web and Rune)
  src/db/             SQLite pool, idempotent migrations, self-healing column repair
  src/domain/         money, split math, pay-date shifting, expression parser
  src/icons/          server-side brand & category icon lookup
  src/services/       payday, item, template, destination, settings, activity logic
  tests/              migration, OpenAPI/auth, workflow, and lifecycle tests
web/
  src/app/            Next.js 16 App Router static pages (Active, Spending, History, Defaults, Calendar, Settings, Login)
  src/components/     UI shell, sheets, icon picker, palette provider, animated history charts
  src/lib/            API client, 42 color palettes, pay calendar math, live SSE sync, TypeScript types
  scripts/            build-export.mjs static export helper
desktop-rune/
  src/                Native Rust Rune desktop app (MVU state, live HTTPS api.rs, icons.rs, theme.rs, generated palettes.rs)
  assets/             Bundled Google Sans Flex variable font and resting Toby RGBA sprite
  updates/            Zero-dependency Ed25519 sign/verify CLI for desktop releases
docs/                 Zensical documentation site, screenshots, and API reference
deploy/               Compose file, systemd units, backup script, SSH deploy script
```
