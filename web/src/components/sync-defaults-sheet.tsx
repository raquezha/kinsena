"use client";

import { ArrowRight, RefreshCw } from "lucide-react";
import { useCallback, useState } from "react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { api, formatCentsInput, formatMoney } from "@/lib/api";
import type {
  Destination,
  Payday,
  PaydayDetail,
  RouteItem,
  TemplateItem,
} from "@/lib/types";
import { cn } from "@/lib/utils";

interface DiffRow {
  kind: "add" | "update" | "delete";
  paydayId: number;
  paydayTitle: string;
  itemId?: number;
  templateId: number;
  name: string;
  summary: string;
  payload?: Record<string, unknown>;
}

function splitEvery(total: number, isMid: boolean): number {
  const half = Math.floor(total / 2);
  const rem = total % 2;
  return isMid ? half + rem : half;
}

function expectedAmount(t: TemplateItem, p: Payday): number | null {
  if (t.defaultAmount === null) return null;
  if (t.fundFrom === "EVERY" && !t.installmentPerPayday) {
    return splitEvery(t.defaultAmount, p.cadence === "MID_MONTH");
  }
  return t.defaultAmount;
}

function expectedMin(t: TemplateItem, p: Payday): number | null {
  if (t.minimumAmount === null) return null;
  if (t.fundFrom === "EVERY" && !t.installmentPerPayday) {
    return splitEvery(t.minimumAmount, p.cadence === "MID_MONTH");
  }
  return t.minimumAmount;
}

function daysInMonth(year: number, month: number): number {
  return new Date(year, month, 0).getDate();
}

function addMonths(year: number, month: number, delta: number): [number, number] {
  const idx = year * 12 + (month - 1) + delta;
  return [Math.floor(idx / 12), ((idx % 12) + 12) % 12 + 1];
}

