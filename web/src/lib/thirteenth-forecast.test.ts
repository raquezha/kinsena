import assert from "node:assert/strict";
import { test } from "node:test";
import {
  buildThirteenthSchedule,
  collectBasicRows,
  detectBasicChange,
  estimateNextThirteenth,
  planNextThirteenth,
  TAX_FREE_BONUS_CEILING,
  type BasicRow,
  type ThirteenthSlip,
} from "./thirteenth-forecast.ts";
import type { PaydayDetail, PaydayIncome } from "./types.ts";

const PESO = 100;

function slip(date: string, index: number, gross: number, net: number): ThirteenthSlip {
  const [y, m] = date.split("-").map(Number);
  return {
    date,
    year: y,
    month: m - 1,
    note: `13th Month Pay ${index}/2`,
    net,
    gross,
    tax: gross - net,
    index,
    total: 2,
    hasRouting: false,
    routedShare: 0,
    freeShare: net,
  };
}

function row(date: string, basic: number, earned = basic): BasicRow {
  return { date, basic: basic * PESO, earned: earned * PESO };
}

/** Twelve semi-monthly paydays after the Dec 14 slip, all at the same basic. */
function cycleRows(count: number, basic: number): BasicRow[] {
  const dates = [
    "2026-12-29", "2027-01-14", "2027-01-29", "2027-02-12", "2027-02-26", "2027-03-15",
    "2027-03-30", "2027-04-15", "2027-04-29", "2027-05-14", "2027-05-28", "2027-06-15",
  ];
  return dates.slice(0, count).map((d) => row(d, basic));
}

const slips = [
  slip("2026-06-04", 1, 23_263_50, 20_463_50),
  slip("2026-12-14", 2, 23_250_17, 20_450_17),
];
const NOW = new Date(2026, 11, 23);
const OLD_ROWS = [row("2026-12-14", 26_000)];

test("schedule finds the next unlogged slot and carries its month and year", () => {
  const s = buildThirteenthSchedule(slips, 1, NOW);
  assert.equal(s.nextSlot?.label, "June 2027");
  assert.equal(s.nextSlot?.year, 2027);
  assert.equal(s.nextSlot?.month, 5);
  assert.equal(s.latestYear, 2026);
  assert.equal(s.loggedLatestYear, 2);
});

test("schedule has no next slot without slips or without an estimate", () => {
  assert.equal(buildThirteenthSchedule([], 100, NOW).nextSlot, null);
  assert.equal(buildThirteenthSchedule(slips, 0, NOW).nextSlot, null);
});

test("schedule infers the second half-year slot from a 1/2 installment", () => {
  const s = buildThirteenthSchedule([slips[0]], 1, new Date(2026, 6, 1));
  assert.equal(s.nextSlot?.label, "December 2026");
});

test("schedule uses the current year's logged slots even for a single full payout", () => {
  const full: ThirteenthSlip = { ...slip("2026-12-14", 1, 50_000_00, 45_000_00), total: 1, index: 1 };
  const s = buildThirteenthSchedule([full], 1, new Date(2027, 0, 5));
  assert.equal(s.nextSlot?.label, "December 2027");
});

test("collectBasicRows takes basic pay and subtracts late, undertime, and absences", () => {
  const income = (id: number, date: string, lines: PaydayIncome["breakdown"], source: PaydayIncome["source"] = "SALARY"): PaydayIncome => ({
    id, paydayId: id, amount: 1, source, note: null, receivedAt: date, breakdown: lines, createdAt: 0,
  });
  const details = [
    {
      incomes: [
        income(1, "2027-01-29", [
          { label: "Basic Salary", kind: "EARNING", amount: 26_000_00 },
          { label: "Late/Undertime", kind: "DEDUCTION", amount: 500_00 },
          { label: "Absences", kind: "DEDUCTION", amount: 1_000_00 },
          { label: "Withholding Tax", kind: "DEDUCTION", amount: 900_00 },
        ]),
        income(2, "2027-01-14", [{ label: " basic salary ", kind: "EARNING", amount: 26_000_00 }]),
        income(3, "2027-02-12", [{ label: "Overtime", kind: "EARNING", amount: 400_00 }]),
        income(4, "2027-02-14", null),
        income(5, "2027-02-15", [{ label: "Basic Salary", kind: "EARNING", amount: 1_00 }], "OTHER"),
        income(6, "2027-02-16", [
          { label: "Basic Salary", kind: "EARNING", amount: 100_00 },
          { label: "Absences", kind: "DEDUCTION", amount: 500_00 },
        ]),
      ],
    },
  ] as unknown as PaydayDetail[];
  const rows = collectBasicRows(details);
  assert.deepEqual(
    rows.map((r) => [r.date, r.basic, r.earned]),
    [
      ["2027-01-14", 26_000_00, 26_000_00],
      ["2027-01-29", 26_000_00, 24_500_00],
      ["2027-02-16", 100_00, 0],
    ],
  );
});

