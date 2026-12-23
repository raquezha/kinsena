"use client";

import { ArrowRight, Plus, Trash2 } from "lucide-react";
import { type FormEvent, useEffect, useMemo, useRef, useState } from "react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { Select } from "@/components/ui-select";
import { api, formatMoney, formatShortDate } from "@/lib/api";
import { THIRTEENTH_LABEL, is13thNote } from "@/lib/thirteenth";
import type { PaydayDetail, PaydayIncome, PayslipLine, PayslipLineKind } from "@/lib/types";

interface DraftLine {
  id: number;
  label: string;
  amount: string;
  kind: PayslipLineKind;
  minutes?: string;
  isCustom?: boolean;
}

const QUICK_CHIPS: Array<{ label: string; kind: PayslipLineKind }> = [
  { label: "Basic Salary", kind: "EARNING" },
  { label: "Additional Pay", kind: "EARNING" },
  { label: "Withheld Tax", kind: "DEDUCTION" },
  { label: "SSS", kind: "DEDUCTION" },
  { label: "PhilHealth", kind: "DEDUCTION" },
  { label: "HDMF", kind: "DEDUCTION" },
  { label: "HDMF MP2", kind: "SAVINGS" },
  { label: "Late/Undertime", kind: "DEDUCTION" },
];

function parseToCents(raw: string): number {
  const cleaned = raw.replace(/[₱$€£¥,\s]/g, "");
  const n = Number(cleaned);
  if (!cleaned || Number.isNaN(n) || n <= 0) return 0;
  return Math.round(n * 100);
}

