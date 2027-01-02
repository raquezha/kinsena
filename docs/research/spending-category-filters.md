# Spending Review category filters

Research for [#22](https://github.com/raquezha/kinsena/issues/22), based on `main` at `170bba7bfd88288dee963836d05f9a6da010c80d`. Research only; no implementation, user testing, or financial data was used. The sketches and scale comparisons below are hypotheses, not observed user behavior.

## Recommendation

Replace the unbounded category strip with a persistent **Category: All categories** / **Category: Electricity** single-select control. Open a searchable list, with All categories always available, a stable alphabetical complete list and an explicit selected mark. Selection applies immediately and closes the picker. Keep date presets and custom dates independently visible and unchanged. On Web, use the existing responsive sheet (phone bottom drawer, tablet dialog, desktop side panel); use an equivalent searchable panel in Rune. A compact anchored picker on desktop is a plausible alternative, but a consistent sheet is the lower-risk first prototype because the project already has a responsive pattern. Retain direct category-row drill-down and ensure it synchronizes the same selection.

Do not start with frequent/recent ranking: current review data has no category selection history, and a period's spending totals are not frequency of selection. Add at most a small, clearly labeled Recent section later if testing shows a benefit; keep All and the full alphabetical list reachable, deduplicate entries, define retention and device/account scope, and do not silently collect or sync behavior. Five categories remain just one extra action away, while 100 can be searched without traversing a long strip. This is a testable prediction, not measured superiority.

### Concept sketch (not a screenshot or tested interface)

```text
Spending review                         Jan 1 – Jan 31
[Today] [This week] [This month] [Custom]
Category: [Electricity ▾]  [Clear category]
No recorded expenses match Electricity in this period.
[All categories]   [Change dates]

Choose category                         [×]
[Search categories                    ]
( ) All categories
( ) Dining
(•) Electricity
( ) Transport
```

The empty-state actions clear only category or open date controls respectively; neither silently changes the other. `All categories` is a choice, not a category called “All”. If the chosen category disappears from a refreshed universe, keep its label and selection until explicitly cleared or changed; explain that it is no longer available. Search text is temporary and never becomes a selected category without an explicit choice. No matching search results means “No categories match your search”, distinct from no matching transactions. Avoid a zero badge unless a correctly scoped count exists; otherwise global categories remain selectable and a clear result empty state explains the date/currency context. A category absent in the period may still have records in another period or currency.

## Source audit: observed code

- Web [`page.tsx`](../../web/src/app/(app)/spending/page.tsx) lines 113–122 stores category, date preset, start/end and currency separately; lines 224–250 sends them as query parameters and guards stale responses. Lines 908–963 render independent date and category button groups with `aria-pressed`, `overflow-x-auto` and one chip per available category. The active chip can be offscreen; no searchable category selector is present. The generic empty message is at 1197. The period category rows at 1159–1190 select a category and open the category review sheet, a flow to preserve.
- Rune [`spending.rs`](../../desktop-rune/src/views/spending.rs) lines 606–750 similarly stores presets and category separately and builds a focusable `row()` for every available category, with no explicit horizontal scrolling wrapper in that code. Date preset changes fetch without clearing category; custom fields have Apply. The generic empty message is at 1039. A category row selects and fetches at 997–1020. Actual clipping, keyboard navigation and screen-reader behavior at large counts were not run or verified. Request IDs reject stale responses in [`spending_actions.rs`](../../desktop-rune/src/features/spending_actions.rs) lines 12–25.
- [`backend/src/domain/spending.rs`](../../backend/src/domain/spending.rs) lines 314–330 collects categories from all EXPENSE/REFUND records before currency, date, payment method or category scope. It normalizes blank labels and uses ASCII-case-insensitive keys; category filtering is also ASCII-case-insensitive (lines 492–495). Period summaries use currency/date/payment method first (377–405), and are independent of selected category; the response returns both `available_categories` and `categories` (689–697). Therefore the global picker can include categories with no records in the current period or currency; do not claim that an absent summary means a globally empty category. The service loads transactions before computing the review ([`services/spending.rs`](../../backend/src/services/spending.rs)); a client-side search over 100 labels adds no endpoint, but payload/query scale and larger histories are unbenchmarked. Preserve the existing server's normalization and accounting; do not infer that monetary totals of zero mean zero records (refunds can offset expenses).
- [`ResponsiveSheet`](../../web/src/components/responsive-sheet.tsx) uses mobile drawer below 768px, tablet dialog at 768–1099px and desktop panel at 1100px and above, with focus restoration logic. Prior [batch 5 audit](../architecture/batch-5-usability-audit.md) documented focus returning to BODY in an earlier build; current code has restoration logic, but this research did not retest it. Existing [product decisions](selective-spending/README.md) favor mobile bottom sheet, tablet dialog and desktop Web/Rune side panel. Platform parity is a repository rule; Rune implementation feasibility and equivalent accessibility require validation.

## Options and scale assessment

These are qualitative predictions for synthetic sets named Category 001–100, supplemented by recognizable names such as Electricity, Dining and Transport. No timings, screenshots or user observations are claimed. Assess at Web phone 390×844, tablet 820×1024 and desktop 1440×1000, and Rune at 900×640 and 1280×800; phone/tablet are Web scenarios, not a claim that Rune supports those devices.

| Option | 5 categories | 25 categories | 100 categories | Tradeoff |
| --- | --- | --- | --- | --- |
| Current chips | Direct, visible if they fit | Horizontal scanning and hidden selection likely | Long traversal and many focus stops | Lowest friction for few; unbounded layout and discoverability costs, especially Rune. |
| Searchable single-select | Extra open step | Search or browse shortens finding a known label | Search remains practical; bounded viewport | Consistent control, but typing and accessible focus management cost; may be slower for small sets. |
| Dedicated searchable filter sheet with optional recent/frequent | Extra step and more chrome | Room for browsing and explanation | Bounded, searchable list | Existing responsive pattern; modal interrupts review and has focus/keyboard/IME risks. A larger multi-filter sheet is unnecessary for one filter. |

Use the searchable sheet as the first concept, not chips plus a hidden adaptive threshold: changing controls at 5/25/100 would make behavior unpredictable. An optional few shortcuts outside the picker can be evaluated later, provided the selected value and full list remain visible. Frequent-by-record-count can reflect imported or repeated transactions rather than user intent; recency based on selection needs its own state and privacy decision. Do not rank by amount or present unavailable counts as fact.

## Interaction and failure cases

- Preserve selected category across Today, week, month and custom changes, including a cross-year week with December data and a January day/month with none. Preserve the date when selecting or clearing category; keep current currency untouched. Category and date state remain visible while results load or fail. Do not show stale results as current; guard overlapping responses, retries and edits. Invalid/reversed custom ranges need a clear validation path, not an implicit category reset.
- Keep All categories reachable when search has no matches; clear search on reopening or explicitly document persistence. Test long names, duplicate/case variants, non-ASCII input, IME composition, empty data and deleted/renamed source labels. Respect existing backend matching rather than promising Unicode folding it does not implement. Indicate selected value without relying on color, including at zoom and large text.
- Web: use an accessible named dialog plus a search field and single-choice list, or an APG-compliant combobox if that pattern is chosen. Tab, arrows where appropriate, Enter, Escape, focus containment and return to the invoking control must be tested; do not trap keyboard focus in a list. Rune needs equivalent keyboard and assistive-technology checks rather than assuming Web semantics transfer. Search filtering should not move the selected value or focus unexpectedly.
- Counts, if later added, must define scope (entry-date range, currency, payment method, expense/refund record count) and be computed for every global option under the same semantics, without changing financial aggregation. A null/unavailable count is not zero. Changing the API, server-side search, virtualization and persistence are implementation decisions, not required for this research.

## External references and limits

- [YNAB Spending Breakdown](https://support.ynab.com/en_us/spending-breakdown-H1H7YxmD0) documents searching its full category list and that select/deselect all while searching affects matching results. This is a different, multi-select product and does not establish that Kinsena should adopt multi-select or that either design has measured performance benefits.
- [YNAB mobile release notes](https://www.ynab.com/whats-new/check-your-income-vs-spending-on-mobile) describe Android category search, suggestions and combinable filters. This is documented competitor behavior, not a hands-on comparison or evidence of Kinsena user preference.
- [W3C APG combobox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) describes keyboard and semantic expectations for a combobox, including Escape and selection. A sheet with a separate search field and radio list must instead use appropriate dialog and radio/list patterns; do not apply combobox roles mechanically.
- Issue #22 links Material chips and Monarch's editing article. The Material page required JavaScript in the research reader; the linked Monarch article describes editing transactions and does not substantiate category filter behavior. Neither is used as evidence of a tested comparison.

## Lean validation and decisions

1. Prepare disposable synthetic fixtures at 5, 25 and 100 categories, with long/similar names, case variants, refunds offsetting expenses, multiple currencies and the December/January week boundary. No personal data. Compare current chips with this concept in a low-fidelity prototype first; clearly label it as a prototype.
2. With a small set of participants, counterbalance tasks: find a named category, return to All, change date with a selected category, explain and recover from an empty result, and search a nonexistent label. Record completion, time, wrong selections, recovery and comments by device/count; do not claim statistical significance. Include keyboard-only and screen-reader sessions, touch and large text. Establish a baseline and treat any failure to retain/identify the selection as a blocker regardless of speed.
3. Before implementation, verify live Web and Rune layouts and request races with synthetic data, focus restoration, touch targets, scrolling, empty/error/loading states and rapid date/category changes. Check that direct category-row drill-down still works. Use the existing test harnesses and backend invariants with disposable databases; do not change calculation logic.
4. Owners decide whether global categories across currencies are understandable, whether the sheet should apply immediately or use explicit Apply/Cancel, whether All stays visible during search, whether recent selections merit storage and where, and whether a compact desktop popover is preferable. This recommendation proposes immediate apply and persistent All; validate before approval. No implementation issue should be opened until the solution is approved.
