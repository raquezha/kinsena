import assert from "node:assert/strict";
import test from "node:test";
import { serializeBudgetChoice, shouldDefaultRecordTransaction } from "./phase1-rules.ts";

test("serializeBudgetChoice handles all three budget participation modes", () => {
  assert.deepEqual(serializeBudgetChoice("auto", null, "EXPENSE"), {});
  assert.deepEqual(serializeBudgetChoice("auto", null, "REFUND"), { budgetId: null });
  assert.deepEqual(serializeBudgetChoice("excluded", null, "EXPENSE"), { budgetId: null });
  assert.deepEqual(serializeBudgetChoice("excluded", 5, "REFUND"), { budgetId: null });
  assert.deepEqual(serializeBudgetChoice("budget", 7, "EXPENSE"), { budgetId: 7 });
  assert.deepEqual(serializeBudgetChoice("budget", 7, "REFUND"), { budgetId: 7 });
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
