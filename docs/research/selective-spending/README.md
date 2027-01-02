# Kinsena: Independent product model review

**Follow-up, January 2, 2027:** [Payday and Spending product boundary](product-boundary.md): current decision study on standalone Payday, selective Spending, credit-card settlement, and payment-method autocomplete. This follow-up does not supersede approved lifecycle behavior or authorize implementation.

**Historical research, December 30, 2026.** Audited revision: [`73ba65b00d6b8e87bd7e001feabb4169492dd444`](https://github.com/raquezha/kinsena/commit/73ba65b00d6b8e87bd7e001feabb4169492dd444). The original independent review is reproduced below with durable repository links replacing conversation-specific links. The evidence captures the historical audit, not a fresh build or current main. Main had advanced to `1074ede71a24948334bf44bbe786998350f2020e` at documentation time. Reproduce each finding on current main before modifying code. Phase issues track execution; this document is the research reference. All examples and images use illustrative or demo data. The UI concepts are proposals, not approved production designs.

[Reproduction instructions](evidence/REPRODUCE.md) | [Evidence manifest](evidence/SHA256SUMS.txt) | [Concept image manifest](images/SHA256SUMS.txt) | [Existing Rune demo screenshot](evidence/Rune-spending-existing.png)

**My verdict: the previous research was directionally correct, but it underestimated problems in the existing Spending implementation and overestimated the need for new features.**

Kinsena doesn't need a Bills module, a Consumption module, or a credit card management system. It already has much of the underlying infrastructure needed for selective tracking.

The more urgent problem is that the existing implementation sometimes confuses **routing money with spending money**.

## 1. Repository and verification

I checked [raquezha/kinsena](https://github.com/raquezha/kinsena) against the commit used in my previous research.

|  | Result |
|--------|--------|
| Previous research | `73ba65b` |
| GitHub main at the time of audit | `73ba65b` |
| New commits since research | 0 |
| GitHub comparison at audit time | [Identical (archived comparison)](evidence/github-compare.json) |

Direct Git fetching failed because of a certificate trust problem. However, I recovered the latest source using the existing local repository, GitHub's commit comparison, and the five changed files from the known ancestor. I verified all five file hashes against GitHub.

### Tests performed

| Verification | Result |
|--------|--------|
| Web unit tests against reconstructed audited source | **208/208 passed** |
| Web production build and TypeScript | **Passed** |
| Backend transaction tests (cached binary) | **11/11 passed** |
| Backend Spending tests (cached binary) | **3/3 passed** |
| Backend payday lifecycle tests (cached binary) | **9/9 passed** |
| Rune tests (older cached binary) | **31/31 passed** |
| Independent API reproduction fixture (cached server) | **All assertions passed** |
| Legacy migration reproduction (cached server) | **Passed** |
| Rune headless rendering (older cached executable) | Rendered successfully |
| Browser interaction tests | Blocked by missing Chromium executable |

**Important limitation:** The Rust tests and API fixtures used preserved executable binaries because Cargo and Rust were unavailable in this environment. I compared the relevant backend source against the newer revision, but I cannot claim a fresh Rust build. Rune also used an older cached executable.

The evidence package contains the scripts, logs, repository comparison, reproduction instructions, and actual Rune rendering.

[Evidence and reproduction instructions](evidence/REPRODUCE.md) (all 15 extracted files preserved; original archive SHA-256 recorded in the evidence manifest).

### Reproduction from the archived files

The original reproduction notes, fixtures, logs, and screenshot are preserved byte-for-byte. Run the historical fixtures only against a freshly compiled disposable server/database; never point them at a deployed server or real financial data. The historical assertions intentionally reproduce defects, so a passing historical fixture does not prove correctness. Add new regression tests that assert the desired behavior after confirming the issue.

From a separate disposable checkout of the audited revision (or current main for Phase 1), with Rust, Node, and Python installed, set `EVIDENCE_DIR` to the absolute path to this research's `evidence/` directory in the documentation checkout. Record the checkout's exact commit and tool versions. Do not use the documentation branch's current runtime as a substitute for building the target revision.

```sh
# Run from the root of the disposable source checkout.
export EVIDENCE_DIR=/absolute/path/to/docs/research/selective-spending/evidence
git rev-parse HEAD
rustc --version
node --version
CARGO_TARGET_DIR="$PWD/backend/target" cargo build --manifest-path backend/Cargo.toml
CARGO_TARGET_DIR="$PWD/backend/target" cargo test --manifest-path backend/Cargo.toml --test transactions_v2 --test spending --test payday_lifecycle_regressions
python3 "$EVIDENCE_DIR/api-fixture.py" "$PWD/backend/target/debug/kinsena-server"
python3 "$EVIDENCE_DIR/migration-fixture.py" "$PWD/backend/target/debug/kinsena-server"
npm ci
npm --prefix web ci
npm --prefix web run test:unit
npm --prefix web run build:export
CARGO_TARGET_DIR="$PWD/desktop-rune/target" cargo test --manifest-path desktop-rune/Cargo.toml
CARGO_TARGET_DIR="$PWD/desktop-rune/target" cargo build --manifest-path desktop-rune/Cargo.toml --features tooling
"$PWD/desktop-rune/target/debug/kinsena-rune" --scene spending --snap /tmp/rune-spending.png --size 1280x800 --scale 1 --theme dark --settle
```

For the browser fixture, install the pinned Playwright dependencies and a supported Chromium (for example, `npx playwright install chromium`). Copy `$EVIDENCE_DIR/browser-fixture.mjs` to `browser-fixture.local.mjs` at the disposable checkout root. In the copy only, change the absolute Playwright import to `import { chromium } from 'playwright';` and remove the hard-coded `executablePath` to use the installed Playwright Chromium, or set it to the actual local Chromium path. Create a temporary output directory, ensure fixture ports 4519–4521 are free, and run:

```sh
mkdir -p /tmp/kinsena-browser-audit-output
node browser-fixture.local.mjs "$PWD/backend/target/debug/kinsena-server" "$PWD/web/out" /tmp/kinsena-browser-audit-output
```

If the historical fixture fails because newer code has fixed the defect or the UI has changed, document that difference and verify it with a current regression test. The reproduction commands above are adapted instructions, not newly executed results.

### Independent documentation review (December 30, 2026)

The original researcher independently recovered the ZIP and compared all 15 evidence files and both additional concept images byte-for-byte with the archived GitHub files. The Rune demo screenshot is part of the 15-file archive, so there are 17 unique original artifacts. All 19 initial PR files matched their GitHub blob hashes; no production files changed. The review compared the audited revision with main at review time, [`af680e760103c8b4db9ed4fd5e0a430f79cade56`](https://github.com/raquezha/kinsena/compare/73ba65b00d6b8e87bd7e001feabb4169492dd444...af680e760103c8b4db9ed4fd5e0a430f79cade56). These results are not fresh runtime verification. Its verdict was approve with corrections.

Implementation is tracked in [milestone 1](https://github.com/raquezha/kinsena/milestone/1): [#5](https://github.com/raquezha/kinsena/issues/5) correctness, [#6](https://github.com/raquezha/kinsena/issues/6) optional capture, [#7](https://github.com/raquezha/kinsena/issues/7) optional details, [#8](https://github.com/raquezha/kinsena/issues/8) review. Review actual results at the end of each phase before proceeding to the next; later phases may shrink or be deferred. No implementation, merge, release, or deployment is authorized by the research itself. At the time of the independent review, the linked-expense undo decision was open. The product-owner decision below supersedes that open item. Effective unit-cost analytics are deferred, not a Phase 4 requirement.

### Product decision: Payday lifecycle and linked expenses (December 30, 2026)

**Approved by the product owner.** Closing a Payday means routing is finished for now; reopening restores editability so omitted items can be added or corrected. Neither action reverses a financial event. Reopening is a regular workflow, not an exceptional case.

| Action | Approved behavior |
|---|---|
| Close Payday | Mark the routing session complete. |
| Reopen Payday | Restore editability; preserve all existing checked items, payments and expense records. |
| Close again | Finalize the updated session without duplicating payments or spending. |
| Reorder items | Preserve checked state, expenses and financial meaning; no financial side effects. |
| Uncheck without a linked expense | Immediate action without confirmation. |
| Uncheck with a linked expense | Offer **Uncheck only (keep expense)**, **Uncheck and remove expense**, or Cancel. |
| Correct an actual expense | Edit the existing Spending record, not the Payday checklist. |

The keep option is the safe default: correcting a checklist must not delete a real purchase or its optional details. The remove option is an explicit correction of an expense recorded by mistake, not a refund or reversal of an actual transfer. Cancel leaves both records unchanged. The choice appears only when a linked expense exists, even if Spending is hidden or disabled; ordinary check-offs and reopen/reorder actions remain frictionless. Follow the existing responsive interaction patterns (mobile bottom sheet, tablet dialog, desktop web/Rune side panel) rather than introducing a new interaction system.

For Phase 1, verify repeated close/reopen/add/reorder/reclose cycles with disposable fixtures and fresh builds. No duplicated expense or transfer, reset checked item, erased payment method or consumption detail (where present), stale payment recap, repeat-payment conflict, or balance change caused merely by lifecycle status. Separately test both uncheck choices, cancellation, rechecking after keeping an expense, Spending enabled/disabled, and preservation of independent/ambiguous historical financial records. A retained expense must not incorrectly mark the item paid or trigger another expense when checked again.

This is a product behavior decision, not a database design or authorization to implement or deploy. The historical research below remains unchanged in substance; its original open question in section 9 is resolved by this later decision. See [Phase 1, issue #5](https://github.com/raquezha/kinsena/issues/5) and the downstream [Phase 2, issue #6](https://github.com/raquezha/kinsena/issues/6).



---

## 2. What I found wrong

### P0 — Routing money is incorrectly classified as spending

**Reproduced through the running backend.**

I created a disposable payday containing these items:

| Payday item | Planned | Recorded actual | Transaction type generated |
|--------|--------|--------|--------|
| Electricity | ₱2,500 | ₱2,450 | EXPENSE |
| Savings | ₱5,000 | ₱5,000 | EXPENSE |
| Credit card payment | ₱10,000 | ₱10,000 | EXPENSE |

The electricity expense is reasonable. The other two classifications are not.

More concerning: I initialized a Savings destination with ₱10,000, then recorded the ₱5,000 routing payment. Kinsena calculated the destination's balance as **₱5,000**, effectively subtracting money that was supposed to be transferred into savings.

### Why?

The bill-payment service unconditionally creates an `EXPENSE` transaction. It also falls back to the route item's destination, while the balance calculation treats an expense's destination as the account money came from.

Those are fundamentally different meanings.

**Source:** [Transaction creation, lines 435–459](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/services/transactions.rs#L435-L459) and [destination balance calculation, lines 1235–1276](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/services/mod.rs#L1235-L1276).

**Recommendation:** Stop treating every completed routing item as an expense. Checking off an item should require no transaction classification whatsoever.

---

### P0 — Disabling Spending can leave behind inconsistent payment records

**Reproduced through the running backend.**

I performed this sequence:

1. Recorded an electricity payment against a Payday item.
2. Disabled Spending.
3. Unchecked the Payday item.
4. Enabled Spending again.

The result:

| State | Result |
|--------|--------|
| Payday item | Unchecked |
| Linked expense | Still active |
| Payment recap | Still includes the expense |
| Attempt to record the payment again | HTTP 409 conflict |

The issue is that both platforms change their undo behavior depending on whether Spending is enabled.

The ordinary checklist endpoint updates routing status without removing linked transactions. The dedicated payment undo endpoint updates both.

**Source:** [Checklist update](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/services/mod.rs#L859-L900), [payment undo](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/services/transactions.rs#L497-L546), [Rune implementation](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/desktop-rune/src/main.rs#L1102-L1177).

**Recommendation:** Hiding a feature must not silently change the meaning of a financial operation.

---

### P1 — Payment method persistence is broken

The previous research identified this as a suspected issue. I can now substantiate it through the API, schema, migration fixture, and client source.

| Layer | Behavior |
|--------|--------|
| Web form | Accepts payment method |
| Web request mapper | Omits payment method |
| Backend transaction input | Has no payment method field |
| Current database schema | Has no payment method column |
| Reload mapper | Explicitly returns an empty payment method |
| Rune | Does not provide equivalent capture functionality |

There is an additional migration problem.

The older `spending_entries` table actually **had** a `payment_method` column. Migration `0012_transactions_v2` didn't copy it into the replacement transaction model.

I reproduced this with a legacy electricity expense containing `BPI Credit` as its payment method. The migrated transaction retained its amount, category, note and legacy ID, but not its payment method.

Fortunately, the original legacy row still existed in my fixture, so recovery is possible where those historical rows remain.

**Source:** [Web transaction mapper](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/web/src/app/(app)/spending/page.tsx#L39-L45) and [migration 0012](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/db/migrations.rs#L594-L717).

I couldn't reproduce the complete browser save-and-reload interaction because Chromium was unavailable. The API and data-model evidence is nevertheless decisive.

---

### P1 — Spending budgets are not truly optional per expense

The previous recommendation called Spending budgets optional. That is only partly correct.

If a budget exists for the expense's date, the backend automatically assigns the expense to it, even when the request explicitly sends `budgetId: null`.

My fixture produced these results:

| Scenario | Actual behavior |
|--------|--------|
| Record electricity charged to credit card | Automatically consumes daily budget |
| Explicitly send no budget | Still assigned to daily budget |
| Record a directly funded Payday bill | Excluded from daily budget |
| Record a refund for that bill separately | Refund increases daily budget availability |
| Move an expense's date outside its existing budget | Can remain attached to the old budget |

This makes selective tracking problematic.

You might want to track ₱2,500 of electricity consumption without reducing the ₱5,000 you allocated for daily food and transport. Currently, the backend cannot express that distinction reliably.

**Source:** [Budget resolution](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/services/transactions.rs#L171-L190) and [budget calculation](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/api/spending.rs#L83-L104).

**Recommendation:** Keep automatic budget assignment as a convenience, but support an explicit **Not included in budget** choice.

---

### P1 — Linked expenses exist but are difficult to review

Both web and Rune intentionally exclude Payday-linked transactions from their normal Spending lists.

That is useful for preventing those payments from consuming discretionary budgets, but **excluding an expense from a budget is not the same as hiding it from expense history**.

There is another problem I reproduced: deleting a route item preserves its linked transaction but clears the route reference. That transaction then qualifies for the normal Spending list, effectively changing its classification because its association disappeared.

**Source:** [Web Spending filter](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/web/src/lib/spending.ts#L58-L61), [Rune Spending filter](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/desktop-rune/src/api.rs#L1464-L1487), and [foreign-key behavior](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/backend/src/db/migrations.rs#L625-L664).

The route association should not determine whether a record represents genuine spending.

---

### What the previous research got wrong or overstated

| Previous assumption | Independent verdict |
|--------|--------|
| Kinsena needs separate models for routing and expenses | **Already substantially implemented.** Repair the semantics before introducing new entities. |
| Linked expenses prevent double counting | **Partially true.** They protect discretionary budgets, not every financial calculation. |
| Reopening Payday may corrupt payments | **Not reproduced.** Reopening correctly preserved existing records and checklist state. |
| Planned amounts differing from actual payments are a bug | **Incorrect.** Such separation is intentional and tested. |
| Spending budgets are optional | **Incomplete.** A user can avoid creating budgets, but cannot reliably exclude individual expenses from an existing budget. |
| Expense tracking is consistent across platforms | **Incorrect.** Rune lacks the web client's complete edit and refund-entry workflow. |
| History needs additional dashboards | **Unsupported.** Existing views and filters could satisfy the requirement. |

The existing installment and reopening behavior is relatively well protected. I would avoid touching it unnecessarily.

---

## 3. The mental model I now recommend

**Two user activities, not two complete financial ledgers.**

| Activity | Question it answers |
|--------|--------|
| **Payday** | Where should I route my available money, and have I done it? |
| **Spending** | What selected expenses do I want to remember or understand? |

History reviews these activities. It isn't a third place where you enter information.

The distinction is especially important for credit cards.

Suppose your statement is ₱10,000:

| Purchase | Recorded in Spending |
|--------|--------|
| Electricity | ₱2,500 |
| Cat food | ₱850 |
| Other purchases | Not tracked |

You route ₱10,000 to the card in Payday and log ₱3,350 of selected purchases in Spending.

**Kinsena should never conclude that you spent ₱13,350.** It should also never assume the remaining ₱6,650 represents identifiable untracked purchases. Statements can include previous balances, interest, credits and other billing periods.

This distinction is consistent with established personal finance practices. YNAB treats purchases and credit card repayments differently, while Actual Budget explicitly separates transfers from spending reports. However, both products support more comprehensive accounting workflows than Kinsena needs. I would adopt the distinction, not their entire architecture. [YNAB transactions and categories](https://support.ynab.com/en_us/getting-started-transactions-and-categories-SJejV3szx?mobile-help=true); [YNAB credit-card payments](https://support.ynab.com/en_us/credit-card-payments-a-guide-r1_506Q1j); [Actual Budget transfers](https://actualbudget.org/docs/transactions/transfers/).

---

## 4. How I would actually use it

These are focused interaction mockups using Kinsena's Dusk palette. **They are proposals, not screenshots of implemented changes.**

### Direct payment versus credit card purchase

![Proposed direct payment and card expense entry workflows](images/Kinsena-entry-concepts.png)

### Direct electricity payment

- Route the bill and check it off normally.
- Only if I care about tracking electricity, choose **Track an expense** from the existing item's actions.
- The amount is prefilled.
- Optionally enter 180 kWh.
- Save.

No need to enter the same amount manually.

### Electricity charged to a card

- Open Spending.
- Enter ₱2,500 and select Electricity.
- Optionally enter 185 kWh and the payment method.
- Exclude it from the daily budget if it is already funded through my bill allocation.

When the credit card statement arrives, I handle it normally in Payday. No reconciliation required.

### Reviewing and correcting the information

![Proposed expense review and correction workflows](images/Kinsena-review-concepts.png)

Notice three intentional choices:

- November has **no recorded bill**, not ₱0 spending.
- Direct and card-funded electricity appear under the same category.
- Editing an actual expense doesn't silently rewrite the original Payday plan.

On mobile this uses your existing bottom-sheet pattern, on tablet a dialog, and on web desktop and Rune a side panel.

---

## 5. Challenge the model against real scenarios

| Scenario | Payday | Optional Spending |
|--------|--------|--------|
| Electricity paid directly | Check off bill | Track from existing item, prefilled |
| Electricity charged to card | Pay card statement later | Record electricity purchase once |
| Partial card payment | Route actual amount being paid | No additional purchase entry |
| Cat food | Normally nothing | ₱850, optionally 4 kg |
| Fuel | Normally nothing | ₱1,500, optionally 25 L |
| Water | Route bill if applicable | Cost and optionally m³ |
| Groceries | Normally nothing | Record selected purchases |
| E-wallet top-up | Check off transfer | Not an expense |
| Savings transfer | Check off transfer | Not an expense |
| Installment | Check off scheduled payment | Optional purchase or installment cost, not both as the same spending measure |
| Refund | Adjust routing if relevant | Record an actual refund against the original expense where known |
| Reimbursement | Add money in only if funding this payday | Offset the expense if tracking net personal cost |
| Split payment | Check off relevant allocations | Record the underlying cost once |
| Returned or failed payment | Reopen the routing obligation | Correct or reverse the expense only when appropriate |

A crucial counterexample is an electricity bill paid across two paydays.

A bill might cost ₱3,000 for 200 kWh, even though you pay ₱1,500 twice. Recording 200 kWh against both payments would incorrectly produce 400 kWh of consumption.

For this uncommon case, simply record the original bill's cost and consumption once in Spending. Do not introduce mandatory split-payment reconciliation merely to support it.

---

## 6. What about History and Consumption?

I inspected the existing History implementation again.

The **Variable bill swings** chart uses checked-off Payday item amounts, grouped by item name. It does not use actual expense transactions or measured consumption.

**Source:** [BillVolatilityChart](https://github.com/raquezha/kinsena/blob/73ba65b00d6b8e87bd7e001feabb4169492dd444/web/src/components/history-charts.tsx#L1932-L1968).

That means your existing History charts can already answer questions about allocation patterns, but not necessarily actual electricity costs or usage.

I would keep those meanings separate.

| View | Meaning |
|--------|--------|
| History | What I routed on previous paydays |
| Spending | Selected actual expenses and refunds |
| Category review | Recorded costs and quantities for things I care about |

### Consumption should be optional expense details

| Category | Amount | Optional quantity |
|--------|--------|--------|
| Electricity | ₱2,500 | 185 kWh |
| Water | ₱450 | 12 m³ |
| Cat food | ₱850 | 4 kg |
| Fuel | ₱1,500 | 25 L |
| Groceries | ₱2,000 | — |

No separate Consumption navigation item. No mandatory meter-reading form. No new dashboard.

If you consistently record electricity consumption, a small trend within the Electricity category becomes useful. If you don't, nothing breaks.

**Never turn missing records into zeroes, estimate missing consumption, or describe selective records as total household spending.**

The same caution applies to the existing account balance calculations. If transactions are incomplete, a calculated balance is not necessarily your actual bank balance.

---

## 7. Alternatives

| Approach | Effort | Verdict |
|--------|--------|--------|
| Use existing expense notes for consumption | Very low | Good immediate workaround, but poor structured trend analysis |
| Extend existing Spending transactions with optional details | Low to moderate | **Recommended** |
| Introduce Bills and Consumption modules | Moderate to high | Unnecessary |
| Add card statements and purchase reconciliation | High | Reject unless tracking cards becomes a separate product goal |
| Build a complete financial ledger | Very high | Contradicts Kinsena's purpose |

I would also challenge the idea of automatically identifying a transaction from its name.

Kinsena shouldn't assume that an item called `BPI` is a bill, a savings transfer, a credit card repayment, or an ordinary expense. The user's optional tracking action provides enough information without requiring another classification form whenever they check something off.

---

## 8. Ordered implementation proposal

No implementation yet.

### Phase 1 — Repair correctness

- Preserve one-tap Payday check-offs.
- Stop automatically classifying all routing payments as expenses.
- Resolve inconsistent undo behavior when Spending is disabled.
- Restore payment method persistence, including recoverable legacy values.
- Support explicit budget exclusion.
- Correct misleading account balance semantics.
- Preserve existing reopening and installment behavior.

### Phase 2 — Reuse Spending

- Add an optional **Track an expense** action to existing Payday item details.
- Reuse the current expense form with the amount prefilled.
- Make recorded direct expenses discoverable without including them in discretionary budget totals.
- Allow correcting the same record later, including after Payday is finished.
- Match edit and refund functionality across web and Rune.

Existing linked payment records must not automatically be reclassified as actual purchases. Their historical meaning is ambiguous. A small, persistent record-purpose distinction may be necessary, but not a new transaction table.

### Phase 3 — Add optional quantity tracking

Extend the existing transaction model with nullable fields:

- Payment method.
- Quantity.
- Unit.
- Billing period, only if needed for meaningful utility comparisons.

Use a new additive migration. Don't modify previously shipped migration history or guess historical consumption.

### Phase 4 — Improve review

- Add category and date filters to Spending.
- Label History metrics accurately as routed amounts.
- Allow users to open recorded utility costs and quantities.
- Add a small consumption trend only after enough useful records exist.

Resist building charts merely because the data is available.

---

## 9. Decisions still worth making (original review)

These were the original recommendations. The linked-expense question and reopening behavior were subsequently resolved in the product decision above.

| Decision | My recommendation |
|--------|--------|
| Should every Payday check prompt for expense tracking? | **No.** Tracking should be an optional action. |
| When unchecking an item with a recorded expense, should the expense disappear? | Offer a choice only when a linked record exists. Distinguish checklist correction from deleting financial evidence. |
| Should a credit card purchase consume a daily budget? | Let the user decide. Payment method alone cannot determine budget participation. |

### Final verdict

I would **not redesign Payday**.

I would fix Spending's existing data semantics, restore broken functionality, and make it genuinely optional.

The feature should feel like this:

> I routed my salary. I'm done. Oh, I also want to remember how much electricity I consumed this month.

Not like this:

> Before I can finish Payday, I need to reconcile three accounts, categorize my statement, and record six transactions.

That is the difference between extending Kinsena and turning it into another finance app.

**No repository files, commits, PRs, releases or deployments were changed during this investigation.**
