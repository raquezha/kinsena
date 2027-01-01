"use client";

import { motion } from "motion/react";
import { useMemo, useState } from "react";
import { effectiveItemAmount, formatMoney, formatShortDate } from "@/lib/api";
import { bulletScale } from "@/lib/chart-geometry";
import {
  basicPerPayday,
  collectBasicRows,
  collectThirteenthSlips,
  is13thNote,
  planNextThirteenth,
  THIRTEENTH_LABEL,
} from "@/lib/thirteenth";
import type { PaydayDetail, TemplateItem } from "@/lib/types";
import { CALM_EASE, BarLabel, compactMoney, type PaydayChartPoint, useElementWidth } from "./chart-shared";
import { barGapPx, planBarLabels } from "@/lib/chart-labels";

export function IncomeMixCard({
  details,
  currency,
}: {
  details: PaydayDetail[];
  currency: string;
}) {
  const mix = useMemo(() => {
    let salary = 0;
    let other = 0;
    for (const d of details) {
      for (const inc of d.incomes) {
        if (inc.source === "OTHER") other += inc.amount;
        else salary += inc.amount;
      }
    }
    const total = salary + other;
    const salPct = total > 0 ? Math.round((salary / total) * 100) : 0;
    const otherPct = total > 0 ? 100 - salPct : 0;
    return { salary, other, total, salPct, otherPct };
  }, [details]);

  if (mix.total === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.2, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Income mix
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          {mix.other > 0 ? (
            <>
              <span className="tabular font-semibold text-[var(--ink)]">{mix.otherPct}%</span> came from extra income.
            </>
          ) : (
            "All recorded income is base salary."
          )}
        </p>
      </div>

      <div className="space-y-3">
        <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full">
          {mix.salary > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.14, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, mix.salPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--accent)] opacity-90"
            />
          )}
          {mix.other > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.2, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, mix.otherPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--positive-bar)] opacity-85"
            />
          )}
        </div>

        <div className="grid grid-cols-2 gap-3 text-[12px]">
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent)] opacity-90" />
              Salary
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(mix.salary, currency)}
            </p>
          </div>
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)] opacity-85" />
              Extra
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(mix.other, currency)}
            </p>
          </div>
        </div>
      </div>
    </motion.section>
  );
}

export function DecisionHabitsCard({ details }: { details: PaydayDetail[] }) {
  const habits = useMemo(() => {
    const counts = { FULL: 0, MINIMUM: 0, CUSTOM: 0, SKIPPED: 0 };
    let total = 0;
    for (const d of details) {
      for (const item of d.items) {
        if (item.decision === "FULL") counts.FULL += 1;
        else if (item.decision === "MINIMUM") counts.MINIMUM += 1;
        else if (item.decision === "CUSTOM") counts.CUSTOM += 1;
        else if (item.decision === "SKIPPED") counts.SKIPPED += 1;
        else continue;
        total += 1;
      }
    }
    return {
      total,
      fullPct: total > 0 ? Math.round((counts.FULL / total) * 100) : 0,
      rows: [
        { label: "Full", count: counts.FULL, color: "var(--positive-bar)" },
        { label: "Min", count: counts.MINIMUM, color: "var(--warning)" },
        { label: "Custom", count: counts.CUSTOM, color: "var(--accent)" },
        { label: "Skipped", count: counts.SKIPPED, color: "var(--ink-muted)" },
      ].filter((r) => r.count > 0),
    };
  }, [details]);

  if (habits.total === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.22, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Payment decisions
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          Full payment selected for <span className="tabular font-semibold text-[var(--ink)]">{habits.fullPct}%</span> of decisions.
        </p>
      </div>

      <div className="space-y-2.5">
        <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full">
          {habits.rows.map((r, idx) => (
            <motion.div
              key={r.label}
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.5, delay: 0.12 + idx * 0.05, ease: CALM_EASE }}
              style={{
                width: `${Math.max(4, Math.round((r.count / habits.total) * 100))}%`,
                backgroundColor: r.color,
                transformOrigin: "left",
              }}
              className="h-full rounded-full opacity-85"
            />
          ))}
        </div>

        <div className="flex flex-wrap gap-x-3.5 gap-y-1 text-[11.5px] text-[var(--ink-muted)]">
          {habits.rows.map((r) => (
            <span key={r.label} className="flex items-center gap-1.5">
              <span
                className="h-2 w-2 rounded-full opacity-85"
                style={{ backgroundColor: r.color }}
              />
              {r.label}
              <span className="tabular font-semibold text-[var(--ink)]">{r.count}</span>
            </span>
          ))}
        </div>
      </div>
    </motion.section>
  );
}

export function ExpectedVarianceCard({
  points,
  currency,
}: {
  points: PaydayChartPoint[];
  currency: string;
}) {
  const variance = useMemo(() => {
    const withExpected = points.filter(
      (pt) => pt.payday.expectedAmount !== null && pt.payday.expectedAmount > 0,
    );
    if (withExpected.length === 0) return null;
    const totalExpected = withExpected.reduce((s, pt) => s + (pt.payday.expectedAmount ?? 0), 0);
    const totalReceived = withExpected.reduce((s, pt) => s + pt.received, 0);
    const diff = totalReceived - totalExpected;
    const aboveCount = withExpected.filter((pt) => pt.received > (pt.payday.expectedAmount ?? 0)).length;
    return { count: withExpected.length, totalExpected, totalReceived, diff, aboveCount };
  }, [points]);

  if (!variance) return null;

  const isPositive = variance.diff > 0;
  const isZero = variance.diff === 0;

  const ratio = variance.totalExpected > 0
    ? Math.min(100, Math.round((variance.totalReceived / variance.totalExpected) * 100))
    : 0;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.35, delay: 0.16, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between gap-3 self-start p-5 sm:self-stretch"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Expected vs actual
        </p>
        <p
          className={`font-display tabular mt-1 text-[24px] font-bold leading-tight ${
            isPositive
              ? "text-[var(--positive)]"
              : isZero
                ? "text-[var(--ink)]"
                : "text-[var(--warning)]"
          }`}
        >
          {isZero
            ? "On target"
            : `${isPositive ? "+" : "-"}${compactMoney(Math.abs(variance.diff), currency)}`}
        </p>
        <p className="mt-0.5 text-[12px] text-[var(--ink-secondary)]">
          {isPositive
            ? "above expected across tracked paydays."
            : isZero
              ? "matches expected salary exactly."
              : "below expected across tracked paydays."}
        </p>
        <div className="mt-3 space-y-1.5">
          <div className="h-2 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
            <div
              className={`h-full rounded-full ${isPositive || isZero ? "bg-[var(--positive-bar)]" : "bg-[var(--warning)]"}`}
              style={{ width: `${ratio}%` }}
            />
          </div>
          <div className="tabular flex justify-between text-[11px] text-[var(--ink-muted)]">
            <span>{ratio}% of expected</span>
            <span>Plan {compactMoney(variance.totalExpected, currency)}</span>
          </div>
        </div>
      </div>

      <div className="flex items-center justify-between border-t border-[var(--line)] pt-3 text-[11.5px] text-[var(--ink-muted)]">
        <span className="tabular">
          {variance.aboveCount} of {variance.count} beat plan
        </span>
        <span className="tabular font-semibold text-[var(--ink-secondary)]">
          {compactMoney(variance.totalReceived, currency)} in
        </span>
      </div>
    </motion.section>
  );
}


