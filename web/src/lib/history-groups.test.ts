import assert from "node:assert/strict";
import { test } from "node:test";
import {
  extractHistoryYears,
  filterPaydaysByYear,
  HISTORY_INITIAL_COUNT,
  windowPaydays,
} from "./history-groups.ts";

type P = { id: number; payDate: string };
const p = (id: number, payDate: string): P => ({ id, payDate });

const MULTI: P[] = [
  p(1, "2023-03-15"),
  p(2, "2023-12-29"),
  p(3, "2024-06-14"),
  p(4, "2025-01-15"),
  p(5, "2025-01-31"),
  p(6, "2026-11-27"),
  p(7, "2026-12-14"),
  p(8, "2026-12-29"),
];

/** Two paydays a month (15th and 30th) for every month of `year`. */
function fullYear(year: number, firstId: number): P[] {
  const out: P[] = [];
  let id = firstId;
  for (let m = 1; m <= 12; m++) {
    const mm = String(m).padStart(2, "0");
    out.push(p(id++, `${year}-${mm}-15`), p(id++, `${year}-${mm}-30`));
  }
  return out;
}

test("initial window is six paydays", () => {
  assert.equal(HISTORY_INITIAL_COUNT, 6);
});

test("empty list gives no years, no rows and no toggle", () => {
  assert.deepEqual(extractHistoryYears([]), []);
  assert.deepEqual(filterPaydaysByYear([], "all"), []);
  const w = windowPaydays([], false);
  assert.deepEqual(w, { items: [], total: 0, hidden: 0, canToggle: false });
});

test("years are unique and descending regardless of input order", () => {
  assert.deepEqual(extractHistoryYears(MULTI), ["2026", "2025", "2024", "2023"]);
  assert.deepEqual(extractHistoryYears([...MULTI].reverse()), ["2026", "2025", "2024", "2023"]);
  assert.deepEqual(extractHistoryYears([p(1, "2026-12-14"), p(2, "2026-11-27")]), ["2026"]);
});

test("year filter keeps only that year, newest first; \"all\" keeps everything", () => {
  assert.deepEqual(filterPaydaysByYear(MULTI, "2026").map((x) => x.id), [8, 7, 6]);
  assert.deepEqual(filterPaydaysByYear(MULTI, "2025").map((x) => x.id), [5, 4]);
  assert.deepEqual(filterPaydaysByYear(MULTI, "2022"), []);
  assert.deepEqual(filterPaydaysByYear(MULTI, "all").map((x) => x.id), [8, 7, 6, 5, 4, 3, 2, 1]);
});

test("same-day paydays fall back to higher id first and input is not mutated", () => {
  const input = [p(1, "2026-05-15"), p(3, "2026-05-15"), p(2, "2026-05-15")];
  const copy = [...input];
  assert.deepEqual(filterPaydaysByYear(input, "all").map((x) => x.id), [3, 2, 1]);
  assert.deepEqual(input, copy);
});

test("six or fewer paydays show everything with no toggle", () => {
  for (const n of [1, 5, 6]) {
    const list = filterPaydaysByYear(fullYear(2026, 1).slice(0, n), "all");
    const w = windowPaydays(list, false);
    assert.equal(w.items.length, n);
    assert.equal(w.canToggle, false);
    assert.equal(w.hidden, 0);
    assert.equal(windowPaydays(list, true).items.length, n);
  }
});

test("a 24-payday year starts at the latest 6 and Show all reveals the rest", () => {
  const list = filterPaydaysByYear(fullYear(2026, 1), "2026");
  assert.equal(list.length, 24);
  const collapsed = windowPaydays(list, false);
  assert.equal(collapsed.items.length, 6);
  assert.deepEqual(collapsed.items.map((x) => x.payDate), [
    "2026-12-30", "2026-12-15", "2026-11-30", "2026-11-15", "2026-10-30", "2026-10-15",
  ]);
  assert.equal(collapsed.total, 24);
  assert.equal(collapsed.hidden, 18);
  assert.equal(collapsed.canToggle, true);
  const expanded = windowPaydays(list, true);
  assert.equal(expanded.items.length, 24);
  assert.equal(expanded.hidden, 18);
  assert.equal(expanded.items[0].payDate, "2026-12-30");
  assert.equal(expanded.items[23].payDate, "2026-01-15");
});

test("year pill slices independently; All spans every year", () => {
  const all = [...fullYear(2024, 1), ...fullYear(2025, 100), ...fullYear(2026, 200)];
  assert.equal(all.length, 72);
  const y25 = windowPaydays(filterPaydaysByYear(all, "2025"), false);
  assert.equal(y25.total, 24);
  assert.ok(y25.items.every((x) => x.payDate.startsWith("2025")));
  const every = windowPaydays(filterPaydaysByYear(all, "all"), false);
  assert.equal(every.total, 72);
  assert.equal(every.hidden, 66);
  assert.ok(every.items.every((x) => x.payDate.startsWith("2026")));
  assert.equal(windowPaydays(filterPaydaysByYear(all, "all"), true).items.length, 72);
});

test("custom or bad limits are clamped", () => {
  const list = filterPaydaysByYear(fullYear(2026, 1), "all");
  assert.equal(windowPaydays(list, false, 3).items.length, 3);
  assert.equal(windowPaydays(list, false, 0).items.length, 1);
  assert.equal(windowPaydays(list, false, Number.NaN).items.length, 6);
});
