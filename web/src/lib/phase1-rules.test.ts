import assert from "node:assert/strict";
import test from "node:test";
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
