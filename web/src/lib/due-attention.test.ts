import assert from "node:assert/strict";
import { test } from "node:test";
import { dueAttention, localDay } from "./due-attention.ts";

const today = "2026-07-15";
const open = { dueDate: today, decision: "FULL", isDone: false } as const;

test("only outstanding items due by the local calendar day are flagged", () => {
  assert.equal(localDay(new Date(2026, 6, 15, 0, 1)), today);
  assert.equal(dueAttention(open, today), "Due today");
  assert.equal(dueAttention({ ...open, decision: "PENDING", dueDate: "2026-07-14" }, today), "Past due");
  for (const dueDate of [null, "", "2026-07-16", "2026-02-30", "invalid"]) {
    assert.equal(dueAttention({ ...open, dueDate }, today), null);
  }
});

test("completed and skipped bills never carry overdue flags", () => {
  assert.equal(dueAttention({ ...open, isDone: true }, "2026-07-16"), null);
  assert.equal(dueAttention({ ...open, decision: "SKIPPED" }, "2026-07-16"), null);
});