test("detectBasicChange reports the latest rate change only", () => {
  assert.equal(detectBasicChange([]), null);
  assert.equal(detectBasicChange([row("2027-01-01", 100)]), null);
  assert.equal(detectBasicChange([row("2027-01-01", 100), row("2027-01-15", 100)]), null);
  const change = detectBasicChange([
    row("2027-01-01", 100),
    row("2027-01-15", 110),
    row("2027-01-30", 120),
    row("2027-02-14", 120),
  ]);
  assert.deepEqual(change, { from: 110 * PESO, to: 120 * PESO, date: "2027-01-30" });
});

const base = {
  slips,
  slotMonths: new Set([5, 11]),
  loggedKeys: new Set(["2026-5", "2026-11"]),
  nextSlot: { year: 2027, month: 5 },
};

test("before any new-cycle slip the estimate is one payday of latest basic, gross", () => {
  const est = estimateNextThirteenth({ ...base, rows: OLD_ROWS })!;
  assert.equal(est.windowStart, "2026-12-14");
  assert.equal(est.paydaysPerInstallment, 12);
  assert.equal(est.loggedPaydays, 0);
  assert.equal(est.remainingPaydays, 12);
  assert.equal(est.earnedSoFar, 0);
  assert.equal(est.latestBasic, 26_000_00);
  assert.equal(est.estGross, 26_000_00);
});

test("a raise moves the estimate on the very next payslip", () => {
  const before = estimateNextThirteenth({ ...base, rows: [...OLD_ROWS, ...cycleRows(2, 26_000)] })!;
  const raised = estimateNextThirteenth({
    ...base,
    rows: [...OLD_ROWS, ...cycleRows(2, 26_000), row("2027-02-12", 30_000)],
  })!;
  assert.equal(before.estGross, 26_000_00);
  assert.equal(raised.loggedPaydays, 3);
  assert.equal(raised.earnedSoFar, Math.round((26_000_00 * 2 + 30_000_00) / 12));
  assert.equal(raised.estGross, Math.round((26_000_00 * 2 + 30_000_00 + 9 * 30_000_00) / 12));
  assert.deepEqual(raised.basicChange, { from: 26_000_00, to: 30_000_00, date: "2027-02-12" });
});

test("a raise on the first payday of the cycle is compared with the previous rate", () => {
  const est = estimateNextThirteenth({
    ...base,
    rows: [row("2026-12-01", 26_000), row("2026-12-29", 28_000)],
  })!;
  assert.deepEqual(est.basicChange, { from: 26_000_00, to: 28_000_00, date: "2026-12-29" });
});

test("a raise that happened before the cycle is not reported as a change", () => {
  const est = estimateNextThirteenth({
    ...base,
    rows: [row("2026-09-01", 24_000), row("2026-10-01", 26_000), ...cycleRows(2, 26_000)],
  })!;
  assert.equal(est.basicChange, null);
});

test("unpaid late, undertime, and absences lower what has been earned", () => {
  const est = estimateNextThirteenth({
    ...base,
    rows: [row("2027-01-14", 26_000, 25_000), row("2027-01-29", 26_000)],
  })!;
  assert.equal(est.earnedBasic, 51_000_00);
  assert.equal(est.estGross, Math.round((51_000_00 + 10 * 26_000_00) / 12));
});

test("slips before the last 13th month installment never count toward the new cycle", () => {
  const est = estimateNextThirteenth({
    ...base,
    rows: [row("2026-12-13", 20_000), row("2026-12-14", 20_000), row("2026-12-29", 26_000)],
  })!;
  assert.equal(est.loggedPaydays, 1);
});

test("a full cycle of logged paydays leaves nothing to project", () => {
  const rows = [...cycleRows(12, 26_000), row("2027-06-30", 26_000)];
  const est = estimateNextThirteenth({ ...base, rows })!;
  assert.equal(est.loggedPaydays, 12);
  assert.equal(est.remainingPaydays, 0);
  assert.equal(est.estGross, 26_000_00);
});

test("net follows the last slip's withholding rate and labels it so", () => {
  const est = estimateNextThirteenth({ ...base, rows: OLD_ROWS })!;
  assert.equal(est.netBasis, "last-slip-rate");
  assert.ok(Math.abs(est.taxRate - 2_800_00 / 26_000_00) < 0.02);
  const rate = (23_250_17 - 20_450_17) / 23_250_17;
  assert.equal(est.estNet, Math.round(est.estGross * (1 - rate)));
});

