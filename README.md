<div align="center">
  <p>
    <a href="https://github.com/raquezha/kinsena/actions/workflows/publish.yml"><img src="https://github.com/raquezha/kinsena/actions/workflows/publish.yml/badge.svg" alt="Publish image CI" /></a>
    <a href="https://github.com/raquezha/kinsena/actions/workflows/docs.yml"><img src="https://github.com/raquezha/kinsena/actions/workflows/docs.yml/badge.svg" alt="Deploy Docs" /></a>
    <a href="https://github.com/raquezha/kinsena/releases"><img src="https://img.shields.io/github/v/release/raquezha/kinsena?color=f59e0b" alt="Latest Release" /></a>
    <a href="https://raquezha.github.io/kinsena/"><img src="https://img.shields.io/badge/docs-zensical-f59e0b" alt="Documentation" /></a>
    <img src="https://img.shields.io/badge/rust-axum%20%2B%20sqlite-dea584?logo=rust" alt="Rust + SQLite" />
    <img src="https://img.shields.io/badge/svelte-5-ff3e00?logo=svelte&logoColor=white" alt="Svelte 5" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License" /></a>
  </p>

  <img src="static/icon.svg" width="84" height="84" alt="Kinsena logo" />
  <h1>Kinsena</h1>
  <p><strong>Kinsenas na. Sahod na. Saan mapupunta ang pera?</strong></p>
  <p>A self-hosted payday routing checklist for bills, statements, and transfers.<br />Single Rust binary (<code>axum</code> + <code>rusqlite</code> + Scalar OpenAPI) serving a Svelte 5 static SPA.</p>

  <p>
    <a href="https://raquezha.github.io/kinsena/">Documentation</a>
    &middot;
    <a href="https://raquezha.github.io/kinsena/getting-started/">Quickstart</a>
    &middot;
    <a href="https://raquezha.github.io/kinsena/api/">API &amp; Scalar Docs</a>
    &middot;
    <a href="docs/llms.txt">AI Docs (<code>llms.txt</code>)</a>
    &middot;
    <a href="https://github.com/raquezha/kinsena/releases">Releases</a>
  </p>
</div>

---

## Why this exists

Full disclosure: this is a personal, AI-assisted project ("AI slop" that I actually use every payday). I'm an Android developer by day, so I use Kinsena as a sandbox to wreak a little havoc, let the AI do its thing, read what it writes, and learn new tech along the way (Rust, `axum`, `rusqlite`, `utoipa`, Svelte 5, Vite, and self-hosted Linux/Docker). It's not every day you can turn a random idea into a real app you rely on twice a month.

## Highlights

- **Payday routing, not bank scraping:** Plan upcoming bills ahead of payday, record money in, and route each item as Full, Min, Custom, or Skip.
- **Smart recurring rules:** Supports **Split monthly** (`EVERY`), **Before due date** (`BEFORE_DUE`), fixed-N installments, and automatic brand/category icons.
- **Single-binary simplicity:** One compiled Rust binary (`kinsena-server`) serves `/api/v1/*`, interactive Scalar API docs at `/docs`, `/openapi.json`, and the static SvelteKit SPA.
- **Exact money math:** Stores integer centavos, parses inline sums like `10,538.91 + 3403`, and logs key routing events into History.
- **Self-hosted & private:** Single passphrase auth, constant-time verification, SQLite-backed HTTP-only sessions, and automated backups.

## Preview

<div align="center">
  <img src="docs/screenshots/showcase.gif" alt="Kinsena across Desktop, Tablet, and Mobile" width="100%" />
</div>

## Quickstart (Docker)

Create a private passphrase file (**at least 16 characters**) outside this repository, then run:

```bash
docker run -d -p 127.0.0.1:8080:8080 \
  -v "$(pwd)/data:/app/data" \
  -v "$HOME/kinsena-deploy/credentials/password:/run/secrets/kinsena_password:ro" \
  -e KINSENA_PASSWORD_FILE=/run/secrets/kinsena_password \
  ghcr.io/raquezha/kinsena:stable
```

Open `http://127.0.0.1:8080` for the app, `/docs` for interactive Scalar API docs, and `/openapi.json` for the OpenAPI 3.1 spec.

## Documentation

Full guides are published at **[raquezha.github.io/kinsena](https://raquezha.github.io/kinsena/)** (built with [Zensical](zensical.toml)):

- [Getting Started](docs/getting-started.md): Docker, source build, and environment variables
- [User Guide](docs/guide.md): Defaults, Split monthly rules, Money in, shortcuts, and security
- [Deployment](docs/deployment.md): SQLite backups, Compose auto-updates, and hardened SSH deploys
- [API & Architecture](docs/api.md): Rust backend, OpenAPI 3.1, Scalar `/docs`, and AI-ready [`llms.txt`](docs/llms.txt)

## Development

```bash
npm run dev               # Vite dev server (proxies /api/v1, /docs, /openapi.json to :8080)
npm run lint              # Prettier + ESLint
npm run check             # svelte-check (TypeScript strict)
npm run test:coverage     # Vitest domain unit tests + coverage
npm run test:e2e          # Playwright E2E against Rust kinsena-server in 3 viewports
cd backend && cargo test  # Rust unit, migration, API workflow, and lifecycle tests
npm run deploy            # Semver bump, tag, push, and deploy
```

## Contributing & Security

- Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.
- See [SECURITY.md](SECURITY.md) for reporting security issues and handling credentials.

## License

MIT. See [LICENSE](LICENSE).
