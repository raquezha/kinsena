"use client";

import { ResponsiveSheet } from "@/components/responsive-sheet";
import { formatMoney, formatShortDate } from "@/lib/api";

export interface RecapBill {
  routeItemId: number;
  name: string;
  plannedAmount: number;
  actualAmount: number;
  actualCurrency: string;
  isCurrencyMismatch: boolean;
}

export interface BudgetRecapData {
  budgetId: number;
  name: string;
  startDate: string;
  endDate: string;
  budgetAmount: number;
  currency: string | null;
  totalExpenses: number | null;
  totalRefunds: number | null;
  netSpent: number | null;
  remaining: number | null;
  percentUsed: number | null;
  isOverspent: boolean | null;
  recordedByCurrency: Array<{ currency: string; netSpent: number }>;
  topCategories: Array<{ category: string; amount: number }>;
  paydayVariance: {
    paydayTitle: string;
    paydayCurrency?: string | null;
    variance: number | null;
    mismatchedCurrencyCount: number;
    bills: RecapBill[];
  } | null;
}

interface RecapSheetProps {
  open: boolean;
  recap: BudgetRecapData | null;
  fallbackCurrency: string;
  carryoverTargets: Array<{ id: number; name: string; currency: string | null }>;
  targetId: string;
  onTargetChange: (id: string) => void;
  carryingOver: boolean;
  error: string;
  inputClass: string;
  onClose: () => void;
  onApplyCarryover: () => void;
}