export function DivergingVarianceChart({
  points,
  currency,
}: {
  points: PaydayChartPoint[];
  currency: string;
}) {
  const [activeId, setActiveId] = useState<number | null>(null);
  const [barsRef, barsWidth] = useElementWidth();

  const items = useMemo(() => {
    return [...points]
      .reverse()
      .filter((pt) => pt.payday.expectedAmount !== null && pt.payday.expectedAmount > 0)
      .map((pt) => {
        const expected = pt.payday.expectedAmount ?? 0;
        return {
          ...pt,
          expected,
          delta: pt.received - expected,
        };
      });
  }, [points]);

  const maxAbs = useMemo(
    () => items.reduce((m, it) => Math.max(m, Math.abs(it.delta)), 1),
    [items],
  );

  const focused = useMemo(() => {
    if (items.length === 0) return null;
    if (activeId !== null) return items.find((i) => i.payday.id === activeId) ?? items[items.length - 1];
    return items[items.length - 1];
  }, [items, activeId]);

  const focusedIdx = focused ? items.findIndex((i) => i.payday.id === focused.payday.id) : -1;
  const visibleLabels = useMemo(
    () =>
      planBarLabels({
        chartWidth: barsWidth,
        labels: items.map((i) => i.label),
        selectedIndex: focusedIdx >= 0 ? focusedIdx : null,
      }),
    [items, barsWidth, focusedIdx],
  );
  const barGap = barGapPx(barsWidth || 320, items.length);

  if (items.length === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.14, ease: CALM_EASE }}
      className="surface-card min-w-0 space-y-4 overflow-hidden p-5"
    >
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            {focused ? `Variance · ${focused.label}` : "Salary variance"}
          </p>
          <p
            className={`font-display tabular mt-0.5 text-[22px] font-bold leading-tight ${
              focused && focused.delta > 0
                ? "text-[var(--positive)]"
                : focused && focused.delta < 0
                  ? "text-[var(--warning)]"
                  : "text-[var(--ink)]"
            }`}
          >
            {focused
              ? focused.delta === 0
                ? "On plan"
                : `${focused.delta > 0 ? "+" : "-"}${compactMoney(Math.abs(focused.delta), currency)}`
              : "On plan"}
          </p>
        </div>
        {focused && (
          <p className="tabular text-right text-[11px] text-[var(--ink-muted)]">
            {compactMoney(focused.received, currency)} vs {compactMoney(focused.expected, currency)}
          </p>
        )}
      </div>

      <div className="relative h-[120px] pt-2">
        <div className="pointer-events-none absolute inset-x-0 top-1/2 border-t border-dashed border-[var(--line-strong)]" />
        <div ref={barsRef} style={{ columnGap: barGap }} className="relative flex h-full items-stretch">
          {items.map((it, idx) => {
            const pct = Math.max(8, Math.round((Math.abs(it.delta) / maxAbs) * 92));
            const isPos = it.delta >= 0;
            const isSel = focused?.payday.id === it.payday.id;
            return (
              <button
                key={it.payday.id}
                type="button"
                onMouseEnter={() => setActiveId(it.payday.id)}
                onFocus={() => setActiveId(it.payday.id)}
                onClick={() => setActiveId(it.payday.id)}
                aria-label={`${it.label}: ${isPos ? "+" : "-"}${formatMoney(Math.abs(it.delta), currency)} vs expected`}
                className="group relative flex min-w-0 flex-1 flex-col items-center rounded-[8px] focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
              >
                <div className="flex w-full flex-1 items-end justify-center pb-0.5">
                  {isPos && it.delta !== 0 && (
                    <motion.div
                      initial={{ scaleY: 0 }}
                      animate={{ scaleY: 1, opacity: isSel ? 1 : 0.65 }}
                      transition={{ duration: 0.45, delay: idx * 0.04, ease: CALM_EASE }}
                      style={{ height: `${pct}%`, transformOrigin: "bottom" }}
                      className="w-full max-w-[26px] rounded-t-[6px] bg-[var(--positive-bar)]"
                    />
                  )}
                </div>
                <div className="flex w-full flex-1 items-start justify-center pt-0.5">
                  {!isPos && (
                    <motion.div
                      initial={{ scaleY: 0 }}
                      animate={{ scaleY: 1, opacity: isSel ? 1 : 0.65 }}
                      transition={{ duration: 0.45, delay: idx * 0.04, ease: CALM_EASE }}
                      style={{ height: `${pct}%`, transformOrigin: "top" }}
                      className="w-full max-w-[26px] rounded-b-[6px] bg-[var(--warning)]"
                    />
                  )}
                </div>
                <span className="mt-1 block w-full">
                  <BarLabel text={it.label} selected={isSel} visible={visibleLabels.has(idx)} />
                </span>
              </button>
            );
          })}
        </div>
      </div>

      <p className="text-[11.5px] text-[var(--ink-muted)]">
        Bars above the line beat expected salary; bars below came in under.
      </p>
    </motion.section>
  );
}

export function BillVolatilityChart({
  details,
  currency,
}: {
  details: PaydayDetail[];
  currency: string;
}) {
  const rows = useMemo(() => {
    const byName = new Map<string, { name: string; values: number[] }>();
    const ordered = [...details].reverse();
    for (const d of ordered) {
      for (const item of d.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        const key = item.name.trim().toLowerCase();
        const entry = byName.get(key) ?? { name: item.name.trim(), values: [] };
        entry.values.push(effectiveItemAmount(item));
        byName.set(key, entry);
      }
    }
    const list = Array.from(byName.values())
      .filter((r) => r.values.length >= 2)
      .map((r) => {
        const min = Math.min(...r.values);
        const max = Math.max(...r.values);
        const latest = r.values[r.values.length - 1];
        const avg = Math.round(r.values.reduce((s, v) => s + v, 0) / r.values.length);
        return { ...r, min, max, latest, avg, spread: max - min };
      })
      .filter((r) => r.spread > 0)
      .sort((a, b) => b.spread - a.spread)
      .slice(0, 5);

    const globalMax = list.reduce((m, r) => Math.max(m, r.max), 1);
    return { list, globalMax };
  }, [details]);

  if (rows.list.length === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.2, ease: CALM_EASE }}
      className="surface-card space-y-4 p-5"
    >
      <div className="flex items-baseline justify-between gap-2">
        <div className="min-w-0">
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Variable bill swings
          </p>
          <p className="mt-0.5 text-[11px] text-[var(--ink-muted)]">
            Checked-off Payday routed amounts, not actual billed usage.
          </p>
        </div>
        <p className="shrink-0 text-[11px] text-[var(--ink-muted)]">Min to max range</p>
      </div>

      <div className="space-y-3.5">
        {rows.list.map((r, idx) => {
          const leftPct = Math.round((r.min / rows.globalMax) * 100);
          const rightPct = Math.round((r.max / rows.globalMax) * 100);
          const latestPct = Math.min(98, Math.max(2, Math.round((r.latest / rows.globalMax) * 100)));
          const widthPct = Math.max(4, rightPct - leftPct);
          return (
            <div key={`${r.name}-${idx}`} className="space-y-1.5">
              <div className="flex items-baseline justify-between gap-2 text-[12.5px]">
                <span className="truncate font-medium text-[var(--ink)]">{r.name}</span>
                <span className="tabular shrink-0 text-[11px] text-[var(--ink-muted)]">
                  {compactMoney(r.min, currency)} to {compactMoney(r.max, currency)}
                </span>
              </div>
              <div className="relative h-2.5 w-full rounded-full bg-[var(--bg-subtle)]">
                <motion.div
                  initial={{ scaleX: 0 }}
                  animate={{ scaleX: 1 }}
                  transition={{ duration: 0.5, delay: 0.1 + idx * 0.05, ease: CALM_EASE }}
                  style={{ left: `${leftPct}%`, width: `${widthPct}%`, transformOrigin: "left" }}
                  className="absolute inset-y-0.5 rounded-full bg-[var(--accent)] opacity-35"
                />
                <span
                  style={{ left: `${latestPct}%` }}
                  title={`Latest: ${formatMoney(r.latest, currency)} · Avg: ${formatMoney(r.avg, currency)}`}
                  className="absolute top-1/2 h-3 w-3 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-[var(--bg-surface)] bg-[var(--accent)]"
                />
              </div>
            </div>
          );
        })}
      </div>

      <p className="text-[11.5px] text-[var(--ink-muted)]">
        Dot marks the latest amount inside each bill&apos;s historical range.
      </p>
    </motion.section>
  );
}


