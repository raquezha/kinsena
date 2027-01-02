"use client";

import { useEffect, useMemo, useState } from "react";
import { Delete, Pencil } from "lucide-react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { currencySymbol, formatMoney } from "@/lib/currency";
import {
  appendKeypadToken,
  evaluateAmountExpression,
  formatCentsPlain,
} from "@/lib/amount-expression";
import { cn } from "@/lib/utils";

interface AmountEditorProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  value: string;
  currency: string;
  title?: string;
  subtitle?: string;
  allowZero?: boolean;
  allowEmpty?: boolean;
  preserveExpression?: boolean;
  onConfirm: (formattedValue: string, cents: number) => void;
}

const KEY_ROWS: ReadonlyArray<ReadonlyArray<{ token: string; label: string; kind?: "op" | "util" }>> = [
  [
    { token: "1", label: "1" },
    { token: "2", label: "2" },
    { token: "3", label: "3" },
    { token: "+", label: "+", kind: "op" },
  ],
  [
    { token: "4", label: "4" },
    { token: "5", label: "5" },
    { token: "6", label: "6" },
    { token: "-", label: "−", kind: "op" },
  ],
  [
    { token: "7", label: "7" },
    { token: "8", label: "8" },
    { token: "9", label: "9" },
    { token: "BACK", label: "Backspace", kind: "util" },
  ],
  [
    { token: ".", label: "." },
    { token: "0", label: "0" },
    { token: "00", label: "00" },
    { token: "AC", label: "AC", kind: "util" },
  ],
];

export function AmountEditor({
  open,
  onOpenChange,
  value,
  currency,
  title = "Enter amount",
  subtitle,
  allowZero = false,
  allowEmpty = false,
  preserveExpression = false,
  onConfirm,
}: AmountEditorProps) {
  return (
    <ResponsiveSheet
      open={open}
      onOpenChange={onOpenChange}
      title={title}
      description={subtitle}
    >
      {open ? (
        <AmountEditorBody
          key={value}
          value={value}
          currency={currency}
          allowZero={allowZero}
          allowEmpty={allowEmpty}
          preserveExpression={preserveExpression}
          onConfirm={onConfirm}
          onClose={() => onOpenChange(false)}
        />
      ) : null}
    </ResponsiveSheet>
  );
}

function AmountEditorBody({
  value,
  currency,
  allowZero,
  allowEmpty,
  preserveExpression,
  onConfirm,
  onClose,
}: {
  value: string;
  currency: string;
  allowZero: boolean;
  allowEmpty: boolean;
  preserveExpression: boolean;
  onConfirm: (formattedValue: string, cents: number) => void;
  onClose: () => void;
}) {
  const [expr, setExpr] = useState(value ?? "");
  const [error, setError] = useState<string | null>(null);

  const result = useMemo(
    () => evaluateAmountExpression(expr, { allowZero, allowEmpty }),
    [expr, allowZero, allowEmpty],
  );

  const previewText = useMemo(() => {
    if (result.ok) {
      if (!expr.trim() && allowEmpty) return `${currencySymbol(currency)}0.00`;
      return formatMoney(result.cents, currency);
    }
    if (!expr.trim()) return `${currencySymbol(currency)}0.00`;
    return `${currencySymbol(currency)}${expr.trim()}`;
  }, [result, expr, allowEmpty, currency]);

  function press(token: string) {
    setError(null);
    setExpr((prev) => appendKeypadToken(prev, token));
  }

  function confirm() {
    if (!result.ok) {
      setError(result.error);
      return;
    }
    if (!expr.trim() && allowEmpty) {
      onConfirm("", 0);
    } else if (preserveExpression && result.hasOperator) {
      onConfirm(expr.trim().replaceAll("−", "-"), result.cents);
    } else {
      onConfirm(formatCentsPlain(result.cents), result.cents);
    }
    onClose();
  }

  // Physical keyboard support on desktop without exposing a native text input
  // (so mobile and tablet never raise the system keyboard).
  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      if (/^[0-9]$/.test(e.key)) {
        e.preventDefault();
        press(e.key);
      } else if (e.key === "." || e.key === ",") {
        e.preventDefault();
        press(".");
      } else if (e.key === "+") {
        e.preventDefault();
        press("+");
      } else if (e.key === "-") {
        e.preventDefault();
        press("-");
      } else if (e.key === "Backspace") {
        e.preventDefault();
        press("BACK");
      } else if (e.key === "Enter") {
        e.preventDefault();
        confirm();
      } else if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "c" || e.key === "C") {
        e.preventDefault();
        press("AC");
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const showExpression =
    expr.trim().length > 0 &&
    (expr.includes("+") || expr.includes("-") || expr.includes("−") || !result.ok);
  const confirmLabel =
    !expr.trim() && allowEmpty
      ? "Clear amount"
      : result.ok
        ? `Confirm ${formatMoney(result.cents, currency)}`
        : "Confirm";

  return (
    <div className="space-y-4">
      <div
        aria-live="polite"
        className={cn(
          "flex min-h-[108px] flex-col items-center justify-center rounded-[18px] bg-[var(--bg-canvas)] px-4 py-5 text-center ring-1 ring-inset",
          error ? "ring-[var(--danger)]" : "ring-[var(--line)]",
        )}
      >
        <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-[var(--ink-muted)]">
          {currency}
        </span>
        <span className="font-display tabular mt-1 break-all text-[34px] font-bold leading-tight tracking-tight text-[var(--ink)]">
          {previewText}
        </span>
        {showExpression ? (
          <span className="tabular mt-1 text-[13px] font-medium text-[var(--ink-muted)]">
            {expr.trim()}
          </span>
        ) : (
          <span className="mt-1 text-[12px] text-[var(--ink-muted)]">
            Use + or − to calculate
          </span>
        )}
      </div>

      {error && (
        <p
          role="alert"
          className="rounded-full bg-[var(--danger-soft)] px-3 py-1.5 text-center text-[12px] font-medium text-[var(--danger)]"
        >
          {error}
        </p>
      )}

      <div className="grid grid-cols-4 gap-2" role="group" aria-label="Amount keypad">
        {KEY_ROWS.flat().map((key) => {
          const isBack = key.token === "BACK";
          return (
            <button
              key={key.token}
              type="button"
              aria-label={isBack ? "Backspace" : key.label}
              onClick={() => press(key.token)}
              className={cn(
                "flex h-14 items-center justify-center rounded-[14px] text-[20px] font-semibold transition-colors active:scale-[0.98]",
                key.kind === "op"
                  ? "bg-[var(--bg-subtle)] text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] hover:bg-[var(--line)]/60"
                  : key.kind === "util"
                    ? "bg-[var(--bg-subtle)] text-[15px] text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)] hover:bg-[var(--line)]/60"
                    : "bg-[var(--bg-surface)] text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] hover:bg-[var(--bg-subtle)]",
              )}
            >
              {isBack ? <Delete className="size-5" aria-hidden="true" /> : key.label}
            </button>
          );
        })}
      </div>

      <div className="space-y-2 pt-1">
        <button
          type="button"
          onClick={confirm}
          className="flex h-12 w-full items-center justify-center rounded-full bg-[var(--accent)] px-5 text-[15px] font-semibold text-[var(--accent-ink)] transition-opacity hover:opacity-95 disabled:opacity-50"
        >
          {confirmLabel}
        </button>
        <button
          type="button"
          onClick={onClose}
          className="flex h-10 w-full items-center justify-center rounded-full text-[14px] font-medium text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
        >
          Cancel
        </button>
      </div>
    </div>
  );
}

