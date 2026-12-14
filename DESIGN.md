---
name: Kinsena
description: Calm, dark-paper twice-a-month paycheck checklist with warm brass accents.
colors:
  primary: '#e0c48a'
  primary-strong: '#f0d9a8'
  primary-ink: '#1a160e'
  neutral-canvas: '#12110e'
  neutral-surface: '#1b1a16'
  neutral-surface-raised: '#23221c'
  neutral-surface-sunken: '#141310'
  neutral-surface-hover: '#2a2822'
  text-primary: '#f4f1ea'
  text-muted: '#c9c2b4'
  text-dim: '#b4ad9f'
  border-subtle: '#2a2924'
  border-default: '#3a3831'
  border-strong: '#524e44'
  danger: '#f0a8a0'
  danger-solid: '#5c2a26'
typography:
  display:
    fontFamily: "'Inter Variable', Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: 'clamp(2.5rem, 9vw, 3.5rem)'
    fontWeight: 800
    lineHeight: 1.25
    letterSpacing: '-0.02em'
    fontFeature: "'tnum' 1, 'lnum' 1"
  headline:
    fontFamily: "'Inter Variable', Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: '1.375rem'
    fontWeight: 700
    lineHeight: 1.25
    letterSpacing: '-0.02em'
  title:
    fontFamily: "'Inter Variable', Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: '1.125rem'
    fontWeight: 700
    lineHeight: 1.25
  body:
    fontFamily: "'Inter Variable', Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: '1rem'
    fontWeight: 400
    lineHeight: 1.65
    letterSpacing: '0.005em'
  label:
    fontFamily: "'Inter Variable', Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: '0.75rem'
    fontWeight: 600
    lineHeight: 1.25
  mono:
    fontFamily: "ui-monospace, SFMono-Regular, 'Roboto Mono', Menlo, monospace"
    fontSize: '0.875rem'
    fontWeight: 500
    lineHeight: 1.5
rounded:
  sm: '10px'
  md: '16px'
  lg: '22px'
  xl: '28px'
  pill: '9999px'
spacing:
  space-1: '4px'
  space-2: '8px'
  space-3: '12px'
  space-4: '16px'
  space-5: '20px'
  space-6: '24px'
  space-7: '28px'
  space-8: '32px'
  space-10: '40px'
  space-12: '48px'
  space-16: '64px'
components:
  button-primary:
    backgroundColor: '{colors.primary}'
    textColor: '{colors.primary-ink}'
    rounded: '{rounded.md}'
    padding: '0 20px'
    height: '52px'
  button-secondary:
    backgroundColor: '{colors.neutral-surface-raised}'
    textColor: '{colors.text-primary}'
    rounded: '{rounded.md}'
    padding: '0 20px'
    height: '52px'
  button-danger:
    backgroundColor: '{colors.danger-solid}'
    textColor: '{colors.danger}'
    rounded: '{rounded.md}'
    padding: '0 20px'
    height: '52px'
  input-field:
    backgroundColor: '{colors.neutral-surface-sunken}'
    textColor: '{colors.text-primary}'
    rounded: '{rounded.md}'
    padding: '12px 16px'
    height: '52px'
  checklist-card:
    backgroundColor: '{colors.neutral-surface}'
    textColor: '{colors.text-primary}'
    rounded: '{rounded.md}'
    padding: '16px 18px'
  destination-chip:
    backgroundColor: '{colors.neutral-surface-raised}'
    textColor: '{colors.primary}'
    rounded: '{rounded.sm}'
    padding: '4px 10px'
---

# Design System: Kinsena

## Overview

**Creative North Star: "The Quiet Ledger"**

Kinsena is built like a calm dark-paper notebook for twice-a-month paycheck routing. Every screen prioritizes scannable currency totals, low-glare reading comfort, and unambiguous action controls over decorative chrome.

We avoid bright neon finance palettes, multi-hue rainbow category badges, stacked card drop shadows, and dense spreadsheet tables. Negative space, hairline borders, and warm brass highlights carry all visual separation.

**Key Characteristics:**

- Warm dark charcoal surfaces with parchment ink for comfortable evening and mobile reading
- Single brass-gold accent reserved for primary actions, remaining totals, and active navigation states
- Tabular lining numerals across every currency figure so columns align vertically at a glance
- Generous 52px minimum tap height on primary form controls and action buttons

