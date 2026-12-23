/** List helpers for the Finished paydays list on History → Overview (year pills + a short flat list). */

export type HistoryGroupInput = {
  id: number;
  payDate: string;
};

/** How many paydays the list shows before "Show all". */
export const HISTORY_INITIAL_COUNT = 6;

function dateKey(p: HistoryGroupInput): string {
  return p.payDate.slice(0, 10);
}

/** Newest first by pay date; ties fall back to higher id first. Returns a new array. */
function sortNewestFirst<T extends HistoryGroupInput>(paydays: readonly T[]): T[] {
  return [...paydays].sort((a, b) => {
    const d = dateKey(b).localeCompare(dateKey(a));
    return d !== 0 ? d : b.id - a.id;
  });
}

/** Unique years present in the paydays, newest first (e.g. ["2026", "2025"]). */
export function extractHistoryYears(paydays: readonly HistoryGroupInput[]): string[] {
  const years = new Set<string>();
  for (const p of paydays) {
    const y = p.payDate.slice(0, 4);
    if (/^\d{4}$/.test(y)) years.add(y);
  }
  return [...years].sort((a, b) => b.localeCompare(a));
}

/** Paydays for one year ("all" = every year), newest first. */
export function filterPaydaysByYear<T extends HistoryGroupInput>(
  paydays: readonly T[],
  year: string | "all" = "all",
): T[] {
  const sorted = sortNewestFirst(paydays);
  return year === "all" ? sorted : sorted.filter((p) => p.payDate.slice(0, 4) === year);
}

export type PaydayWindow<T> = {
  /** Rows to render, newest first. */
  items: T[];
  /** Size of the whole filtered list. */
  total: number;
  /** How many rows "Show all" would reveal. */
  hidden: number;
  /** True when there are more rows than the initial window, so the toggle should render. */
  canToggle: boolean;
};

/** The latest `limit` paydays, or the full list when `expanded`. Expects the list newest first. */
export function windowPaydays<T>(
  sortedPaydays: readonly T[],
  expanded: boolean,
  limit = HISTORY_INITIAL_COUNT,
): PaydayWindow<T> {
  const n = Number.isFinite(limit) ? Math.max(1, Math.floor(limit)) : HISTORY_INITIAL_COUNT;
  const total = sortedPaydays.length;
  const canToggle = total > n;
  const items = canToggle && !expanded ? sortedPaydays.slice(0, n) : [...sortedPaydays];
  return { items, total, hidden: canToggle ? total - n : 0, canToggle };
}
