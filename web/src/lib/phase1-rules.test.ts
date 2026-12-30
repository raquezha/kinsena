import assert from "node:assert/strict";
import test from "node:test";
import { buildMonthlyTotals } from "./insights-year.ts";
import { serializeBudgetChoice, shouldDefaultRecordTransaction } from "./phase1-rules.ts";

test("serializeBudgetChoice handles all three budget participation modes on create and edit", () => {
  assert.deepEqual(serializeBudgetChoice("auto", null, "EXPENSE", false), {});
  assert.deepEqual(serializeBudgetChoice("auto", null, "EXPENSE", true), { autoBudget: true });
  assert.deepEqual(serializeBudgetChoice("auto", null, "REFUND", false), { budgetId: null, autoBudget: false });
  assert.deepEqual(serializeBudgetChoice("auto", null, "REFUND", true), { budgetId: null, autoBudget: false });
  assert.deepEqual(serializeBudgetChoice("excluded", null, "EXPENSE", true), { budgetId: null, autoBudget: false });
  assert.deepEqual(serializeBudgetChoice("excluded", 5, "REFUND", false), { budgetId: null, autoBudget: false });
  assert.deepEqual(serializeBudgetChoice("budget", 7, "EXPENSE", true), { budgetId: 7, autoBudget: false });
  assert.deepEqual(serializeBudgetChoice("budget", 7, "REFUND", false), { budgetId: 7, autoBudget: false });
});

test("shouldDefaultRecordTransaction avoids duplicates and never treats ACCOUNT destinations as purchases", () => {
  const destinations = [
    { id: 1, kind: "ACCOUNT" as const },
    { id: 2, kind: "BILLER" as const },
  ];
  assert.equal(shouldDefaultRecordTransaction({ destinationId: 1 }, destinations), false);
  assert.equal(shouldDefaultRecordTransaction({ destinationId: 2 }, destinations), true);
  assert.equal(shouldDefaultRecordTransaction({ destinationId: null }, destinations), true);
  assert.equal(
    shouldDefaultRecordTransaction({ destinationId: 2, hasKeptExpense: true }, destinations),
    false,
  );
});

test("buildMonthlyTotals preserves zero, negative, income-only, and propagates unknown free amounts", () => {
  const rows = buildMonthlyTotals([
    // Jan: valid zero free money (30,000 in, 30,000 routed)
    { payday: { payDate: "2026-01-15" }, received: 3_000_000, routed: 3_000_000, freeUnknown: false },
    // Feb: negative free money (over-allocated by 2,000)
    { payday: { payDate: "2026-02-15" }, received: 1_000_000, routed: 1_200_000, freeUnknown: false },
    // Mar: mixed known + unknown routing details -> month free MUST be null/unknown
    { payday: { payDate: "2026-03-15" }, received: 3_000_000, routed: 2_500_000, freeUnknown: false },
    { payday: { payDate: "2026-03-30" }, received: 3_000_000, routed: 0, freeUnknown: true },
    // Apr: legitimate income-only payday
    { payday: { payDate: "2026-04-15" }, received: 1_500_000, routed: 0, freeUnknown: false },
  ]);

  assert.equal(rows.length, 4);
  assert.equal(rows[0].key, "2026-01");
  assert.equal(rows[0].free, 0);
  assert.equal(rows[0].freeUnknown, false);

  assert.equal(rows[1].key, "2026-02");
  assert.equal(rows[1].free, -200_000);
  assert.equal(rows[1].freeUnknown, false);

  assert.equal(rows[2].key, "2026-03");
  assert.equal(rows[2].received, 6_000_000);
  assert.equal(rows[2].free, null);
  assert.equal(rows[2].freeUnknown, true);

  assert.equal(rows[3].key, "2026-04");
  assert.equal(rows[3].free, 1_500_000);
  assert.equal(rows[3].freeUnknown, false);
});
