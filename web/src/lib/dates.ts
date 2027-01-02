/**
 * Calendar date helpers.
 *
 * All functions here operate on local calendar dates (`YYYY-MM-DD`) rather than
 * UTC timestamps so values never drift across day or month boundaries for users
 * outside UTC.
 *
 * Week-start convention across Web and Desktop Rune: Monday (ISO 8601).
 */

export const REVIEW_WEEK_START = "monday" as const;

export type ReviewDatePreset = "today" | "this_week" | "this_month" | "custom";

export function parseIsoDate(iso: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!match) return null;
  const y = Number(match[1]);
  const m = Number(match[2]);
  const d = Number(match[3]);
  if (!y || m < 1 || m > 12 || d < 1 || d > 31) return null;
  const dt = new Date(y, m - 1, d);
  if (dt.getFullYear() !== y || dt.getMonth() !== m - 1 || dt.getDate() !== d) {
    return null;
  }
  return dt;
}

export function formatIsoDate(dt: Date): string {
  const y = dt.getFullYear();
  const m = String(dt.getMonth() + 1).padStart(2, "0");
  const d = String(dt.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

export function localTodayIso(now: Date = new Date()): string {
  return formatIsoDate(now);
}

/**
 * Formats an ISO calendar date (`YYYY-MM-DD`) as a readable local calendar date.
 * - Default (long): `"January 1, 2027"`
 * - Short: `"Jan 1, 2027"`
 */
export function formatReadableDate(
  iso: string,
  options?: { short?: boolean },
): string {
  const dt = parseIsoDate(iso);
  if (!dt) return iso;
  return dt.toLocaleDateString("en-US", {
    month: options?.short ? "short" : "long",
    day: "numeric",
    year: "numeric",
  });
}

export function formatShortDate(iso: string): string {
  const dt = parseIsoDate(iso);
  if (!dt) return iso;
  return dt.toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
  });
}

/**
 * Formats an inclusive calendar date range consistently across Web and Rune,
 * collapsing repeated month/year segments without using dashes.
 */
export function formatDateRange(
  start?: string | null,
  end?: string | null,
  options?: { short?: boolean },
): string {
  const s = start?.trim() || "";
  const e = end?.trim() || "";
  if (!s && !e) return "All recorded dates";
  if (s && !e) return `From ${formatReadableDate(s, options)}`;
  if (!s && e) return `Through ${formatReadableDate(e, options)}`;

  const sDate = parseIsoDate(s);
  const eDate = parseIsoDate(e);
  if (!sDate || !eDate) {
    return `${formatReadableDate(s, options)} to ${formatReadableDate(e, options)}`;
  }

  const monthFmt: "short" | "long" = options?.short ? "short" : "long";
  const sMonth = sDate.toLocaleDateString("en-US", { month: monthFmt });
  const eMonth = eDate.toLocaleDateString("en-US", { month: monthFmt });
  const sYear = sDate.getFullYear();
  const eYear = eDate.getFullYear();
  const sDay = sDate.getDate();
  const eDay = eDate.getDate();

  if (s === e) {
    return `${sMonth} ${sDay}, ${sYear}`;
  }
  if (sYear === eYear && sDate.getMonth() === eDate.getMonth()) {
    return `${sMonth} ${sDay} to ${eDay}, ${sYear}`;
  }
  if (sYear === eYear) {
    return `${sMonth} ${sDay} to ${eMonth} ${eDay}, ${sYear}`;
  }
  return `${sMonth} ${sDay}, ${sYear} to ${eMonth} ${eDay}, ${eYear}`;
}

/**
 * Returns the inclusive Monday to Sunday calendar week containing `anchorIso`.
 */
export function weekRangeMonday(anchorIso: string): { start: string; end: string } {
  const dt = parseIsoDate(anchorIso) ?? new Date();
  const day = dt.getDay(); // 0=Sun, 1=Mon, ..., 6=Sat
  const offsetFromMonday = day === 0 ? -6 : 1 - day;
  const start = new Date(dt.getFullYear(), dt.getMonth(), dt.getDate() + offsetFromMonday);
  const end = new Date(start.getFullYear(), start.getMonth(), start.getDate() + 6);
  return { start: formatIsoDate(start), end: formatIsoDate(end) };
}

/**
 * Returns the inclusive first to last day of the calendar month containing `anchorIso`.
 */
export function monthRange(anchorIso: string): { start: string; end: string } {
  const dt = parseIsoDate(anchorIso) ?? new Date();
  const start = new Date(dt.getFullYear(), dt.getMonth(), 1);
  const end = new Date(dt.getFullYear(), dt.getMonth() + 1, 0);
  return { start: formatIsoDate(start), end: formatIsoDate(end) };
}

export function presetDateRange(
  preset: Exclude<ReviewDatePreset, "custom">,
  anchorIso: string = localTodayIso(),
): { start: string; end: string } {
  if (preset === "today") return { start: anchorIso, end: anchorIso };
  if (preset === "this_week") return weekRangeMonday(anchorIso);
  return monthRange(anchorIso);
}
