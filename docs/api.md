# API & Architecture

Kinsena compiles to one Rust binary (`kinsena-server`) that serves:

- `/api/v1/*`: Authenticated REST API (`axum` + `rusqlite`)
- `/docs`: Interactive Scalar OpenAPI 3.1 explorer
- `/openapi.json`: OpenAPI 3.1 JSON specification generated via `utoipa`
- `/`: Static Svelte 5 + SvelteKit SPA (`@sveltejs/adapter-static`)

## AI-Readable Documentation

If you are connecting an AI coding agent or LLM tool:

- **API spec:** Point it to `/openapi.json` on your running server.
- **Human & agent docs:** Point it to [`llms.txt`](llms.txt) (concise index) or [`llms-full.txt`](llms-full.txt) (full markdown context).

## Codebase Map

```text
backend/
  src/api/            Axum v1 handlers, utoipa schemas, Scalar /docs
  src/auth/           passphrase file, constant-time check, sessions, rate limit
  src/db/             SQLite pool, idempotent migrations, legacy upgrades
  src/domain/         money, split math, pay-date shifting, expression parser
  src/icons/          server-side brand & category icon lookup
  src/services/       payday, item, template, destination, settings, activity logic
  tests/              migration, OpenAPI/auth, workflow, and lifecycle tests
src/
  lib/domain/         pure TypeScript domain rules shared with the UI
  lib/client/         /api/v1 client, form dispatchers, optimistic checklist, undo
  lib/ui/             CSS tokens, layout, sheets, checklist, brand, icons
  routes/             SvelteKit static SPA pages and client load modules
e2e/                  Playwright tests against kinsena-server
deploy/               Compose file, systemd units, backup script, SSH gates
```
