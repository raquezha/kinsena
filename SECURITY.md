# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Kinsena, please do **not** open a public GitHub issue with exploit details.

Instead, report it privately via GitHub Security Advisories (**Security > Advisories > Report a vulnerability**) on `raquezha/kinsena`.

## Security Design Notes

- On a fresh server without a saved password hash, the default admin login is `admin` / `admin` and displays a startup warning plus an Admin banner until changed in **Admin > Security** (Argon2 hash, minimum 8 characters).
- The legacy `KINSENA_PASSWORD_FILE` variable is deprecated and optional. If set, it overrides the default bootstrap login until a password is saved in the database.
- Admin accounts are blocked server-side (`403 Forbidden`) from all financial routes. Banning a user revokes their active sessions immediately.
- Session tokens are hashed before storage in SQLite and sent using HTTP-only, `SameSite=Strict` cookies (`Secure` on HTTPS).
- Never bind `HOST=0.0.0.0` directly on untrusted networks; place Kinsena behind an authenticated HTTPS reverse proxy or private VPN interface.
