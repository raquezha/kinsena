import assert from "node:assert/strict";
import { test } from "node:test";
import {
  defaultOpenMonthKeys,
  extractHistoryYears,
  groupPaydaysByMonth,
} from "./history-groups.ts";

type P = { id: number; payDate: string; amount: number };
const p = (id: number, payDate: string, amount = 1000): P => ({ id, payDate, amount });
const amt = (x: P) => x.amount;

const MULTI: P[] = [
  p(1, "2023-03-15", 100),
  p(2, "2023-12-29", 200),
  p(3, "2024-06-14", 300),
  p(4, "2025-01-15", 400),
  p(5, "2025-01-31", 500),
  p(6, "2026-11-27", 600),
  p(7, "2026-12-14", 700),
  p(8, "2026-12-29", 800),
];

test("empty list gives no years, no groups, no open keys", () => {
  assert.deepEqual(extractHistoryYears([]), []);
  assert.deepEqual(groupPaydaysByMonth([], "all"), []);
  assert.equal(defaultOpenMonthKeys([]).size, 0);
});

test("single year", () => {
  const list = [p(1, "2026-12-14"), p(2, "2026-11-27")];
  assert.deepEqual(extractHistoryYears(list), ["2026"]);
  assert.deepEqual(groupPaydaysByMonth(list, "2026").map((g) => g.key), ["2026-12", "2026-11"]);
});

test("multi-year 2023-2026 years are unique and descending, regardless of input order", () => {
  assert.deepEqual(extractHistoryYears(MULTI), ["2026", "2025", "2024", "2023"]);
  assert.deepEqual(extractHistoryYears([...MULTI].reverse()), ["2026", "2025", "2024", "2023"]);
});

test("groups are newest first even when input is oldest first", () => {
  const groups = groupPaydaysByMonth(MULTI, "all", amt);
  assert.deepEqual(groups.map((g) => g.key), ["2026-12", "2026-11", "2025-01", "2024-06", "2023-12", "2023-03"]);
  assert.deepEqual(groups[0].items.map((x) => x.id), [8, 7]);
  assert.equal(groups[0].label, "December 2026");
  assert.equal(groups[3].label, "June 2024");
});

test("year filter keeps only that year; \"all\" keeps everything", () => {
  assert.deepEqual(groupPaydaysByMonth(MULTI, "2025").map((g) => g.key), ["2025-01"]);
  assert.deepEqual(groupPaydaysByMonth(MULTI, "2023").map((g) => g.key), ["2023-12", "2023-03"]);
  assert.equal(groupPaydaysByMonth(MULTI, "all").length, 6);
  assert.deepEqual(groupPaydaysByMonth(MULTI, "2022"), []);
});

test("month counts and totals", () => {
  const dec = groupPaydaysByMonth(MULTI, "all", amt)[0];
  assert.equal(dec.count, 2);
  assert.equal(dec.total, 1500);
  assert.equal(dec.year, "2026");
  const jan = groupPaydaysByMonth(MULTI, "2025", amt)[0];
  assert.equal(jan.count, 2);
  assert.equal(jan.total, 900);
  const noAmount = groupPaydaysByMonth(MULTI, "2024")[0];
  assert.equal(noAmount.total, 0);
});

test("default open keys: 0, 1, 2 and 12 months", () => {
  const mk = (n: number) => Array.from({ length: n }, (_, i) => ({ key: `m${i}` }));
  assert.deepEqual([...defaultOpenMonthKeys(mk(0))], []);
  assert.deepEqual([...defaultOpenMonthKeys(mk(1))], ["m0"]);
  assert.deepEqual([...defaultOpenMonthKeys(mk(2))], ["m0", "m1"]);
  assert.deepEqual([...defaultOpenMonthKeys(mk(12))], ["m0", "m1"]);
  assert.deepEqual([...defaultOpenMonthKeys(mk(12), 3)], ["m0", "m1", "m2"]);
  assert.deepEqual([...defaultOpenMonthKeys(mk(12), 0)], []);
  assert.deepEqual([...defaultOpenMonthKeys(mk(12), -4)], []);
});