export function RecapSheet({
  open,
  recap,
  fallbackCurrency,
  carryoverTargets,
  targetId,
  onTargetChange,
  carryingOver,
  error,
  inputClass,
  onClose,
  onApplyCarryover,
}: RecapSheetProps) {
  const targets =
    recap && recap.currency !== null
      ? carryoverTargets.filter(
          (b) => b.id !== recap.budgetId && b.currency === recap.currency,
        )
      : [];

  return (
    <ResponsiveSheet
      open={open}
      onOpenChange={(next) => {
        if (!next && !carryingOver) onClose();
      }}
      title={recap ? `${recap.name} recap` : "Spending recap"}
      description={
        recap
          ? `${formatShortDate(recap.startDate)} to ${formatShortDate(recap.endDate)}`
          : undefined
      }
    >
      {recap && (
        <div className="space-y-5">
          {recap.currency === null ||
          recap.netSpent === null ||
          recap.remaining === null ||
          recap.percentUsed === null ? (
            <div className="rounded-[16px] bg-[var(--bg-canvas)] p-4">
              <p className="text-xs text-[var(--ink-muted)]">Remaining</p>
              <p className="mt-0.5 text-2xl font-bold text-[var(--ink)]">
                Unavailable
              </p>
              <p className="mt-1 text-xs text-[var(--ink-muted)]">
                Confirm this budget&apos;s currency before viewing remaining balance or carryover.
              </p>
              {recap.recordedByCurrency.length > 0 && (
                <p className="tabular mt-2 text-xs text-[var(--ink-muted)]">
                  Recorded separately:{" "}
                  {recap.recordedByCurrency
                    .map((c) => formatMoney(c.netSpent, c.currency))
                    .join(" · ")}
                </p>
              )}
            </div>
          ) : (
            <div className="rounded-[16px] bg-[var(--bg-canvas)] p-4">
              <p className="text-xs text-[var(--ink-muted)]">
                {recap.isOverspent ? "Over budget" : "Remaining"}
              </p>
              <p
                className={`tabular mt-0.5 text-2xl font-bold ${recap.isOverspent ? "text-[var(--danger)]" : "text-[var(--ink)]"}`}
              >
                {formatMoney(Math.abs(recap.remaining), recap.currency)}
              </p>
              <p className="tabular mt-1 text-xs text-[var(--ink-muted)]">
                {formatMoney(recap.netSpent, recap.currency)} spent of{" "}
                {formatMoney(recap.budgetAmount, recap.currency)} ({recap.percentUsed}%)
              </p>
              <div className="mt-3 h-2 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <div
                  className={`h-full rounded-full ${recap.isOverspent ? "bg-[var(--danger)]" : "bg-[var(--accent)]"}`}
                  style={{
                    width: `${Math.min(100, Math.max(0, recap.percentUsed))}%`,
                  }}
                />
              </div>
            </div>
          )}

          {recap.topCategories.length > 0 && recap.currency && (
            <div className="space-y-2">
              <p className="text-xs font-semibold text-[var(--ink-muted)]">
                Top categories
              </p>
              <dl className="divide-y divide-[var(--line)] rounded-[14px] bg-[var(--bg-canvas)] px-4">
                {recap.topCategories.map((cat) => (
                  <div
                    key={cat.category}
                    className="flex items-center justify-between py-2.5 text-sm"
                  >
                    <dt>{cat.category}</dt>
                    <dd className="tabular font-semibold">
                      {formatMoney(cat.amount, recap.currency ?? fallbackCurrency)}
                    </dd>
                  </div>
                ))}
              </dl>
            </div>
          )}

          {recap.paydayVariance && recap.paydayVariance.bills.length > 0 && (
            <div className="space-y-2">
              <div className="flex items-baseline justify-between gap-2">
                <p className="text-xs font-semibold text-[var(--ink-muted)]">
                  Bills ({recap.paydayVariance.paydayTitle})
                </p>
                <p
                  className={`tabular text-xs font-semibold ${recap.paydayVariance.variance !== null && recap.paydayVariance.variance > 0 ? "text-[var(--danger)]" : "text-[var(--ink-muted)]"}`}
                >
                  {recap.paydayVariance.variance === null
                    ? recap.paydayVariance.mismatchedCurrencyCount > 0
                      ? "Currency mismatch"
                      : "Variance unavailable"
                    : recap.paydayVariance.variance === 0
                      ? "On plan"
                      : recap.paydayVariance.variance < 0
                        ? `${formatMoney(-recap.paydayVariance.variance, recap.currency ?? fallbackCurrency)} saved`
                        : `${formatMoney(recap.paydayVariance.variance, recap.currency ?? fallbackCurrency)} over`}
                </p>
              </div>
              <dl className="divide-y divide-[var(--line)] rounded-[14px] bg-[var(--bg-canvas)] px-4">
                {recap.paydayVariance.bills.map((bill) => (
                  <div
                    key={bill.routeItemId}
                    className="flex items-center justify-between gap-3 py-2.5 text-sm"
                  >
                    <dt className="min-w-0 truncate">{bill.name}</dt>
                    <dd className="tabular shrink-0 text-right text-xs">
                      <span className="font-semibold text-[var(--ink)]">
                        {formatMoney(
                          bill.actualAmount,
                          bill.actualCurrency || recap.currency || fallbackCurrency,
                        )}
                      </span>
                      <span className="ml-1.5 text-[var(--ink-muted)]">
                        {bill.isCurrencyMismatch
                          ? recap.paydayVariance?.paydayCurrency
                            ? `plan ${formatMoney(bill.plannedAmount, recap.paydayVariance.paydayCurrency)} (different currency)`
                            : "different currency"
                          : recap.paydayVariance?.paydayCurrency
                            ? `plan ${formatMoney(bill.plannedAmount, recap.paydayVariance.paydayCurrency)}`
                            : "plan unavailable"}
                      </span>
                    </dd>
                  </div>
                ))}
              </dl>
            </div>
          )}

          {recap.currency !== null &&
            recap.remaining !== null &&
            recap.remaining > 0 &&
            targets.length > 0 && (
              <div className="space-y-3 rounded-[14px] bg-[var(--bg-canvas)] p-4">
                <p className="text-xs font-semibold text-[var(--ink)]">
                  Carry over remaining balance
                </p>
                <select
                  value={targetId}
                  onChange={(e) => onTargetChange(e.target.value)}
                  className={inputClass}
                >
                  {targets.map((b) => (
                    <option key={b.id} value={b.id.toString()}>
                      {b.name}
                    </option>
                  ))}
                </select>
                {error && (
                  <p role="alert" className="text-xs font-medium text-[var(--danger)]">
                    {error}
                  </p>
                )}
                <button
                  type="button"
                  disabled={carryingOver || !targetId}
                  onClick={onApplyCarryover}
                  className="min-h-11 w-full rounded-full bg-[var(--ink)] px-4 text-sm font-semibold text-[var(--bg-canvas)] disabled:opacity-50"
                >
                  {carryingOver
                    ? "Applying..."
                    : `Carry over ${formatMoney(recap.remaining, recap.currency)}`}
                </button>
              </div>
            )}
        </div>
      )}
    </ResponsiveSheet>
  );
}
