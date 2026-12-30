# Phase 1 Linux verification

The [historical run](../SHA256SUMS.txt) is unchanged. This directory records the Linux verification of the follow-up to reviewed commit `fb099d049b1b774a23fbe442b8e6b53c6d35add2`. [Environment and binary fingerprints](environment.txt) identify the source, compiler versions, and release inputs.

## Reproduce

1. Run the locked backend tests and build a release binary. The suite includes migrations for fresh, upgraded, and drifted databases.
2. With Node 24, run the locked Web install, unit tests, `tsc --noEmit`, lint, and static export.
3. In `desktop-rune`, run `cargo test --locked` and `cargo build --release --locked` with the pinned Rust toolchain.
4. Run `python -B fixture.py BACKEND_RELEASE_BINARY WEB_EXPORT`. The script starts a loopback server and generates data and credentials in a private temporary directory. It does not open an existing database.
5. Run `node web-runtime.cjs CONNECTION_JSON OUTPUT` with Playwright and Chromium installed. Use `--compare-only` after the API mutations to verify spending and capture Admin. Set `PLAYWRIGHT_MODULE` if Playwright is installed outside the project.
6. Run `python -B financial-api.py CONNECTION_JSON OUTPUT_JSON` to record API responses before and after the Spending and transfer mutations.
7. On an isolated X11 display, run `python -B rune-runtime.py RUNE_RELEASE_BINARY CONNECTION_JSON OUTPUT`. Install `xdotool`, ImageMagick, and Tesseract for the window checks. Use `--admin` for the Admin capture.

Use a new fixture for multiple runs of a mutation script. Do not copy the temporary connection file, passwords, session data, or databases into this directory. All amounts in the JSON responses are integer centavos.

## Status: incomplete

Do not treat this directory as final Phase 1 verification. The native runtime driver reached finish, reopen, and adding a forgotten item, but failed while rechecking it. A separate native run reached cancel, keep, recheck without a duplicate, and remove. These runs used separate disposable fixtures. The failures are driver interaction failures and do not establish a product defect.

Still required: complete the authenticated native lifecycle and year-switch checks, verify Rune spending and all palettes in the running app, compare all four platforms on the same dataset, and complete the full visual matrix. The screenshots and JSON under `rune-partial` and `rune-lifecycle-partial` record only the actions listed in their results. They are not proof of the remaining checks.

## Automated results

Logs normalize local paths and trailing whitespace.

| Component | Tests | Build and static checks |
|---|---:|---|
| Rust backend | 61 passed, including 7 migration tests | Locked release build and Clippy passed |
| Web | 211 passed | Node 24 export, type check, and ESLint passed. ESLint reported three warnings in unchanged Web source. |
| Rune | 36 passed | Locked release build succeeded with Rust 1.99.1, the pinned toolchain. Clippy passed with system Rust 1.100.1. The earlier pinned-toolchain Clippy log is incomplete. |

## Corrections

- Rune History did not expose the backend reopen operation. The History side panel now supports reopening the latest finished payday and selects the reopened payday after refresh. The backend still enforces which payday can reopen.
- Rune recomputed the free amount from received money and checked allocations even when the API marked the result unknown. The History rows now preserve unknown, zero, and negative API values. The History free-rate card uses the API summary for live aggregate values.
- Rune saved a payment method on expenses but did not show it when listing those expenses. The list now shows the saved method.

Login and Admin source files were identical to the fetched main branch. No release, deploy, merge, or changes to Issue #5 were made. The correction commit still requires independent review.
