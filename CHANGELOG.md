# Changelog

## Unreleased

- Default fresh server admin login is `admin` / `admin` with a startup warning and Admin banner until changed in **Admin > Security** (Argon2 hash). `KINSENA_PASSWORD_FILE` is now deprecated and optional.
- Redesigned Admin console across web (232px sidebar on desktop and tablet, icons-only floating dock on mobile) and Rune, with `Payday` removed from Admin on every platform.
- Added **Admin > Settings** on web and Rune with Theme (`System`, `Light`, `Dark`), the 42-palette picker, and version/update checks.
- Added user ban/unban (`0016_user_ban`) with optional reason and immediate session revocation, plus a server-side `403` guard blocking `admin` from all financial routes.
- Bundled all 38 exact `lucide-react@1.94.0` SVG paths into `backend/assets/lucide-icons.json` (`scripts/sync-lucide-icons.mjs`), synced to `desktop-rune/src/icons.rs` with a byte-for-byte parity test.
- Upgraded demo seeding to 3 full years of semi-monthly paydays with salary progression, payslip breakdowns, lateness deductions with minutes, 13th month pay, routed items, and everyday spending.
- Open a user to manage access, reset a password or delete the account. Add users from a separate form.
- Desktop confirms destructive user actions and waits for the server before reporting success.
- Daily spending excludes transfers, income and linked bills. Editing an expense keeps its account assignment.
