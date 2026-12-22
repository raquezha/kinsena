# Kinsena Design Principles

Short durable UI rules for Kinsena across `web/` and all 42 light and dark palettes.

## Core rules

1. **Content drives design.** Lead with the payday question: what is left after bills, what is paid, and what is still unpaid.
2. **Hierarchy before decoration.** One dominant number or chart per section. No concentric rings, dot grids, or decorative wallpaper on main app screens.
3. **Typography is the primary tool.** Use Bricolage for headings and display numbers, Inter for UI copy, and `tabular-nums` for every money value and percentage. Keep route rows consistent (`15px` title, `12px` subtitle, `15px` tabular amount).
4. **Spacing communicates relationships.** Group related controls tightly, keep generous outer breathing room (`p-5 sm:p-6`, `gap-3`), and give every interactive control at least a `44 x 44px` hit area on mobile (`h-11 w-11` wrapper on compact rings).
5. **Color carries meaning.** Use the active theme's tonal ramp (`--accent`, `--positive-bar`, `--ink-muted`) for charts and monochrome `--tile-bg` / `--tile-fg` for icon tiles. Reserve semantic hues strictly for status pills (`● Paid`, `● Overdue`, `● Min`, `● Custom`, `● Ready`, `● Skipped`).
6. **Every border needs a reason.** Stick to two calm surface layers: solid tinted `--bg-canvas` behind `--bg-surface` cards with `1px` hairline dividers (`--line`). Avoid nested card inside card inside pill boxes.
7. **Motion serves a purpose.** Use `motion` for state changes only: spring updates on the 3-part paycheck bar and chart bars, `layoutId` sliding tab pill, and gentle `AnimatePresence` crossfades between `Overview` and `Insights`.
8. **Let the product speak.** Desktop uses aligned columns (`ITEM`, `STATUS`, `AMOUNT`); mobile and tablet use clean cards that avoid unnecessary truncation.
9. **Write like a human.** Plain labels that explain the math (`Left after bills`, `Paid / Unpaid / Free`, `+ Add money received`, `Arrives Dec 29`).
10. **Remove anything that doesn't help.** No duplicate primary buttons on the same viewport (for example, hide the hero `+ Add money received` button on `sm:` and up where the top bar already shows `+ Money in`).

## Contrast & theme parity

- All 42 palettes must pass WCAG contrast checks in both light and dark modes for text, buttons, hero surfaces, status pills, and icon tiles.
- Prefer calm, slightly desaturated canvases in light mode and elevated charcoal surfaces (never pure `#000000`) in dark mode.
