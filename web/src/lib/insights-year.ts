/** Year scoping and year-over-year math for History → Insights. Pure helpers, no UI imports. */
import { effectiveItemAmount } from "./item-amount.ts";
import type { PaydayDetail } from "./types.ts";

type YearInput = { id: number; payDate: string };

/** Years that have closed paydays, newest first (e.g. ["2026", "2025"]). */
export function deriveInsightYears(paydays: readonly YearInput[]): string[] {
  const years = new Set<string>();
  for (const p of paydays) {
    const y = p.payDate.slice(0, 4);
    if (/^\d{4}$/.test(y)) years.add(y);
  }
  return [...years].sort((a, b) => b.localeCompare(a));
}

/** The selected year when it still exists, otherwise the latest year with data (null when there is none). */
export function resolveInsightYear(years: readonly string[], selected: string | null): string | null {
  if (selected !== null && years.includes(selected)) return selected;
  return years[0] ?? null;
}

/** Closed paydays that belong to one calendar year, newest first. */
export function scopePaydaysToYear<T extends YearInput>(paydays: readonly T[], year: string | null): T[] {
  if (year === null) return [];
  return paydays
    .filter((p) => p.payDate.slice(0, 4) === year)
    .sort((a, b) => {
      const d = b.payDate.slice(0, 10).localeCompare(a.payDate.slice(0, 10));
      return d !== 0 ? d : b.id - a.id;
    });
}

/** The latest `limit` closed paydays regardless of year, for the live "Right now" cards. */
export function latestPaydays<T extends YearInput>(paydays: readonly T[], limit = 24): T[] {
  return [...paydays]
    .sort((a, b) => {
      const d = b.payDate.slice(0, 10).localeCompare(a.payDate.slice(0, 10));
      return d !== 0 ? d : b.id - a.id;
    })
    .slice(0, Math.max(0, limit));
}

/** Pay dates from this month-day onward count as a full year: a payday in the last days of December. */
const FULL_YEAR_FROM = "12-20";

export interface PriorPeriod<T> {
  paydays: T[];
  /** True when the selected year is still in progress, so the prior year was cut to the same point. */
  ytd: boolean;
}

/**
 * Prior-year paydays to compare against. A finished year compares with the whole prior year; the latest year,
 * when it is still running (no payday in the last days of December), compares with the prior year up to the same
 * month and day, so a half year is never set against a full one.
 */
export function priorYearPeriod<T extends YearInput>(
  selected: readonly YearInput[],
  prior: readonly T[],
  isLatestYear: boolean,
): PriorPeriod<T> {
  if (!isLatestYear || selected.length === 0) return { paydays: [...prior], ytd: false };
  const last = selected.reduce((m, p) => (p.payDate.slice(5, 10) > m ? p.payDate.slice(5, 10) : m), "");
  if (last >= FULL_YEAR_FROM) return { paydays: [...prior], ytd: false };
  const kept = prior.filter((p) => p.payDate.slice(5, 10) <= last);
  return { paydays: kept, ytd: kept.length < prior.length };
}

/** The calendar year right before `year`, only when it has closed paydays. */
export function previousInsightYear(years: readonly string[], year: string | null): string | null {
  if (year === null) return null;
  const prev = String(Number(year) - 1);
  return years.includes(prev) ? prev : null;
}

export interface YearSummary {
  /** Closed paydays counted in the summary. */
  paydays: number;
  gross: number;
  net: number;
  /** Tax and government deductions (every DEDUCTION payslip line). */
  deductions: number;
  /** Average share kept free per routed payday, in percent with one decimal; null when nothing was routed. */
  freeRate: number | null;
}

/** Totals for one year of closed payday details. Mirrors the Payslip breakdown and Kept free cards. */
export function summarizeYear(details: readonly PaydayDetail[]): YearSummary {
  let gross = 0;
  let net = 0;
  let deductions = 0;
  let rateSum = 0;
  let rateCount = 0;
  for (const d of details) {
    let received = 0;
    for (const inc of d.incomes) {
      received += inc.amount;
      net += inc.amount;
      const lines = (inc.breakdown ?? []).filter((l) => l.amount > 0);
      if (lines.length === 0) {
        gross += inc.grossAmount && inc.grossAmount > 0 ? inc.grossAmount : inc.amount;
        continue;
      }
      let earnings = 0;
      let slipDeductions = 0;
      let slipSavings = 0;
      for (const l of lines) {
        if (l.kind === "EARNING") earnings += l.amount;
        else if (l.kind === "DEDUCTION") slipDeductions += l.amount;
        else if (l.kind === "SAVINGS") slipSavings += l.amount;
      }
      deductions += slipDeductions;
      if (inc.grossAmount && inc.grossAmount > 0) gross += inc.grossAmount;
      else gross += earnings > 0 ? earnings : inc.amount + slipDeductions + slipSavings;
    }
    if (d.incomes.length === 0) {
      received = d.payday.receivedAmount ?? 0;
      net += received;
      gross += received;
    }
    if (d.items.some(i => i.isDone && i.decision !== "SKIPPED") && received > 0) {
      const routed = d.items.filter((i) => i.isDone && i.decision !== "SKIPPED").reduce((s, i) => s + effectiveItemAmount(i), 0);
      const free = Math.max(0, received - routed);
      rateSum += Math.round((free / received) * 1000) / 10;
      rateCount += 1;
    }
  }
  return {
    paydays: details.length,
    gross,
    net,
    deductions,
    freeRate: rateCount > 0 ? Math.round((rateSum / rateCount) * 10) / 10 : null,
  };
}

