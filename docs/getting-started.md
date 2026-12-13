# Getting Started

You can run Kinsena with a single Docker container or compile it directly from source.

## 1. Create a private passphrase

Kinsena uses one passphrase (at least **16 characters**) stored in a plain text file outside this repository.

```bash
mkdir -p ~/kinsena-deploy/credentials
printf 'replace-this-with-a-long-private-passphrase\n' > ~/kinsena-deploy/credentials/password
chmod 600 ~/kinsena-deploy/credentials/password
```

!!! warning "Never commit your passphrase"
Keep the passphrase file out of Git and synced notes. Kinsena refuses to start without it.

## 2. Start Kinsena

=== "Docker (recommended)"

    The official image bundles the Rust server (`kinsena-server`) and static frontend into one container running as UID `1000`:

    ```bash
    docker run -d -p 127.0.0.1:8080:8080 \
      -v "$(pwd)/data:/app/data" \
      -v "$HOME/kinsena-deploy/credentials/password:/run/secrets/kinsena_password:ro" \
      -e KINSENA_PASSWORD_FILE=/run/secrets/kinsena_password \
      ghcr.io/raquezha/kinsena:stable
    ```

=== "From Source"

    Requires **Rust (stable)** and **Node.js 22.17+** (see `.nvmrc`):

    ```bash
    npm ci
    npm run build
    cd backend
    KINSENA_PASSWORD_FILE="$HOME/kinsena-deploy/credentials/password" \
      STATIC_DIR=../build \
      cargo run --release
    ```

Open `http://127.0.0.1:8080` in your browser. Interactive API docs live at `/docs`, and the OpenAPI 3.1 JSON spec lives at `/openapi.json`.

## Configuration Reference

| Variable                | Default           | Purpose                                                        |
| ----------------------- | ----------------- | -------------------------------------------------------------- |
| `KINSENA_PASSWORD_FILE` | (required)        | Path to your passphrase file (minimum 16 characters)           |
| `DB_PATH`               | `data/kinsena.db` | SQLite database file (created automatically)                   |
| `HOST`                  | `127.0.0.1`       | Bind IPv4/IPv6 address (falls back to `IP` if `HOST` is unset) |
| `PORT`                  | `8080`            | Port to listen on                                              |
| `STATIC_DIR`            | `build`           | Directory containing the built static SvelteKit SPA            |

!!! tip "Remote access safely"
Avoid exposing `HOST=0.0.0.0` on a public or shared network. Put Kinsena behind an HTTPS reverse proxy or bind to a private VPN interface.
