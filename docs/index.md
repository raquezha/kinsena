# Kinsena

**Kinsenas na. Sahod na. Saan mapupunta ang pera?**

Kinsena is a calm, self hosted payday checklist. You list your bills, savings, and transfers ahead of time, and when money lands you decide item by item where every peso (or dollar) goes.

!!! info "Payday first, optional Spending"
    Kinsena is **not** a bank sync tool and never forces daily expense tracking. The payday checklist works on its own. When you want more detail, optional **Spending** lets you record expenses, refunds, payment methods, quantities, and billing periods without automatically marking bills paid. Everything lives in SQLite files you control.

## Built for every screen

One design system adapts across phone, tablet, and desktop across Web (Next.js 16) and native desktop (Rune):

- **Mobile (under 640 px):** Bottom tab bar, floating add button, and swipeable bottom sheets.
- **Tablet (640 px to 1100 px):** Compact side rail, wider cards, and centered dialogs.
- **Desktop (1100 px and wider):** Full sidebar, keyboard shortcuts, and a structured checklist grid.

![Kinsena Payday, Spending, History, Defaults, and Settings](screenshots/showcase.gif)

## Where to go next

- **[Getting Started](getting-started.md):** Spin up Kinsena with Docker in one command, or build from source.
- **[User Guide](guide.md):** Learn Defaults, Split monthly rules, Spending, currency confirmation, and keyboard shortcuts.
- **[Deployment](deployment.md):** Backups (main plus user workspaces), Docker Compose, standalone SSH deploys, and GitHub Actions.
- **[API & Architecture](api.md):** Explore the Rust backend, shared financial domain modules, Scalar `/docs`, `/openapi.json`, and `llms.txt`.
- **[Desktop (Rune)](desktop.md):** Native Rust desktop client architecture, shared assets, and signed releases.
