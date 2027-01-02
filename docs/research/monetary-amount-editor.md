# Monetary amount editor: research for #24

Research only; reviewed main at `170bba7bfd88288dee963836d05f9a6da010c80d`. No implementation or user study is claimed. The examples below are synthetic. Scope is money entry, not a screen redesign.

## Recommendation

Prototype a reusable **amount-editing interaction**, with field-specific adapters, and compare it to today's native text input before deciding to ship. On phones use a contained, explicitly confirmed keypad in the existing sheet; on tablets use a compact keypad alongside the amount where space permits. On desktop Web and Rune retain direct physical-keyboard editing and offer a mouse-operable keypad on demand. Do not force a modal or mouse clicks for every desktop field. Preserve each outer form's existing Save action: keypad Done updates only its draft, not a transaction or server. A separate Cancel restores the value on opening. This is a hypothesis, not evidence of superiority. If the prototype does not improve touch correction without slowing batch entry or introducing errors, retain native input.

Use ordinary decimal entry (typing `12.34` means twelve and 34/100), not a hidden cents-shift model. Retain `+` expressions on existing Payday routes that accept them; show expression and exact preview, preserve the original expression on an unchanged edit, and do not silently reduce it to its sum. No general subtract/multiply/divide/percent in the first candidate: they add rounding and negative-value policy questions without demonstrated need. `+` must be reachable on touch for expression-capable fields and physical keyboards. Keep other fields' existing contracts rather than presenting operators they cannot accept.

## Observed inventory

Paths below refer to the reviewed revision. A surface listed on one client should not be inferred to exist on the other; parity gaps are candidates for investigation, not permission to add features here.

| Flow | Web observed | Rune observed |
| --- | --- | --- |
| Payday planning | Custom decision amount; add/edit full amount and minimum; optional expected cycle/other amount in [`page.tsx`](../../web/src/app/(app)/page.tsx) | Add item and edit full planned amount in [`views/payday.rs`](../../desktop-rune/src/views/payday.rs); plan parser distinguishes blank and zero |
| Money in / payslips | Add/edit income amount; import net amount and line amounts; breakdown line amounts in [`page.tsx`](../../web/src/app/(app)/page.tsx), [`import-payslips-sheet.tsx`](../../web/src/components/import-payslips-sheet.tsx), [`payslip-breakdown-sheet.tsx`](../../web/src/components/payslip-breakdown-sheet.tsx) | Income amount in Payday view; do not assume Web import/breakdown parity |
| Payday payment / budget | Actual payment and spending budget in Payday sheet | Actual payment in Payday view; budget amount in Spending view |
| Spending | Budget create/edit; expense/refund/income/transfer entry amount and edit, including draft review and phrase-based batch entry in [`spending/page.tsx`](../../web/src/app/(app)/spending/page.tsx) | Budget and expense entry/edit in [`views/spending.rs`](../../desktop-rune/src/views/spending.rs) and [`spending_actions.rs`](../../desktop-rune/src/features/spending_actions.rs) |
| Defaults | Default/monthly amount, minimum and balance snapshot in [`defaults/page.tsx`](../../web/src/app/(app)/defaults/page.tsx) | Default amount entry in [`views/defaults.rs`](../../desktop-rune/src/views/defaults.rs); displayed balance is not an editor |
| Accounts / transfers | Transfer amount and account opening balance in [`settings/page.tsx`](../../web/src/app/(app)/settings/page.tsx) | Transfer amount in [`views/settings.rs`](../../desktop-rune/src/views/settings.rs); account opening balance is displayed, not an observed edit control |

The Web uses text controls with `inputMode="decimal"`, including [`ScalingMoneyInput`](../../web/src/components/scaling-money-input.tsx), rather than a universal number widget. Rune uses `TextEdit` and text inputs. Names, notes, merchant, payment method, dates, installment counts and measured quantities/units are not money inputs; in particular [`measurement-fields.tsx`](../../web/src/components/measurement-fields.tsx) also uses decimal input but must remain quantity entry. Phrase entry is ordinary text containing multiple drafts, not one amount field. Keep rapid multi-line payslip and Spending batch workflows intact.

