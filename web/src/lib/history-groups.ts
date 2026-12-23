/** Grouping helpers for the Finished paydays list on History → Overview. */

export type HistoryGroupInput = {
  id: number;
  payDate: string;
};

export type PaydayMonthGroup<T extends HistoryGroupInput> = {
  /** "YYYY-MM" */
  key: string;
  /** e.g. "December 2026" */
  label: string;
  year: string;
  count: number;
  /** Sum of received amounts for the month, in cents. */
  total: number;
  items: T[];
};

const MONTHS = [
  "January", "February", "March", "April", "May", "June",
  "July", "August", "September", "October", "November", "December",
];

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

/**
 * Group paydays into months, newest month first, optionally limited to one year ("all" = every year).
 * `amountOf` supplies each payday's received amount so totals match the rows.
 */
export function groupPaydaysByMonth<T extends HistoryGroupInput>(
  paydays: readonly T[],
  year: string | "all" = "all",
  amountOf: (p: T) => number = () => 0,
): PaydayMonthGroup<T>[] {
  const groups: PaydayMonthGroup<T>[] = [];
  const byKey = new Map<string, PaydayMonthGroup<T>>();
  for (const p of sortNewestFirst(paydays)) {
    const y = p.payDate.slice(0, 4);
    if (year !== "all" && y !== year) continue;
    const key = p.payDate.slice(0, 7);
    let g = byKey.get(key);
    if (!g) {
      const m = Number(p.payDate.slice(5, 7));
      const label = m >= 1 && m <= 12 ? `${MONTHS[m - 1]} ${y}` : key;
      g = { key, label, year: y, count: 0, total: 0, items: [] };
      byKey.set(key, g);
      groups.push(g);
    }
    g.items.push(p);
    g.count += 1;
    const amt = amountOf(p);
    if (Number.isFinite(amt)) g.total += amt;
  }
  return groups;
}

/** Keys of the newest `count` month groups, which start expanded. */
export function defaultOpenMonthKeys(
  groups: readonly { key: string }[],
  count = 2,
): Set<string> {
  const n = Number.isFinite(count) ? Math.max(0, Math.floor(count)) : 0;
  return new Set(groups.slice(0, n).map((g) => g.key));
}
