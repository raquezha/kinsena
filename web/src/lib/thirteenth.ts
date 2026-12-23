import { effectivePaydayReceived } from "@/lib/api";
import type { PaydayDetail, PaydayIncome } from "@/lib/types";

export const THIRTEENTH_LABEL = "13th Month Pay";

const THIRTEENTH_PATTERN = /(13th|thirteenth)\b|mid[- ]?year\s*(bonus|13th)/i;

export function is13thNote(note: string | null | undefined): boolean {
  return Boolean(note && THIRTEENTH_PATTERN.test(note));
}

/** Reads "1/2" or "2 of 2" style progress from a note. */
export function parseInstallment(
  note: string | null | undefined,
): { index: number; total: number } | null {
  if (!note) return null;
  const m = note.match(/(\d+)\s*(?:\/|of)\s*(\d+)/i);
  if (!m) return null;
  const index = Number(m[1]);
  const total = Number(m[2]);
  if (!index || !total || index > total || total > 4) return null;
  return { index, total };
}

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

export function collectThirteenthSlips(details: PaydayDetail[]): ThirteenthSlip[] {
  const slips: ThirteenthSlip[] = [];
  for (const d of details) {
    const hasRouting = d.items.length > 0;
    const paydayReceived = effectivePaydayReceived(d.payday, d.incomes);
    const paydayRouted = hasRouting
      ? d.items
          .filter((i) => i.decision !== "SKIPPED")
          .reduce((s, i) => s + i.chosenAmount, 0)
      : 0;
    const total13thInPayday = d.incomes
      .filter((inc) => inc.source === "OTHER" && is13thNote(inc.note) && inc.amount > 0)
      .reduce((s, inc) => s + inc.amount, 0);
    const non13thIncome = Math.max(0, paydayReceived - total13thInPayday);
    // Any routing beyond non-13th income came out of the 13th month payout(s).
    const routedFrom13th = hasRouting
      ? Math.max(0, Math.min(total13thInPayday, paydayRouted - non13thIncome))
      : 0;

    for (const inc of d.incomes) {
      if (inc.source !== "OTHER" || !is13thNote(inc.note) || inc.amount <= 0) continue;
      const [y, m] = inc.receivedAt.split("-").map(Number);
      if (!y || !m) continue;
      const parsed = parseInstallment(inc.note);
      const gross = inc.grossAmount && inc.grossAmount > 0 ? inc.grossAmount : inc.amount;
      const tax = Math.max(0, gross - inc.amount);
      const shareRatio = total13thInPayday > 0 ? inc.amount / total13thInPayday : 1;
      const routedShare = Math.round(routedFrom13th * shareRatio);
      const freeShare = Math.max(0, inc.amount - routedShare);

      slips.push({
        date: inc.receivedAt,
        year: y,
        month: m - 1,
        note: inc.note?.trim() || THIRTEENTH_LABEL,
        net: inc.amount,
        gross,
        tax,
        index: parsed?.index ?? null,
        total: parsed?.total ?? null,
        hasRouting,
        routedShare,
        freeShare,
      });
    }
  }
  return slips.sort((a, b) => a.date.localeCompare(b.date));
}

function basicLine(income: PaydayIncome): number {
  const line = (income.breakdown ?? []).find(
    (l) => l.kind === "EARNING" && l.label.trim().toLowerCase() === "basic salary",
  );
  return line?.amount ?? 0;
}

/**
 * A 13th month installment equals the basic pay earned in the covered period divided
 * by 12. With 12 paydays in a half year, that is one payday of basic pay.
 */
export function basicPerPayday(details: PaydayDetail[]): number {
  const rows: Array<{ date: string; basic: number }> = [];
  for (const d of details) {
    for (const inc of d.incomes) {
      if (inc.source !== "SALARY") continue;
      const basic = basicLine(inc);
      if (basic > 0) rows.push({ date: inc.receivedAt, basic });
    }
  }
  const recent = rows
    .sort((a, b) => b.date.localeCompare(a.date))
    .slice(0, 6)
    .map((r) => r.basic)
    .sort((a, b) => a - b);
  if (recent.length === 0) return 0;
  return recent[Math.floor(recent.length / 2)];
}

/** Share of a 13th month installment that reaches your account after tax. */
export function thirteenthNetRatio(slips: ThirteenthSlip[]): number {
  const usable = slips.filter((s) => s.gross >= s.net && s.gross > 0);
  if (usable.length === 0) return 0.89;
  const net = usable.reduce((s, x) => s + x.net, 0);
  const gross = usable.reduce((s, x) => s + x.gross, 0);
  return gross > 0 ? net / gross : 0.89;
}

export function buildThirteenthSchedule(
  slips: ThirteenthSlip[],
  estInstallment: number,
): {
  latestYear: number;
  slotMonths: Set<number>;
  loggedKeys: Set<string>;
  loggedLatestYear: number;
  nextSlot: { label: string; amount: number } | null;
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

  let nextSlot: { label: string; amount: number } | null = null;
  if (slips.length > 0 && estInstallment > 0) {
    const base = new Date();
    for (let i = 0; i <= 12 && !nextSlot; i++) {
      const dt = new Date(base.getFullYear(), base.getMonth() + i, 1);
      const y = dt.getFullYear();
      const m = dt.getMonth();
      if (slotMonths.has(m) && !loggedKeys.has(`${y}-${m}`)) {
        nextSlot = {
          label: dt.toLocaleDateString("en-US", { month: "long", year: "numeric" }),
          amount: estInstallment,
        };
      }
    }
  }

  return { latestYear, slotMonths, loggedKeys, loggedLatestYear, nextSlot };
}