function isoDate(year: number, month: number, day: number): string {
  return `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

function fundPaydayIso(dueYear: number, dueMonth: number, dueDay: number): string {
  const clamped = Math.min(Math.max(1, dueDay), daysInMonth(dueYear, dueMonth));
  const endDay = Math.min(30, daysInMonth(dueYear, dueMonth));
  if (clamped >= endDay) return isoDate(dueYear, dueMonth, endDay);
  if (clamped >= 15) return isoDate(dueYear, dueMonth, 15);
  const [py, pm] = addMonths(dueYear, dueMonth, -1);
  return isoDate(py, pm, Math.min(30, daysInMonth(py, pm)));
}

function fitsPayday(t: TemplateItem, p: Payday): boolean {
  if (p.cadence === "OTHER") return false;
  if (t.fundFrom === "EVERY") return true;
  if (t.fundFrom === "MID_MONTH") return p.cadence === "MID_MONTH";
  if (t.fundFrom === "MONTH_END") return p.cadence === "MONTH_END";
  if (t.dueDay === null) return true;
  const sched = p.scheduledDate.slice(0, 10);
  const [sy, sm] = sched.split("-").map(Number);
  if (!sy || !sm) return false;
  for (const offset of [-1, 0, 1]) {
    const [cy, cm] = addMonths(sy, sm, offset);
    if (fundPaydayIso(cy, cm, t.dueDay) === sched) return true;
  }
  return false;
}

function isRouted(item: RouteItem): boolean {
  return item.isDone || item.decision !== "PENDING";
}

export function SyncDefaultsButton({
  openPaydays,
  templates,
  destinations,
  currency,
  onDone,
}: {
  openPaydays: Payday[];
  templates: TemplateItem[];
  destinations: Destination[];
  currency: string;
  onDone: (msg: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [loading, setLoading] = useState(false);
  const [applying, setApplying] = useState(false);
  const [rows, setRows] = useState<DiffRow[]>([]);
  const [keptCount, setKeptCount] = useState(0);

  const preview = useCallback(async () => {
    if (openPaydays.length === 0) return;
    setLoading(true);
    try {
      const details = await Promise.all(
        openPaydays.map((p) => api.get<PaydayDetail>(`/api/v1/paydays/${p.id}`)),
      );
      const byId = new Map(templates.map((t) => [t.id, t]));
      const destMap = new Map(destinations.map((d) => [d.id, d.name]));
      const nextRows: DiffRow[] = [];
      let kept = 0;

      for (const detail of details) {
        const p = detail.payday;
        const present = new Set<number>();

        for (const item of detail.items) {
          if (item.templateId === null) continue;
          present.add(item.templateId);
          const t = byId.get(item.templateId);
          const doneInstallment =
            t && t.installmentCount !== null && t.installmentsCompleted >= t.installmentCount;
          const invalid = !t || !t.isActive || doneInstallment || !fitsPayday(t, p);

          if (invalid) {
            if (isRouted(item)) {
              kept += 1;
            } else {
              nextRows.push({
                kind: "delete",
                paydayId: p.id,
                paydayTitle: p.title.replace(/\s+payday$/i, ""),
                itemId: item.id,
                templateId: item.templateId,
                name: item.name,
                summary: !t
                  ? "Removed from Defaults"
                  : !t.isActive
                    ? "Paused"
                    : doneInstallment
                      ? "Installments done"
                      : "No longer on this payday",
              });
            }
            continue;
          }

          const amt = expectedAmount(t, p);
          const min = expectedMin(t, p);
          const changes: string[] = [];
          if (item.name !== t.name) changes.push(`Name → ${t.name}`);
          if (amt !== null && item.fullAmount !== amt) {
            changes.push(`${formatMoney(item.fullAmount, currency)} → ${formatMoney(amt, currency)}`);
          }
          if (item.minimumAmount !== min) {
            changes.push(
              `Min ${min === null ? "cleared" : formatMoney(min, currency)}`,
            );
          }
          if (item.destinationId !== t.destinationId) {
            changes.push(
              `To ${t.destinationId ? (destMap.get(t.destinationId) ?? "Destination") : "Unassigned"}`,
            );
          }

          if (changes.length > 0) {
            if (isRouted(item)) {
              kept += 1;
            } else {
              nextRows.push({
                kind: "update",
                paydayId: p.id,
                paydayTitle: p.title.replace(/\s+payday$/i, ""),
                itemId: item.id,
                templateId: t.id,
                name: t.name,
                summary: changes.join(" · "),
                payload: {
                  name: t.name,
                  ...(amt !== null ? { fullAmount: formatCentsInput(amt) } : {}),
                  minimumAmount: min === null ? "" : formatCentsInput(min),
                  destinationId: t.destinationId,
                },
              });
            }
          }
        }

        for (const t of templates) {
          if (present.has(t.id) || !t.isActive) continue;
          const doneInstallment =
            t.installmentCount !== null && t.installmentsCompleted >= t.installmentCount;
          if (doneInstallment || !fitsPayday(t, p)) continue;
          const amt = expectedAmount(t, p);
          nextRows.push({
            kind: "add",
            paydayId: p.id,
            paydayTitle: p.title.replace(/\s+payday$/i, ""),
            templateId: t.id,
            name: t.name,
            summary: amt !== null ? `Add ${formatMoney(amt, currency)}` : "Add (varies)",
          });
        }
      }

      setRows(nextRows);
      setKeptCount(kept);
      setOpen(true);
    } finally {
      setLoading(false);
    }
  }, [currency, destinations, openPaydays, templates]);

  async function applyChanges() {
    setApplying(true);
    try {
      const paydaysToAdd = new Set<number>();
      for (const r of rows) {
        if (r.kind === "delete" && r.itemId) {
          await api.del(`/api/v1/items/${r.itemId}`);
        } else if (r.kind === "update" && r.itemId && r.payload) {
          await api.patch(`/api/v1/items/${r.itemId}`, r.payload);
        } else if (r.kind === "add") {
          paydaysToAdd.add(r.paydayId);
        }
      }
      for (const pid of paydaysToAdd) {
        await api.post(`/api/v1/paydays/${pid}/sync-defaults`);
      }
      setOpen(false);
      onDone(rows.length === 0 ? "Already up to date" : "Updated open paydays");
    } finally {
      setApplying(false);
    }
  }

  return (
    <>
      <button
        type="button"
        disabled={loading || openPaydays.length === 0}
        onClick={() => void preview()}
        className="flex h-10 items-center gap-1.5 rounded-full bg-[var(--bg-surface)] px-4 text-[13px] font-semibold text-[var(--ink)] shadow-[var(--shadow-card)] disabled:opacity-50"
      >
        <RefreshCw className={cn("h-4 w-4", loading && "animate-spin")} strokeWidth={1.9} />
        Update payday
      </button>

      <ResponsiveSheet
        open={open}
        onOpenChange={setOpen}
        title="Update open paydays"
        description={
          rows.length === 0
            ? "Your open paydays already match Defaults."
            : `${rows.length} pending change${rows.length === 1 ? "" : "s"} across open paydays.`
        }
        footer={
          rows.length > 0 && (
            <button
              type="button"
              disabled={applying}
              onClick={() => void applyChanges()}
              className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-60"
            >
              <span>{applying ? "Applying..." : `Apply ${rows.length} change${rows.length === 1 ? "" : "s"}`}</span>
              <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
            </button>
          )
        }
      >
        {rows.length === 0 ? (
          <div className="bento-mint rings-bg p-5 text-center">
            <p className="text-[15px] font-bold">Everything is in sync</p>
            <p className="mt-1 text-[13px] opacity-80">
              No adds, updates, or removals needed right now.
            </p>
          </div>
        ) : (
          <div className="space-y-2.5">
            {rows.map((r, i) => (
              <div
                key={`${r.kind}-${r.paydayId}-${r.templateId}-${i}`}
                className="flex items-start justify-between gap-3 rounded-[16px] bg-[var(--bg-subtle)] p-3.5"
              >
                <div className="min-w-0">
                  <p className="truncate text-[14px] font-semibold text-[var(--ink)]">
                    {r.name}
                  </p>
                  <p className="mt-0.5 text-[12px] text-[var(--ink-muted)]">
                    {r.paydayTitle} · {r.summary}
                  </p>
                </div>
                <span
                  className={cn(
                    "shrink-0 rounded-full px-2.5 py-0.5 text-[11px] font-bold uppercase",
                    r.kind === "add" && "bg-[var(--positive-soft)] text-[var(--positive)]",
                    r.kind === "update" && "bg-[var(--pastel-sky)] text-[var(--pastel-sky-ink)]",
                    r.kind === "delete" && "bg-[var(--danger-soft)] text-[var(--danger)]",
                  )}
                >
                  {r.kind}
                </span>
              </div>
            ))}
            {keptCount > 0 && (
              <p className="pt-1 text-center text-[12px] text-[var(--ink-muted)]">
                {keptCount} already-routed item{keptCount === 1 ? "" : "s"} left untouched.
              </p>
            )}
          </div>
        )}
      </ResponsiveSheet>
    </>
  );
}
