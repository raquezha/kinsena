"use client";

import { THIRTEENTH_LABEL, is13thNote } from "@/lib/thirteenth";
import { ArrowRight, ChevronDown, Plus, Trash2 } from "lucide-react";
import { type FormEvent, useMemo, useState } from "react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { ScalingMoneyInput } from "@/components/scaling-money-input";
import { Select } from "@/components/ui-select";
import { api, formatMoney } from "@/lib/api";
import type {
  IncomeSource,
  Payday,
  PaydayCadence,
  PayslipLine,
  PayslipLineKind,
} from "@/lib/types";
import { cn } from "@/lib/utils";

interface ParsedPayslipRow {
  date: string;
  amount: string;
  source: IncomeSource;
  note: string;
  grossAmount?: string;
  breakdown?: PayslipLine[];
}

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

function defaultTitleForDate(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  if (!y || !m || !d) return iso;
  return new Date(y, m - 1, d).toLocaleDateString("en-US", {
    month: "long",
    day: "numeric",
  });
}

function cadenceForDate(iso: string): PaydayCadence {
  const day = Number(iso.split("-")[2]);
  if (!day || Number.isNaN(day)) return "OTHER";
  return day <= 20 ? "MID_MONTH" : "MONTH_END";
}

function parseBulkLines(raw: string): { rows: ParsedPayslipRow[]; errors: string[] } {
  const rows: ParsedPayslipRow[] = [];
  const errors: string[] = [];
  const lines = raw.split(/\r?\n/);
  lines.forEach((line, idx) => {
    const trimmed = line.trim();
    if (!trimmed) return;
    const parts = trimmed.split(",").map((p) => p.trim());
    const date = parts[0] ?? "";
    const amountRaw = (parts[1] ?? "").replace(/[₱$€£¥,\s]/g, "");
    const sourceRaw = (parts[2] ?? "SALARY").toUpperCase();
    const note = parts.slice(3).join(", ").trim();

    if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) {
      errors.push(`Line ${idx + 1}: use YYYY-MM-DD date format`);
      return;
    }
    const numeric = Number(amountRaw);
    if (!amountRaw || Number.isNaN(numeric) || numeric <= 0) {
      errors.push(`Line ${idx + 1}: invalid amount`);
      return;
    }
    const source: IncomeSource = sourceRaw === "OTHER" ? "OTHER" : "SALARY";
    if (source === "OTHER" && !note) {
      errors.push(`Line ${idx + 1}: add a note for OTHER income`);
      return;
    }
    rows.push({ date, amount: amountRaw, source, note });
  });
  return { rows, errors };
}