export function PunctualityCard({
  details,
  currency,
}: {
  details: PaydayDetail[];
  currency: string;
}) {
  const [activeKey, setActiveKey] = useState<string | null>(null);

  const stats = useMemo(() => {
    const entries: Array<{
      key: string;
      date: string;
      label: string;
      minutes: number;
      amount: number;
    }> = [];

    for (const d of details) {
      for (const inc of d.incomes) {
        if (!inc.breakdown || inc.breakdown.length === 0) continue;
        let minutes = 0;
        let amount = 0;
        for (const line of inc.breakdown) {
          if (line.label.trim().toLowerCase() === "late/undertime" && line.amount > 0) {
            amount += line.amount;
            if (line.minutes && line.minutes > 0) minutes += line.minutes;
          }
        }
        const date = inc.receivedAt || d.payday.payDate;
        entries.push({
          key: `${d.payday.id}:${inc.id}`,
          date,
          label: formatShortDate(date),
          minutes,
          amount,
        });
      }
    }

    if (entries.length === 0) return null;
    entries.sort((a, b) => a.date.localeCompare(b.date));

    const totalMinutes = entries.reduce((s, e) => s + e.minutes, 0);
    const totalAmount = entries.reduce((s, e) => s + e.amount, 0);
    let streak = 0;
    for (let i = entries.length - 1; i >= 0; i--) {
      if (entries[i].amount === 0 && entries[i].minutes === 0) streak += 1;
      else break;
    }

    return { entries, totalMinutes, totalAmount, streak };
  }, [details]);

  if (!stats) return null;

  const focused =
    (activeKey ? stats.entries.find((e) => e.key === activeKey) : undefined) ??
    stats.entries[stats.entries.length - 1];
  const allClean = stats.totalAmount === 0 && stats.totalMinutes === 0;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="surface-card min-w-0 space-y-5 overflow-hidden p-6"
    >
      <div className="space-y-1.5">
        <div className="flex items-center justify-between gap-3">
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Punctuality
          </p>
          <span
            className={`shrink-0 rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
              allClean || stats.streak > 0
                ? "bg-[var(--positive-soft)] text-[var(--positive)]"
                : "bg-[var(--pastel-butter)] text-[var(--pastel-butter-ink)]"
            }`}
          >
            {stats.streak > 0 ? `${stats.streak} clean streak` : "Keep going"}
          </span>
        </div>
        <p className="font-display tabular text-[28px] font-bold leading-none text-[var(--ink)]">
          {stats.totalMinutes > 0 ? `${stats.totalMinutes} min` : "0 min"}
        </p>
        <p className="text-[12px] text-[var(--ink-muted)]">
          {allClean
            ? `No late or undertime across ${stats.entries.length} ${stats.entries.length === 1 ? "slip" : "slips"}.`
            : `${formatMoney(stats.totalAmount, currency)} late/undertime across ${stats.entries.length} ${stats.entries.length === 1 ? "slip" : "slips"}`}
        </p>
      </div>

      <div className="space-y-2.5">
        <div className="flex items-center gap-1.5">
          {stats.entries.map((entry) => {
            const clean = entry.amount === 0 && entry.minutes === 0;
            const selected = focused.key === entry.key;
            return (
              <button
                key={entry.key}
                type="button"
                onMouseEnter={() => setActiveKey(entry.key)}
                onFocus={() => setActiveKey(entry.key)}
                onClick={() => setActiveKey(entry.key)}
                aria-label={`${entry.label}: ${clean ? "On time" : `${entry.minutes} min, ${formatMoney(entry.amount, currency)}`}`}
                className={`h-2.5 min-w-0 flex-1 rounded-full transition ${
                  clean
                    ? "bg-[var(--positive-bar)]"
                    : "bg-[var(--danger)]"
                } ${
                  selected
                    ? "opacity-100 ring-2 ring-[var(--ink)]/25 ring-offset-2 ring-offset-[var(--bg-surface)]"
                    : clean
                      ? "opacity-45 hover:opacity-80"
                      : "opacity-75 hover:opacity-100"
                }`}
              />
            );
          })}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] text-[var(--ink-muted)]">
          <p className="tabular">
            {focused.label}:{" "}
            <span className="font-medium text-[var(--ink-secondary)]">
              {focused.amount === 0 && focused.minutes === 0
                ? "On time (0 min)"
                : `${focused.minutes > 0 ? `${focused.minutes} min · ` : ""}${formatMoney(focused.amount, currency)}`}
            </span>
          </p>
          <div className="flex items-center gap-3 text-[11px]">
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)] opacity-60" />
              On time
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-[var(--danger)] opacity-80" />
              Late
            </span>
          </div>
        </div>
      </div>
    </motion.section>
  );
}

