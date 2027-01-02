import { formatDateRange } from "./dates.ts";

export function cents(value: string): number | null {
  const match = /^(\d{1,10})(?:\.(\d{1,2}))?$/.exec(value.trim());
  if (!match) return null;
  const amount = Number(match[1]) * 100 + Number((match[2] ?? "").padEnd(2, "0"));
  return Number.isSafeInteger(amount) && amount <= 1_000_000_000_000 ? amount : null;
}

// Calendar dates only. Avoid local DST and UTC offset shifts.
export function budgetEnd(start: string, payDates: string[]) {
  const next = payDates.filter(date => date > start).sort()[0];
  const end = new Date((next ?? start) + "T00:00:00Z");
  end.setUTCDate(end.getUTCDate() + (next ? -1 : 14));
  return end.toISOString().slice(0, 10);
}

// Demo only. One small labelled vocabulary per category, scored by token overlap.
const examples = {
  Food: "lunch coffee kape dinner breakfast merienda almusal pagkain jollibee",
  Groceries: "groceries palengke grocery supermarket gulay bigas",
  Transport: "grab jeep jeepney angkas taxi bus pamasahe train gas",
  Shopping: "keyboard damit shoes sapatos shirt lazada shopee",
  Health: "gamot pharmacy medicine hospital checkup",
  Entertainment: "movie cinema sine concert",
};

function suggestCategory(label: string) {
  const words = new Set(label.toLowerCase().split(/\s+/));
  let best = 0, category = "Other";
  for (const [name, sample] of Object.entries(examples)) {
    const score = sample.split(" ").filter(word => words.has(word)).length;
    if (score > best) { best = score; category = name; }
    else if (score === best) category = "Other";
  }
  return category;
}

export function previewExpenses(text: string) {
  const shared = /\s+lahat\s+(gcash|cash|maya)$/i;
  const method = text.trim().match(shared)?.[1];
  const parts = text.trim().replace(shared, "").split(",");
  if (parts.length > 5 || text.length > 250) return null;
  const drafts = [];
  for (const part of parts) {
    const match = /^₱?(\d+(?:\.\d{1,2})?)\s+([\p{L}][\p{L} '-]{0,79})$/u.exec(part.trim());
    if (!match) return null;
    const amount = cents(match[1]);
    if (!amount) return null;
    const label = match[2];
    const payment = /\s+(gcash|cash|maya)$/i;
    const own = label.match(payment)?.[1];
    const merchant = label.replace(payment, "").trim();
    if ((own && method) || /\b(lahat|gcash|cash|maya|refund)\b/i.test(merchant)) return null;
    drafts.push({ amount, merchant, category: suggestCategory(merchant), paymentMethod: own ?? method ?? "" });
  }
  return drafts;
}

// The shared ledger also contains account movements and bill payments.
export function isDailySpending(tx: { type: string; routeItemId: number | null }) {
  return tx.routeItemId == null && (tx.type === "EXPENSE" || tx.type === "REFUND");
}

// Visibility in Spending Entries is separate from discretionary budget membership (Phase 2 Decision #1).
export function isVisibleSpending(tx: { type: string }) {
  return tx.type === "EXPENSE" || tx.type === "REFUND";
}

// Plain user-facing provenance label; never exposes raw internal source tags.
export function spendingProvenanceLabel(tx: {
  routeItemId: number | null;
  budgetId: number | null;
  detachedFromRouteItemId?: number | null;
  source?: string | null;
}): string | null {
  if (tx.routeItemId != null && tx.budgetId == null) return "Not in budget";
  if (tx.routeItemId == null && (tx.detachedFromRouteItemId != null || tx.source === "PAYDAY")) {
    return "Previously linked to Payday";
  }
  return null;
}

export const MEASUREMENT_UNITS = ["kWh", "m³", "kg", "L"] as const;
export const CUSTOM_UNIT_MAX_LENGTH = 24;
export const CUSTOM_UNIT_SENTINEL = "__custom__";

const ALLOWED_CUSTOM_UNIT_RE = /^[\p{L}\p{N} /·^°²³µμ\-_.%()]+$/u;

export function isPresetUnit(unit: string): boolean {
  return (MEASUREMENT_UNITS as readonly string[]).includes(unit);
}

/**
 * Normalizes preset aliases and custom unit labels to match backend validation rules.
 */
export function normalizeMeasurementUnit(raw: string): string {
  const collapsed = raw.trim().replace(/\s+/g, " ");
  if (!collapsed) return "";
  const lower = collapsed.toLowerCase();
  if (lower === "kwh") return "kWh";
  if (lower === "m3" || collapsed === "m³") return "m³";
  if (lower === "kg") return "kg";
  if (lower === "l") return "L";
  return collapsed;
}

export function validateMeasurementUnit(raw: string): string | null {
  if (/[\u0000-\u001f\u007f]/.test(raw)) {
    return "Unit cannot contain control characters.";
  }
  const normalized = normalizeMeasurementUnit(raw);
  if (!normalized) return "Enter a unit label or choose None.";
  if ([...normalized].length > CUSTOM_UNIT_MAX_LENGTH) {
    return `Custom unit must be ${CUSTOM_UNIT_MAX_LENGTH} characters or fewer.`;
  }
  if (!ALLOWED_CUSTOM_UNIT_RE.test(normalized)) {
    return "Custom unit can only include letters, numbers, spaces, and common unit symbols.";
  }
  return null;
}

// Preserves explicit zero ("0 kWh") while returning null for missing quantities.
export function formatMeasurementLabel(tx: {
  quantity?: string | null;
  unit?: string | null;
}): string | null {
  if (tx.quantity == null || tx.quantity.trim() === "" || !tx.unit) return null;
  return `${tx.quantity} ${tx.unit}`;
}

export function formatBillingPeriodLabel(tx: {
  billingPeriodStart?: string | null;
  billingPeriodEnd?: string | null;
}): string | null {
  if (!tx.billingPeriodStart || !tx.billingPeriodEnd) return null;
  return formatDateRange(tx.billingPeriodStart, tx.billingPeriodEnd, { short: true });
}