## Contracts and hazards observed in source

- [`backend/src/domain/mod.rs`](../../backend/src/domain/mod.rs) parses nonnegative `+` terms with grouped commas, up to 256 characters. It sums at decimal precision and rounds the total half-up to cents, with a limit of 9,999,999,999 cents. For example `0.005 + 0.005` becomes one cent; rounding each term separately would be wrong. Route-item full expressions are persisted by [`route_items.rs`](../../backend/src/services/route_items.rs). Blank `parse_amount` yields zero with an empty expression; `parse_optional_amount` yields `None`, whereas explicit zero is `Some(0)`. Individual services impose further rules.
- [`web/src/lib/spending.ts`](../../web/src/lib/spending.ts) accepts ungrouped digits with at most two decimal places and a maximum of 1,000,000,000,000 cents; calling forms add their own positivity rules. [`money.rs`](../../backend/src/domain/money.rs) documents the distinct backend transaction/budget limit. Do not treat these limits as interchangeable.
- Rune [`api.rs`](../../desktop-rune/src/api.rs) has a positive `parse_cents` and a nonnegative optional `parse_plan_cents`; it accepts properly grouped commas and leading currency symbols but rejects more than two decimal places. Rune's plan parser does not implement the backend's addition-expression grammar. This is a current client difference; preserve existing accepted data and investigate parity explicitly rather than assuming shared behavior.
- Currency accompanies the record; never infer it from a symbol or current settings when editing an older record. PHP and USD are supported in existing flows. An editor should carry the actual record currency and field limits through its adapter; neither conversion nor new currency precision is implied.
- Blank, zero, and unchanged are three states. For optional planned values blank can mean unknown, not zero; positive-only transactions cannot accept zero. A prefilled value must not be cleared merely by opening. The server remains authoritative; on error or stale revision preserve the draft and allow review, never silently retry a financial mutation with a newer revision. Existing product rules in [`product-rules.md`](../agents/product-rules.md) distinguish actual payment, planned amount and spending participation.

## Candidate interactions and failure modes

| Candidate | Benefit | Risk / decision |
| --- | --- | --- |
| Existing native decimal text input | Familiar selection, paste, assistive and physical keyboards; fast many-field entry | Keyboard layout varies, may hide `+`, obscure context or make correction awkward. Baseline, not assumed failure. |
| Dedicated touch keypad with draft and Done/Cancel | Stable controls, clear correction, explicit expression affordance; amount stays visible | Can obscure parent sheet, duplicate OS keyboard, add a confirmation per field and slow batches. Test touch and external keyboards; provide native accessible editing fallback if needed. |
| Desktop visible mouse keypad plus keyboard | Discoverable alternative for mouse users | Consumes space and tab stops; never block normal typing. |
| Desktop optional keypad, direct text default | Retains fast typing, paste, selection and batch navigation | Discovery and consistent focus need testing; preferred desktop prototype. |

Synthetic phone sketch (not a production layout):

```text
Edit amount · PHP                 Cancel
Amount                 120.50 + 4.25
Preview                     124.75
[ 7 ] [ 8 ] [ 9 ] [ + ]
[ 4 ] [ 5 ] [ 6 ] [ ⌫ ]
[ 1 ] [ 2 ] [ 3 ] [ Clear ]
[ 0 ] [ . ]          [ Done ]
```

`+` and preview appear only for fields whose contract supports expressions. Tablet can place this grid beside the labelled value; desktop begins with a standard editable field and optional grid. This is a wireframe, not proof of fit or accessibility.