export function IncomeHorizonCard({
  points,
  allPoints,
  year,
  currency,
}: {
  /** Paydays for Payday and Month views (the selected year when `year` is set). */
  points: PaydayChartPoint[];
  /** Every closed payday; the Year view compares all years from these. Defaults to `points`. */
  allPoints?: PaydayChartPoint[];
  /** Selected year, highlighted by default in the Year view. */
  year?: string | null;
  currency: string;
}) {
  const [granularity, setGranularity] = useState<"payday" | "month" | "year">("month");
  const [activeKey, setActiveKey] = useState<string | null>(null);
  const [barsRef, barsWidth] = useElementWidth();

  const buckets = useMemo(() => {
    const valid = (granularity === "year" ? (allPoints ?? points) : points).filter((p) => p.received > 0);
    if (granularity === "payday") {
      const spansYears = new Set(valid.map((p) => p.payday.payDate.slice(0, 4))).size > 1;
      return [...valid].reverse().map((p) => ({
        key: `p:${p.payday.id}`,
        label: spansYears ? `${p.label} ’${p.payday.payDate.slice(2, 4)}` : p.label,
        total: p.received,
        bonus13th: p.bonus13th ?? 0,
      }));
    }

    const years = new Set(valid.map((p) => p.payday.payDate.slice(0, 4)));
    const multiYear = years.size > 1;
    const map = new Map<
      string,
      { key: string; label: string; total: number; bonus13th: number }
    >();
    for (const p of valid) {
      const iso = p.payday.payDate.slice(0, 10);
      const b13 = p.bonus13th ?? 0;
      if (granularity === "month") {
        const key = iso.slice(0, 7);
        const [y, m] = key.split("-").map(Number);
        const label =
          y && m
            ? multiYear
              ? `${new Date(y, m - 1, 1).toLocaleDateString("en-US", { month: "short" })} ’${String(y).slice(-2)}`
              : new Date(y, m - 1, 1).toLocaleDateString("en-US", { month: "short" })
            : key;
        const prev = map.get(key) ?? { key, label, total: 0, bonus13th: 0 };
        prev.total += p.received;
        prev.bonus13th += b13;
        map.set(key, prev);
      } else {
        const key = iso.slice(0, 4);
        const prev = map.get(key) ?? { key, label: key, total: 0, bonus13th: 0 };
        prev.total += p.received;
        prev.bonus13th += b13;
        map.set(key, prev);
      }
    }
    return Array.from(map.values()).sort((a, b) => a.key.localeCompare(b.key));
  }, [points, allPoints, granularity]);

  const activeIdx = activeKey ? buckets.findIndex((b) => b.key === activeKey) : -1;
  const yearIdx = granularity === "year" && year ? buckets.findIndex((b) => b.key === year) : -1;
  const focusedIdx = Math.max(0, activeIdx >= 0 ? activeIdx : yearIdx >= 0 ? yearIdx : buckets.length - 1);
  const sparse = granularity === "year" || buckets.length <= 6;
  const showValues = sparse;
  const visibleLabels = useMemo(
    () =>
      planBarLabels({
        chartWidth: barsWidth,
        labels: buckets.map((b) => b.label),
        selectedIndex: focusedIdx,
      }),
    [buckets, barsWidth, focusedIdx],
  );
  const barGap = barGapPx(barsWidth || 320, buckets.length);

  if (buckets.length === 0) return null;

  const maxVal = buckets.reduce((m, b) => Math.max(m, b.total), 1);
  const avgVal = Math.round(buckets.reduce((s, b) => s + b.total, 0) / buckets.length);
  const focused = buckets[focusedIdx] ?? buckets[buckets.length - 1];
  const anyBonus = buckets.some((b) => b.bonus13th > 0);
  const showAvg = buckets.length > 1;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="surface-card min-w-0 space-y-5 overflow-hidden p-6"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Income by {granularity} · {focused.label}
          </p>
          <div className="mt-1 flex flex-wrap items-baseline gap-2.5">
            <p className="font-display tabular text-[26px] font-bold leading-none text-[var(--ink)]">
              {formatMoney(focused.total, currency)}
            </p>
            {focused.bonus13th > 0 && (
              <span className="tabular rounded-full bg-[var(--positive-soft)] px-2 py-0.5 text-[11px] font-semibold text-[var(--positive)]">
                incl. +{compactMoney(focused.bonus13th, currency)} 13th
              </span>
            )}
          </div>
        </div>

        <div className="inline-flex rounded-full bg-[var(--bg-subtle)] p-1">
          {(
            [
              { id: "payday", label: "Payday" },
              { id: "month", label: "Month" },
              { id: "year", label: "Year" },
            ] as const
          ).map((opt) => {
            const active = granularity === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                aria-pressed={active}
                onClick={() => {
                  setGranularity(opt.id);
                  setActiveKey(null);
                }}
                className={`relative rounded-full px-3 py-1 text-[11.5px] font-semibold transition-colors ${
                  active ? "text-[var(--accent-ink)]" : "text-[var(--ink-secondary)] hover:text-[var(--ink)]"
                }`}
              >
                {active && (
                  <motion.span
                    layoutId="income-horizon-pill"
                    transition={{ type: "spring", stiffness: 380, damping: 32 }}
                    className="absolute inset-0 rounded-full bg-[var(--accent)]"
                  />
                )}
                <span className="relative z-10">{opt.label}</span>
              </button>
            );
          })}
        </div>
      </div>

      <div className="min-w-0">
        <div
          role="group"
          aria-label={`Income by ${granularity}`}
          data-income-plot={granularity}
          className="relative h-[160px]"
        >
          {/* Inner plot area: leaves headroom for direct value labels so bars never touch the card edge. */}
          <div className="absolute inset-x-0 top-5 bottom-0">
            {showAvg && (
              <div
                aria-hidden="true"
                data-testid="income-avg-line"
                style={{ bottom: `${Math.min(100, (avgVal / maxVal) * 100)}%` }}
                className="pointer-events-none absolute inset-x-0 z-0 border-t border-dashed border-[var(--line-strong)]"
              />
            )}
            <div
              ref={barsRef}
              style={{ columnGap: barGap }}
              className="relative z-10 flex h-full items-end"
            >
              {buckets.map((bucket, idx) => {
                const heightPct = Math.max(6, Math.round((bucket.total / maxVal) * 100));
                const bonusPct =
                  bucket.bonus13th > 0
                    ? Math.min(100, Math.max(8, Math.round((bucket.bonus13th / bucket.total) * 100)))
                    : 0;
                const isSelected = focusedIdx === idx;
                return (
                  <button
                    key={bucket.key}
                    type="button"
                    onMouseEnter={() => setActiveKey(bucket.key)}
                    onFocus={() => setActiveKey(bucket.key)}
                    onClick={() => setActiveKey(bucket.key)}
                    aria-label={`${bucket.label}: ${formatMoney(bucket.total, currency)}${
                      bucket.bonus13th > 0
                        ? `, includes ${formatMoney(bucket.bonus13th, currency)} 13th month pay`
                        : ""
                    }`}
                    className="group flex h-full min-w-0 flex-1 items-end justify-center focus:outline-none focus-visible:[&>div>div]:ring-2 focus-visible:[&>div>div]:ring-[var(--accent)]"
                  >
                    <div
                      style={{ height: `${heightPct}%` }}
                      className={`relative w-full ${sparse ? "max-w-[56px]" : "max-w-[42px]"}`}
                    >
                      {showValues && (
                        <span
                          data-income-value=""
                          className={`tabular pointer-events-none absolute bottom-full left-1/2 mb-1 -translate-x-1/2 whitespace-nowrap rounded bg-[var(--bg-surface)] px-1 text-[10.5px] leading-3 font-semibold transition-colors ${
                            isSelected ? "text-[var(--ink)]" : "text-[var(--ink-muted)]"
                          }`}
                        >
                          {compactMoney(bucket.total, currency)}
                        </span>
                      )}
                      <motion.div
                        initial={{ scaleY: 0, opacity: 0.4 }}
                        animate={{ scaleY: 1, opacity: isSelected ? 1 : 0.5 }}
                        transition={{
                          scaleY: { duration: 0.45, delay: Math.min(idx, 24) * 0.02, ease: CALM_EASE },
                          opacity: { duration: 0.18 },
                        }}
                        style={{ transformOrigin: "bottom" }}
                        className="flex h-full w-full flex-col justify-end overflow-hidden rounded-[10px]"
                      >
                        {bonusPct > 0 && (
                          <div
                            style={{ height: `${bonusPct}%` }}
                            className="w-full shrink-0 border-b-2 border-[var(--bg-surface)] bg-[var(--brand-mint)] opacity-80"
                          />
                        )}
                        <div
                          className={`w-full flex-1 ${
                            isSelected ? "bg-[var(--accent)]" : "bg-[var(--positive-bar)] group-hover:opacity-80"
                          }`}
                        />
                      </motion.div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
        <div style={{ columnGap: barGap }} className="mt-2.5 flex">
          {buckets.map((bucket, idx) => (
            <div key={bucket.key} className="min-w-0 flex-1">
              <BarLabel
                text={bucket.label}
                selected={focusedIdx === idx}
                visible={visibleLabels.has(idx)}
              />
            </div>
          ))}
        </div>
      </div>

      {(showAvg || anyBonus) && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-[var(--ink-muted)]">
          {showAvg && (
            <span className="flex items-center gap-1.5">
              <span className="w-3 border-t border-dashed border-[var(--line-strong)]" aria-hidden="true" />
              <span className="tabular" data-testid="income-avg-label">
                Avg {compactMoney(avgVal, currency)}
              </span>
            </span>
          )}
          {anyBonus && (
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-[var(--brand-mint)]" aria-hidden="true" />
              13th month pay
            </span>
          )}
        </div>
      )}

      <p className="text-[12px] text-[var(--ink-muted)]">
        Average {formatMoney(avgVal, currency)} per {granularity} across {buckets.length}{" "}
        {buckets.length === 1 ? granularity : `${granularity}s`}.
      </p>
    </motion.section>
  );
}

/** Stephen Few bullet graph: earned fill on a projected-gross track, with a target tick. */
function BulletBar({
  earned,
  target,
  prior,
  logged,
  total,
  summary,
  priorNote,
  currency,
}: {
  earned: number;
  target: number;
  prior: number | null;
  logged: number;
  total: number;
  /** Right side of the row under the bar, e.g. "~₱26k net · ~₱29k gross". */
  summary: string;
  /** Short note shown only when basic pay changed mid-cycle. */
  priorNote: string | null;
  currency: string;
}) {
  const scale = bulletScale(earned, target, prior);
  const tick = (pct: number) => ({ left: `${Math.min(99.5, Math.max(0.5, pct))}%` });
  return (
    <div className="space-y-1.5 pt-1">
      <div
        role="img"
        aria-label={`Earned ${formatMoney(earned, currency)} of a projected ${formatMoney(target, currency)} gross, ${logged} of ${total} paydays logged`}
        className="relative h-3 w-full rounded-full bg-[var(--bg-hover)]"
      >
        <motion.div
          initial={{ width: 0 }}
          animate={{ width: `${scale.earnedPct}%` }}
          transition={{ duration: 0.6, ease: CALM_EASE }}
          className="absolute inset-y-0 left-0 rounded-full bg-[var(--accent)]"
        />
        {scale.priorPct !== null && (
          <span
            aria-hidden="true"
            style={tick(scale.priorPct)}
            className="absolute -top-0.5 -bottom-0.5 w-px -translate-x-1/2 bg-[var(--ink-muted)] opacity-70"
          />
        )}
        <span
          aria-hidden="true"
          style={tick(scale.targetPct)}
          className="absolute -top-1 -bottom-1 w-[3px] -translate-x-1/2 rounded-full bg-[var(--ink)]"
        />
      </div>
      <div className="tabular flex flex-wrap items-center justify-between gap-x-3 text-[11px] font-medium text-[var(--ink-muted)]">
        <span>
          {logged}/{total} paydays
        </span>
        <span className="text-[var(--ink-secondary)]">{summary}</span>
      </div>
      {scale.priorPct !== null && prior !== null && priorNote && (
        <p className="tabular text-[11px] text-[var(--ink-muted)]">{priorNote}</p>
      )}
    </div>
  );
}

export function ThirteenthMonthCard({
  details,
  currency,
  showEstimate = true,
}: {
  details: PaydayDetail[];
  currency: string;
  /** Hide the next-installment estimate, e.g. when looking at a finished past year. */
  showEstimate?: boolean;
}) {
  const data = useMemo(() => {
    const slips = collectThirteenthSlips(details);
    if (slips.length === 0) return null;

    const basic = basicPerPayday(details);
    const plan = planNextThirteenth(slips, collectBasicRows(details));
    const schedule = plan.schedule;
    const yearSlips = slips.filter((s) => s.year === schedule.latestYear);

    const totalGross = yearSlips.reduce((s, x) => s + x.gross, 0);
    const totalTax = yearSlips.reduce((s, x) => s + x.tax, 0);
    const totalNet = yearSlips.reduce((s, x) => s + x.net, 0);
    const taxRatePct = totalGross > 0 ? Math.round((totalTax / totalGross) * 1000) / 10 : 0;

    const avgGross = Math.round(totalGross / yearSlips.length);
    const basicDiffPct =
      basic > 0 ? Math.round(((avgGross - basic) / basic) * 1000) / 10 : null;
    const matchesBasicCheck = basicDiffPct !== null && Math.abs(basicDiffPct) <= 2.5;

    const totalRouted = yearSlips.reduce((s, x) => s + x.routedShare, 0);
    const totalFree = yearSlips.reduce((s, x) => s + x.freeShare, 0);
    const routedPct = totalNet > 0 ? Math.round((totalRouted / totalNet) * 100) : 0;

    const expectedTotal = yearSlips.reduce((m, x) => Math.max(m, x.total ?? 0), 0);

    return {
      year: schedule.latestYear,
      yearSlips,
      expectedTotal,
      totalGross,
      totalTax,
      totalNet,
      taxRatePct,
      basic,
      avgGross,
      basicDiffPct,
      matchesBasicCheck,
      totalRouted,
      totalFree,
      routedPct,
      nextSlot: showEstimate ? plan.nextSlot : null,
      estimate: showEstimate ? plan.estimate : null,
    };
  }, [details, showEstimate]);

  if (!data) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.08, ease: CALM_EASE }}
      className="surface-card min-w-0 space-y-4 overflow-hidden p-6"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            13th month pay · {data.year}
          </p>
          <p className="font-display tabular mt-1 text-[26px] font-bold leading-none text-[var(--ink)]">
            {formatMoney(data.totalNet, currency)}
          </p>
          <p className="mt-1 text-[12px] text-[var(--ink-muted)]">
            {data.yearSlips.length}
            {data.expectedTotal > 0 ? ` of ${data.expectedTotal}` : ""} installments logged
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {data.matchesBasicCheck && (
            <span className="rounded-full bg-[var(--positive-soft)] px-2.5 py-1 text-[11px] font-semibold text-[var(--positive)]">
              Matches basic ÷ 12
            </span>
          )}
          {data.nextSlot && (
            <span className="tabular rounded-full bg-[var(--bg-subtle)] px-2.5 py-1 text-[11px] font-semibold text-[var(--ink-secondary)]">
              Est. {data.nextSlot.label} · ~{compactMoney(data.nextSlot.amount, currency)} gross
            </span>
          )}
        </div>
      </div>

      {/* Installments list */}
      <div className="divide-y divide-[var(--line)] rounded-[14px] bg-[var(--bg-subtle)]/60 px-3.5">
        {data.yearSlips.map((slip) => (
          <div
            key={`${slip.date}-${slip.note}`}
            className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-[12.5px]"
          >
            <div className="min-w-0">
              <p className="truncate font-semibold text-[var(--ink)]">{slip.note}</p>
              <p className="text-[11px] text-[var(--ink-muted)]">
                {formatShortDate(slip.date)}
                {slip.tax > 0 && ` · Tax ${compactMoney(slip.tax, currency)}`}
                {slip.hasRouting
                  ? ` · ${compactMoney(slip.routedShare, currency)} routed`
                  : " · Income only"}
              </p>
            </div>
            <div className="text-right">
              <p className="tabular font-semibold text-[var(--ink)]">
                {formatMoney(slip.net, currency)}
              </p>
              {slip.gross > slip.net && (
                <p className="tabular text-[11px] text-[var(--ink-muted)]">
                  Gross {compactMoney(slip.gross, currency)}
                </p>
              )}
            </div>
          </div>
        ))}
      </div>

      {/* Tax + Routing summary */}
      <div className="grid gap-3 sm:grid-cols-3">
        <div className="rounded-[12px] bg-[var(--bg-subtle)]/60 px-3.5 py-2.5">
          <p className="text-[10.5px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
            Gross
          </p>
          <p className="tabular mt-0.5 text-[14px] font-semibold text-[var(--ink)]">
            {formatMoney(data.totalGross, currency)}
          </p>
        </div>
        <div className="rounded-[12px] bg-[var(--bg-subtle)]/60 px-3.5 py-2.5">
          <p className="text-[10.5px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
            Tax withheld ({data.taxRatePct}%)
          </p>
          <p className="tabular mt-0.5 text-[14px] font-semibold text-[var(--ink)]">
            {formatMoney(data.totalTax, currency)}
          </p>
        </div>
        <div className="rounded-[12px] bg-[var(--bg-subtle)]/60 px-3.5 py-2.5">
          <p className="text-[10.5px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
            Allocated vs free
          </p>
          <p className="tabular mt-0.5 text-[14px] font-semibold text-[var(--ink)]">
            {compactMoney(data.totalRouted, currency)} ({data.routedPct}%) ·{" "}
            <span className="text-[var(--positive)]">{compactMoney(data.totalFree, currency)} free</span>
          </p>
        </div>
      </div>

      {data.estimate && data.nextSlot && (
        <div className="space-y-1.5 rounded-[12px] bg-[var(--bg-subtle)]/60 px-3.5 py-3">
          <p className="text-[10.5px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
            Next installment · {data.nextSlot.label}
          </p>
          <p className="tabular text-[14px] font-semibold text-[var(--ink)]">
            {data.estimate.loggedPaydays > 0 && (
              <>
                Earned {formatMoney(data.estimate.earnedSoFar, currency)}
                <span className="font-normal text-[var(--ink-muted)]"> · </span>
              </>
            )}
            {data.estimate.loggedPaydays > 0 ? (
              <>Est. {formatMoney(data.estimate.estGross, currency)}</>
            ) : (
              <>Est. {formatMoney(data.estimate.estGross, currency)} gross</>
            )}
          </p>
          <BulletBar
            earned={data.estimate.earnedSoFar}
            target={data.estimate.estGross}
            prior={
              data.estimate.basicChange
                ? Math.round(
                    (data.estimate.paydaysPerInstallment * data.estimate.basicChange.from) / 12,
                  )
                : null
            }
            logged={data.estimate.loggedPaydays}
            total={data.estimate.paydaysPerInstallment}
            summary={
              data.estimate.netBasis === "tax-free"
                ? `Tax-free · ~${compactMoney(data.estimate.estGross, currency)} gross`
                : data.estimate.estNet !== null
                  ? `~${compactMoney(data.estimate.estNet, currency)} net · ~${compactMoney(data.estimate.estGross, currency)} gross`
                  : `~${compactMoney(data.estimate.estGross, currency)} gross`
            }
            priorNote={
              data.estimate.basicChange
                ? `Prior pace ~${compactMoney(
                    Math.round(
                      (data.estimate.paydaysPerInstallment * data.estimate.basicChange.from) / 12,
                    ),
                    currency,
                  )} · ${compactMoney(data.estimate.basicChange.to, currency)} since ${formatShortDate(data.estimate.basicChange.date)}`
                : null
            }
            currency={currency}
          />
        </div>
      )}

      {data.basic > 0 && (
        <p className="tabular text-[11.5px] text-[var(--ink-muted)]">
          Avg installment gross {formatMoney(data.avgGross, currency)} vs median basic per payday{" "}
          {formatMoney(data.basic, currency)}
          {data.basicDiffPct !== null &&
            ` (${data.basicDiffPct >= 0 ? "+" : ""}${data.basicDiffPct}%)`}.
        </p>
      )}
    </motion.section>
  );
}

