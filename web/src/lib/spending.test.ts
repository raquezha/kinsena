import assert from "node:assert/strict";
import { test } from "node:test";
import { budgetEnd, cents, isDailySpending } from "./spending.ts";

test("end the budget before the nearest later pay date", () => {
  assert.equal(budgetEnd("2028-02-15", ["2028-03-15", "2028-02-15", "2028-03-01"]), "2028-02-29");
  assert.equal(budgetEnd("2026-12-31", ["2027-01-01"]), "2026-12-31");
});

test("default to 15 inclusive days without a later payday", () => {
  assert.equal(budgetEnd("2026-12-25", ["2026-12-15"]), "2027-01-08");
});

test("spending and payday forms share exact centavo parsing", () => {
  assert.equal(cents("12000.01"), 1200001);
  assert.equal(cents("0.1"), 10);
  for (const invalid of ["", "1.009", "-1", "1e4"]) assert.equal(cents(invalid), null);
});

import { previewExpenses } from "./spending.ts";

test("Taglish draft amounts, categories and shared payment method", () => {
  const result = previewExpenses("250 lunch, 180 coffee, 300 Grab lahat GCash");
  assert.deepEqual(result?.map(d => [d.amount, d.category, d.paymentMethod]), [
    [25000, "Food", "GCash"], [18000, "Food", "GCash"], [30000, "Transport", "GCash"],
  ]);
  assert.equal(previewExpenses("₱15.50 pamasahe cash")?.[0].amount, 1550);
  assert.equal(previewExpenses("5000 keyboard")?.[0].category, "Shopping");
  assert.equal(previewExpenses("1 lunch taxi")?.[0].category, "Other");
});

test("reject ambiguous or partially invalid batches", () => {
  for (const text of ["", "-1 lunch", "0 taxi", "1.111 lunch", "1,500 kape", "30 taxi, wrong",
    "20 kape cash lahat Maya", "1 a,2 b,3 c,4 d,5 e,6 f", "20 refund"]) {
    assert.equal(previewExpenses(text), null);
  }
});

test("daily entries exclude income, transfers and linked bills even without a budget", () => {
  for (const type of ["EXPENSE", "REFUND", "INCOME", "TRANSFER"]) {
    assert.equal(isDailySpending({ type, routeItemId: null }), type === "EXPENSE" || type === "REFUND");
    assert.equal(isDailySpending({ type, routeItemId: 7 }), false);
  }
});
