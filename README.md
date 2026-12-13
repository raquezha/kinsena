# Kinsena

**Kinsenas na. Sahod na. Saan mapupunta ang pera?**

A self-hosted payday routing checklist for bills, statements, and transfers. Single Rust binary (`axum` + `rusqlite` + `utoipa` OpenAPI 3.1 + Scalar `/docs`) serving a Svelte 5 static SPA.

| Mobile                                                  | Tablet                                                  | Desktop                                                   |
| ------------------------------------------------------- | ------------------------------------------------------- | --------------------------------------------------------- |
| ![Mobile Active](docs/screenshots/mobile-checklist.png) | ![Tablet Active](docs/screenshots/tablet-checklist.png) | ![Desktop Active](docs/screenshots/desktop-checklist.png) |

## Quickstart (Docker)

Create a private passphrase file (**at least 16 characters**) outside the repository, then run:

```bash
docker run -d -p 127.0.0.1:8080:8080 \
  -v "$(pwd)/data:/app/data" \
  -v "$HOME/kinsena-deploy/credentials/password:/run/secrets/kinsena_password:ro" \
  -e KINSENA_PASSWORD_FILE=/run/secrets/kinsena_password \
  ghcr.io/raquezha/kinsena:stable
```

Open `http://127.0.0.1:8080` (API docs at `/docs`, OpenAPI 3.1 JSON at `/openapi.json`).

## Documentation

Full guides live in [`docs/`](docs/index.md) (built with [Zensical](zensical.toml)):

- [Getting Started](docs/getting-started.md): Source build, Docker, and environment variables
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

## License

MIT. See [LICENSE](LICENSE).