export function ImportPayslipsSheet({
  open,
  onOpenChange,
  currency,
  onImported,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  currency: string;
  onImported: (count: number) => Promise<void>;
}) {
  const [mode, setMode] = useState<"single" | "bulk">("single");
  const [date, setDate] = useState("");
  const [amount, setAmount] = useState("");
  const [source, setSource] = useState<IncomeSource>("SALARY");
  const [note, setNote] = useState("");
  const [bulkText, setBulkText] = useState("");
  const [breakdownOpen, setBreakdownOpen] = useState(false);
  const [draftLines, setDraftLines] = useState<DraftLine[]>([]);
  const [nextLineId, setNextLineId] = useState(1);
  const [error, setError] = useState<string | null>(null);
  const [shakeKey, setShakeKey] = useState(0);
  const [busy, setBusy] = useState(false);

  const parsedBulk = useMemo(() => parseBulkLines(bulkText), [bulkText]);
  const chips = useMemo(
    () =>
      source === "OTHER" && is13thNote(note)
        ? [
            { label: THIRTEENTH_LABEL, kind: "EARNING" as PayslipLineKind },
            ...QUICK_CHIPS.filter((c) => c.label !== "Basic Salary"),
          ]
        : QUICK_CHIPS,
    [note, source],
  );

  const breakdownTotals = useMemo(() => {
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
    const computedNet = Math.max(0, gross - deductions - savings);
    return { gross, deductions, savings, computedNet, validLines };
  }, [draftLines]);

  function addChip(label: string, kind: PayslipLineKind, isCustom = false) {
    setDraftLines((prev) => [...prev, { id: nextLineId, label, amount: "", kind, isCustom }]);
    setNextLineId((n) => n + 1);
  }

  function updateLine(id: number, patch: Partial<Omit<DraftLine, "id">>) {
    setDraftLines((prev) => prev.map((l) => (l.id === id ? { ...l, ...patch } : l)));
  }

  function removeLine(id: number) {
    setDraftLines((prev) => prev.filter((l) => l.id !== id));
  }

  async function saveRows(rows: ParsedPayslipRow[]) {
    setBusy(true);
    setError(null);
    let saved = 0;
    try {
      for (const row of rows) {
        const title = row.note || defaultTitleForDate(row.date);
        const created = await api.post<Payday>("/api/v1/paydays", {
          title,
          cadence: cadenceForDate(row.date),
          scheduledDate: row.date,
          payDate: row.date,
          note: row.note || undefined,
        });
        await api.post(`/api/v1/paydays/${created.id}/incomes`, {
          amount: row.amount,
          source: row.source,
          note: row.note || undefined,
          receivedAt: row.date,
          grossAmount: row.grossAmount,
          breakdown: row.breakdown,
        });
        await api.post(`/api/v1/paydays/${created.id}/finish`);
        saved += 1;
      }
      setDate("");
      setAmount("");
      setNote("");
      setBulkText("");
      setDraftLines([]);
      setBreakdownOpen(false);
      onOpenChange(false);
      await onImported(rows.length);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not save payslip.";
      if (saved > 0) {
        await onImported(saved);
        setError(`Saved ${saved} of ${rows.length} before stopping: ${msg}`);
      } else {
        setError(msg);
      }
    } finally {
      setBusy(false);
    }
  }

  async function handleSingleSubmit(e: FormEvent) {
    e.preventDefault();
    const cleaned = amount.replace(/,/g, "").trim();
    const numeric = Number(cleaned);
    if (!date) {
      setError("Pick the pay date.");
      return;
    }
    if (!cleaned || Number.isNaN(numeric) || numeric <= 0) {
      setError("Enter an amount greater than zero.");
      setShakeKey((k) => k + 1);
      return;
    }
    if (source === "OTHER" && !note.trim()) {
      setError("Add a short note describing this other income.");
      return;
    }
    const hasBreakdown = breakdownOpen && breakdownTotals.validLines.length > 0;
    await saveRows([
      {
        date,
        amount: cleaned,
        source,
        note: note.trim(),
        grossAmount:
          hasBreakdown && breakdownTotals.gross > 0
            ? (breakdownTotals.gross / 100).toFixed(2)
            : undefined,
        breakdown: hasBreakdown ? breakdownTotals.validLines : undefined,
      },
    ]);
  }

  async function handleBulkSubmit(e: FormEvent) {
    e.preventDefault();
    if (parsedBulk.errors.length > 0) {
      setError(parsedBulk.errors[0]);
      return;
    }
    if (parsedBulk.rows.length === 0) {
      setError("Paste at least one payslip line.");
      return;
    }
    await saveRows(parsedBulk.rows);
  }

  return (
    <ResponsiveSheet
      open={open}
      onOpenChange={(next) => {
        if (!busy) {
          setError(null);
          onOpenChange(next);
        }
      }}
      title="Add past payslips"
      description="Income only history entries. Spending and savings rate charts stay untouched."
    >
      <div className="space-y-4">
        <div className="grid grid-cols-2 gap-1.5 rounded-full bg-[var(--bg-subtle)] p-1">
          {(
            [
              { id: "single", label: "Single" },
              { id: "bulk", label: "Paste list" },
            ] as const
          ).map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => {
                setMode(item.id);
                setError(null);
              }}
              className={cn(
                "h-9 rounded-full text-[13px] font-semibold transition-colors",
                mode === item.id
                  ? "surface-card text-[var(--ink)]"
                  : "text-[var(--ink-muted)]",
              )}
            >
              {item.label}
            </button>
          ))}
        </div>

        {mode === "single" ? (
          <form onSubmit={handleSingleSubmit} className="space-y-3.5">
            <div className="grid grid-cols-2 gap-2.5">
              <label className="block space-y-1.5">
                <span className="text-[12px] font-medium text-[var(--ink-secondary)]">
                  Pay date
                </span>
                <input
                  type="date"
                  required
                  value={date}
                  onChange={(e) => setDate(e.target.value)}
                  className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3 text-[13px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
              </label>
              <div className="space-y-1.5">
                <span className="text-[12px] font-medium text-[var(--ink-secondary)]">
                  Type
                </span>
                <div className="grid h-11 grid-cols-2 gap-1 rounded-[12px] bg-[var(--bg-subtle)] p-1">
                  {(["SALARY", "OTHER"] as const).map((src) => (
                    <button
                      key={src}
                      type="button"
                      onClick={() => setSource(src)}
                      className={cn(
                        "rounded-[9px] text-[12px] font-semibold transition-colors",
                        source === src
                          ? "surface-card text-[var(--ink)]"
                          : "text-[var(--ink-muted)]",
                      )}
                    >
                      {src === "SALARY" ? "Salary" : "Other"}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div className="space-y-1.5">
              <span className="text-[12px] font-medium text-[var(--ink-secondary)]">
                Net amount
              </span>
              <ScalingMoneyInput
                required
                currency={currency}
                value={amount}
                shakeKey={shakeKey}
                onChange={(next) => {
                  setAmount(next);
                  if (error) setError(null);
                }}
                placeholder="0.00"
              />
            </div>

            <label className="block space-y-1.5">
              <span className="text-[12px] font-medium text-[var(--ink-secondary)]">
                {source === "OTHER" ? "Note (required for Other)" : "Note (optional)"}
              </span>
              <input
                value={note}
                onChange={(e) => setNote(e.target.value)}
                placeholder="e.g. November 30 payslip"
                className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </label>

            <div className="rounded-[14px] border border-[var(--line)]">
              <button
                type="button"
                aria-expanded={breakdownOpen}
                onClick={() => setBreakdownOpen((v) => !v)}
                className="flex h-10 w-full items-center justify-between px-3.5 text-[13px] font-semibold text-[var(--ink)]"
              >
                <span>
                  Payslip breakdown
                  {breakdownTotals.validLines.length > 0 && (
                    <span className="ml-1.5 text-[11px] font-medium text-[var(--ink-muted)]">
                      ({breakdownTotals.validLines.length})
                    </span>
                  )}
                </span>
                <ChevronDown
                  className={cn(
                    "h-4 w-4 text-[var(--ink-muted)] transition-transform",
                    breakdownOpen && "rotate-180",
                  )}
                />
              </button>

              {breakdownOpen && (
                <div className="space-y-4 border-t border-[var(--line)] p-4">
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

                  {breakdownTotals.gross > 0 && (
                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--line)] pt-3.5 text-[12px] text-[var(--ink-secondary)]">
                      <span className="tabular">
                        Gross {formatMoney(breakdownTotals.gross, currency)} · Net{" "}
                        <strong className="text-[var(--ink)]">
                          {formatMoney(breakdownTotals.computedNet, currency)}
                        </strong>
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          setAmount((breakdownTotals.computedNet / 100).toFixed(2))
                        }
                        className="rounded-full bg-[var(--bg-subtle)] px-3 py-1 text-[11.5px] font-semibold text-[var(--ink)] transition hover:bg-[var(--bg-hover)]"
                      >
                        Use net
                      </button>
                    </div>
                  )}
                </div>
              )}
            </div>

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
              <span>{busy ? "Saving..." : "Save past payslip"}</span>
              <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
                <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
              </span>
            </button>
          </form>
        ) : (
          <form onSubmit={handleBulkSubmit} className="space-y-3.5">
            <label className="block space-y-1.5">
              <span className="text-[12px] font-medium text-[var(--ink-secondary)]">
                One line per payslip (date, amount, type, note)
              </span>
              <textarea
                rows={6}
                value={bulkText}
                onChange={(e) => {
                  setBulkText(e.target.value);
                  if (error) setError(null);
                }}
                placeholder={"2026-09-15, 26500.00, SALARY, September 15\n2026-09-30, 26500.00, SALARY, September 30\n2026-10-15, 26609.42, SALARY"}
                className="tabular w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 py-2.5 text-[13px] leading-relaxed text-[var(--ink)] placeholder:text-[var(--ink-muted)]/70 focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </label>

            <div className="flex items-center justify-between text-[12px] text-[var(--ink-muted)]">
              <span className="tabular">
                {parsedBulk.rows.length} valid{" "}
                {parsedBulk.rows.length === 1 ? "payslip" : "payslips"} ready
              </span>
              {parsedBulk.errors.length > 0 && (
                <span className="font-medium text-[var(--danger)]">
                  {parsedBulk.errors.length}{" "}
                  {parsedBulk.errors.length === 1 ? "line needs" : "lines need"} fixing
                </span>
              )}
            </div>

            {error && (
              <p className="rounded-[12px] bg-[var(--danger-soft)] px-3 py-2 text-[12px] font-medium text-[var(--danger)]">
                {error}
              </p>
            )}

            <button
              type="submit"
              disabled={busy || parsedBulk.rows.length === 0}
              className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)] disabled:opacity-50"
            >
              <span>
                {busy
                  ? "Importing..."
                  : `Import ${parsedBulk.rows.length || ""} ${parsedBulk.rows.length === 1 ? "payslip" : "payslips"}`.trim()}
              </span>
              <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
                <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
              </span>
            </button>
          </form>
        )}
      </div>
    </ResponsiveSheet>
  );
}
