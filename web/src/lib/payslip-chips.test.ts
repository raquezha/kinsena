import assert from "node:assert/strict";
import { test } from "node:test";
import { PAYSLIP_QUICK_CHIPS, isPresetPayslipLabel } from "./payslip-chips.ts";
import { collectBasicRows } from "./thirteenth-forecast.ts";
import type { PaydayDetail } from "./types.ts";

const kindOf = (label: string) => PAYSLIP_QUICK_CHIPS.find((c) => c.label === label)?.kind;

test("payslip pills include the TOTAL ADJUSTMENTS items as earnings", () => {
  for (const label of [
    "Additional Pay",
    "Tax Refund",
    "Meal Allowance",
    "Communication Allowance",
    "Holiday Pay",
    "Reimbursement",
  ]) {
    assert.equal(kindOf(label), "EARNING", label);
  }
});

test("tax refund is an earning, not confused with withheld tax", () => {
  assert.equal(kindOf("Tax Refund"), "EARNING");
  assert.equal(kindOf("Withheld Tax"), "DEDUCTION");
});

test("pill labels are unique and keep the original deduction pills", () => {
  const labels = PAYSLIP_QUICK_CHIPS.map((c) => c.label.toLowerCase());
  assert.equal(new Set(labels).size, labels.length);
  for (const label of ["Basic Salary", "Withheld Tax", "SSS", "PhilHealth", "HDMF", "Late/Undertime"]) {
    assert.ok(PAYSLIP_QUICK_CHIPS.some((c) => c.label === label), label);
  }
  assert.equal(kindOf("HDMF MP2"), "SAVINGS");
  assert.equal(kindOf("Late/Undertime"), "DEDUCTION");
});

test("new adjustment labels count as presets, unknown labels stay custom", () => {
  assert.equal(isPresetPayslipLabel("  tax refund "), true);
  assert.equal(isPresetPayslipLabel("Communication Allowance"), true);
  assert.equal(isPresetPayslipLabel("13th Month Pay", ["13th Month Pay"]), true);
  assert.equal(isPresetPayslipLabel("Rice subsidy"), false);
});

test("adjustments and allowances never count as basic pay for the 13th month", () => {
  const P = 100;
  const breakdown = [
    { label: "Basic Salary", kind: "EARNING" as const, amount: 26_100 * P },
    { label: "Additional Pay", kind: "EARNING" as const, amount: 6_000 * P },
    { label: "Tax Refund", kind: "EARNING" as const, amount: 1_563_07 },
    { label: "Meal Allowance", kind: "EARNING" as const, amount: 1_500 * P },
    { label: "Communication Allowance", kind: "EARNING" as const, amount: 1_000 * P },
    { label: "Holiday Pay", kind: "EARNING" as const, amount: 800 * P },
    { label: "Reimbursement", kind: "EARNING" as const, amount: 500 * P },
  ];
  const detail = {
    payday: { id: 1, isClosed: true, payDate: "2026-12-15" },
    items: [],
    incomes: [
      { id: 1, paydayId: 1, amount: 30_000 * P, source: "SALARY", note: null, receivedAt: "2026-12-15", breakdown },
    ],
  } as unknown as PaydayDetail;
  const rows = collectBasicRows([detail]);
  assert.equal(rows.length, 1);
  assert.equal(rows[0].basic, 26_100 * P);
  assert.equal(rows[0].earned, 26_100 * P);
});