export function SalaryHealthCard({
  details,
  currency,
}: {
  details: PaydayDetail[];
  currency: string;
}) {
  const analysis = useMemo(() => {
    const slips: Array<{ date: string; title: string; amount: number; breakdown: Map<string, { label: string; amount: number }> }> = [];

    for (const d of details) {
      for (const inc of d.incomes) {
        if (inc.source !== "SALARY" || inc.amount <= 0) continue;
        const bmap = new Map<string, { label: string; amount: number }>();
        for (const line of inc.breakdown ?? []) {
          if (line.amount <= 0) continue;
          const k = line.label.trim().toLowerCase();
          bmap.set(k, { label: line.label.trim(), amount: line.amount });
        }
        slips.push({
          date: inc.receivedAt || d.payday.payDate,
          title: d.payday.title,
          amount: inc.amount,
          breakdown: bmap,
        });
      }
    }

    if (slips.length < 2) return null;
    slips.sort((a, b) => a.date.localeCompare(b.date));

    const amounts = slips.map((s) => s.amount).sort((a, b) => a - b);
    const mid = Math.floor(amounts.length / 2);
    const median =
      amounts.length % 2 === 0
        ? Math.round((amounts[mid - 1] + amounts[mid]) / 2)
        : amounts[mid];

    const latest = slips[slips.length - 1];
    const prev = slips[slips.length - 2];
    const diffFromMedian = latest.amount - median;
    const pctFromMedian = median > 0 ? Math.round((diffFromMedian / median) * 1000) / 10 : 0;

    // Outlier-resistant linear trend across slips within +/- 35% of median.
    let annualDelta = 0;
    const inliers = slips.filter((s) => median > 0 && Math.abs(s.amount - median) / median <= 0.35);
    if (inliers.length >= 4) {
      const n = inliers.length;
      const meanX = (n - 1) / 2;
      const meanY = inliers.reduce((s, x) => s + x.amount, 0) / n;
      let num = 0;
      let den = 0;
      for (let i = 0; i < n; i++) {
        num += (i - meanX) * (inliers[i].amount - meanY);
        den += (i - meanX) * (i - meanX);
      }
      const slope = den > 0 ? num / den : 0;
      annualDelta = Math.round(slope * 24);
    }

    const alerts: Array<{ id: string; label: string; detail: string; tone: "up" | "down" | "warn" }> = [];

    // Salary swings > 2% and > ₱200 vs median.
    for (const s of [...slips].reverse()) {
      const delta = s.amount - median;
      const pct = median > 0 ? (delta / median) * 100 : 0;
      if (Math.abs(delta) >= 20000 && Math.abs(pct) >= 2) {
        alerts.push({
          id: `slip:${s.date}:${s.amount}`,
          label: `${formatShortDate(s.date)} · ${s.title}`,
          detail: `${delta > 0 ? "+" : "-"}${formatMoney(Math.abs(delta), currency)} vs median (${pct > 0 ? "+" : ""}${pct.toFixed(1)}%)`,
          tone: delta > 0 ? "up" : "down",
        });
      }
      if (alerts.length >= 3) break;
    }

    // Breakdown line changes between latest and previous slip that both have breakdowns.
    if (latest.breakdown.size > 0 && prev.breakdown.size > 0) {
      for (const [k, cur] of latest.breakdown.entries()) {
        const old = prev.breakdown.get(k);
        if (!old) continue;
        const delta = cur.amount - old.amount;
        if (Math.abs(delta) >= 5000) {
          alerts.push({
            id: `line:${k}`,
            label: cur.label,
            detail: `${delta > 0 ? "+" : "-"}${formatMoney(Math.abs(delta), currency)} vs ${formatShortDate(prev.date)}`,
            tone: "warn",
          });
        }
      }
    }

    return {
      count: slips.length,
      median,
      latest,
      diffFromMedian,
      pctFromMedian,
      annualDelta,
      alerts: alerts.slice(0, 4),
    };
  }, [details, currency]);

  if (!analysis) return null;

  const isSteady = analysis.alerts.length === 0;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="surface-card space-y-4 p-6"
    >
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Salary consistency
          </p>
          <p className="mt-1 text-[14px] font-semibold text-[var(--ink)]">
            {isSteady
              ? "Paychecks are steady."
              : analysis.diffFromMedian > 0
                ? `Latest slip is ${compactMoney(analysis.diffFromMedian, currency)} above your usual.`
                : analysis.diffFromMedian < 0
                  ? `Latest slip is ${compactMoney(Math.abs(analysis.diffFromMedian), currency)} below your usual.`
                  : `${analysis.alerts.length} ${analysis.alerts.length === 1 ? "swing" : "swings"} spotted across your slips.`}
          </p>
          <p className="mt-0.5 text-[12px] text-[var(--ink-muted)]">
            Median {formatMoney(analysis.median, currency)} across {analysis.count} salary slips
            {Math.abs(analysis.annualDelta) >= 100000
              ? ` · Trend ${analysis.annualDelta > 0 ? "+" : "-"}${compactMoney(Math.abs(analysis.annualDelta), currency)}/yr`
              : ""}
          </p>
        </div>
        <span
          className={`shrink-0 rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
            isSteady
              ? "bg-[var(--positive-soft)] text-[var(--positive)]"
              : "bg-[var(--pastel-butter)] text-[var(--pastel-butter-ink)]"
          }`}
        >
          {isSteady ? "Steady" : `${analysis.alerts.length} to check`}
        </span>
      </div>

      {analysis.alerts.length > 0 && (
        <div className="divide-y divide-[var(--line)] border-t border-[var(--line)] pt-1">
          {analysis.alerts.map((alert) => (
            <div
              key={alert.id}
              className="flex items-baseline justify-between gap-3 py-2.5 text-[12.5px]"
            >
              <span className="min-w-0 truncate font-medium text-[var(--ink)]">
                {alert.label}
              </span>
              <span
                className={`tabular shrink-0 font-semibold ${
                  alert.tone === "down"
                    ? "text-[var(--danger)]"
                    : alert.tone === "up"
                      ? "text-[var(--positive)]"
                      : "text-[var(--ink-secondary)]"
                }`}
              >
                {alert.detail}
              </span>
            </div>
          ))}
        </div>
      )}
    </motion.section>
  );
}

