# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Kinsena, please do **not** open a public GitHub issue with exploit details.

Instead, report it privately via GitHub Security Advisories (**Security > Advisories > Report a vulnerability**) on `raquezha/kinsena`.

## Security Design Notes

- Passphrases are read from `KINSENA_PASSWORD_FILE` (minimum 16 characters), compared in constant time, and never stored in SQLite or Git.
- Session tokens are random and stored in SQLite using HTTP-only, `SameSite=Strict` cookies (`Secure` on HTTPS).
- Never bind `HOST=0.0.0.0` directly on untrusted networks; place Kinsena behind an authenticated HTTPS reverse proxy or private VPN interface.
