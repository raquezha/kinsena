import type { PaydayDetail } from "./types";

/** Statutory ceiling for tax-exempt 13th month pay and other benefits (TRAIN Law, RA 10963), in cents. */
export const TAX_FREE_BONUS_CEILING = 90_000_00;

export interface ThirteenthSlip {
  date: string;
  year: number;
  month: number; // 0 based
  note: string;
  net: number;
  gross: number;
  tax: number;
  index: number | null;
  total: number | null;
  hasRouting: boolean;
  routedShare: number;
  freeShare: number;
}

export interface BasicRow {
  date: string;
  /** Contractual basic pay of the payday, before late, undertime, or absence deductions. */
  basic: number;
  /** Basic pay actually earned: basic minus late, undertime, and absence deductions. */
  earned: number;
}

export interface BasicChange {
  from: number;
  to: number;
  date: string;
}

export interface NextSlot {
  label: string;
  amount: number;
  year: number;
  month: number; // 0 based
}

const BASIC_LABEL = "basic salary";
const BASIC_REDUCTION = /late|undertime|absen|lwop|leave without pay|tardi/i;

/** Basic pay rows from logged salary payslips, oldest first. */
export function collectBasicRows(details: PaydayDetail[]): BasicRow[] {
  const rows: BasicRow[] = [];
  for (const d of details) {
    for (const inc of d.incomes) {
      if (inc.source !== "SALARY") continue;
      const lines = inc.breakdown ?? [];
      const basic = lines
        .filter((l) => l.kind === "EARNING" && l.label.trim().toLowerCase() === BASIC_LABEL)
        .reduce((s, l) => s + l.amount, 0);
      if (basic <= 0) continue;
      const reduction = lines
        .filter((l) => l.kind === "DEDUCTION" && BASIC_REDUCTION.test(l.label))
        .reduce((s, l) => s + Math.max(0, l.amount), 0);
      rows.push({ date: inc.receivedAt, basic, earned: Math.max(0, basic - reduction) });
    }
  }
  return rows.sort((a, b) => a.date.localeCompare(b.date));
}

/** Most recent basic rate that differs from the one before it, within the rows given. */
export function detectBasicChange(rows: BasicRow[]): BasicChange | null {
  for (let i = rows.length - 1; i > 0; i--) {
    if (rows[i].basic !== rows[i - 1].basic) {
      return { from: rows[i - 1].basic, to: rows[i].basic, date: rows[i].date };
    }
  }
  return null;
}

function monthLabel(year: number, month: number): string {
  return new Date(year, month, 1).toLocaleDateString("en-US", { month: "long", year: "numeric" });
}

export function buildThirteenthSchedule(
  slips: ThirteenthSlip[],
  estInstallment: number,
  now: Date = new Date(),
): {
  latestYear: number;
  slotMonths: Set<number>;
  loggedKeys: Set<string>;
  loggedLatestYear: number;
  nextSlot: NextSlot | null;
} {
  const latestYear = slips.reduce((y, x) => Math.max(y, x.year), 0);
  const slotMonths = new Set<number>();
  for (const sl of slips) {
    if (sl.year !== latestYear) continue;
    slotMonths.add(sl.month);
    if (sl.total === 2) slotMonths.add((sl.month + 6) % 12);
  }
  const loggedKeys = new Set(slips.map((sl) => `${sl.year}-${sl.month}`));
  const loggedLatestYear = slips.filter((sl) => sl.year === latestYear).length;

  let nextSlot: NextSlot | null = null;
  if (slips.length > 0 && estInstallment > 0) {
    for (let i = 0; i <= 12 && !nextSlot; i++) {
      const dt = new Date(now.getFullYear(), now.getMonth() + i, 1);
      const y = dt.getFullYear();
      const m = dt.getMonth();
      if (slotMonths.has(m) && !loggedKeys.has(`${y}-${m}`)) {
        nextSlot = { label: monthLabel(y, m), amount: estInstallment, year: y, month: m };
      }
    }
  }

  return { latestYear, slotMonths, loggedKeys, loggedLatestYear, nextSlot };
}

export type NetBasis = "last-slip-rate" | "tax-free" | "over-ceiling";

export interface ThirteenthEstimate {
  /** Date of the last logged 13th month slip; the accrual window opens after it. */
  windowStart: string | null;
  paydaysPerInstallment: number;
  loggedPaydays: number;
  remainingPaydays: number;
  /** Sum of basic pay actually earned in the window so far. */
  earnedBasic: number;
  /** earnedBasic / 12, the part of the next installment already accrued. */
  earnedSoFar: number;
  latestBasic: number;
  /** Gross installment: earnedSoFar + remainingPaydays * latestBasic / 12. */
  estGross: number;
  /** Net after the last slip's withholding rate, or gross when tax-free. Null when unknowable. */
  estNet: number | null;
  netBasis: NetBasis;
  taxRate: number;
  projectedAnnualBonuses: number;
  taxableExcess: number;
  basicChange: BasicChange | null;
}

