import assert from "node:assert/strict";
import { test } from "node:test";
import { pickVisibleLabels, slotsPerLabelFor } from "./chart-labels.ts";

function spacingOk(set: Set<number>, gap: number): boolean {
  const sorted = [...set].sort((a, b) => a - b);
  return sorted.every((v, i) => i === 0 || v - sorted[i - 1] >= gap);
}

test("no labels for an empty chart", () => {
  assert.equal(pickVisibleLabels(0, 3, null).size, 0);
});

test("every label shows when each bar has room", () => {
  assert.deepEqual([...pickVisibleLabels(4, 1, null)].sort(), [0, 1, 2, 3]);
});

test("labels are always at least slotsPerLabel bars apart", () => {
  for (let count = 1; count <= 40; count++) {
    for (let gap = 1; gap <= 6; gap++) {
      for (const selected of [null, 0, Math.floor(count / 2), count - 1]) {
        const picked = pickVisibleLabels(count, gap, selected);
        assert.ok(spacingOk(picked, gap), `count=${count} gap=${gap} selected=${selected}`);
      }
    }
  }
});

test("the selected bar and the newest bar keep their labels when they fit", () => {
  const picked = pickVisibleLabels(16, 3, 5);
  assert.ok(picked.has(5));
  assert.ok(picked.has(15));
  assert.ok(!picked.has(4) && !picked.has(6));
});

test("the selected bar wins over the newest bar when they collide", () => {
  const picked = pickVisibleLabels(16, 3, 14);
  assert.ok(picked.has(14));
  assert.ok(!picked.has(15));
});

test("an out-of-range selection is ignored", () => {
  const picked = pickVisibleLabels(10, 2, 99);
  assert.ok(picked.has(9));
  assert.ok(spacingOk(picked, 2));
});

test("fractional or tiny gaps behave like one slot", () => {
  assert.equal(pickVisibleLabels(5, 0, null).size, 5);
  assert.equal(pickVisibleLabels(5, 0.4, null).size, 5);
});

test("slotsPerLabelFor scales with chart width", () => {
  assert.equal(slotsPerLabelFor(0, 15, 50), 1);
  assert.equal(slotsPerLabelFor(300, 0, 50), 1);
  assert.equal(slotsPerLabelFor(300, 15, 50), 3);
  assert.equal(slotsPerLabelFor(900, 15, 50), 1);
});
