# Kinsena stabilization audit

Baseline [f37ecbf](https://github.com/raquezha/kinsena/commit/f37ecbf). This review covers the server, web export and Rune desktop client. The live installation was outside the review.

## Findings and changes

| Finding | Resolution | Regression check |
| --- | --- | --- |
| A fresh server accepted a shared password | Require a password file until the owner has saved a password | Start without credentials, configure a file, rotate, restart without the file |
| An ineligible account operation could remove sessions | Check eligibility within the write transaction | Check rejected edits, owner access and session revocation |
| Native account changes appeared successful before the request completed | Wait for the result, reload users and ignore replies for another session | Disconnect during a change and confirm no false success |
| Native password generation used time as a seed | Use OS randomness, mask inputs and clear secrets on logout | Check rotation, dismissal and logout |
| Four controls competed with each name | Open a dedicated detail view per user and separate creation from the list | Check narrow phones, keyboard navigation and long names |
| Server and security settings could save each other's edits | Submit only the current section on web. Read server values before enabling native edits | Change one section and reload the other |
| The desktop maintenance switch was omitted from requests | Include it in the existing settings patch | Read the saved value back |
| The clients treated unrelated ledger entries as expenses | Limit daily entries to unlinked expenses and refunds. Preserve account IDs on web edits | Run the spending filters and V2 transaction tests |
| Admin access used an outdated role check in Settings | Read the authenticated profile and provide a path between Admin and Payday | Sign in with each role and check navigation |

## Verification

Run the web unit suite, ESLint, TypeScript and static export from web. Run the locked Rust tests and Clippy with warnings denied from backend. Run locked tests from desktop-rune and build with the tooling feature for the headless scenes.

The backend suites exercise account isolation, demo resets, duplicate payments, undo, budget recap, transfers, account balances and migration recovery. Browser checks used disposable accounts. The 42-palette check measures action text and secondary text on surfaces in both modes. Other text, icons, hover and disabled states still need visual review.

## Release limits

A server release does not establish desktop installer availability. Rune checks release metadata. The signing utilities verify an archive separately. Test a signed update, interrupted download, recovery and rollback on each target before promising installation from the app.

Admin snapshots cover the main database. Use a matching set of private workspaces for a full recovery. Keep operator secrets separate from snapshots. Validate recovery in an isolated directory before any production switch.