export function PayslipBreakdownCard({
  details,
  currency,
}: {
  details: PaydayDetail[];
  currency: string;
}) {
  const stats = useMemo(() => {
    let slipCount = 0;
    let totalGross = 0;
    let totalDeductions = 0;
    let totalSavings = 0;
    let totalNet = 0;
    const totals = new Map<string, { label: string; amount: number; kind: string; minutes: number }>();

    for (const d of details) {
      for (const inc of d.incomes) {
        const lines = inc.breakdown;
        if (!lines || lines.length === 0) continue;
        slipCount += 1;
        let slipGross = inc.grossAmount ?? 0;
        let lineEarnings = 0;
        let slipDeductions = 0;
        let slipSavings = 0;
        for (const line of lines) {
          if (line.amount <= 0) continue;
          const rawLabel = line.label.trim();
          // Older 13th month slips were logged under "Basic Salary"; keep them out of basic pay.
          const label =
            inc.source === "OTHER" &&
            is13thNote(inc.note) &&
            line.kind === "EARNING" &&
            rawLabel.toLowerCase() === "basic salary"
              ? THIRTEENTH_LABEL
              : rawLabel;
          const key = `${line.kind}:${label.toLowerCase()}`;
          const prev = totals.get(key) ?? { label, amount: 0, kind: line.kind, minutes: 0 };
          prev.amount += line.amount;
          if (line.minutes && line.minutes > 0) prev.minutes += line.minutes;
          totals.set(key, prev);
          if (line.kind === "EARNING") lineEarnings += line.amount;
          else if (line.kind === "DEDUCTION") {
            totalDeductions += line.amount;
            slipDeductions += line.amount;
          } else if (line.kind === "SAVINGS") {
            totalSavings += line.amount;
            slipSavings += line.amount;
          }
        }
        if (slipGross <= 0) {
          slipGross = lineEarnings > 0 ? lineEarnings : inc.amount + slipDeductions + slipSavings;
        }
        totalGross += slipGross;
        totalNet += inc.amount;
      }
    }

    const deductionRows = Array.from(totals.values())
      .filter((r) => r.kind === "DEDUCTION" || r.kind === "SAVINGS")
      .sort((a, b) => b.amount - a.amount);

    return { slipCount, totalGross, totalDeductions, totalSavings, totalNet, deductionRows };
  }, [details]);

  if (stats.slipCount === 0) return null;

  const barTotal = Math.max(stats.totalGross, stats.totalNet + stats.totalDeductions + stats.totalSavings, 1);
  const netPct = Math.round((stats.totalNet / barTotal) * 100);
  const savePct = Math.round((stats.totalSavings / barTotal) * 100);
  const dedPct = Math.max(0, 100 - netPct - savePct);

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="surface-card min-w-0 space-y-5 overflow-hidden p-6"
    >
      <div className="flex items-baseline justify-between gap-2">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Payslip breakdown
          </p>
          <p className="font-display tabular mt-1 text-[22px] font-bold leading-tight text-[var(--ink)]">
            {formatMoney(stats.totalGross, currency)}{" "}
            <span className="text-[13px] font-medium text-[var(--ink-muted)]">gross</span>
          </p>
        </div>
        <span className="tabular shrink-0 rounded-full bg-[var(--bg-subtle)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--ink-secondary)]">
          {stats.slipCount} {stats.slipCount === 1 ? "slip" : "slips"}
        </span>
      </div>

      <div className="space-y-2.5">
        <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full bg-[var(--bg-subtle)] p-0.5">
          {stats.totalNet > 0 && (
            <div
              className="h-full rounded-full bg-[var(--accent)]"
              style={{ width: `${Math.max(4, netPct)}%` }}
            />
          )}
          {stats.totalSavings > 0 && (
            <div
              className="h-full rounded-full bg-[var(--positive-bar)]"
              style={{ width: `${Math.max(4, savePct)}%` }}
            />
          )}
          {stats.totalDeductions > 0 && (
            <div
              className="h-full rounded-full bg-[var(--ink-muted)] opacity-45"
              style={{ width: `${Math.max(4, dedPct)}%` }}
            />
          )}
        </div>

        <div className="grid grid-cols-3 gap-2 text-[12px]">
          <div>
            <span className="flex items-center gap-1.5 text-[11px] text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent)]" />
              Net pay
            </span>
            <p className="tabular mt-0.5 font-bold text-[var(--ink)]">
              {compactMoney(stats.totalNet, currency)}
            </p>
          </div>
          <div>
            <span className="flex items-center gap-1.5 text-[11px] text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)]" />
              Savings
            </span>
            <p className="tabular mt-0.5 font-bold text-[var(--ink)]">
              {compactMoney(stats.totalSavings, currency)}
            </p>
          </div>
          <div>
            <span className="flex items-center gap-1.5 text-[11px] text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--ink-muted)] opacity-60" />
              Tax &amp; gov&apos;t
            </span>
            <p className="tabular mt-0.5 font-bold text-[var(--ink)]">
              {compactMoney(stats.totalDeductions, currency)}
            </p>
          </div>
        </div>
      </div>

      {stats.deductionRows.length > 0 && (
        <div className="divide-y divide-[var(--line)] border-t border-[var(--line)] pt-2">
          {stats.deductionRows.map((row) => (
            <div
              key={`${row.kind}:${row.label}`}
              className="flex items-center justify-between gap-2 py-2 text-[13px]"
            >
              <div className="flex min-w-0 items-center gap-2">
                <span className="truncate font-medium text-[var(--ink)]">{row.label}</span>
                {row.minutes > 0 && (
                  <span className="tabular shrink-0 text-[11px] font-medium text-[var(--ink-muted)]">
                    {row.minutes} min
                  </span>
                )}
                {row.kind === "SAVINGS" && (
                  <span className="shrink-0 rounded-full bg-[var(--positive-soft)] px-2 py-0.5 text-[10px] font-semibold text-[var(--positive)]">
                    Savings
                  </span>
                )}
              </div>
              <span className="tabular shrink-0 font-semibold text-[var(--ink)]">
                {formatMoney(row.amount, currency)}
              </span>
            </div>
          ))}
        </div>
      )}
    </motion.section>
  );
}