/** Percent change from `prev` to `cur` with one decimal; null when there is no usable baseline. */
export function pctChange(cur: number, prev: number): number | null {
  if (!Number.isFinite(cur) || !Number.isFinite(prev) || prev <= 0) return null;
  return Math.round(((cur - prev) / prev) * 1000) / 10;
}

/** Percentage-point change with one decimal; null when either side is missing. */
export function ptsChange(cur: number | null, prev: number | null): number | null {
  if (cur === null || prev === null) return null;
  return Math.round((cur - prev) * 10) / 10;
}

export type DeltaTone = "up" | "down" | "flat";

export interface YearDelta {
  /** Short badge copy, e.g. "+8.4% vs 2025" or "+2.1 pts vs 2025". */
  text: string;
  tone: DeltaTone;
}

/** Badge copy for a change; null hides the badge. */
export function formatYearDelta(change: number | null, unit: "%" | "pts", prevLabel: string): YearDelta | null {
  if (change === null || !Number.isFinite(change)) return null;
  const tone: DeltaTone = change > 0 ? "up" : change < 0 ? "down" : "flat";
  const sign = change > 0 ? "+" : change < 0 ? "\u2212" : "";
  const num = Math.abs(change).toFixed(1);
  return { text: `${sign}${num}${unit === "pts" ? " pts" : "%"} vs ${prevLabel}`, tone };
}

export interface YearSummaryDeltas {
  gross: YearDelta | null;
  net: YearDelta | null;
  deductions: YearDelta | null;
  freeRate: YearDelta | null;
}

/** YoY badges for each metric. Every badge is null when there is no previous year. */
export function summaryDeltas(
  cur: YearSummary,
  prev: YearSummary | null,
  prevYear: string | null,
  ytd = false,
): YearSummaryDeltas {
  if (!prev || prevYear === null || prev.paydays === 0) {
    return { gross: null, net: null, deductions: null, freeRate: null };
  }
  const label = ytd ? `${prevYear} YTD` : prevYear;
  return {
    gross: formatYearDelta(pctChange(cur.gross, prev.gross), "%", label),
    net: formatYearDelta(pctChange(cur.net, prev.net), "%", label),
    deductions: formatYearDelta(pctChange(cur.deductions, prev.deductions), "%", label),
    freeRate: formatYearDelta(ptsChange(cur.freeRate, prev.freeRate), "pts", label),
  };
}

export interface MonthlyTotal {
  key: string;
  label: string;
  received: number;
  routed: number;
  /** Null when any payday in the month has unknown routing details. Preserves 0 and negative values. */
  free: number | null;
  freeUnknown: boolean;
  count: number;
}

/** Month rows oldest to newest. `limit` keeps the latest N months; omit it to keep every month. */
export function buildMonthlyTotals(
  points: ReadonlyArray<{ payday: { payDate: string }; received: number; routed: number; freeUnknown?: boolean }>,
  limit?: number,
): MonthlyTotal[] {
  const map = new Map<string, MonthlyTotal>();
  for (const pt of points) {
    const key = pt.payday.payDate.slice(0, 7);
    const dt = new Date(`${key}-01T00:00:00`);
    const label = Number.isNaN(dt.getTime()) ? key : dt.toLocaleDateString("en-US", { month: "short" });
    const prev = map.get(key) ?? {
      key,
      label,
      received: 0,
      routed: 0,
      free: 0,
      freeUnknown: false,
      count: 0,
    };
    prev.received += pt.received;
    prev.routed += pt.routed;
    prev.count += 1;
    if (pt.freeUnknown) {
      prev.freeUnknown = true;
      prev.free = null;
    } else if (!prev.freeUnknown) {
      prev.free = prev.received - prev.routed;
    }
    map.set(key, prev);
  }
  const list = [...map.values()].sort((a, b) => a.key.localeCompare(b.key));
  return limit === undefined ? list : list.slice(-Math.max(0, limit));
}