export function PayslipBreakdownSheet({
  income,
  paydayId,
  currency,
  onClose,
  onSaved,
}: {
  income: PaydayIncome | null;
  paydayId: number | null;
  currency: string;
  onClose: () => void;
  onSaved: (detail: PaydayDetail) => void;
}) {
  const initialLines = useMemo<DraftLine[]>(
    () =>
      (income?.breakdown ?? []).map((line, idx) => ({
        id: idx + 1,
        label: line.label,
        amount: (line.amount / 100).toFixed(2).replace(/\.00$/, ""),
        kind: line.kind,
        minutes: line.minutes ? String(line.minutes) : "",
        isCustom:
          ![...QUICK_CHIPS.map((c) => c.label), THIRTEENTH_LABEL].some(
            (label) => label.toLowerCase() === line.label.trim().toLowerCase(),
          ),
      })),
    [income],
  );
  const [draftLines, setDraftLines] = useState<DraftLine[]>(initialLines);
  const [payDate, setPayDate] = useState(income?.receivedAt ?? "");
  const [syncNet, setSyncNet] = useState(false);
  const [nextId, setNextId] = useState(initialLines.length + 1);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pendingFocusRef = useRef<{ id: number; field: "label" | "amount" } | null>(null);
  const labelRefs = useRef<Record<number, HTMLInputElement | null>>({});
  const amountRefs = useRef<Record<number, HTMLInputElement | null>>({});

  useEffect(() => {
    const pending = pendingFocusRef.current;
    if (!pending) return;
    const el =
      pending.field === "label"
        ? labelRefs.current[pending.id]
        : amountRefs.current[pending.id];
    if (el) {
      pendingFocusRef.current = null;
      el.focus({ preventScroll: false });
      el.scrollIntoView({ block: "nearest" });
    }
  }, [draftLines]);

  const chips = useMemo(
    () =>
      income?.source === "OTHER" && is13thNote(income?.note)
        ? [
            { label: THIRTEENTH_LABEL, kind: "EARNING" as PayslipLineKind },
            ...QUICK_CHIPS.filter((c) => c.label !== "Basic Salary"),
          ]
        : QUICK_CHIPS,
    [income?.note, income?.source],
  );

  const totals = useMemo(() => {
    let gross = 0;
    let deductions = 0;
    let savings = 0;
    const validLines: PayslipLine[] = [];
    for (const line of draftLines) {
      const cents = parseToCents(line.amount);
      const label = line.label.trim();
      if (!label || cents <= 0) continue;
      const isLateLine = label.toLowerCase() === "late/undertime";
      const mins =
        isLateLine && line.minutes
          ? Math.round(Number(line.minutes.replace(/\D/g, "")))
          : 0;
      validLines.push({
        label,
        amount: cents,
        kind: line.kind,
        minutes: Number.isFinite(mins) && mins > 0 ? mins : undefined,
      });
      if (line.kind === "EARNING") gross += cents;
      else if (line.kind === "DEDUCTION") deductions += cents;
      else savings += cents;
    }
    return {
      gross,
      deductions,
      savings,
      computedNet: Math.max(0, gross - deductions - savings),
      validLines,
    };
  }, [draftLines]);

  function addChip(label: string, kind: PayslipLineKind, isCustom = false) {
    const id = nextId;
    pendingFocusRef.current = { id, field: isCustom ? "label" : "amount" };
    setDraftLines((prev) => [...prev, { id, label, amount: "", kind, isCustom }]);
    setNextId((n) => n + 1);
  }

  function updateLine(id: number, patch: Partial<Omit<DraftLine, "id">>) {
    setDraftLines((prev) => prev.map((l) => (l.id === id ? { ...l, ...patch } : l)));
  }

  function removeLine(id: number) {
    setDraftLines((prev) => prev.filter((l) => l.id !== id));
  }

  async function handleSave(e: FormEvent) {
    e.preventDefault();
    if (!income || !paydayId) return;
    setBusy(true);
    setError(null);
    try {
      const updated = await api.patch<PaydayDetail>(
        `/api/v1/paydays/${paydayId}/incomes/${income.id}`,
        {
          grossAmount: totals.gross > 0 ? (totals.gross / 100).toFixed(2) : "",
          breakdown: totals.validLines,
          amount:
            syncNet && totals.computedNet > 0
              ? (totals.computedNet / 100).toFixed(2)
              : undefined,
          receivedAt:
            payDate && payDate !== income.receivedAt ? payDate : undefined,
        },
      );
      onSaved(updated);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not save breakdown.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <ResponsiveSheet
      open={income !== null}
      onOpenChange={(open) => {
        if (!open && !busy) onClose();
      }}
      title="Payslip breakdown"
      description={
        income
          ? `${income.note || (income.source === "SALARY" ? "Salary" : "Other income")} · ${formatShortDate(income.receivedAt)} · ${formatMoney(income.amount, currency)} net`
          : undefined
      }
    >
      <form onSubmit={handleSave} className="space-y-4">
        <label className="block space-y-1.5">
          <span className="text-[12px] font-medium text-[var(--ink-secondary)]">
            Pay date
          </span>
          <input
            type="date"
            value={payDate}
            onChange={(e) => setPayDate(e.target.value)}
            className="h-10 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3 text-[13.5px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
          />
        </label>

        <div className="flex flex-wrap gap-2">
          {chips.filter(
            (chip) =>
              !draftLines.some(
                (line) => line.label.trim().toLowerCase() === chip.label.toLowerCase(),
              ),
          ).map((chip) => (
            <button
              key={chip.label}
              type="button"
              onClick={() => addChip(chip.label, chip.kind)}
              className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-subtle)] px-3 py-1.5 text-[11.5px] font-semibold text-[var(--ink-secondary)] transition hover:bg-[var(--bg-hover)] hover:text-[var(--ink)]"
            >
              <Plus className="h-3 w-3" strokeWidth={2.4} />
              {chip.label}
            </button>
          ))}
          <button
            type="button"
            onClick={() => addChip("", "DEDUCTION", true)}
            className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-surface)] px-3 py-1.5 text-[11.5px] font-semibold text-[var(--ink)] ring-1 ring-inset ring-[var(--line-strong)] transition hover:bg-[var(--bg-hover)]"
          >
            <Plus className="h-3 w-3" strokeWidth={2.4} />
            Custom
          </button>
        </div>

        {draftLines.length > 0 && (
          <div className="divide-y divide-[var(--line)] border-t border-[var(--line)]">
            {draftLines.map((line) => (
              <div key={line.id} className="space-y-2.5 py-3.5 first:pt-3.5 last:pb-1">
                <div className="flex items-center gap-2">
                  {line.isCustom ? (
                    <input
                      ref={(el) => {
                        labelRefs.current[line.id] = el;
                      }}
                      value={line.label}
                      onChange={(e) => updateLine(line.id, { label: e.target.value })}
                      placeholder="Line label"
                      className="h-10 min-w-0 flex-1 rounded-[12px] bg-[var(--bg-subtle)] px-3 text-[13.5px] font-medium text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                    />
                  ) : (
                    <span className="min-w-0 flex-1 truncate px-1 text-[13.5px] font-semibold text-[var(--ink)]">
                      {line.label}
                    </span>
                  )}
                  <button
                    type="button"
                    onClick={() => removeLine(line.id)}
                    aria-label={`Remove ${line.label || "line"}`}
                    className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-[var(--ink-muted)] transition hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
                <div className="grid grid-cols-[132px_1fr] gap-2.5">
                  <Select
                    value={line.kind}
                    aria-label={`Kind for ${line.label || "line"}`}
                    onChange={(e) =>
                      updateLine(line.id, { kind: e.target.value as PayslipLineKind })
                    }
                    className="h-10 pr-9 pl-3 text-[13px] font-medium"
                  >
                    <option value="EARNING">Earning</option>
                    <option value="DEDUCTION">Deduction</option>
                    <option value="SAVINGS">Savings</option>
                  </Select>
                  <input
                    ref={(el) => {
                      amountRefs.current[line.id] = el;
                    }}
                    inputMode="decimal"
                    value={line.amount}
                    onChange={(e) => updateLine(line.id, { amount: e.target.value })}
                    placeholder="0.00"
                    className="tabular h-10 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3 text-right text-[14px] font-semibold text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                  />
                </div>
                {line.label.trim().toLowerCase() === "late/undertime" && (
                  <input
                    inputMode="numeric"
                    value={line.minutes ?? ""}
                    onChange={(e) => updateLine(line.id, { minutes: e.target.value })}
                    placeholder="Minutes (optional)"
                    className="tabular h-9 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[12.5px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                  />
                )}
              </div>
            ))}
          </div>
        )}

        {totals.gross > 0 && income && (
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--line)] pt-3.5 text-[12px] text-[var(--ink-secondary)]">
            <span className="tabular">
              Gross {formatMoney(totals.gross, currency)} · Computed net{" "}
              <strong className="text-[var(--ink)]">
                {formatMoney(totals.computedNet, currency)}
              </strong>
            </span>
            {(() => {
              const targetNet = syncNet ? totals.computedNet : income.amount;
              const diff = totals.computedNet - targetNet;
              if (diff === 0) {
                return (
                  <span className="rounded-full bg-[var(--positive-soft)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--positive)]">
                    {syncNet ? "Will update net" : "Matches net"}
                  </span>
                );
              }
              return (
                <button
                  type="button"
                  onClick={() => setSyncNet(true)}
                  className="tabular rounded-full bg-[var(--pastel-butter)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--pastel-butter-ink)] transition hover:opacity-90"
                >
                  Off by {formatMoney(Math.abs(diff), currency)} · Use net
                </button>
              );
            })()}
          </div>
        )}

        {error && (
          <p className="rounded-[12px] bg-[var(--danger-soft)] px-3 py-2 text-[12px] font-medium text-[var(--danger)]">
            {error}
          </p>
        )}

        <button
          type="submit"
          disabled={busy}
          className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)] disabled:opacity-50"
        >
          <span>{busy ? "Saving..." : "Save breakdown"}</span>
          <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
            <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
          </span>
        </button>
      </form>
    </ResponsiveSheet>
  );
}