## Colors

One warm brass accent over layered charcoal neutrals, paired with muted coral reserved strictly for destructive or error states.

### Primary

- **Brass Gold** (`#e0c48a`): Primary action buttons, kept balance hero amount, active checkboxes, and active navigation highlights.
- **Sunlit Brass** (`#f0d9a8`): Text selection highlight and emphasized accent states.
- **Espresso Ink** (`#1a160e`): High-contrast dark ink placed directly on Brass Gold button fills.

### Neutral

- **Warm Charcoal** (`#12110e`): Page canvas and persistent navigation bar background.
- **Charcoal Paper** (`#1b1a16`): Resting surface for checklist item cards, summary cards, and statement ledgers.
- **Raised Charcoal** (`#23221c`): Elevated modal sheets, secondary buttons, and active rail pills.
- **Sunken Charcoal** (`#141310`): Form input wells, recessed breakdown rows, and inset surfaces.
- **Hover Charcoal** (`#2a2822`): Interactive hover surface state.
- **Parchment Ink** (`#f4f1ea`): Primary headings, item names, and currency amounts.
- **Warm Stone** (`#c9c2b4`): Secondary copy, helper descriptions, and inactive navigation labels.
- **Muted Pebble** (`#b4ad9f`): Tertiary metadata, section labels, and subdued counters (WCAG AA compliant on dark surfaces).
- **Hairline Umber** (`#2a2924`), **Warm Umber** (`#3a3831`), **Strong Umber** (`#524e44`): Progressive border steps separating resting cards, interactive controls, and active outlines.

### Status

- **Muted Coral** (`#f0a8a0`) and **Deep Terracotta** (`#5c2a26`): Destructive swipe actions, error toasts, and delete buttons.

**The One Brass Voice Rule.** Reserve Brass Gold (`#e0c48a`) for primary actions, focus outlines, and money kept; never dilute it across decorative illustrations or passive labels.

**The Token Contrast Rule.** Never drop secondary text below Muted Pebble (`#b4ad9f`) on Charcoal Paper (`#1b1a16`) so all labels stay above WCAG AA 4.5:1 contrast.

## Typography

**Display, Body, and Label Fonts:** Self-hosted `'Inter Variable'` (with system sans-serif fallback) provides crisp optical sizing on screens, paired with monospace (`ui-monospace`) only where raw code or technical identifiers appear.

### Hierarchy

- **Display** (`clamp(2.5rem, 9vw, 3.5rem)`, weight 800, line-height 1.25, `-0.02em` tracking, tabular lining numerals): Kept-amount hero total in the cycle summary card.
- **Headline** (`1.375rem`, weight 700, line-height 1.25, `-0.02em` tracking): Page titles and primary sheet headers.
- **Title** (`1.125rem`, weight 700, line-height 1.25): Section headers and history card cycle titles.
- **Body** (`1rem`, weight 400, line-height 1.65, `0.005em` tracking): General prose, descriptions, and form input values.
- **Label** (`0.75rem`, weight 600, line-height 1.25): Metadata, pill labels, installment counters, and uppercase eyebrows.

**The Tabular Currency Rule.** Apply `tabular-nums` and `lining-nums` (`'tnum' 1, 'lnum' 1`) on every `.money`, `.tabular`, and currency input so digits never jitter during live edits or scroll alignment.

## Layout

Content sits inside a responsive container capped at `1180px` max width (`--content-max`). Navigation adapts across three layout tiers:

- **Mobile (`< 640px`)**: Fixed bottom tab bar (`4rem` plus safe-area bottom inset) and `6rem` bottom content clearance so scrolling cards never sit under the floating Add button.
- **Tablet (`640px` to `1099px`)**: Left icon-and-pill rail (`80px` width) alongside scrollable content.
- **Desktop (`>= 1100px`)**: Collapsible left sidebar (`260px` width) with nested payday switcher pills and side-by-side multi-column grids (`900px` and `1024px` card breakpoints).

Spacing follows a 4px base grid (`4px`, `8px`, `12px`, `16px`, `20px`, `24px`, `28px`, `32px`, `40px`, `48px`, `64px`).

## Elevation & Depth

