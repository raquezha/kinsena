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
