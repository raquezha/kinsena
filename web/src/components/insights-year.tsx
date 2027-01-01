"use client";

import { Select } from "@/components/ui-select";
import { formatMoney } from "@/lib/api";
import type { DeltaTone, YearDelta, YearSummary, YearSummaryDeltas } from "@/lib/insights-year";

function cnYear(active: boolean): string {
  return (
    "tabular rounded-full px-2.5 py-0.5 text-[11.5px] font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] " +
    (active
      ? "bg-[var(--accent)] text-[var(--accent-ink)]"
      : "bg-[var(--bg-surface)] text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)] hover:text-[var(--ink)]")
  );
}

const TONE_CLASS: Record<DeltaTone | "neutral", string> = {
  up: "bg-[var(--positive-soft)] text-[var(--positive)]",
  down: "bg-[var(--warning-soft)] text-[var(--warning)]",
  flat: "bg-[var(--bg-subtle)] text-[var(--ink-secondary)]",
  neutral: "bg-[var(--bg-subtle)] text-[var(--ink-secondary)]",
};

function DeltaBadge({ delta, neutral = false }: { delta: YearDelta | null; neutral?: boolean }) {
  if (!delta) return null;
  return (
    <span
      data-yoy-badge=""
      className={`tabular mt-1.5 inline-block max-w-full whitespace-nowrap rounded-full px-2 py-0.5 text-[10.5px] font-semibold ${
        TONE_CLASS[neutral ? "neutral" : delta.tone]
      }`}
    >
      {delta.text}
    </span>
  );
}

function Stat({
  label,
  value,
  delta,
  neutral,
}: {
  label: string;
  value: string;
  delta: YearDelta | null;
  neutral?: boolean;
}) {
  return (
    <div className="flex min-w-0 flex-col items-start overflow-hidden" data-year-stat={label}>
      <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
        {label}
      </p>
      <p
        title={value}
        className="font-display tabular mt-1.5 max-w-full truncate text-[18px] font-bold leading-tight text-[var(--ink)] sm:text-[21px]"
      >
        {value}
      </p>
      <DeltaBadge delta={delta} neutral={neutral} />
    </div>
  );
}

function YearFilter({
  years,
  year,
  onSelect,
}: {
  years: string[];
  year: string;
  onSelect: (year: string) => void;
}) {
  if (years.length > 4) {
    return (
      <Select
        aria-label="Filter insights by year"
        data-year-pills=""
        value={year}
        onChange={(e) => onSelect(e.target.value)}
        className="tabular h-8 rounded-full border border-[var(--line)] bg-[var(--bg-surface)] pr-8 pl-3 text-[12px] font-semibold text-[var(--ink)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
      >
        {years.map((y) => (
          <option key={y} value={y}>
            {y}
          </option>
        ))}
      </Select>
    );
  }
  return (
    <div
      role="group"
      aria-label="Filter insights by year"
      data-year-pills=""
      className="flex max-w-full flex-wrap items-center gap-1"
    >
      {years.map((y) => (
        <button
          key={y}
          type="button"
          aria-pressed={y === year}
          onClick={() => onSelect(y)}
          className={cnYear(y === year)}
        >
          {y}
        </button>
      ))}
    </div>
  );
}

/** Year selector: pills for 2-4 years, compact dropdown for 5+ years. */
export function YearInReview({
  years,
  year,
  onSelect,
  summary,
  deltas,
  currency,
  showSummary = true,
}: {
  years: string[];
  year: string;
  onSelect: (year: string) => void;
  summary: YearSummary;
  deltas: YearSummaryDeltas;
  currency: string;
  showSummary?: boolean;
}) {
  if (!showSummary) {
    if (years.length < 2) return null;
    return (
      <div
        data-year-pills-only={year}
        className="flex min-h-7 max-w-full items-center justify-end px-1"
      >
        <YearFilter years={years} year={year} onSelect={onSelect} />
      </div>
    );
  }
  return (
    <section className="space-y-3" data-year-review={year}>
      <div className="flex min-h-7 items-center justify-between gap-x-3 px-1">
        <h2 className="text-[15px] font-semibold text-[var(--ink)]">{year} in review</h2>
        {years.length > 1 && (
          <YearFilter years={years} year={year} onSelect={onSelect} />
        )}
      </div>
      <div className="surface-card grid grid-cols-1 gap-x-6 gap-y-5 p-5 sm:grid-cols-2 sm:p-6">
        <Stat label="Gross" value={formatMoney(summary.gross, currency)} delta={deltas.gross} />
        <Stat label="Net pay" value={formatMoney(summary.net, currency)} delta={deltas.net} />
        <Stat
          label="Tax & gov't"
          value={formatMoney(summary.deductions, currency)}
          delta={deltas.deductions}
          neutral
        />
        <Stat
          label="Unallocated"
          value={summary.freeRate === null ? "\u2014" : `${summary.freeRate}%`}
          delta={deltas.freeRate}
        />
      </div>
    </section>
  );
}

/** Understated divider that separates year-scoped cards from live, current-state cards. */
export function RightNowHeader() {
  return (
    <div className="flex items-center gap-3 px-1 pt-1" data-right-now="">
      <h2 className="text-[15px] font-semibold text-[var(--ink)]">Right now</h2>
      <span className="h-px flex-1 bg-[var(--line)]" aria-hidden="true" />
    </div>
  );
}
