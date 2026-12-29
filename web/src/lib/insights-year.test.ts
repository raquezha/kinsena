import assert from "node:assert/strict";
import { test } from "node:test";
import {
  buildMonthlyTotals,
  deriveInsightYears,
  formatYearDelta,
  latestPaydays,
  pctChange,
  previousInsightYear,
  priorYearPeriod,
  ptsChange,
  resolveInsightYear,
  scopePaydaysToYear,
  summarizeYear,
  summaryDeltas,
} from "./insights-year.ts";
import type { PaydayDetail } from "./types.ts";

const p = (id: number, payDate: string) => ({ id, payDate });

type Line = { label: string; kind: "EARNING" | "DEDUCTION" | "SAVINGS"; amount: number };
function detail(
  id: number,
  payDate: string,
  opts: { net: number; gross?: number | null; lines?: Line[] | null; routed?: number; skipped?: number; noIncome?: boolean },
): PaydayDetail {
  const items = [] as unknown[];
  if (opts.routed !== undefined) {
    items.push({ id: id * 10, chosenAmount: opts.routed, decision: "FULL", isDone: true });
    if (opts.skipped) items.push({ id: id * 10 + 1, chosenAmount: opts.skipped, decision: "SKIPPED" });
  }
  return {
    payday: { id, payDate, receivedAmount: opts.net },
    items,
    incomes: opts.noIncome
      ? []
      : [{ id: id * 100, paydayId: id, amount: opts.net, grossAmount: opts.gross ?? null, breakdown: opts.lines ?? null }],
  } as unknown as PaydayDetail;
}

test("deriveInsightYears lists distinct years newest first and ignores junk", () => {
  const list = [p(1, "2023-01-15"), p(2, "2026-03-01"), p(3, "2024-06-15"), p(4, "2026-04-01"), p(5, "bad"), p(6, "2025-12-31")];
  assert.deepEqual(deriveInsightYears(list), ["2026", "2025", "2024", "2023"]);
  assert.deepEqual(deriveInsightYears([]), []);
});

test("resolveInsightYear defaults to the latest year and survives stale selections", () => {
  const years = ["2026", "2025", "2023"];
  assert.equal(resolveInsightYear(years, null), "2026");
  assert.equal(resolveInsightYear(years, "2025"), "2025");
  assert.equal(resolveInsightYear(years, "2024"), "2026");
  assert.equal(resolveInsightYear([], "2025"), null);
});

test("scopePaydaysToYear keeps one calendar year, newest first", () => {
  const list = [p(1, "2025-12-30"), p(2, "2026-01-15"), p(3, "2026-01-15"), p(4, "2026-12-30"), p(5, "2025-01-01")];
  assert.deepEqual(scopePaydaysToYear(list, "2026").map((x) => x.id), [4, 3, 2]);
  assert.deepEqual(scopePaydaysToYear(list, "2025").map((x) => x.id), [1, 5]);
  assert.deepEqual(scopePaydaysToYear(list, "2022"), []);
  assert.deepEqual(scopePaydaysToYear(list, null), []);
  assert.equal(list[0].id, 1, "input is not mutated");
});

test("a four-year, 96-payday history scopes to at most 24 paydays per year", () => {
  const list = [];
  let id = 1;
  for (const y of [2023, 2024, 2025, 2026]) for (let m = 1; m <= 12; m++) for (const d of ["15", "28"]) list.push(p(id++, `${y}-${String(m).padStart(2, "0")}-${d}`));
  assert.equal(list.length, 96);
  for (const y of deriveInsightYears(list)) assert.equal(scopePaydaysToYear(list, y).length, 24);
});

test("latestPaydays takes the newest N across years", () => {
  const list = [p(1, "2024-01-01"), p(2, "2026-01-01"), p(3, "2025-01-01")];
  assert.deepEqual(latestPaydays(list, 2).map((x) => x.id), [2, 3]);
  assert.deepEqual(latestPaydays(list, 0), []);
});

test("previousInsightYear only returns an adjacent year that has data", () => {
  assert.equal(previousInsightYear(["2026", "2025", "2023"], "2026"), "2025");
  assert.equal(previousInsightYear(["2026", "2025", "2023"], "2025"), null);
  assert.equal(previousInsightYear(["2026", "2025", "2023"], "2023"), null);
  assert.equal(previousInsightYear([], null), null);
});

