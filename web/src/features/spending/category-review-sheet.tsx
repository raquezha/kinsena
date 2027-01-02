"use client";

import { ChevronRight } from "lucide-react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { formatMoney, formatReadableDate } from "@/lib/api";
import { formatBillingPeriodLabel, formatMeasurementLabel } from "@/lib/spending";
import type { SpendingReview } from "@/lib/types";

interface CategoryReviewSheetProps {
  open: boolean;
  category: string;
  review: SpendingReview | null;
  onClose: () => void;
  onSelectEntryId: (id: number) => void;
}

export function CategoryReviewSheet({
  open,
  category,
  review,
  onClose,
  onSelectEntryId,
}: CategoryReviewSheetProps) {
  return (
    <ResponsiveSheet
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      title={category || "Category review"}
      description={
        review
          ? `${review.recordCount} ${review.recordCount === 1 ? "record" : "records"} · ${review.measuredCount} measured`
          : undefined
      }
    >
      {review && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 gap-3 rounded-[14px] bg-[var(--bg-canvas)] p-4 sm:grid-cols-2">
            <div className="min-w-0">
              <p className="text-xs text-[var(--ink-muted)]">Recorded cost</p>
              <p className="tabular mt-1 break-words text-lg font-bold text-[var(--ink)]">
                {formatMoney(review.netRecorded, review.currency)}
              </p>
            </div>
            <div className="min-w-0 border-t border-[var(--line)] pt-3 sm:border-t-0 sm:border-l sm:pt-0 sm:pl-3">
              <p className="text-xs text-[var(--ink-muted)]">Measured</p>
              {review.unitTotals.length > 0 ? (
                <div className="mt-1 space-y-0.5 text-sm font-semibold text-[var(--ink)]">
                  {review.unitTotals.map((u) => (
                    <p key={u.unit} className="tabular break-words">
                      {u.netQuantity} {u.unit}
                    </p>
                  ))}
                </div>
              ) : (
                <p className="mt-1 text-sm font-semibold text-[var(--ink-muted)]">
                  None
                </p>
              )}
            </div>
          </div>
          <ul className="divide-y divide-[var(--line)]">
            {review.entries.map((re) => (
              <li key={re.id}>
                <button
                  type="button"
                  onClick={() => onSelectEntryId(re.id)}
                  className="flex min-h-14 w-full items-center justify-between gap-3 py-3 text-left text-sm"
                >
                  <div className="min-w-0 flex-1">
                    <p className="break-words font-medium text-[var(--ink)]">
                      {re.merchant || re.category}
                    </p>
                    <p className="break-words text-xs leading-relaxed text-[var(--ink-muted)]">
                      {[
                        formatReadableDate(re.occurredOn, { short: true }),
                        formatMeasurementLabel(re) ?? "Quantity not recorded",
                        formatBillingPeriodLabel(re),
                        re.paymentMethod,
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </p>
                  </div>
                  <span className="tabular shrink-0 font-semibold text-[var(--ink)]">
                    {re.type === "REFUND" ? "+" : "−"}
                    {formatMoney(re.amount, re.currency)}
                  </span>
                  <ChevronRight className="size-4 shrink-0 text-[var(--ink-muted)]" />
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </ResponsiveSheet>
  );
}
