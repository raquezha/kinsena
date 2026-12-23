import type { PayslipLineKind } from "./types";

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

/** True when a saved line label matches one of the preset pills (so it is not custom). */
export function isPresetPayslipLabel(label: string, extraLabels: string[] = []): boolean {
  const key = label.trim().toLowerCase();
  return [...PAYSLIP_QUICK_CHIPS.map((c) => c.label), ...extraLabels].some(
    (l) => l.toLowerCase() === key,
  );
}
