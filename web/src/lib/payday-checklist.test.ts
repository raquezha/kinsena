import assert from "node:assert/strict";
import { test } from "node:test";
import { canStartItemToggle, createPaydayLoadGate, findNewMatchingIncomes, findNewMatchingItems, needsItemAmount, sameOpenItemIds, summarizeChecklist } from "./payday-checklist.ts";
import type { Decision } from "./types.ts";

function item(id: number, fullAmount: number, isDone = false, decision: Decision = "PENDING", chosenAmount = 0) {
  return { id, fullAmount, fullAmountExpr: null, isDone, decision, chosenAmount };
}

test("the same plan survives checking off every item", () => {
  const items = [item(1, 250000), item(2, 400000), item(3, 600000)];
  for (const done of [0, 1, 3]) {
    const summary = summarizeChecklist(items.map((i, n) => ({ ...i, isDone: n < done })));
    assert.equal(summary.plannedAmount, 1250000);
    assert.equal(summary.plannedAmount - 1200000, 50000);
    assert.equal(summary.checked.length, done);
    assert.equal(summary.open.length, 3 - done);
    assert.equal(summary.openAmount, [1250000, 1000000, 600000, 0][done]);
  }
});

test("effective plan includes historical pending completed rows and choices, not skipped rows", () => {
  const summary = summarizeChecklist([
    item(5, 250000, true),
    item(3, 250000, false, "MINIMUM", 100000),
    item(2, 70000, false, "CUSTOM", 40000),
    item(1, 100000, true, "SKIPPED"),
    item(4, 0),
  ]);
  assert.equal(summary.checkedAmount, 250000);
  assert.equal(summary.openAmount, 140000);
  assert.equal(summary.plannedAmount, 390000);
  assert.deepEqual(summary.open.map(i => i.id), [3, 2, 4]);
  assert.equal(summary.blankCount, 1);
  assert.equal(summary.skipped.length, 1);
});

test("empty and all skipped are distinct", () => {
  assert.equal(summarizeChecklist([]).skipped.length, 0);
  assert.equal(summarizeChecklist([item(2, 5000, false, "SKIPPED")]).skipped.length, 1);
  assert.equal(summarizeChecklist([item(2, 5000, false, "SKIPPED")]).totalCount, 0);
});

test("a later selection rejects earlier results and checks selected identity", async () => {
  const gate = createPaydayLoadGate();
  gate.select(1);
  const first = gate.begin();
  gate.select(2);
  const second = gate.begin();
  let rendered: number | null = null;
  const accept = (ticket: number, id: number) => {
    if (gate.isCurrent(ticket) && gate.matches(id)) rendered = id;
  };
  await Promise.resolve().then(() => accept(second, 2));
  await Promise.resolve().then(() => accept(first, 1));
  assert.equal(rendered, 2);
  const third = gate.begin();
  assert.equal(gate.isCurrent(second), false);
  assert.equal(gate.isCurrent(third), true);
  assert.equal(gate.matches(1), false);
});

test("ambiguous addition detects only newly seen matching rows", () => {
  const rows = [{ id: 1, name: "Bill" }, { id: 2, name: "bill" }, { id: 3, name: "Other" }];
  assert.deepEqual(findNewMatchingItems(rows, [1], "Bill").map(i => i.id), [2]);
  assert.deepEqual(findNewMatchingItems(rows, [1, 2], "Bill"), []);
});

test("a missing amount survives checking off a blank row, while explicit zero remains known", () => {
  const blank = item(1, 0, true, "FULL");
  const explicitZero = { ...blank, id: 2, fullAmountExpr: "0" };
  assert.equal(needsItemAmount(blank), true);
  assert.equal(needsItemAmount(explicitZero), false);
  assert.equal(summarizeChecklist([blank, explicitZero]).blankCount, 1);
});

test("writes require a successful latest read for the selected payday", () => {
  const gate = createPaydayLoadGate();
  gate.select(1);
  const old = gate.begin();
  const latest = gate.begin();
  gate.finish(old, true);
  assert.equal(gate.canWrite(1), false);
  gate.finish(latest, true);
  assert.equal(gate.canWrite(1), true);
  gate.select(2);
  assert.equal(gate.canWrite(1), false);
  assert.equal(gate.canWrite(2), false);
  const failed = gate.begin();
  gate.finish(failed, false);
  assert.equal(gate.canWrite(2), false);
  const retry = gate.begin();
  gate.finish(retry, true);
  assert.equal(gate.canWrite(2), true);
});

test("reorder must cover exactly the currently open rows", () => {
  const rows = [item(1, 100), item(2, 200), item(3, 300, true), item(4, 400, false, "SKIPPED")];
  assert.equal(sameOpenItemIds(rows, [2, 1]), true);
  assert.equal(sameOpenItemIds(rows, [1, 1]), false);
  assert.equal(sameOpenItemIds(rows, [1, 3]), false);
  assert.equal(sameOpenItemIds(rows, [1]), false);
  assert.equal(sameOpenItemIds(rows, [1, 2, 4]), false);
});

test("rapid checks allow distinct items while blocking duplicate clicks on the same item", () => {
  const pending = new Set<number>([10]);
  assert.equal(canStartItemToggle(pending, 10), false);
  assert.equal(canStartItemToggle(pending, 11), true);
  pending.add(11);
  assert.equal(canStartItemToggle(pending, 11), false);
  assert.equal(canStartItemToggle(pending, 12), true);
});

test("income reconciliation distinguishes identical existing entries from newly recorded candidates", () => {
  const expected = { source: "OTHER" as const, amount: 125050, note: "Bonus" };
  const rows = [
    { ...expected, id: 1 }, { ...expected, id: 2 },
    { ...expected, id: 3, source: "SALARY" as const },
    { ...expected, id: 4, amount: 125051 },
    { ...expected, id: 5, note: "Other transfer" },
  ];
  assert.deepEqual(findNewMatchingIncomes(rows, [1], expected).map(i => i.id), [2]);
  assert.deepEqual(findNewMatchingIncomes(rows, [1, 2], expected), []);
});
