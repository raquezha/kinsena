# Getting Started

## Docker (recommended)

Kinsena ships a single-container image (`ghcr.io/raquezha/kinsena:stable`) running the Rust `kinsena-server` binary and static SvelteKit SPA.

Create a private passphrase file (**at least 16 characters**) outside the repository and start the container:

```bash
docker run -d -p 127.0.0.1:8080:8080 \
  -v "$(pwd)/data:/app/data" \
  -v "$HOME/kinsena-deploy/credentials/password:/run/secrets/kinsena_password:ro" \
  -e KINSENA_PASSWORD_FILE=/run/secrets/kinsena_password \
  ghcr.io/raquezha/kinsena:stable
```

The container runs as UID `1000` and checks `GET /api/v1/health` for health.

## Build and run from source

Requires **Rust (stable)** and **Node.js 22.17+** (see `.nvmrc`).

```bash
npm ci
npm run build
cd backend
KINSENA_PASSWORD_FILE="$HOME/kinsena-deploy/credentials/password" \
  STATIC_DIR=../build \
  cargo run --release
```

Open `http://127.0.0.1:8080` for the app, `/docs` for interactive Scalar API docs, and `/openapi.json` for the OpenAPI 3.1 schema.

## Configuration

| Variable                | Default           | Purpose                                              |
| ----------------------- | ----------------- | ---------------------------------------------------- |
| `KINSENA_PASSWORD_FILE` | (required)        | Path to the passphrase file (at least 16 characters) |
| `DB_PATH`               | `data/kinsena.db` | SQLite database file (parent directory is created)   |
| `HOST`                  | `127.0.0.1`       | Bind address (`HOST`, or falls back to `IP` if set)  |
| `PORT`                  | `8080`            | Port to listen on                                    |
| `STATIC_DIR`            | `build`           | Directory containing the built static SPA bundle     |

Never bind `HOST=0.0.0.0` directly on an untrusted network. Expose Kinsena through a private VPN interface or an authenticated HTTPS reverse proxy.
