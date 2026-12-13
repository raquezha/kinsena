# Kinsena

**Kinsenas na. Sahod na. Saan mapupunta ang pera?**

Kinsena is a self-hosted payday routing checklist for bills, statements, and transfers. Before payday you record incoming bills and due dates. When money arrives you go item by item and decide where it goes: a biller, an account, or kept unrouted.

It is not a bank integration or an expense tracker.

## Layouts

Kinsena adapts to three viewports using one CSS token system (no UI library or external CDN):

- **Mobile (under 640 px):** Bottom navigation, floating add button, and a draggable bottom sheet editor.
- **Tablet (640 px to 1100 px):** Slim icon rail, roomier content, and centered dialogs.
- **Desktop (1100 px and wider):** Full sidebar, side-panel editors, keyboard shortcuts, and a top summary hero above a responsive checklist grid.

| Mobile                                              | Tablet                                              | Desktop                                               |
| --------------------------------------------------- | --------------------------------------------------- | ----------------------------------------------------- |
| ![Mobile Active](screenshots/mobile-checklist.png)  | ![Tablet Active](screenshots/tablet-checklist.png)  | ![Desktop Active](screenshots/desktop-checklist.png)  |
| ![Mobile Defaults](screenshots/mobile-defaults.png) | ![Tablet Defaults](screenshots/tablet-defaults.png) | ![Desktop Defaults](screenshots/desktop-defaults.png) |
| ![Mobile History](screenshots/mobile-history.png)   | ![Tablet History](screenshots/tablet-history.png)   | ![Desktop History](screenshots/desktop-history.png)   |

## Next Steps

- [Getting Started](getting-started.md): Run with Docker or build from source.
- [User Guide](guide.md): Defaults, split monthly rules, money in, shortcuts, and security.
- [Deployment](deployment.md): Self-hosting, backups, auto-updates, and hardened SSH deploys.
- [API & Architecture](api.md): Rust (`axum` + `rusqlite`) backend, OpenAPI 3.1, Scalar `/docs`, and AI-ready `llms.txt`.