test("without observed withholding, net is gross up to the 90k ceiling", () => {
  const untaxed = [slip("2026-06-04", 1, 20_000_00, 20_000_00), slip("2026-12-14", 2, 20_000_00, 20_000_00)];
  const est = estimateNextThirteenth({ ...base, slips: untaxed, rows: OLD_ROWS })!;
  assert.equal(est.netBasis, "tax-free");
  assert.equal(est.estNet, est.estGross);
  assert.equal(est.taxableExcess, 0);
});

test("above the 90k ceiling with no observed withholding net is unknown, excess is reported", () => {
  const untaxed = [slip("2026-06-04", 1, 20_000_00, 20_000_00), slip("2026-12-14", 2, 20_000_00, 20_000_00)];
  const est = estimateNextThirteenth({
    ...base,
    slips: untaxed,
    rows: [row("2026-12-14", 60_000)],
  })!;
  assert.equal(est.netBasis, "over-ceiling");
  assert.equal(est.estNet, null);
  assert.equal(est.projectedAnnualBonuses, 2 * 60_000_00 + 0);
  assert.equal(est.taxableExcess, est.projectedAnnualBonuses - TAX_FREE_BONUS_CEILING);
});

test("the annual projection counts slips already logged in the target year", () => {
  const withJune = [...slips, slip("2027-06-04", 1, 26_000_00, 23_000_00)];
  const est = estimateNextThirteenth({
    ...base,
    slips: withJune,
    loggedKeys: new Set(["2026-5", "2026-11", "2027-5"]),
    rows: OLD_ROWS,
    nextSlot: { year: 2027, month: 11 },
  })!;
  assert.equal(est.projectedAnnualBonuses, 26_000_00 + est.estGross);
});

test("no payslip basic data means no estimate", () => {
  assert.equal(estimateNextThirteenth({ ...base, rows: [] }), null);
});

test("a single yearly payout window is a full 24 paydays", () => {
  const est = estimateNextThirteenth({
    ...base,
    slotMonths: new Set([11]),
    rows: OLD_ROWS,
    nextSlot: { year: 2027, month: 11 },
  })!;
  assert.equal(est.paydaysPerInstallment, 24);
  assert.equal(est.estGross, 26_000_00 * 2);
});

test("planNextThirteenth ties the schedule to the estimate", () => {
  const plan = planNextThirteenth(slips, OLD_ROWS, NOW);
  assert.equal(plan.nextSlot?.label, "June 2027");
  assert.equal(plan.nextSlot?.amount, plan.estimate?.estGross);
  const none = planNextThirteenth(slips, [], NOW);
  assert.equal(none.estimate, null);
  assert.equal(none.nextSlot, null);
  const noSlot = planNextThirteenth([], OLD_ROWS, NOW);
  assert.equal(noSlot.estimate, null);
});

test("with no slip logged yet every payslip counts and the default is two paydays a month", () => {
  const est = estimateNextThirteenth({
    ...base,
    slips: [],
    slotMonths: new Set([11]),
    loggedKeys: new Set<string>(),
    rows: [row("2026-12-01", 26_000)],
    nextSlot: { year: 2026, month: 11 },
  })!;
  assert.equal(est.windowStart, null);
  assert.equal(est.loggedPaydays, 1);
  assert.equal(est.taxRate, 0);
  assert.equal(est.netBasis, "tax-free");
});

test("a custom payday cadence changes the window length", () => {
  const est = estimateNextThirteenth({ ...base, rows: OLD_ROWS, paydaysPerMonth: 4 })!;
  assert.equal(est.paydaysPerInstallment, 24);
});

test("an empty slot set still yields a one-installment year", () => {
  const est = estimateNextThirteenth({ ...base, slotMonths: new Set<number>(), rows: OLD_ROWS })!;
  assert.equal(est.paydaysPerInstallment, 24);
});

test("a slip whose net exceeds its gross is not used for the tax rate", () => {
  const odd = [slip("2026-06-04", 1, 20_000_00, 20_000_00), { ...slip("2026-12-14", 2, 20_000_00, 21_000_00), tax: 0 }];
  const est = estimateNextThirteenth({ ...base, slips: odd, rows: OLD_ROWS })!;
  assert.equal(est.taxRate, 0);
});

test("a slip with zero gross is not used for the tax rate", () => {
  const zero = [{ ...slip("2026-12-14", 2, 0, 0), gross: 0, net: 0, tax: 0 }];
  const est = estimateNextThirteenth({ ...base, slips: zero, rows: OLD_ROWS })!;
  assert.equal(est.taxRate, 0);
});

test("slips logged out of date order still anchor on the newest one", () => {
  const reversed = [slips[1], slips[0]];
  const est = estimateNextThirteenth({ ...base, slips: reversed, rows: OLD_ROWS })!;
  assert.equal(est.windowStart, "2026-12-14");
});
