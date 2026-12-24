import assert from "node:assert/strict";
import { test } from "node:test";
import { budgetEnd, cents } from "./spending.ts";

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