/**
 * Next 13th month installment per PD 851: total basic salary actually earned divided by 12.
 * Paydays already logged since the previous installment count at what they really paid; the
 * rest use the latest basic pay, so a raise moves the estimate on the very next payslip.
 */
export function estimateNextThirteenth(input: {
  rows: BasicRow[];
  slips: ThirteenthSlip[];
  slotMonths: Set<number>;
  loggedKeys: Set<string>;
  nextSlot: { year: number; month: number };
  paydaysPerMonth?: number;
}): ThirteenthEstimate | null {
  const { rows, slips, slotMonths, loggedKeys, nextSlot } = input;
  if (rows.length === 0) return null;

  const perMonth = input.paydaysPerMonth ?? 2;
  const installmentsPerYear = Math.max(1, slotMonths.size);
  const paydaysPerInstallment = Math.max(1, Math.round((12 * perMonth) / installmentsPerYear));

  const lastSlip = slips.reduce<ThirteenthSlip | null>(
    (best, s) => (best === null || s.date > best.date ? s : best),
    null,
  );
  const windowStart = lastSlip?.date ?? null;
  const windowRows = windowStart ? rows.filter((r) => r.date > windowStart) : rows;

  const latestBasic = rows[rows.length - 1].basic;
  const loggedPaydays = Math.min(windowRows.length, paydaysPerInstallment);
  const counted = windowRows.slice(0, loggedPaydays);
  const remainingPaydays = paydaysPerInstallment - loggedPaydays;
  const earnedBasic = counted.reduce((s, r) => s + r.earned, 0);
  const earnedSoFar = Math.round(earnedBasic / 12);
  const estGross = Math.round((earnedBasic + remainingPaydays * latestBasic) / 12);

  const rated = lastSlip && lastSlip.gross > 0 && lastSlip.gross >= lastSlip.net ? lastSlip : null;
  const taxRate = rated ? rated.tax / rated.gross : 0;

  let loggedGrossInYear = 0;
  for (const s of slips) if (s.year === nextSlot.year) loggedGrossInYear += s.gross;
  let unloggedSlots = 0;
  for (const m of slotMonths) {
    if (m >= nextSlot.month && !loggedKeys.has(`${nextSlot.year}-${m}`)) unloggedSlots++;
  }
  const projectedAnnualBonuses = loggedGrossInYear + Math.max(1, unloggedSlots) * estGross;
  const taxableExcess = Math.max(0, projectedAnnualBonuses - TAX_FREE_BONUS_CEILING);

  let estNet: number | null;
  let netBasis: NetBasis;
  if (taxRate > 0) {
    estNet = Math.round(estGross * (1 - taxRate));
    netBasis = "last-slip-rate";
  } else if (taxableExcess === 0) {
    estNet = estGross;
    netBasis = "tax-free";
  } else {
    estNet = null;
    netBasis = "over-ceiling";
  }

  const firstInWindow = windowRows.length > 0 ? rows.indexOf(windowRows[0]) : rows.length;
  const basicChange = detectBasicChange(rows.slice(Math.max(0, firstInWindow - 1)));

  return {
    windowStart,
    paydaysPerInstallment,
    loggedPaydays,
    remainingPaydays,
    earnedBasic,
    earnedSoFar,
    latestBasic,
    estGross,
    estNet,
    netBasis,
    taxRate,
    projectedAnnualBonuses,
    taxableExcess,
    basicChange,
  };
}

/** Schedule, next slot, and the gross estimate for it, from logged slips and payslip basic rows. */
export function planNextThirteenth(
  slips: ThirteenthSlip[],
  rows: BasicRow[],
  now: Date = new Date(),
): {
  schedule: ReturnType<typeof buildThirteenthSchedule>;
  nextSlot: NextSlot | null;
  estimate: ThirteenthEstimate | null;
} {
  const schedule = buildThirteenthSchedule(slips, 1, now);
  const next = schedule.nextSlot;
  const estimate = next
    ? estimateNextThirteenth({
        rows,
        slips,
        slotMonths: schedule.slotMonths,
        loggedKeys: schedule.loggedKeys,
        nextSlot: next,
      })
    : null;
  return {
    schedule,
    nextSlot: next && estimate ? { ...next, amount: estimate.estGross } : null,
    estimate,
  };
}
