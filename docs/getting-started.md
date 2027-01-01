# Getting Started

You can run Kinsena with a single Docker container or compile it directly from source.

## 1. Start Kinsena

=== "Docker (recommended)"

    The official image bundles the Rust server (`kinsena-server`) and static frontend into one container running as UID `1000`:

    ```bash
    docker run -d -p 127.0.0.1:8080:8080 \
      -v "$(pwd)/data:/app/data" \
      ghcr.io/raquezha/kinsena:stable
    ```

=== "From Source"

    Requires **Rust (stable)** and **Node.js 24+** (see `.nvmrc`):

    ```bash
    npm --prefix web ci
    npm --prefix web run build:export
    cd backend
    STATIC_DIR=../web/out cargo run --release
    ```

Open `http://127.0.0.1:8080` in your browser. Interactive API docs live at `/docs`, and the OpenAPI 3.1 JSON spec lives at `/openapi.json`.

## 2. First login and creating accounts

There is no public signup. On a fresh database:

1. Sign in with username `admin` and password `admin`.
2. Open **Admin > Security** and change the default password right away (minimum 8 characters, saved as an Argon2 hash).
3. Open **Admin > Users** to create private user accounts (minimum 16 characters) or demo accounts.
4. Sign out and sign in as your new user account to use Payday, Spending, History, Calendar, and Defaults. The `admin` account only manages server settings and cannot access any financial data (`403 Forbidden`).

!!! note "Deprecated option"
    `KINSENA_PASSWORD_FILE` is deprecated and no longer required. If set, it still overrides the default `admin` / `admin` login until you save a new password in **Admin > Security**.

## Configuration Reference

| Variable                | Default                                    | Purpose                                                          |
| ----------------------- | ------------------------------------------ | ---------------------------------------------------------------- |
| `DB_PATH`               | `data/kinsena.db`                          | SQLite database file (created automatically; user DBs live in `kinsena.workspaces/`). |
| `HOST`                  | `127.0.0.1` (binary) / `0.0.0.0` (container) | Bind IPv4/IPv6 address (falls back to `IP` if `HOST` is unset). |
| `PORT`                  | `8080`                                     | Port to listen on.                                               |
| `STATIC_DIR`            | `build` (binary) / `/app/static` (container) | Directory containing the built static Next.js export (`web/out`). |
| `KINSENA_PASSWORD_FILE` | deprecated (optional)                      | Legacy passphrase file override until an admin password is saved. |

!!! tip "Remote access safely"
    Avoid exposing `HOST=0.0.0.0` on a public or shared network. Put Kinsena behind an HTTPS reverse proxy or bind to a private VPN interface.
