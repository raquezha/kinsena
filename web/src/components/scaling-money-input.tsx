"use client";

import { motion } from "motion/react";
import { useMemo } from "react";
import { cn } from "@/lib/utils";

const CURRENCY_SYMBOLS: Record<string, string> = {
  PHP: "₱",
  USD: "$",
  EUR: "€",
  GBP: "£",
  JPY: "¥",
  SGD: "S$",
  AUD: "A$",
  CAD: "C$",
};

function fontSizeClassForLength(len: number): string {
  if (len <= 6) return "text-[36px] leading-[1.1]";
  if (len <= 9) return "text-[30px] leading-[1.15]";
  if (len <= 12) return "text-[24px] leading-[1.2]";
  if (len <= 16) return "text-[20px] leading-[1.25]";
  return "text-[17px] leading-[1.3]";
}

export function ScalingMoneyInput({
  value,
  onChange,
  currency,
  placeholder = "0.00",
  required,
  error,
  shakeKey = 0,
  id,
  className,
}: {
  value: string;
  onChange: (next: string) => void;
  currency: string;
  placeholder?: string;
  required?: boolean;
  error?: string | null;
  shakeKey?: number;
  id?: string;
  className?: string;
}) {
  const symbol = useMemo(
    () => CURRENCY_SYMBOLS[currency] ?? `${currency} `,
    [currency],
  );
  const displayLen = Math.max(value.trim().length, placeholder.length);
  const sizeClass = fontSizeClassForLength(displayLen);

  return (
    <div className="space-y-2">
      <motion.div
        key={shakeKey}
        initial={false}
        animate={
          shakeKey > 0
            ? { x: [0, -7, 7, -4, 4, 0] }
            : { x: 0 }
        }
        transition={{ duration: 0.34, ease: "easeInOut" }}
        className={cn(
          "flex h-[74px] w-full items-center gap-2 rounded-[18px] bg-[var(--bg-subtle)] px-4 ring-1 ring-inset transition-shadow focus-within:ring-2",
          error
            ? "ring-[var(--danger)] focus-within:ring-[var(--danger)]"
            : "ring-[var(--line)] focus-within:ring-[var(--ink)]",
          className,
        )}
      >
        <span
          aria-hidden="true"
          className="font-display shrink-0 select-none text-[22px] font-semibold text-[var(--ink-muted)]"
        >
          {symbol}
        </span>
        <input
          id={id}
          required={required}
          inputMode="decimal"
          autoComplete="off"
          value={value}
          aria-invalid={error ? true : undefined}
          onChange={(e) => onChange(e.target.value)}
          placeholder={placeholder}
          className={cn(
            "font-display tabular min-w-0 flex-1 bg-transparent font-bold tracking-tight text-[var(--ink)] placeholder:text-[var(--ink-muted)]/50 focus:outline-none transition-[font-size] duration-150",
            sizeClass,
          )}
        />
      </motion.div>
      {error && (
        <motion.p
          initial={{ opacity: 0, y: -2 }}
          animate={{ opacity: 1, y: 0 }}
          className="inline-flex items-center rounded-full bg-[var(--danger-soft)] px-2.5 py-1 text-[12px] font-medium text-[var(--danger)]"
        >
          {error}
        </motion.p>
      )}
    </div>
  );
}