interface AmountFieldProps {
  value: string;
  onChange: (nextValue: string) => void;
  currency: string;
  placeholder?: string;
  label?: string;
  subtitle?: string;
  allowZero?: boolean;
  allowEmpty?: boolean;
  preserveExpression?: boolean;
  error?: string | null;
  id?: string;
  className?: string;
  compact?: boolean;
  "aria-label"?: string;
}

/**
 * Tap-to-edit money field that ALWAYS opens the dedicated AmountEditor instead
 * of raising a system keyboard on mobile/tablet.
 */
export function AmountField({
  value,
  onChange,
  currency,
  placeholder = "0.00",
  label = "Enter amount",
  subtitle,
  allowZero = false,
  allowEmpty = false,
  preserveExpression = false,
  error,
  id,
  className,
  compact = false,
  "aria-label": ariaLabel,
}: AmountFieldProps) {
  const [open, setOpen] = useState(false);
  const symbol = useMemo(() => currencySymbol(currency), [currency]);
  const parsed = useMemo(
    () => evaluateAmountExpression(value, { allowZero: true, allowEmpty: true }),
    [value],
  );
  const placeholderText = /^\d/.test(placeholder)
    ? `${symbol}${placeholder}`
    : placeholder;
  const display =
    value.trim().length > 0 && parsed.ok
      ? formatMoney(parsed.cents, currency)
      : value.trim().length > 0
        ? `${symbol}${value.trim()}`
        : placeholderText;
  const isEmpty = value.trim().length === 0;

  return (
    <>
      <button
        id={id}
        type="button"
        aria-label={ariaLabel ? `${ariaLabel}: ${display}` : `${label}: ${display}`}
        onClick={() => setOpen(true)}
        className={cn(
          compact
            ? "flex h-11 w-full items-center justify-between gap-2 rounded-[12px] bg-[var(--bg-subtle)] px-3 text-left text-[15px] font-semibold ring-1 ring-inset transition-shadow focus-visible:outline-none focus-visible:ring-2"
            : "flex h-[56px] w-full items-center justify-between gap-2 rounded-[14px] bg-[var(--bg-subtle)] px-4 text-left text-[18px] font-semibold ring-1 ring-inset transition-shadow focus-visible:outline-none focus-visible:ring-2",
          error
            ? "ring-[var(--danger)] focus-visible:ring-[var(--danger)]"
            : "ring-[var(--line)] focus-visible:ring-[var(--ink)]",
          className,
        )}
      >
        <span
          className={cn(
            "tabular min-w-0 truncate",
            isEmpty ? "text-[var(--ink-muted)]/60" : "text-[var(--ink)]",
          )}
        >
          {display}
        </span>
        <Pencil
          aria-hidden="true"
          className="size-3.5 shrink-0 text-[var(--ink-muted)]"
        />
      </button>
      {error && (
        <p
          role="alert"
          className="mt-1 inline-flex items-center rounded-full bg-[var(--danger-soft)] px-2.5 py-0.5 text-[12px] font-medium text-[var(--danger)]"
        >
          {error}
        </p>
      )}
      <AmountEditor
        open={open}
        onOpenChange={setOpen}
        value={value}
        currency={currency}
        title={label}
        subtitle={subtitle}
        allowZero={allowZero}
        allowEmpty={allowEmpty}
        preserveExpression={preserveExpression}
        onConfirm={(next) => onChange(next)}
      />
    </>
  );
}
