# Kinsena Design Principles

Short durable UI rules for Kinsena across `web/` and all 42 light and dark palettes.

## Core rules

1. **Content drives design.** Lead with the payday question: what is left after bills, what is paid, and what is still unpaid.
2. **Hierarchy before decoration.** One dominant number or chart per section. No concentric rings, dot grids, or decorative wallpaper on main app screens.
3. **Typography is the primary tool.** Use Google Sans Flex for headings, display numbers, and UI copy, and `tabular-nums` for every money value and percentage. Keep route rows consistent (`15px` title, `12px` subtitle, `15px` tabular amount).
4. **Spacing communicates relationships.** Group related controls tightly, keep generous outer breathing room (`p-5 sm:p-6`, `gap-3`), and give every interactive control at least a `44 x 44px` hit area on mobile (`h-11 w-11` wrapper on compact rings).
5. **Reserve emphasis for action.** Only open bills with valid dates due today or earlier get a warning. Use text as well as color. The checklist section and checkmark convey completion. Minimum and custom decisions use ordinary text.
6. **Every border needs a reason.** Stick to two calm surface layers: solid tinted `--bg-canvas` behind `--bg-surface` cards with `1px` hairline dividers (`--line`). Avoid nested card inside card inside pill boxes.
7. **Motion serves a purpose.** Use a 120 ms fade for a new panel, 160 ms for selection changes and 200 ms for balance bars. Keep navigation available immediately. Respect reduced motion and avoid celebratory effects.
8. **Let the product speak.** Align item names and amounts. Keep warning text readable on narrow screens. Remove columns that would repeat the section heading.
9. **Use short labels.** Prefer “Left after bills”, “Money in” and “Set budget”.
10. **Remove anything that doesn't help.** No duplicate primary buttons on the same viewport (for example, hide the hero `+ Add money received` button on `sm:` and up where the top bar already shows `+ Money in`).

## Contrast & theme parity

- All 42 palettes must pass WCAG contrast checks in both light and dark modes for text, buttons, hero surfaces, due-date warnings, and icon tiles.
- Prefer calm, slightly desaturated canvases in light mode and elevated charcoal surfaces (never pure `#000000`) in dark mode.

## Navigation

- Keep the mobile add action centered with two labeled destinations on each side. It opens an expense in Spending and an item elsewhere.
- With Spending on, keep Payday, Spending and History one tap away. More opens Defaults, Calendar and Settings. With Spending off, show Payday, History, Defaults and Settings. Calendar remains in the Payday header.
- Announce the current page, keep keyboard order aligned with the visual order, and preserve direct navigation on tablet and desktop.

## References

- [USWDS tags](https://designsystem.digital.gov/components/tag/) explains why repeated tags dilute important information.
- [Android navigation bars](https://developer.android.com/develop/ui/compose/components/navigation-bar) recommends three to five peer destinations.
- [WCAG animation from interactions](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html) covers disabling nonessential motion.

## Administration

Use the same type hierarchy, icons and surface spacing as Payday. Keep account names left aligned with the account type beneath. Show Disabled only when it applies. Align one chevron at the trailing edge. Open details from the whole row and keep permanent deletion separate from routine controls.

Use a responsive sheet on web and a focused detail panel in Rune. Keep form errors next to the action. Clear temporary credentials on dismissal and restore focus to the opener. Use fictional names in review images.