Kinsena uses **flat tonal layering with hairline borders** rather than stacked drop shadows. Surface hierarchy comes from stepping between Warm Charcoal (`#12110e`), Charcoal Paper (`#1b1a16`), and Raised Charcoal (`#23221c`) separated by `1px` borders (`#2a2924` and `#3a3831`).

**Shadow Vocabulary:**

- **Floating FAB** (`0 10px 28px rgb(224 196 138 / 0.22), 0 4px 12px rgb(0 0 0 / 0.5)`): Lifts the floating action button off scrollable checklist grids.
- **Sheet Panel** (`0 -16px 48px rgb(0 0 0 / 0.55)`): Grounds bottom sheets and centered modal dialogs above a blurred scrim (`rgb(8 7 5 / 0.66)`).
- **Toast / Float** (`0 12px 32px rgb(0 0 0 / 0.55)`): Separates transient status notifications at the top of the viewport.

**The Flat Card Rule.** Keep resting cards (checklist items, summary cards, statement ledgers, template rows) free of drop shadows; reserve shadows strictly for floating sheets, toasts, and the Add button.

## Shapes

Generous rounded corners soften dark technical surfaces and unify touch controls across mobile and desktop:

- **Small (`10px`)**: Icon badges, destination chips, and compact controls.
- **Medium (`16px`)**: Buttons, inputs, checklist cards, and summary containers.
- **Large (`22px`)**: Hero containers and expanded modal cards.
- **Extra Large (`28px`)**: Bottom sheet top corners and desktop dialog panels.
- **Full Pill (`9999px`)**: Progress tracks, payday pills, and status chips.

## Components

- **Primary Button**: Solid Brass Gold fill with Espresso Ink label, `16px` radius, `52px` minimum height, `0 20px` horizontal padding; scales to `0.97` on `:active` and shows a `2px` Brass Gold `:focus-visible` ring (`2px` offset).
- **Secondary & Danger Buttons**: Raised Charcoal (`#23221c`) with Warm Umber (`#3a3831`) border for secondary actions, or Deep Terracotta (`#5c2a26`) with Muted Coral (`#f0a8a0`) text for destructive confirmation.
- **Text & Currency Inputs**: Sunken Charcoal (`#141310`) fill, `16px` radius, `52px` minimum height, `12px 16px` padding; `:focus` shifts border to Brass Gold with a soft `3px` glow ring (`rgb(224 196 138 / 0.14)`). Currency inputs enforce `tabular-nums`, bold `1.125rem` weight.
- **Checklist Item Card**: Charcoal Paper (`#1b1a16`) surface with `1px` Hairline Umber (`#2a2924`) border, `16px` radius, `16px 18px` padding; supports drag-and-drop reordering via left grip, `28px` touch checkbox (`18px` visual box), destination route pill, and swipe-left delete reveal (`#5c2a26`). Paid and skipped items dim inner content to `0.62` opacity.
- **Bottom / Modal Sheet**: Raised Charcoal (`#23221c`) container (`28px` top radius on mobile bottom sheet, centered dialog at `>= 640px`), backdrop scrim blur (`6px`), touch grab handle (`touch-action: none`).
- **Navigation Rail & Bottom Bar**: Warm Charcoal (`#12110e`) backdrop with Brass Gold active icon/label states and `2px` Brass Gold `:focus-visible` outline.

## Do's and Don'ts

### Do:

- **Do** use CSS tokens from `src/lib/ui/styles/tokens.css` for every color, radius, spacing step, and easing curve.
- **Do** enforce `tabular-nums` and `lining-nums` on every monetary figure and balance input.
- **Do** preserve `2px solid var(--accent)` `:focus-visible` outlines on interactive controls across keyboard navigation.
- **Do** guard flex/grid text containers with `min-width: 0` and ellipsis truncation or `overflow-wrap: anywhere` for long custom names.

### Don't:

- **Don't** add box shadows to resting checklist cards, summary cards, or ledger panels.
- **Don't** hard-code low-opacity white text (`rgb(255 255 255 / 0.4)`) in component CSS; use `var(--text-dim)` or `var(--text-muted)`.
- **Don't** strip `outline: none` on buttons or links without supplying a visible keyboard focus indicator.
- **Don't** disable all transitions via `0.01ms` hacks under `prefers-reduced-motion`; rely on the tokenized `0ms` duration overrides and view-transition disabling in `tokens.css` and `base.css`.
