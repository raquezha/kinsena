# API & Architecture

Kinsena is a single Rust binary (`kinsena-server`) serving `/api/v1/*`, OpenAPI 3.1 docs, and the static SvelteKit SPA (`build/`).

## Interactive API Docs & OpenAPI

- **Scalar UI:** `/docs`
- **OpenAPI 3.1 JSON:** `/openapi.json` (generated via `utoipa` and `utoipa-axum`)
- **Health check:** `GET /api/v1/health`

## AI-Readable Documentation

For LLM coding tools and agents:

- **API schema:** Fetch `/openapi.json` from any running Kinsena instance.
- **Docs index & full text:** Read [`llms.txt`](llms.txt) and [`llms-full.txt`](llms-full.txt) (following the `llmstxt.org` convention).

## Repository Layout

```text
backend/
  src/api/            Axum v1 handlers + utoipa OpenAPI schemas & Scalar /docs
  src/auth/           passphrase file, constant-time check, sessions, rate limit
  src/db/             SQLite pool, idempotent migrations, legacy schema upgrades
  src/domain/         money, split math, pay-date shifting, expression parser
  src/icons/          server-side brand & category icon resolution
  src/services/       payday, item, template, destination, settings, activity use cases
  tests/              migration, OpenAPI/auth, workflow, and lifecycle regression tests
src/
  lib/domain/         pure TypeScript rules shared with UI (calendar, money, planner)
  lib/client/         /api/v1 client, form dispatchers, optimistic checklist, undo
  lib/ui/             CSS tokens, layout, sheets, checklist, brand, icons
  routes/             SvelteKit static SPA pages and client load modules
e2e/                  Playwright tests against kinsena-server
deploy/               Compose file, systemd units, backup script, forced-command gates
```
