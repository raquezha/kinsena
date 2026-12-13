# Kinsena

**Kinsenas na. Sahod na. Saan mapupunta ang pera?**

Kinsena is a calm, self-hosted payday checklist. You list your bills, savings, and transfers ahead of time, and when money lands you decide item by item where every peso (or dollar) goes.

!!! info "What Kinsena is not"
Kinsena is **not** a bank sync tool or a daily expense tracker. There are no bank logins, no ads, and no cloud accounts. Everything lives in one SQLite file you control.

## Built for every screen

One design system adapts across phone, tablet, and desktop with zero third-party UI libraries:

- **Mobile (under 640 px):** Bottom tab bar, floating add button, and swipeable bottom sheets.
- **Tablet (640 px to 1100 px):** Compact side rail, wider cards, and centered dialogs.
- **Desktop (1100 px and wider):** Full sidebar, keyboard shortcuts, and a multi-column checklist grid.

| Mobile                                              | Tablet                                              | Desktop                                               |
| --------------------------------------------------- | --------------------------------------------------- | ----------------------------------------------------- |
| ![Mobile Active](screenshots/mobile-checklist.png)  | ![Tablet Active](screenshots/tablet-checklist.png)  | ![Desktop Active](screenshots/desktop-checklist.png)  |
| ![Mobile Defaults](screenshots/mobile-defaults.png) | ![Tablet Defaults](screenshots/tablet-defaults.png) | ![Desktop Defaults](screenshots/desktop-defaults.png) |
| ![Mobile History](screenshots/mobile-history.png)   | ![Tablet History](screenshots/tablet-history.png)   | ![Desktop History](screenshots/desktop-history.png)   |

## Where to go next

- **[Getting Started](getting-started.md):** Spin up Kinsena with Docker in one command, or build from source.
- **[User Guide](guide.md):** Learn Defaults, Split monthly rules, Money in, and keyboard shortcuts.
- **[Deployment](deployment.md):** Backups, auto-updating Compose setups, and locked-down SSH deploys.
- **[API & Architecture](api.md):** Explore the Rust backend, Scalar `/docs`, `/openapi.json`, and `llms.txt`.
