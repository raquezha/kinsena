# Contributing to Kinsena

Thanks for contributing! Kinsena is a single-binary Rust (`axum` + `rusqlite`) and Svelte 5 static SPA project.

## Local Setup

Requires **Rust (stable)** and **Node.js 24+** (see `.nvmrc`).

```bash
npm ci
npm run build
```

Run the backend in one terminal (signs in with `admin` / `admin` on a fresh database until you change it in **Admin > Security**):

```bash
cd backend
STATIC_DIR=../web/out cargo run
```

`KINSENA_PASSWORD_FILE` is deprecated and optional for local development.

Optionally run the Vite dev server in a second terminal for hot reload (`npm run dev`).

## Before Opening a Pull Request

Make sure all checks pass:

```bash
npm run lint
npm run check
npm run test:coverage
cd backend && cargo test
```

If you changed UI flows or API endpoints, also run the Playwright suite:

```bash
npm run test:e2e
```

## Guidelines

- Keep all deployment docs, scripts, and configs generic and open-source neutral (never commit personal hostnames, IPs, or private credentials).
- Keep SQLite migrations in `backend/src/db/migrations.rs` additive and idempotent so existing `kinsena.db` files upgrade safely in place.
- Keep `simple-icons` build-time only (`scripts/export-brand-icons.mjs`); never import it from client `.svelte` or `.ts` modules.
