import type { Holiday, PayRule, PaydayCadence } from "./types";

const WEEKDAY_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;
const MONTH_NAMES = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
] as const;

export interface ScheduleSlot {
  year: number;
  month: number;
  monthName: string;
  cadence: PaydayCadence;
  scheduledDate: string;
  payDate: string;
  shifted: boolean;
  reason: string | null;
  locked: boolean;
  paydayId: number | null;
  extra?: boolean;
}

function parseIso(iso: string): { y: number; m: number; d: number } {
  const [y, m, d] = iso.slice(0, 10).split("-").map(Number);
  return { y, m, d };
}

function toIso(date: Date): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

function lastDayOfMonth(year: number, month: number): number {
  return new Date(year, month, 0).getDate();
}

function weekdayOf(iso: string): number {
  const { y, m, d } = parseIso(iso);
  return new Date(y, m - 1, d).getDay();
}

function addDays(iso: string, delta: number): string {
  const { y, m, d } = parseIso(iso);
  return toIso(new Date(y, m - 1, d + delta));
}

function shortDate(iso: string): string {
  const { y, m, d } = parseIso(iso);
  return new Date(y, m - 1, d).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });
}

function countsAsHoliday(kind: Holiday["kind"], rule: PayRule): boolean {
  return kind === "NATIONAL" ? rule.includeNationalHolidays : rule.includeLocalHolidays;
}

function holidaysOn(iso: string, holidays: Holiday[], rule: PayRule): Holiday[] {
  return holidays.filter((h) => h.date === iso && countsAsHoliday(h.kind, rule));
}

function isNonWorking(iso: string, rule: PayRule, holidays: Holiday[]): boolean {
  if (rule.weekendDays.includes(weekdayOf(iso))) return true;
  return holidaysOn(iso, holidays, rule).length > 0;
}

function computePayDate(scheduled: string, rule: PayRule, holidays: Holiday[]): string {
  if (!rule.shiftOnNonWorking) return scheduled;
  const step = rule.shift === "NEXT" ? 1 : -1;
  let current = scheduled;
  for (let i = 0; i < 366; i += 1) {
    if (!isNonWorking(current, rule, holidays)) return current;
    current = addDays(current, step);
  }
  return scheduled;
}

function moveReason(
  scheduled: string,
  actual: string,
  rule: PayRule,
  holidays: Holiday[],
): string | null {
  if (scheduled === actual) return null;
  const names: string[] = [];
  let weekend = false;
  const step = actual > scheduled ? 1 : -1;
  let current = scheduled;
  for (let i = 0; i < 366 && current !== actual; i += 1) {
    if (rule.weekendDays.includes(weekdayOf(current))) weekend = true;
    for (const h of holidaysOn(current, holidays, rule)) {
      if (!names.includes(h.name)) names.push(h.name);
    }
    current = addDays(current, step);
  }
  const causes: string[] = [];
  if (weekend) causes.push("weekend");
  if (names.length > 0) causes.push(names.join(", "));
  const from = `${WEEKDAY_SHORT[weekdayOf(scheduled)]} ${shortDate(scheduled)}`;
  const causeText = causes.join(", ") || "non-working day";
  return `Moved from ${from} (${causeText})`;
}

export function buildYearSchedule(
  year: number,
  rule: PayRule,
  holidays: Holiday[],
  byScheduledDate: Map<string, { id: number; payDate: string; isClosed: boolean }>,
): ScheduleSlot[] {
  const [d1, d2] = [...rule.daysOfMonth].sort((a, b) => a - b);
  const slots: ScheduleSlot[] = [];
  const usedIds = new Set<number>();
  const allEntriesById = new Map<number, { id: number; payDate: string; isClosed: boolean }>();
  for (const entry of byScheduledDate.values()) {
    allEntriesById.set(entry.id, entry);
  }
  const allEntries = Array.from(allEntriesById.values());
  const findNearby = (target: string, fallback: string) => {
    const exact = byScheduledDate.get(target);
    if (exact && !usedIds.has(exact.id)) return exact;
    const shifted = byScheduledDate.get(fallback);
    if (shifted && !usedIds.has(shifted.id)) return shifted;
    const targetMs = Date.parse(`${target}T00:00:00Z`);
    let best: { id: number; payDate: string; isClosed: boolean } | undefined;
    let bestDist = 4 * 86_400_000;
    for (const p of allEntries) {
      if (usedIds.has(p.id)) continue;
      const dist = Math.abs(Date.parse(`${p.payDate}T00:00:00Z`) - targetMs);
      if (dist < bestDist) {
        bestDist = dist;
        best = p;
      }
    }
    return best;
  };

  for (let month = 1; month <= 12; month += 1) {
    const last = lastDayOfMonth(year, month);
    const mid = toIso(new Date(year, month - 1, Math.min(d1, last)));
    const end = toIso(new Date(year, month - 1, Math.min(d2, last)));
    const raw: { cadence: PaydayCadence; date: string }[] =
      mid === end
        ? [{ cadence: "MONTH_END", date: end }]
        : [
            { cadence: "MID_MONTH", date: mid },
            { cadence: "MONTH_END", date: end },
          ];

    for (const item of raw) {
      const computed = computePayDate(item.date, rule, holidays);
      const existing = findNearby(item.date, computed);
      if (existing) usedIds.add(existing.id);
      const finalDate = existing?.payDate ?? computed;
      const reason =
        finalDate === item.date
          ? null
          : finalDate === computed
            ? moveReason(item.date, finalDate, rule, holidays)
            : `Scheduled ${WEEKDAY_SHORT[weekdayOf(item.date)]} ${shortDate(item.date)}`;
      slots.push({
        year,
        month,
        monthName: MONTH_NAMES[month - 1],
        cadence: item.cadence,
        scheduledDate: item.date,
        payDate: finalDate,
        shifted: finalDate !== item.date,
        reason,
        locked: existing?.isClosed ?? false,
        paydayId: existing?.id ?? null,
      });
    }
  }

  for (const entry of allEntries) {
    if (usedIds.has(entry.id)) continue;
    if (!entry.payDate.startsWith(`${year}-`)) continue;
    const { m } = parseIso(entry.payDate);
    if (m < 1 || m > 12) continue;
    slots.push({
      year,
      month: m,
      monthName: MONTH_NAMES[m - 1],
      cadence: "MONTH_END",
      scheduledDate: entry.payDate,
      payDate: entry.payDate,
      shifted: false,
      reason: null,
      locked: entry.isClosed,
      paydayId: entry.id,
      extra: true,
    });
  }

  slots.sort((a, b) => a.month - b.month || a.payDate.localeCompare(b.payDate));
  return slots;
}

export function formatWeekdayDate(iso: string): string {
  const { y, m, d } = parseIso(iso);
  return `${WEEKDAY_SHORT[weekdayOf(iso)]}, ${new Date(y, m - 1, d).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  })}`;
}