test("summarizeYear totals gross, net, deductions and the average kept-free rate", () => {
  const lines: Line[] = [
    { label: "Basic Salary", kind: "EARNING", amount: 1000 },
    { label: "Allowance", kind: "EARNING", amount: 200 },
    { label: "Withholding Tax", kind: "DEDUCTION", amount: 100 },
    { label: "SSS", kind: "DEDUCTION", amount: 50 },
  ];
  const s = summarizeYear([
    detail(1, "2026-01-15", { net: 1050, gross: 1200, lines, routed: 735 }), // free 315/1050 = 30%
    detail(2, "2026-01-30", { net: 1050, gross: null, lines, routed: 525, skipped: 999 }), // free 50%, skipped ignored, gross from earnings
    detail(3, "2026-02-15", { net: 500 }), // no slip, no routing
  ]);
  assert.equal(s.paydays, 3);
  assert.equal(s.gross, 1200 + 1200 + 500);
  assert.equal(s.net, 2600);
  assert.equal(s.deductions, 300);
  assert.equal(s.freeRate, 40);
});

test("summarizeYear falls back to net + deductions when a slip has no gross or earnings", () => {
  const s = summarizeYear([detail(1, "2026-01-15", { net: 900, lines: [{ label: "Tax", kind: "DEDUCTION", amount: 100 }] })]);
  assert.equal(s.gross, 1000);
  assert.equal(s.deductions, 100);
  assert.equal(s.freeRate, null);
});

test("summarizeYear uses the payday amount when no incomes are logged and handles empty input", () => {
  const s = summarizeYear([detail(1, "2026-01-15", { net: 700, noIncome: true, routed: 700 })]);
  assert.equal(s.net, 700);
  assert.equal(s.gross, 700);
  assert.equal(s.freeRate, 0);
  const empty = summarizeYear([]);
  assert.deepEqual(empty, { paydays: 0, gross: 0, net: 0, deductions: 0, freeRate: null });
});

test("pctChange and ptsChange round to one decimal and refuse missing baselines", () => {
  assert.equal(pctChange(1084, 1000), 8.4);
  assert.equal(pctChange(900, 1000), -10);
  assert.equal(pctChange(1000, 1000), 0);
  assert.equal(pctChange(100, 0), null);
  assert.equal(pctChange(100, -5), null);
  assert.equal(pctChange(Number.NaN, 5), null);
  assert.equal(ptsChange(32.1, 30), 2.1);
  assert.equal(ptsChange(28, 30.5), -2.5);
  assert.equal(ptsChange(null, 30), null);
  assert.equal(ptsChange(30, null), null);
});

test("formatYearDelta writes short badge copy with a tone", () => {
  assert.deepEqual(formatYearDelta(8.4, "%", "2025"), { text: "+8.4% vs 2025", tone: "up" });
  assert.deepEqual(formatYearDelta(-2, "%", "2025"), { text: "\u22122.0% vs 2025", tone: "down" });
  assert.deepEqual(formatYearDelta(2.1, "pts", "2025"), { text: "+2.1 pts vs 2025", tone: "up" });
  assert.deepEqual(formatYearDelta(0, "%", "2025"), { text: "0.0% vs 2025", tone: "flat" });
  assert.equal(formatYearDelta(null, "%", "2025"), null);
});

test("summaryDeltas compares to the previous year and omits every badge without one", () => {
  const cur = { paydays: 24, gross: 1100, net: 880, deductions: 110, freeRate: 32.1 };
  const prev = { paydays: 24, gross: 1000, net: 800, deductions: 100, freeRate: 30 };
  const d = summaryDeltas(cur, prev, "2025");
  assert.equal(d.gross?.text, "+10.0% vs 2025");
  assert.equal(d.net?.text, "+10.0% vs 2025");
  assert.equal(d.deductions?.text, "+10.0% vs 2025");
  assert.equal(d.freeRate?.text, "+2.1 pts vs 2025");
  assert.deepEqual(summaryDeltas(cur, null, null), { gross: null, net: null, deductions: null, freeRate: null });
  const none = summaryDeltas(cur, { ...prev, paydays: 0 }, "2025");
  assert.equal(none.gross, null);
  const noRate = summaryDeltas({ ...cur, freeRate: null }, prev, "2025");
  assert.equal(noRate.freeRate, null);
  assert.equal(noRate.gross?.text, "+10.0% vs 2025");
});

