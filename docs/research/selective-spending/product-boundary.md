# Payday and Spending: product boundary

**Decision study, January 2, 2027.** Product research, not a shipped feature or implementation specification. Track follow-up decisions in [issue #25](https://github.com/raquezha/kinsena/issues/25). See the [previous selective-Spending research](README.md) for historical context.

## Decision in one sentence
Keep Payday as the authoritative planner of allocations and check-offs; retain Spending as an optional record of selected purchases and measurements. **Do not add a card-to-Payday automation or a new account tracker now.** Test whether a deliberately invoked contextual aid solves a real problem before proposing even that change.

## 1. Revisit the premise instead of just designing an integration

The [current README](https://github.com/raquezha/kinsena/blob/84af8aed72e4915b9500f2f8c39124d9b933823b/README.md) already defines a distinct job: route available income on payday, handle recurring obligations, arrange their priority, and mark the work done. It says not to require connection to accounts or categorization of every receipt. It also documents the existing one-way bridges:
- Payday may create an optional Spending budget from leftover money, without creating a financial event. Later Payday changes do not rewrite the budget.
- A checked item may optionally capture or link an existing expense and retain its identity. Ordinary check-offs do not require capture. Disabling Spending hides its UI/actions and disables its API without deleting its records.
- [Prior approved #6](https://github.com/raquezha/kinsena/issues/6) already makes recorded card purchases independent from routing a card's statement. The [historical review](https://github.com/raquezha/kinsena/blob/main/docs/research/selective-spending/README.md) explains why: amounts routed, actual costs, budget participation and balances are different measures.

This means the project does **not** need another integration merely because two modules coexist. It needs to show which user decision is currently difficult. A person can need a plan before spending, or a record of selected spending after the fact, or both. A complete ledger is a third product.

## 2. What similar products actually assume

| Model | Source-backed behavior | Tradeoff for Kinsena |
|---|---|---|
| Payday cash-flow planner | The [CFPB cash-flow toolkit](https://files.consumerfinance.gov/f/documents/cfpb_your-money-your-goals_financial-empowerment_toolkit.pdf#page=99) considers *when* income and obligations arrive, unlike merely looking at monthly totals. | Confirms the distinct timing/planning problem. The toolkit uses income/expense evidence; it does not establish that compulsory ongoing purchase logging is needed for the Kinsena checklist. |
| YNAB, envelope budget + card accounts | [YNAB credit-card guide](https://support.ynab.com/en_us/handling-credit-cards-overview-ry7cNub1s) reserves funded purchase amounts for card payment; [account register guidance](https://support.ynab.com/en_us/getting-started-ynab-basics-and-key-terms-BJCaIHaTZe) expects balances and transactions to reflect accounts. | Useful when completeness and category funding are maintained. Applying automatic reservation to optional entries with unknown coverage changes the contract. |
| Actual Budget, envelope + transfers | [Actual credit cards](https://actualbudget.org/docs/budgeting/credit-cards/) treats card payoffs as account transfers. | Correct semantic distinction, but full account balance maintenance is not necessary to route a user-entered statement amount. |
| Monarch, connected transaction reporting | [Transfers and credit-card payment docs](https://help.monarch.com/hc/en-us/articles/360048393292-Transfers-and-Credit-Card-Payments) exclude settlement from new spending; [budget setup](https://help.monarch.com/hc/en-us/articles/360048883631-Creating-Your-Budget-in-Monarch) prioritizes account connection and accurate categorization. | Strong pattern for complete reporting, not a reason to copy transaction sync, rules, or budgeting breadth. |
| Goodbudget, envelope planning | [Accounts](https://goodbudget.com/help/getting-started-guide/step-2-add-accounts/) ties allocated funds to account totals; [card payments](https://goodbudget.com/help/tackling-debt/credit-card-payments/) distinguishes ordinary payoffs as transfers and debt payments. | Again, its automatic consistency depends on a broader account model. |

These are documented product approaches, not hands-on app usability comparisons or evidence that one is superior for Kinsena.

## 3. Behavioral evidence cuts both ways
- [Lukas & Howard, The Influence of Budgets on Consumer Spending (2022/2023)](https://doi.org/10.1093/jcr/ucac024) used app data, a field experiment and diary study. Budgets were often optimistic yet reduced observed spending over time. This is evidence that making a plan can matter even when adherence is imperfect, not a causal test of Kinsena's two-module design.
- [Huebner, Fleisch & Ilic, credit-card feedback field experiment (2020)](https://doi.org/10.1016/j.chb.2020.106504) reports reduced spending when feedback includes both ordinary and exceptional purchases; ordinary-only feedback did not show the same effect. Their intervention used card transaction data and weekly feedback. A manually selected subset is not equivalent.
- [CFPB consumer research (2017)](https://www.consumerfinance.gov/data-research/research-reports/consumer-insights-managing-spending/) found that tracking and budgeting can feel burdensome and often are not consulted regularly; participants expressed interest in timely feedback. Expressed interest is not observed long-term adoption.

Takeaway: tracking can be valuable, and planning can be valuable without perfect compliance. Neither finding proves that adding an extra mandatory workflow or giving partial data more prominence improves outcomes.

## 4. Information-theoretic counterexample, synthetic tabletop test
The same record, "Card A / Grocery / 1,000", is compatible with several different actual situations:

| World | Other facts absent from optional Spending | Statement due / chosen route |
|---|---|---|
| A | Only purchase, posted in statement | 1,000 / 1,000 |
| B | Another unrecorded 2,500 in same statement | 3,500 / 3,500 |
| C | Purchase after cutoff; no earlier balance | 0 current / 0 |
| D | Prior unpaid balance 4,000, current statement includes tracked 1,000 | 5,000 / could choose 2,000 partial payment |
| E | Same purchase plus 300 statement credit | 700 / 700 |

All have identical observed selected purchase subtotal. There is no correct mapping from subtotal to statement due or desired payment without additional information. Even a displayed subtotal may be misread as a recommendation. The actual payment source is the user or verified statement, not a partial tracker. A recorded period total of zero is *no recorded purchases*, not proof of no purchase or no debt.

Conversely, in a direct-bill scenario there is one known cost associated with a single route item, so the already implemented optional link is appropriate. Don't force the card scenario to behave like the direct-bill scenario.

## 5. Candidate decisions, including doing less
| Option | Benefit | Failure / cost | Verdict |
|---|---|---|---|
| Payday only, turn Spending off | Minimal mental overhead, no tracking dependency | Loses selected purchase/quantity answers when useful | Supported existing mode, not a reason to delete data or remove optional feature |
| Current selective Spending | Clear independent value when people deliberately record, e.g. compare utility usage, fuel quantity, or recurring purchase costs | Optional records may be sparse; a full expense habit is not guaranteed | **Keep**, simplify confusing labels/workflows rather than add integration by default |
| On-demand evidence inside a Payday card item | Might reduce switching to Spending to inspect a known category or card | New matching/identity, partial data ambiguity, user may still need bank statement; not necessarily fewer inputs | Prototype only if actual user tasks demonstrate switching friction |
| Copy a subtotal to route with confirmation | Fewer keystrokes in the exceptional complete-record case | Wrong amount in worlds B–E, possible anchoring, conflicts with user-defined routing | Do not advance until evidence clearly supports a safe constrained use |
| Ledger/account sync and automatic allocation | Could reconcile true balances and automate fully funded card reserves | New product contract, mandatory completeness, imports, currencies, billing cycles, partial payments, refunds, debt, sensitive financial access and maintenance | Not within current product goal |

Do not rename optional Spending to a comprehensive tracker if it cannot answer complete-balance questions. Its value can be selected purchase history or quantity-based insight. Savings routing already exists; a savings balance/goal module would be a different question. Subscriptions can be expected obligations rather than automatically posted expenses, and maintenance dates need not become money records.

## 6. Test the decision, not just code
Run a small, disposable, within-person comparison of current UI vs a read-only on-demand aid (no production change). Use synthetic scenarios A–E, a direct tracked bill, prior-linked expense, untracked direct bill, savings transfer, and Spending off. Randomize order of variants; give participants the actual synthetic statement separately. Instructions must not coach them to copy a subtotal. Test phone and native desktop; account for learning effects. For each task record:
- Correct selected route/payment and reason, ability to explain statement amount vs recorded subtotal, duplicate-expense errors and hidden data assumptions.
- Time to finish, amount re-entry count, navigation switches, correction taps, and whether the person voluntarily uses the optional aid.
- A short workload rating (1–5) plus why. Log a missed or abandoned purchase as a valid input, not a test failure. Keep personal financial data out of recordings.

Predefine a decision gate: the aid must preserve zero financial misclassification, never suggest a wrong actual amount, leave Payday-only completion equally frictionless, and show a repeatable reduction in task time or back-and-forth without worsening comprehension. A small pilot establishes usability evidence, not a statistical population estimate. If no improvement appears, do nothing. If a benefit appears, propose the narrowest UX change as its own issue and test backend/client invariants separately. The above scenarios are analytical examples, **not** runtime tests or user-study results.

## 7. Final recommendation and guardrails
Protect this product sentence: **Route your payday, without keeping a ledger.** (Working positioning, not an approved tagline.) Retain current optional Spending for purposeful records, not to prove a complete financial picture. No automatic rewriting of Payday, no hidden matching assumptions, no mandatory expense capture, no balance inference from a selected subtotal, no double counting of card settlements, and no automatic new maintenance/subscriptions/savings modules.

**Current decision status:** repo and competitor docs plus behavioral research support the standalone boundary; the need for any new aid remains unproven. Keep #25 open for a workflow validation/owner decision rather than treating this as implementation authorization. Do not change existing product behavior or close unrelated bugs/research issues.

## Payment-method autocomplete concept

A distinct, concrete usability problem is repeatedly typing the same optional payment-method label when recording a purchase.

- **Payday destination:** the recipient of the routed money (a bank/account, biller, person or other destination).
- **Spending payment method:** how a purchase was funded (cash, a card, a wallet, etc.). The two can have similar labels without being the same concept. A recorded method does not establish an account balance, a statement, or an amount due.

The product-owner preference is to investigate suggestions for previously used payment methods while retaining custom entry. Current [Web input](https://github.com/raquezha/kinsena/blob/84af8aed72e4915b9500f2f8c39124d9b933823b/web/src/app/(app)/spending/page.tsx#L825-L827) is free text. The [review domain](https://github.com/raquezha/kinsena/blob/84af8aed72e4915b9500f2f8c39124d9b933823b/backend/src/domain/spending.rs#L319-L332) already derives payment-method values; verify the scope and suitability for suggestions before adding another endpoint.

Compare recent-value autocomplete and a separately managed method list. Prefer the smallest solution that reduces typing, preserves blank/custom values and historical labels, deduplicates suggestions predictably, and works across touch, keyboard, Web and Rune. Never automatically turn all Payday destinations into payment methods, create financial-account records, or change any routed amount. Any rename or merge is an explicit separate operation. The concept requires a separate implementation decision.

See [the clarification](https://github.com/raquezha/kinsena/issues/25#issuecomment-8305798794). No runtime tests or product changes were performed for this decision study.