Open copies the raw value, including blank and expression, to an isolated draft. Support insertion at cursor/selection, backspace, explicit Clear to empty (not zero), and undo through standard editing where available. Done validates with the relevant field policy and updates the parent draft only; Cancel, Escape or an explicit dismissal restores the opening value. Decide and test backdrop/system-back behavior; it must not silently commit. Parent Save remains the only mutation. Never discard an invalid paste: retain it with a readable error, without guessing decimal/group separators or truncating precision. A pasted `1,234.56` may be valid on one route and invalid on another today; expose the actual policy. Do not reinterpret `1,23` as a different amount. Preserve original text until an explicit edit; do not auto-round or drop operators. Test maximum, overflow and incomplete `12.`, `1+`, and empty drafts. Amount validation is not an excuse to alter existing server contracts.

Label each input with purpose and currency; give digit, decimal, delete, clear, add, Done and Cancel accessible names, visible focus, logical reading order and actionable errors. Announce expression result without excessive per-key speech. Test VoiceOver/TalkBack and Rune accessibility support, keyboard-only navigation, selection/paste, external keyboards, zoom/large text, light/dark themes, narrow landscape, scroll and keyboard/safe-area overlap. Restore focus to the originating field. Aim for 44 CSS-pixel touch targets where feasible; WCAG 2.2 minimum is 24 CSS pixels subject to exceptions, and 44 is enhanced, not the minimum. Avoid nesting inaccessible dialogs or trapping focus. Keep batch row navigation and an efficient next-field path; never commit multiple entries merely by leaving a field.

## External evidence

- [Apple's virtual keyboard guidance](https://developer.apple.com/design/human-interface-guidelines/virtual-keyboards) recommends a keyboard suited to content and permits app-specific custom input views; it does not establish that a custom keypad is faster here. [Apple text-field guidance](https://developer.apple.com/design/human-interface-guidelines/text-fields) supports persistent labels and context-appropriate validation.
- [HTML inputmode](https://html.spec.whatwg.org/multipage/interaction.html#attr-inputmode) is a virtual-keyboard hint; `decimal` requests fractional numeric input, not validation or a guaranteed key layout. [WCAG 2.2](https://www.w3.org/TR/WCAG22/) covers keyboard operation, focus and target sizes.
- [YNAB's documentation](https://support.ynab.com/en_us/using-the-calculator-an-overview-Sy52riYRc) describes a mobile number pad with arithmetic and explicit completion, and keyboard operators on Web. [Its transaction guide](https://support.ynab.com/en_us/how-to-add-transactions-in-ynab-HyDwA_byi) distinguishes Done for amount entry from Save for the transaction. [Actual Budget's tips](https://actualbudget.org/docs/getting-started/tips-tricks/) describe math in transaction amounts and continuing entry after submission. These are documented product behaviors, not independently observed tests or proof Kinsena needs the same operators.

## Lean validation and decisions

Make a non-production, synthetic prototype of native baseline and candidate with identical tasks. Recruit a small mix of touch and keyboard users, including assistive-technology users where possible; compare phone, tablet, desktop Web and Rune, with external keyboard and mouse. Have each person enter `120.50`, correct a middle digit, paste a grouped amount, cancel a prefilled value, distinguish blank from zero, edit a Payday `12.50 + 3.25`, and enter several Spending/payslip lines. Include an invalid input, maximum boundary, and a stale-save scenario. Record completion and incorrect committed values, cancellation/data loss, correction steps, time, focus/announcement failures, and preference; observe without coaching. Use only synthetic values. This is a pilot, not a statistically representative estimate.

Hard gates: no changed value after cancel or opening unchanged; no incorrect cents, currency, expression loss or accidental server commit; no inaccessible essential action; no loss of batch flow. Compare task times and corrections against baseline; advance only with a repeatable touch benefit and no material desktop/batch regression. Verify parser boundaries and API payloads with focused automated tests in a separately approved implementation task. The current research did not run a device study, prototype, or live accessibility audit.

Open decisions: whether keypad should be default or opt-in on touch; insertion vs replacement selection on first focus; how locale decimal separators map without ambiguous grouping; exact system-back/backdrop behavior; whether and how to expose existing addition in Rune without losing expression text; accessibility feasibility in Rune; which optional fields allow explicit zero; and whether future currencies require a precision contract beyond two decimals. Resolve with product owners and evidence before implementation. Do not merge or close #24 as part of this research.
