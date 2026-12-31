import assert from "node:assert/strict";
import { test } from "node:test";
import { ICON_CATALOG, resolveCategoryIcon, spendingCategories } from "./icon-catalog.ts";

test("the Payday picker and spending categories resolve the same catalog entries", () => {
  assert.equal(new Set(ICON_CATALOG.map(item => item.key)).size, ICON_CATALOG.length);
  assert.equal(new Set(spendingCategories).size, 13);
  for (const item of ICON_CATALOG) {
    assert.equal(resolveCategoryIcon("Rent", item.key), item);
    if (item.spending) {
      assert.equal(resolveCategoryIcon(item.spending), item);
      assert.equal(resolveCategoryIcon(" " + item.spending.toUpperCase(), null, "tag"), item);
    }
  }
});

test("explicit overrides, auto matching and fallback icons", () => {
  assert.equal(resolveCategoryIcon("Electricity", "home").key, "home");
  assert.equal(resolveCategoryIcon("Meralco", null).key, "zap");
  assert.equal(resolveCategoryIcon("Rent", "brand:unknown").key, "home");
  assert.equal(resolveCategoryIcon("Food budget").key, "wallet");
  assert.equal(resolveCategoryIcon("CC payment").key, "credit-card");
  assert.equal(resolveCategoryIcon("Account").key, "repeat");
  assert.equal(resolveCategoryIcon("Custom", null, "tag").key, "tag");
});
