# Agent notes (Kinsena)

Short durable rules for coding agents. Task progress stays in `.workflow/tasks/*/WORK.md`.

## Open-source neutrality (Hard Rule)

- Never hardcode or mention personal hostnames, server providers, network tools, or private deployment topologies in tracked files, CI workflows, scripts, or docs. Keep deployment tooling and documentation generic so any open-source user can deploy anywhere.

## Stack

- Frontend: Svelte 5 + SvelteKit (`@sveltejs/adapter-static` SPA) + TypeScript. Styling uses CSS tokens in `src/lib/ui`, not Tailwind.
- Backend: Rust (`axum` + `rusqlite` + `utoipa` OpenAPI 3.1 + Scalar UI at `/docs`) in `backend/`, serving `/api/v1/*` and the static `build/` bundle.
- Icons use the existing `Icon` path catalog / Lucide-static names. Do not add `lucide-react` or React components.
- `simple-icons` is build-time only (`scripts/export-brand-icons.mjs` -> `backend/assets/brands.json`), resolved on the Rust server (`backend/src/icons/mod.rs`). Never import `simple-icons` from `.svelte` or client modules.

## Data & migrations

- SQLite migrations live in `backend/src/db/migrations.rs` and must remain additive and idempotent (`IF NOT EXISTS` / column-existence checks) for existing `kinsena.db` databases.
- Do not rewrite history of already-shipped SQL unless re-runs stay safe.
- Back up `data/kinsena.db` before major upgrades. Never delete `./data` to “fix” migrations.

## Product invariants

- Open checklist order: skip, then open before done, then manual `sortOrder`, then `id`. Due date does not order open items.
- Activity feed emits only: decide, skip, add item, remove item, finish, toggle done, in the same SQLite transaction as the mutation.
- Template/route `icon`: `null` = Auto; catalog key = category override; `brand:<key>` = brand override. Resolve brands on the server.
- Funding labels: `EVERY` displays as `"Split monthly"` and `BEFORE_DUE` displays as `"Before due date"`.
- Defaults and Active item sheets share the collapsible inline icon picker; keep Defaults page structure stable unless a task says otherwise.

## Docs

- User-facing workflow: `README.md`
- Condensed domain rules: `docs/agents/product-rules.md`
- Temporary task state: `.workflow/tasks/*/WORK.md` only

## UI copy and prose checks

- After editing UI text (labels, helper copy, empty states, error messages, dialogs) or docs (`README.md`, `docs/`), run `ai-slop-lint check <file> --profile agent` (or `--profile readme` for docs) and fix real findings without dropping facts. Note that `ai-slop-lint` checks prose habits, not CSS layout or visual design.

## Cross-platform UI parity (Hard Rule)

- Every UI or UX change must be implemented across all active platforms (`web/` and `desktop-rune/`, and any future client platforms) in the same task without asking. Do not ship a screen, sheet, empty state, toggle, or copy change on one platform while leaving the others behind.
