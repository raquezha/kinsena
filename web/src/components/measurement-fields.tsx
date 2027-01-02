"use client";

import { useState } from "react";
import { Select } from "@/components/ui-select";
import {
  CUSTOM_UNIT_MAX_LENGTH,
  CUSTOM_UNIT_SENTINEL,
  isPresetUnit,
  MEASUREMENT_UNITS,
} from "@/lib/spending";

export interface MeasurementDraft {
  quantity: string;
  unit: string;
  billingPeriodStart: string;
  billingPeriodEnd: string;
}

interface MeasurementFieldsProps {
  value: MeasurementDraft;
  onChange: (patch: Partial<MeasurementDraft>) => void;
  variant?: "spending" | "payday";
}

/**
 * Shared optional quantity, unit, and billing period fields used by both the
 * Spending entry sheet and the Payday record payment sheet.
 * Preserves explicit "0" quantities and empty/unset values.
 */
export function MeasurementFields({
  value,
  onChange,
  variant = "spending",
}: MeasurementFieldsProps) {
  const [customMode, setCustomMode] = useState(
    () => Boolean(value.unit) && !isPresetUnit(value.unit),
  );
  const effectiveCustomMode =
    customMode || (Boolean(value.unit) && !isPresetUnit(value.unit));
  const selectValue = effectiveCustomMode ? CUSTOM_UNIT_SENTINEL : value.unit;

  const inputClass =
    variant === "payday"
      ? "h-11 w-full rounded-[12px] bg-[var(--bg-canvas)] px-3 text-[14px] text-[var(--ink)] outline-none ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
      : "mt-1 h-11 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-3 text-[14px] font-normal text-[var(--ink)]";
  const selectClass =
    variant === "payday"
      ? "h-11 rounded-[12px] bg-[var(--bg-canvas)] pr-9 pl-3 ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
      : "h-11 rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] pr-9 pl-3 text-[14px] font-normal text-[var(--ink)]";
  const labelClass =
    variant === "payday"
      ? "mb-1.5 block text-[13px] font-medium text-[var(--ink-secondary)]"
      : "block text-xs font-semibold text-[var(--ink-muted)]";

  return (
    <div className="space-y-3 pb-3">
      <div className="grid grid-cols-[1fr_7.5rem] gap-2">
        <label className="block">
          <span className={labelClass}>Quantity</span>
          <input
            name="quantity"
            inputMode="decimal"
            placeholder="e.g. 185.5"
            value={value.quantity}
            onChange={(e) => onChange({ quantity: e.target.value })}
            className={inputClass}
          />
        </label>
        <label className="block">
          <span className={labelClass}>Unit</span>
          <Select
            name="unit"
            aria-label="Unit"
            wrapperClassName={variant === "spending" ? "mt-1" : undefined}
            value={selectValue}
            onChange={(e) => {
              const next = e.target.value;
              if (next === CUSTOM_UNIT_SENTINEL) {
                setCustomMode(true);
                if (isPresetUnit(value.unit)) onChange({ unit: "" });
              } else {
                setCustomMode(false);
                onChange({ unit: next });
              }
            }}
            className={selectClass}
          >
            <option value="">None</option>
            {MEASUREMENT_UNITS.map((u) => (
              <option key={u} value={u}>
                {u}
              </option>
            ))}
            <option value={CUSTOM_UNIT_SENTINEL}>Custom</option>
          </Select>
        </label>
      </div>
      {effectiveCustomMode && (
        <label className="block">
          <span className={labelClass}>Custom unit</span>
          <input
            name="customUnit"
            type="text"
            maxLength={CUSTOM_UNIT_MAX_LENGTH}
            placeholder="e.g. pack, bag, hr"
            value={isPresetUnit(value.unit) ? "" : value.unit}
            onChange={(e) => onChange({ unit: e.target.value })}
            className={inputClass}
          />
          <span className="mt-1 block text-[11px] text-[var(--ink-muted)]">
            Up to {CUSTOM_UNIT_MAX_LENGTH} characters. Totals group matching labels only.
          </span>
        </label>
      )}
      <div className="grid grid-cols-2 gap-2">
        <label className="block">
          <span className={labelClass}>Period start</span>
          <input
            name="billingPeriodStart"
            type="date"
            value={value.billingPeriodStart}
            onChange={(e) => onChange({ billingPeriodStart: e.target.value })}
            className={inputClass}
          />
        </label>
        <label className="block">
          <span className={labelClass}>Period end</span>
          <input
            name="billingPeriodEnd"
            type="date"
            value={value.billingPeriodEnd}
            onChange={(e) => onChange({ billingPeriodEnd: e.target.value })}
            className={inputClass}
          />
        </label>
      </div>
    </div>
  );
}