export function BalanceSnapshotsCard({
  templates,
  currency,
}: {
  templates: TemplateItem[];
  currency: string;
}) {
  const tracked = useMemo(
    () =>
      templates
        .filter((t) => !t.isArchived && t.balanceSnapshot !== null && t.balanceSnapshot > 0)
        .sort((a, b) => (b.balanceSnapshot ?? 0) - (a.balanceSnapshot ?? 0)),
    [templates],
  );

  if (tracked.length === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="surface-card space-y-4 p-6"
    >
      <div className="flex items-baseline justify-between gap-2">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Balance snapshots
          </p>
          <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
            Statement balances tracked alongside your payday transfers.
          </p>
        </div>
        <span className="tabular shrink-0 rounded-full bg-[var(--bg-subtle)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--ink-secondary)]">
          {tracked.length} {tracked.length === 1 ? "account" : "accounts"}
        </span>
      </div>

      <div className="divide-y divide-[var(--line)]">
        {tracked.map((t) => {
          const monthlyTransfer =
            t.defaultAmount !== null
              ? t.fundFrom === "EVERY" && t.installmentPerPayday && t.installmentCount
                ? t.defaultAmount * 2
                : t.defaultAmount
              : null;
          return (
            <div key={t.id} className="flex items-start justify-between gap-3 py-3 first:pt-1 last:pb-0">
              <div className="min-w-0">
                <p className="truncate text-[14px] font-semibold text-[var(--ink)]">{t.name}</p>
                <p className="mt-0.5 text-[12px] text-[var(--ink-muted)]">
                  <span>{t.balanceUpdatedAt ? `As of ${formatShortDate(t.balanceUpdatedAt)}` : "Date not set"}</span>
                  {monthlyTransfer !== null && monthlyTransfer > 0 && (
                    <>
                      <span> · </span>
                      <span className="whitespace-nowrap">
                        Routing {compactMoney(monthlyTransfer, currency)}/mo
                      </span>
                    </>
                  )}
                </p>
              </div>
              <p className="font-display tabular shrink-0 text-[18px] font-bold text-[var(--ink)]">
                {formatMoney(t.balanceSnapshot ?? 0, currency)}
              </p>
            </div>
          );
        })}
      </div>
    </motion.section>
  );
}