test("buildMonthlyTotals returns every month of a year, or only the latest N when limited", () => {
  const pts = [];
  for (let m = 1; m <= 12; m++) {
    const mm = String(m).padStart(2, "0");
    pts.push({ payday: { payDate: `2025-${mm}-15` }, received: 100, routed: 60 });
    pts.push({ payday: { payDate: `2025-${mm}-28` }, received: 120, routed: 80 });
  }
  const all = buildMonthlyTotals(pts);
  assert.equal(all.length, 12);
  assert.equal(all[0].label, "Jan");
  assert.equal(all[11].label, "Dec");
  assert.equal(all[0].received, 220);
  assert.equal(all[0].routed, 140);
  assert.equal(all[0].count, 2);
  const last6 = buildMonthlyTotals(pts, 6);
  assert.deepEqual(last6.map((m) => m.label), ["Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]);
  assert.deepEqual(buildMonthlyTotals([]), []);
});

test("priorYearPeriod compares a running latest year with the same stretch of the prior year", () => {
  const selected = [p(10, "2026-01-15"), p(11, "2026-01-30"), p(12, "2026-06-15")];
  const prior = [p(1, "2025-01-15"), p(2, "2025-06-15"), p(3, "2025-06-30"), p(4, "2025-12-30")];
  const r = priorYearPeriod(selected, prior, true);
  assert.deepEqual(r.paydays.map((x) => x.id), [1, 2]);
  assert.equal(r.ytd, true);
});

test("priorYearPeriod keeps the whole prior year for finished or non-latest years", () => {
  const prior = [p(1, "2025-01-15"), p(4, "2025-12-31")];
  const done = priorYearPeriod([p(10, "2026-01-15"), p(11, "2026-12-30")], prior, true);
  assert.equal(done.paydays.length, 2, "a Dec 30 payday means the year is complete, even if last year ended Dec 31");
  assert.equal(done.ytd, false);
  const older = priorYearPeriod([p(10, "2024-03-15")], prior, false);
  assert.equal(older.paydays.length, 2);
  assert.equal(older.ytd, false);
  assert.deepEqual(priorYearPeriod([], prior, true).paydays.length, 2);
});

test("a running year that lines up with the prior year is not labelled YTD", () => {
  const r = priorYearPeriod([p(10, "2026-12-14")], [p(1, "2025-01-15"), p(2, "2025-12-14")], true);
  assert.equal(r.paydays.length, 2);
  assert.equal(r.ytd, false);
});

test("summaryDeltas labels a year-to-date comparison", () => {
  const cur = { paydays: 12, gross: 550, net: 440, deductions: 55, freeRate: 31 };
  const prev = { paydays: 12, gross: 500, net: 400, deductions: 50, freeRate: 30 };
  const d = summaryDeltas(cur, prev, "2025", true);
  assert.equal(d.gross?.text, "+10.0% vs 2025 YTD");
  assert.equal(d.freeRate?.text, "+1.0 pts vs 2025 YTD");
});

test("zero gross, zero deductions and zero prior values never produce NaN or Infinity badges", () => {
  const zero = summarizeYear([]);
  assert.equal(pctChange(0, 0), null);
  assert.equal(pctChange(0, 100), -100);
  const d = summaryDeltas(zero, { paydays: 3, gross: 0, net: 0, deductions: 0, freeRate: null }, "2025");
  assert.deepEqual(d, { gross: null, net: null, deductions: null, freeRate: null });
  const drop = summaryDeltas(zero, { paydays: 3, gross: 100, net: 100, deductions: 10, freeRate: 20 }, "2025");
  assert.equal(drop.gross?.text, "\u2212100.0% vs 2025");
  assert.equal(drop.freeRate, null);
});

test("deductions and gross total exactly what the Payslip breakdown card sums, per slip", () => {
  const d1 = detail(1, "2026-01-15", { net: 800, gross: 1000, lines: [
    { label: "Withholding Tax", kind: "DEDUCTION", amount: 120 },
    { label: "SSS", kind: "DEDUCTION", amount: 50 },
    { label: "PhilHealth", kind: "DEDUCTION", amount: 30 },
    { label: "Pag-IBIG savings", kind: "SAVINGS", amount: 20 },
    { label: "Zero line", kind: "DEDUCTION", amount: 0 },
  ] });
  const s = summarizeYear([d1]);
  assert.equal(s.deductions, 200);
  assert.equal(s.gross, 1000);
  assert.equal(s.net, 800);
});
