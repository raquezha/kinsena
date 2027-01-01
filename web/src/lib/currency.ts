export const CURRENCY_SYMBOLS: Record<string, string> = {
  PHP: "₱",
  USD: "$",
  EUR: "€",
  GBP: "£",
  JPY: "¥",
  SGD: "S$",
  AUD: "A$",
  CAD: "C$",
};

/** Default workspace and admin currency options (8 codes). */
export const SETTINGS_CURRENCIES = [
  "PHP",
  "USD",
  "EUR",
  "GBP",
  "SGD",
  "JPY",
  "AUD",
  "CAD",
] as const;

/** Extended spending budget currency options (19 codes). */
export const BUDGET_CURRENCIES = [
  "PHP",
  "USD",
  "EUR",
  "GBP",
  "JPY",
  "SGD",
  "AUD",
  "CAD",
  "HKD",
  "KRW",
  "MYR",
  "THB",
  "TWD",
  "VND",
  "IDR",
  "INR",
  "CNY",
  "NZD",
  "CHF",
] as const;

export function currencySymbol(currency: string): string {
  return CURRENCY_SYMBOLS[currency] ?? `${currency} `;
}

export function formatMoney(cents: number, currency = "PHP"): string {
  const sym = currencySymbol(currency);
  const sign = cents < 0 ? "-" : "";
  const abs = Math.abs(cents) / 100;
  return `${sign}${sym}${abs.toLocaleString("en-US", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })}`;
}

export function formatMoneyOrUnconfirmed(
  cents: number,
  currency: string | null | undefined,
): string {
  const code = currency?.trim();
  if (code) return formatMoney(cents, code);
  const sign = cents < 0 ? "-" : "";
  const abs = Math.abs(cents) / 100;
  return `${sign}${abs.toLocaleString("en-US", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })} (unconfirmed)`;
}

export function formatCentsInput(cents: number | null): string {
  if (cents === null) return "";
  return (cents / 100).toFixed(2).replace(/\.00$/, "");
}