export function PayoffTimelineCard({
  templates,
  currency,
}: {
  templates: TemplateItem[];
  currency: string;
}) {
  const rows = useMemo(() => {
    const now = new Date();
    const list = templates
      .filter(
        (t) =>
          !t.isArchived &&
          t.isActive &&
          (t.installmentCount ?? 0) > 0 &&
          t.installmentsCompleted < (t.installmentCount ?? 0),
      )
      .map((t) => {
        const remaining = Math.max(0, (t.installmentCount ?? 0) - t.installmentsCompleted);
        const monthsLeft = t.installmentPerPayday ? Math.ceil(remaining / 2) : remaining;
        const finishDate = new Date(now.getFullYear(), now.getMonth() + monthsLeft, 1);
        const finishLabel = finishDate.toLocaleDateString("en-US", {
          month: "short",
          year: "numeric",
        });
        const totalLeft = t.defaultAmount !== null ? remaining * t.defaultAmount : null;
        return { id: t.id, name: t.name, monthsLeft, finishLabel, totalLeft };
      })
      .sort((a, b) => a.monthsLeft - b.monthsLeft);

    const maxMonths = list.reduce((m, r) => Math.max(m, r.monthsLeft), 1);
    return { list, maxMonths };
  }, [templates]);

  if (rows.list.length === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.18, ease: CALM_EASE }}
      className="surface-card flex h-full flex-col gap-4 p-5"
    >
      <div className="flex items-baseline justify-between gap-2">
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Payoff timeline
        </p>
        <p className="text-[11px] text-[var(--ink-muted)]">Estimated finish</p>
      </div>

      <div className="space-y-3.5">
        {rows.list.map((r, idx) => {
          const widthPct = Math.max(10, Math.round((r.monthsLeft / rows.maxMonths) * 100));
          return (
            <div key={r.id} className="space-y-1.5">
              <div className="flex items-baseline justify-between gap-2 text-[12.5px]">
                <span className="truncate font-semibold text-[var(--ink)]">{r.name}</span>
                <span className="tabular shrink-0 text-[11.5px] font-semibold text-[var(--positive)]">
                  {r.finishLabel}
                </span>
              </div>
              <div className="h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <motion.div
                  initial={{ width: 0 }}
                  animate={{ width: `${widthPct}%` }}
                  transition={{ duration: 0.55, delay: 0.12 + idx * 0.06, ease: CALM_EASE }}
                  className="h-full rounded-full bg-[var(--positive-bar)] opacity-75"
                />
              </div>
              <div className="flex items-center justify-between text-[11px] text-[var(--ink-muted)]">
                <span className="tabular">
                  {r.monthsLeft} {r.monthsLeft === 1 ? "month" : "months"} left
                </span>
                {r.totalLeft !== null && (
                  <span className="tabular">{compactMoney(r.totalLeft, currency)} remaining</span>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </motion.section>
  );
}

