"use client";

import { useState } from "react";
import { AlertTriangle } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { BUDGET_CURRENCIES } from "@/lib/currency";
import { Select } from "@/components/ui-select";
import type { Payday } from "@/lib/types";

interface PaydayCurrencyConfirmProps {
  paydayId: number;
  onConfirmed: (payday: Payday) => void | Promise<void>;
}

export function PaydayCurrencyConfirm({
  paydayId,
  onConfirmed,
}: PaydayCurrencyConfirmProps) {
  const [selected, setSelected] = useState("");
  const [confirming, setConfirming] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit() {
    if (!selected || saving) return;
    setSaving(true);
    setError(null);
    try {
      const updated = await api.post<Payday>(
        `/api/v1/paydays/${paydayId}/confirm-currency`,
        { currency: selected },
      );
      setConfirming(false);
      setSelected("");
      await onConfirmed(updated);
    } catch (err) {
      setError(
        err instanceof ApiError
          ? err.message
          : "Could not confirm payday currency. Try again.",
      );
    } finally {
      setSaving(false);
    }
  }

  return (
    <div
      role="region"
      aria-label="Confirm payday currency"
      className="space-y-3 rounded-[16px] border border-[var(--line)] bg-[var(--bg-subtle)] p-4"
    >
      <div className="flex items-start gap-2.5">
        <AlertTriangle
          className="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent)]"
          aria-hidden="true"
        />
        <div className="min-w-0 space-y-1">
          <p className="text-[13px] font-semibold text-[var(--ink)]">
            Confirm currency for this legacy payday
          </p>
          <p className="text-[12px] text-[var(--ink-secondary)]">
            Currency was not saved when this payday was created. Choose the original currency before recording or linking payments. This confirmation is permanent.
          </p>
        </div>
      </div>

      {error && (
        <p role="alert" className="text-[12px] font-medium text-[var(--danger)]">
          {error}
        </p>
      )}

      <div className="flex flex-wrap items-center gap-2">
        <Select
          aria-label="Payday currency"
          value={selected}
          disabled={saving}
          onChange={(e) => {
            setSelected(e.target.value);
            setConfirming(false);
            setError(null);
          }}
          className="h-9 min-w-[160px] rounded-full border border-[var(--line)] bg-[var(--bg-surface)] pr-8 pl-3 text-[13px] font-semibold text-[var(--ink)] focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
        >
          <option value="">Select currency…</option>
          {BUDGET_CURRENCIES.map((code) => (
            <option key={code} value={code}>
              {code}
            </option>
          ))}
        </Select>

        {!confirming ? (
          <button
            type="button"
            disabled={!selected || saving}
            onClick={() => setConfirming(true)}
            className="h-9 rounded-full bg-[var(--accent)] px-4 text-[12.5px] font-semibold text-[var(--accent-ink)] transition disabled:opacity-50"
          >
            {selected ? `Review ${selected}` : "Confirm currency"}
          </button>
        ) : (
          <>
            <button
              type="button"
              disabled={saving}
              onClick={() => void submit()}
              className="h-9 rounded-full bg-[var(--accent)] px-4 text-[12.5px] font-semibold text-[var(--accent-ink)] transition disabled:opacity-50"
            >
              {saving ? "Confirming…" : `Permanently set ${selected}`}
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() => {
                setConfirming(false);
                setSelected("");
                setError(null);
              }}
              className="h-9 rounded-full px-3 text-[12.5px] font-semibold text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink)] disabled:opacity-50"
            >
              Cancel
            </button>
          </>
        )}
      </div>
    </div>
  );
}
