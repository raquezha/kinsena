"use client";

import { ChevronRight } from "lucide-react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { formatMoney, formatShortDate } from "@/lib/api";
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
          <div className="grid grid-cols-2 gap-3 rounded-[14px] bg-[var(--bg-canvas)] p-4">
            <div>
              <p className="text-xs text-[var(--ink-muted)]">Recorded cost</p>
              <p className="tabular mt-1 text-lg font-bold text-[var(--ink)]">
                {formatMoney(review.netRecorded, review.currency)}
              </p>
            </div>
            <div className="border-l border-[var(--line)] pl-3">
              <p className="text-xs text-[var(--ink-muted)]">Measured</p>
              <p className="tabular mt-1 text-sm font-semibold text-[var(--ink)]">
                {review.unitTotals.length > 0
                  ? review.unitTotals
                      .map((u) => `${u.netQuantity} ${u.unit}`)
                      .join(", ")
                  : "None"}
              </p>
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
                    <p className="font-medium text-[var(--ink)]">
                      {re.merchant || re.category}
                    </p>
                    <p className="text-xs text-[var(--ink-muted)]">
                      {[
                        formatShortDate(re.occurredOn),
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
