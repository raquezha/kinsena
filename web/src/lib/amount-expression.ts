// Exact integer-centavo expression parser matching backend/src/domain/mod.rs.
// Supports plain amounts and sums/differences using + and - with zero float drift.

export const MAX_AMOUNT_CENTS = 1_000_000_000_000;
export const MAX_EXPRESSION_LENGTH = 256;

interface ScaledTerm {
  sign: 1 | -1;
  digits: bigint;
  scale: number;
}

function isValidWhole(whole: string): boolean {
  if (!whole) return false;
  if (whole.includes(",")) {
    const parts = whole.split(",");
    const first = parts[0];
    if (!first || first.length > 3 || !/^\d+$/.test(first)) return false;
    for (let i = 1; i < parts.length; i += 1) {
      if (parts[i].length !== 3 || !/^\d{3}$/.test(parts[i])) return false;
    }
    return true;
  }
  return /^\d+$/.test(whole);
}

function splitSignedTerms(expression: string): Array<{ sign: 1 | -1; raw: string }> {
  const parts: Array<{ sign: 1 | -1; raw: string }> = [];
  let start = 0;
  let sign: 1 | -1 = 1;
  for (let i = 0; i < expression.length; i += 1) {
    const ch = expression[i];
    if (ch === "+" || ch === "-" || ch === "−") {
      const slice = expression.slice(start, i).trim();
      if (slice.length > 0 || i > 0) {
        parts.push({ sign, raw: slice });
      }
      sign = ch === "-" || ch === "−" ? -1 : 1;
      start = i + 1;
    }
  }
  parts.push({ sign, raw: expression.slice(start).trim() });
  return parts;
}

export interface EvalResult {
  ok: true;
  cents: number;
  hasOperator: boolean;
}

export interface EvalError {
  ok: false;
  error: string;
}

export function evaluateAmountExpression(
  raw: string,
  options?: { allowZero?: boolean; allowEmpty?: boolean; allowNegative?: boolean },
): EvalResult | EvalError {
  const trimmed = raw.trim();
  if (!trimmed) {
    if (options?.allowEmpty) return { ok: true, cents: 0, hasOperator: false };
    return { ok: false, error: "Enter an amount." };
  }
  if (trimmed.length > MAX_EXPRESSION_LENGTH) {
    return { ok: false, error: "Amount is too long." };
  }

  const normalized = trimmed.replaceAll("−", "-");
  const hasOperator = normalized.includes("+") || normalized.slice(1).includes("-");
  const rawParts = splitSignedTerms(normalized);
  const terms: ScaledTerm[] = [];

  for (const part of rawParts) {
    if (!part.raw) {
      return { ok: false, error: "Finish the expression." };
    }
    const dotIdx = part.raw.indexOf(".");
    let wholeRaw = part.raw;
    let frac = "";
    if (dotIdx !== -1) {
      if (part.raw.indexOf(".", dotIdx + 1) !== -1) {
        return { ok: false, error: "Only one decimal point per number." };
      }
      wholeRaw = part.raw.slice(0, dotIdx);
      frac = part.raw.slice(dotIdx + 1);
      if (!frac || !/^\d+$/.test(frac)) {
        return { ok: false, error: "Enter digits after the decimal point." };
      }
    }
    if (!isValidWhole(wholeRaw)) {
      return { ok: false, error: "Enter a valid number." };
    }
    const cleanWhole = wholeRaw.replaceAll(",", "");
    terms.push({
      sign: part.sign,
      digits: BigInt(cleanWhole + frac),
      scale: frac.length,
    });
  }

  const zero = BigInt(0);
  const one = BigInt(1);
  const two = BigInt(2);
  const ten = BigInt(10);
  const maxScale = Math.max(2, ...terms.map((t) => t.scale));
  let total = zero;
  for (const term of terms) {
    const factor = ten ** BigInt(maxScale - term.scale);
    total += BigInt(term.sign) * term.digits * factor;
  }

  const divisor = ten ** BigInt(maxScale - 2);
  const neg = total < zero;
  const absTotal = neg ? -total : total;
  const remainder = absTotal % divisor;
  const roundUp = divisor > one && remainder * two >= divisor;
  const absCents = absTotal / divisor + (roundUp ? one : zero);
  const signedCents = neg ? -absCents : absCents;

  if (absCents > BigInt(MAX_AMOUNT_CENTS)) {
    return { ok: false, error: "Amount is too large." };
  }
  if (signedCents < zero && !options?.allowNegative) {
    return { ok: false, error: "Amount cannot be negative." };
  }
  if (signedCents === zero && !options?.allowZero) {
    return { ok: false, error: "Amount must be greater than zero." };
  }

  return { ok: true, cents: Number(signedCents), hasOperator };
}

export function formatCentsPlain(cents: number): string {
  const neg = cents < 0;
  const abs = Math.abs(Math.trunc(cents));
  const whole = Math.floor(abs / 100);
  const frac = String(abs % 100).padStart(2, "0");
  return `${neg ? "-" : ""}${whole}.${frac}`;
}

export function appendKeypadToken(current: string, token: string): string {
  if (token === "AC") return "";
  if (token === "BACK") return current.slice(0, -1);
  if (token === "+" || token === "-") {
    const trimmed = current.trimEnd();
    if (!trimmed) return "";
    if (trimmed.endsWith("+") || trimmed.endsWith("-") || trimmed.endsWith("−")) {
      return `${trimmed.slice(0, -1).trimEnd()} ${token} `;
    }
    if (trimmed.endsWith(".")) return `${trimmed}0 ${token} `;
    return `${trimmed} ${token} `;
  }
  // Get the active number token after the last operator.
  const lastOpIdx = Math.max(
    current.lastIndexOf("+"),
    current.lastIndexOf("-"),
    current.lastIndexOf("−"),
  );
  const active = lastOpIdx === -1 ? current : current.slice(lastOpIdx + 1).trimStart();
  if (token === ".") {
    if (active.includes(".")) return current;
    return active.length === 0 ? `${current}0.` : `${current}.`;
  }
  if (token === "00") {
    if (active === "" || active === "0") return current;
    const dotIdx = active.indexOf(".");
    if (dotIdx !== -1 && active.length - dotIdx - 1 >= 2) return current;
    if (dotIdx !== -1 && active.length - dotIdx - 1 === 1) return `${current}0`;
    return `${current}00`;
  }
  // Single digit 0-9
  if (/^\d$/.test(token)) {
    const dotIdx = active.indexOf(".");
    if (dotIdx !== -1 && active.length - dotIdx - 1 >= 2) return current;
    if (active === "0") {
      return `${current.slice(0, -1)}${token}`;
    }
    return `${current}${token}`;
  }
  return current;
}
