import type { PayslipLineKind } from "./types";

// Canonical label shared with the 13th month helpers (THIRTEENTH_LABEL in thirteenth.ts).
const THIRTEENTH_LABEL = "13th Month Pay";

export interface PayslipChip {
  label: string;
  kind: PayslipLineKind;
}

/**
 * Quick-add pills for the payslip breakdown editors (past payslip sheet and the
 * Past payslip import sheet). Earnings follow the payslip order: total basic pay,
 * then the TOTAL ADJUSTMENTS block (additional pay, tax refund, allowances,
 * holiday pay, reimbursement).
 */
export const PAYSLIP_QUICK_CHIPS: PayslipChip[] = [
  { label: "Basic Salary", kind: "EARNING" },
  { label: "Additional Pay", kind: "EARNING" },
  { label: "Tax Refund", kind: "EARNING" },
  { label: "Meal Allowance", kind: "EARNING" },
  { label: "Communication Allowance", kind: "EARNING" },
  { label: "Holiday Pay", kind: "EARNING" },
  { label: "Reimbursement", kind: "EARNING" },
  { label: "Withheld Tax", kind: "DEDUCTION" },
  { label: "SSS", kind: "DEDUCTION" },
  { label: "PhilHealth", kind: "DEDUCTION" },
  { label: "HDMF", kind: "DEDUCTION" },
  { label: "HDMF MP2", kind: "SAVINGS" },
  { label: "Late/Undertime", kind: "DEDUCTION" },
];

const THIRTEENTH_CHIP: PayslipChip = { label: THIRTEENTH_LABEL, kind: "EARNING" };

/**
 * Pills for one payslip editor. 13th month slips lead with 13th Month Pay in place
 * of Basic Salary; every other slip offers 13th Month Pay after the other earnings.
 */
export function payslipQuickChips(isThirteenthSlip: boolean): PayslipChip[] {
  if (isThirteenthSlip) {
    return [THIRTEENTH_CHIP, ...PAYSLIP_QUICK_CHIPS.filter((c) => c.label !== "Basic Salary")];
  }
  const afterEarnings = PAYSLIP_QUICK_CHIPS.findIndex((c) => c.kind !== "EARNING");
  const chips = [...PAYSLIP_QUICK_CHIPS];
  chips.splice(afterEarnings < 0 ? chips.length : afterEarnings, 0, THIRTEENTH_CHIP);
  return chips;
}

/** True when a saved line label matches one of the preset pills (so it is not custom). */
export function isPresetPayslipLabel(label: string, extraLabels: string[] = []): boolean {
  const key = label.trim().toLowerCase();
  return [...PAYSLIP_QUICK_CHIPS.map((c) => c.label), THIRTEENTH_LABEL, ...extraLabels].some(
    (l) => l.toLowerCase() === key,
  );
}
