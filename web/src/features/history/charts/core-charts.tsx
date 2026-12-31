"use client";

import { motion } from "motion/react";
import { useId, useMemo, useState } from "react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { effectiveItemAmount, formatMoney, formatShortDate } from "@/lib/api";
import { buildLineGeometry } from "@/lib/chart-geometry";
import { barGapPx, planBarLabels } from "@/lib/chart-labels";
import { buildMonthlyTotals } from "@/lib/insights-year";
import type { Destination, HistoryMonthlyTotal, Payday, PaydayDetail } from "@/lib/types";
import {
  type AllocationSegment,
  BarLabel,
  buildSmoothPath,
  CALM_EASE,
  compactMoney,
  type PaydayChartPoint,
  PLOT_H,
  useElementWidth,
} from "./chart-shared";

export function PaydayTrendChart({
  points,
  currency,
  onSelect,
}: {
  points: PaydayChartPoint[];
  currency: string;
  onSelect: (payday: Payday) => void;
}) {
  const [activeId, setActiveId] = useState<number | null>(null);
  const [excl13th, setExcl13th] = useState(false);
  const [barsRef, barsWidth] = useElementWidth();

  const has13th = useMemo(
    () => points.some((p) => (p.bonus13th ?? 0) > 0),
    [points],
  );

  const ordered = useMemo(() => {
    const base = [...points].reverse();
    if (!excl13th || !has13th) return base;
    return base
      .map((p) => {
        const received = Math.max(0, p.received - (p.bonus13th ?? 0));
        const free = Math.max(0, received - p.routed);
        return { ...p, received, free };
      })
      .filter((p) => p.received > 0);
  }, [points, excl13th, has13th]);

  const avgReceived = useMemo(() => {
    if (ordered.length === 0) return 0;
    return Math.round(ordered.reduce((s, p) => s + p.received, 0) / ordered.length);
  }, [ordered]);

  const focused = useMemo(() => {
    if (ordered.length === 0) return null;
    if (activeId !== null) {
      return ordered.find((p) => p.payday.id === activeId) ?? ordered[ordered.length - 1];
    }
    return ordered[ordered.length - 1];
  }, [ordered, activeId]);

  const visibleLabels = useMemo(() => {
    const selectedIdx = focused ? ordered.findIndex((p) => p.payday.id === focused.payday.id) : -1;
    return planBarLabels({
      chartWidth: barsWidth,
      labels: ordered.map((p) => p.label),
      selectedIndex: selectedIdx >= 0 ? selectedIdx : null,
    });
  }, [ordered, focused, barsWidth]);

  const gradId = useId();
  const chartW = barsWidth || 320;
  const geometry = useMemo(
    () =>
      buildLineGeometry(
        ordered.map((p) => p.received),
        chartW,
        PLOT_H,
      ),
    [ordered, chartW],
  );
  const linePath = useMemo(() => buildSmoothPath(geometry.points), [geometry]);
  const areaPath = useMemo(() => {
    const pts = geometry.points;
    if (pts.length < 2) return "";
    return `${buildSmoothPath(pts)} L ${pts[pts.length - 1].x.toFixed(1)} ${PLOT_H} L ${pts[0].x.toFixed(1)} ${PLOT_H} Z`;
  }, [geometry]);
  const focusedIdx = focused ? ordered.findIndex((p) => p.payday.id === focused.payday.id) : -1;
  const focusedPt = focusedIdx >= 0 ? geometry.points[focusedIdx] : null;
  const avgY = geometry.yOf(avgReceived);

  if (ordered.length === 0) return null;


  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="surface-card min-w-0 space-y-5 overflow-hidden p-6"
    >
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div className="min-w-0">
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            {focused
              ? `${focused.payday.title} · Paid ${formatShortDate(focused.payday.payDate)}`
              : "Payday trend"}
          </p>
          <p className="font-display tabular mt-1 text-[28px] font-bold leading-none text-[var(--ink)]">
            {focused ? formatMoney(focused.received, currency) : formatMoney(0, currency)}
          </p>
        </div>
        {focused && (
          <div className="flex flex-wrap items-center gap-x-3.5 gap-y-1 text-[12px] font-medium">
            <span className="flex items-center gap-1.5 text-[var(--ink-secondary)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent)]" />
              <span className="tabular">{compactMoney(focused.routed, currency)}</span>
              <span className="text-[var(--ink-muted)]">routed</span>
            </span>
            <span className="flex items-center gap-1.5 text-[var(--ink-secondary)]">
              <span className="h-2 w-2 rounded-full bg-[var(--bg-hover)] ring-1 ring-inset ring-[var(--line-strong)]" />
              <span className="tabular">{focused.freeUnknown ? "Unavailable" : compactMoney(focused.free, currency)}</span>
              {!focused.freeUnknown && <span className="text-[var(--ink-muted)]">free</span>}
            </span>
            {ordered.length > 1 && (
              <span className="flex items-center gap-1.5 text-[var(--ink-muted)]">
                <span className="w-3 border-t border-dashed border-[var(--line-strong)]" />
                <span className="tabular">Avg {compactMoney(avgReceived, currency)}</span>
              </span>
            )}
            {has13th && (
              <button
                type="button"
                aria-pressed={excl13th}
                onClick={() => setExcl13th((v) => !v)}
                className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold transition-colors ${
                  excl13th
                    ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                    : "bg-[var(--bg-subtle)] text-[var(--ink-secondary)] hover:text-[var(--ink)]"
                }`}
              >
                Excl. 13th
              </button>
            )}
          </div>
        )}
      </div>

      <div className="relative pt-2">
        <div ref={barsRef} className="relative h-[190px]">
          <svg
            aria-hidden="true"
            width={chartW}
            height={PLOT_H}
            viewBox={`0 0 ${chartW} ${PLOT_H}`}
            className="pointer-events-none absolute inset-x-0 top-0 z-0 overflow-visible"
          >
            <defs>
              <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.28" />
                <stop offset="100%" stopColor="var(--accent)" stopOpacity="0" />
              </linearGradient>
            </defs>
            {ordered.length > 1 && (
              <line
                x1={0}
                x2={chartW}
                y1={avgY}
                y2={avgY}
                stroke="var(--line-strong)"
                strokeWidth={1}
                strokeDasharray="4 4"
              />
            )}
            {focusedPt && (
              <line
                x1={focusedPt.x}
                x2={focusedPt.x}
                y1={4}
                y2={PLOT_H}
                stroke="var(--line-strong)"
                strokeWidth={1}
              />
            )}
            {ordered.length > 1 && (
              <>
                <path d={areaPath} fill={`url(#${gradId})`} />
                <motion.path
                  d={linePath}
                  fill="none"
                  stroke="var(--accent)"
                  strokeWidth={2.25}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  initial={{ pathLength: 0, opacity: 0.4 }}
                  animate={{ pathLength: 1, opacity: 1 }}
                  transition={{ duration: 0.7, ease: CALM_EASE }}
                />
              </>
            )}
            {geometry.points.map((pt, idx) => {
              const isSelected = focused?.payday.id === ordered[idx].payday.id;
              return (
                <g key={ordered[idx].payday.id}>
                  {isSelected && (
                    <circle cx={pt.x} cy={pt.y} r={9} fill="var(--accent)" fillOpacity={0.16} />
                  )}
                  <circle
                    cx={pt.x}
                    cy={pt.y}
                    r={isSelected ? 5 : 3.5}
                    fill={isSelected ? "var(--accent)" : "var(--bg-surface)"}
                    stroke="var(--accent)"
                    strokeWidth={2}
                  />
                </g>
              );
            })}
          </svg>

          <div className="absolute inset-0 z-10 flex">
            {ordered.map((point, idx) => {
              const isSelected = focused?.payday.id === point.payday.id;
              return (
                <button
                  key={point.payday.id}
                  type="button"
                  onMouseEnter={() => setActiveId(point.payday.id)}
                  onFocus={() => setActiveId(point.payday.id)}
                  onClick={() => {
                    setActiveId(point.payday.id);
                    onSelect(point.payday);
                  }}
                  aria-label={`${point.payday.title}: received ${formatMoney(point.received, currency)}, routed ${formatMoney(point.routed, currency)}`}
                  className="group relative flex h-full min-w-0 flex-1 flex-col justify-end focus:outline-none focus-visible:bg-[var(--bg-subtle)]/60"
                >
                  <span style={{ height: PLOT_H }} className="block w-full" />
                  <BarLabel
                    text={point.label}
                    selected={isSelected}
                    visible={visibleLabels.has(idx)}
                  />
                </button>
              );
            })}
          </div>
        </div>
      </div>

      <p className="text-[12px] text-[var(--ink-muted)]">
        Tap any payday dot to open its full summary.
      </p>
    </motion.section>
  );
}

export function FreeRateChart({
  points,
  currency,
}: {
  points: PaydayChartPoint[];
  currency: string;
}) {
  const [activeId, setActiveId] = useState<number | null>(null);
  const [scrubbing, setScrubbing] = useState(false);
  const [excl13th, setExcl13th] = useState(false);
  const [plotRef, plotWidth] = useElementWidth();

  const has13th = useMemo(
    () => points.some((p) => (p.bonus13th ?? 0) > 0),
    [points],
  );

  const ordered = useMemo(() => {
    return [...points]
      .reverse()
      .map((p) => {
        const received =
          excl13th && has13th ? Math.max(0, p.received - (p.bonus13th ?? 0)) : p.received;
        const free = excl13th && has13th ? Math.max(0, received - p.routed) : p.free;
        return { ...p, received, free };
      })
      .filter((p) => p.received > 0)
      .map((p) => ({
        ...p,
        rate: Math.round((p.free / p.received) * 1000) / 10,
      }));
  }, [points, excl13th, has13th]);

  const avgRate = useMemo(() => {
    if (ordered.length === 0) return 0;
    return (
      Math.round(
        (ordered.reduce((sum, p) => sum + p.rate, 0) / ordered.length) * 10,
      ) / 10
    );
  }, [ordered]);

  const focused = useMemo(() => {
    if (ordered.length === 0) return null;
    if (activeId !== null) {
      return ordered.find((p) => p.payday.id === activeId) ?? ordered[ordered.length - 1];
    }
    return ordered[ordered.length - 1];
  }, [ordered, activeId]);

  if (ordered.length === 0) return null;

  // Match the viewBox to the rendered width so the line spans the full card on tablet and wide phones.
  const w = plotWidth > 0 ? Math.round(plotWidth) : 320;
  const h = 128;
  const padX = 14;
  const padY = 18;
  const plotW = w - padX * 2;
  const plotH = h - padY * 2;

  const coords = ordered.map((p, idx) => {
    const x =
      ordered.length === 1 ? w / 2 : padX + (idx / (ordered.length - 1)) * plotW;
    const y = padY + (1 - Math.min(100, Math.max(0, p.rate)) / 100) * plotH;
    return { x, y, p };
  });

  const linePath = buildSmoothPath(coords);
  const areaPath =
    coords.length > 1
      ? `${linePath} L ${coords[coords.length - 1].x.toFixed(1)} ${(h - padY).toFixed(1)} L ${coords[0].x.toFixed(1)} ${(h - padY).toFixed(1)} Z`
      : "";

  const avgY = padY + (1 - Math.min(100, Math.max(0, avgRate)) / 100) * plotH;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.06, ease: CALM_EASE }}
      className="surface-card flex min-w-0 flex-col justify-between space-y-4 overflow-hidden p-6"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            {focused ? `Unallocated · ${focused.label}` : "Unallocated routing rate"}
          </p>
          <p className="font-display tabular mt-1 text-[28px] font-bold leading-none text-[var(--ink)]">
            {focused ? `${focused.rate}%` : "0%"}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          {has13th && (
            <button
              type="button"
              aria-pressed={excl13th}
              onClick={() => setExcl13th((v) => !v)}
              className={`rounded-full px-2.5 py-1 text-[11px] font-semibold transition-colors ${
                excl13th
                  ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                  : "bg-[var(--bg-subtle)] text-[var(--ink-secondary)] hover:text-[var(--ink)]"
              }`}
            >
              Excl. 13th
            </button>
          )}
          <div className="rounded-full bg-[var(--bg-subtle)] px-2.5 py-1 text-right">
            <span className="tabular text-[11px] font-semibold text-[var(--ink-secondary)]">
              Avg {avgRate}%
            </span>
          </div>
        </div>
      </div>

      <div ref={plotRef} className="w-full py-1">
        <svg
          viewBox={`0 0 ${w} ${h}`}
          className="h-[128px] w-full touch-none select-none overflow-visible"
          role="img"
          aria-label="Kept free percentage over recent paydays"
          onPointerMove={(e) => {
            if (ordered.length <= 1) return;
            const rect = e.currentTarget.getBoundingClientRect();
            const relX = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
            const idx = Math.round(relX * (ordered.length - 1));
            const target = ordered[idx];
            if (target) setActiveId(target.payday.id);
          }}
          onPointerDown={(e) => {
            if (ordered.length <= 1) return;
            setScrubbing(true);
            e.currentTarget.setPointerCapture?.(e.pointerId);
            const rect = e.currentTarget.getBoundingClientRect();
            const relX = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
            const idx = Math.round(relX * (ordered.length - 1));
            const target = ordered[idx];
            if (target) setActiveId(target.payday.id);
          }}
          onPointerUp={() => setScrubbing(false)}
          onPointerCancel={() => setScrubbing(false)}
          onPointerLeave={() => setScrubbing(false)}
        >
          <defs>
            <linearGradient id="kinsena-free-grad" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--positive-bar)" stopOpacity="0.22" />
              <stop offset="100%" stopColor="var(--positive-bar)" stopOpacity="0.0" />
            </linearGradient>
          </defs>

          {ordered.length > 1 && (
            <line
              x1={padX}
              x2={w - padX}
              y1={avgY}
              y2={avgY}
              stroke="var(--line-strong)"
              strokeWidth="1"
              strokeDasharray="4 5"
              opacity="0.7"
            />
          )}

          {focused && (() => {
            const fc = coords.find((c) => c.p.payday.id === focused.payday.id);
            if (!fc) return null;
            return (
              <motion.line
                initial={false}
                animate={{ x1: fc.x, x2: fc.x }}
                transition={{ type: "spring", stiffness: 420, damping: 36 }}
                y1={padY - 4}
                y2={h - padY + 4}
                stroke="var(--positive-bar)"
                strokeWidth="1.25"
                strokeDasharray="3 3"
                opacity="0.45"
              />
            );
          })()}

          {areaPath && (
            <motion.path
              d={areaPath}
              fill="url(#kinsena-free-grad)"
              initial={{ opacity: 0 }}
              animate={{ opacity: scrubbing ? 0.35 : 1 }}
              transition={{ duration: scrubbing ? 0.14 : 0.3, ease: CALM_EASE }}
            />
          )}

          {coords.length > 1 && (
            <motion.path
              d={linePath}
              fill="none"
              stroke="var(--positive-bar)"
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeLinejoin="round"
              initial={{ pathLength: 0, opacity: 1 }}
              animate={{ pathLength: 1, opacity: scrubbing ? 0.38 : 1 }}
              transition={{
                pathLength: { duration: 0.75, ease: CALM_EASE },
                opacity: { duration: scrubbing ? 0.14 : 0.25 },
              }}
            />
          )}

          {coords.map(({ x, y, p }, idx) => {
            const active = focused?.payday.id === p.payday.id;
            return (
              <g
                key={p.payday.id}
                onMouseEnter={() => setActiveId(p.payday.id)}
                onClick={() => setActiveId(p.payday.id)}
                className="cursor-pointer"
              >
                <circle cx={x} cy={y} r={14} fill="transparent" />
                {active && (
                  <motion.circle
                    cx={x}
                    cy={y}
                    r={9}
                    fill="var(--positive-bar)"
                    initial={{ scale: 0, opacity: 0 }}
                    animate={{ scale: 1, opacity: 0.16 }}
                    transition={{ duration: 0.25 }}
                  />
                )}
                <motion.circle
                  cx={x}
                  cy={y}
                  r={active ? 4.5 : 3}
                  fill={active ? "var(--positive-bar)" : "var(--bg-surface)"}
                  stroke="var(--positive-bar)"
                  strokeWidth="2"
                  initial={{ scale: 0, opacity: 0 }}
                  animate={{ scale: 1, opacity: 1 }}
                  transition={{ duration: 0.3, delay: 0.15 + idx * 0.05 }}
                />
              </g>
            );
          })}
        </svg>
      </div>

      <p className="text-[12px] text-[var(--ink-muted)]">
        {focused
          ? focused.freeUnknown
            ? "Routing details unavailable."
            : `${formatMoney(focused.free, currency)} left after routing ${formatMoney(focused.routed, currency)}.`
          : `Tracked across ${ordered.length} paydays.`}
      </p>
    </motion.section>
  );
}

export function AllocationChart({
  segments,
  currency,
  title = "Where money went",
  subtitle,
  compact = false,
}: {
  segments: AllocationSegment[];
  currency: string;
  title?: string;
  subtitle?: string;
  compact?: boolean;
}) {
  if (segments.length === 0) return null;

  const total = segments.reduce((sum, s) => sum + s.amount, 0) || 1;
  const Wrapper = compact ? "section" : motion.section;
  const wrapperProps = compact
    ? { className: "space-y-3" }
    : {
        initial: { opacity: 0, y: 12 },
        animate: { opacity: 1, y: 0 },
        transition: { duration: 0.42, delay: 0.12, ease: CALM_EASE },
        className: "surface-card space-y-5 p-6",
      };

  return (
    <Wrapper {...wrapperProps}>
      <div className="flex items-baseline justify-between gap-2">
        <p
          className={
            compact
              ? "text-[12px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]"
              : "text-[15px] font-semibold text-[var(--ink)]"
          }
        >
          {title}
        </p>
        {subtitle && (
          <p className="text-[12px] text-[var(--ink-muted)]">{subtitle}</p>
        )}
      </div>

      <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full">
        {segments.map((seg, idx) => {
          const widthPct = Math.max(2, (seg.amount / total) * 100);
          return (
            <motion.div
              key={seg.name}
              title={`${seg.name}: ${formatMoney(seg.amount, currency)} (${seg.pct}%)`}
              initial={{ scaleX: 0, opacity: 0.4 }}
              animate={{ scaleX: 1, opacity: seg.opacity ?? 1 }}
              transition={{
                duration: 0.55,
                delay: 0.08 + idx * 0.05,
                ease: CALM_EASE,
              }}
              style={{
                width: `${widthPct}%`,
                backgroundColor: seg.color,
                transformOrigin: "left",
              }}
              className="h-full rounded-full"
            />
          );
        })}
      </div>

      <div className={compact ? "grid grid-cols-2 gap-x-4 gap-y-2" : "space-y-3"}>
        {segments.map((seg) => (
          <div
            key={seg.name}
            className="flex min-w-0 items-center justify-between gap-3 text-[13px]"
          >
            <div className="flex min-w-0 items-center gap-2.5">
              <span
                className="h-2.5 w-2.5 shrink-0 rounded-full"
                style={{
                  backgroundColor: seg.color,
                  opacity: seg.opacity ?? 1,
                }}
              />
              <span className="truncate font-medium text-[var(--ink)]">
                {seg.name}
              </span>
            </div>
            <div className="flex shrink-0 items-baseline gap-2">
              {!compact && (
                <span className="tabular text-[11.5px] text-[var(--ink-muted)]">
                  {seg.pct}%
                </span>
              )}
              <span className="tabular font-semibold text-[var(--ink)]">
                {compact ? compactMoney(seg.amount, currency) : formatMoney(seg.amount, currency)}
              </span>
            </div>
          </div>
        ))}
      </div>
    </Wrapper>
  );
}

export function DestinationRankingChart({
  details,
  destinations,
  currency,
}: {
  details: PaydayDetail[];
  destinations: Destination[];
  currency: string;
}) {
  const [expanded, setExpanded] = useState(false);
  const allRows = useMemo(() => {
    const destMap = new Map(destinations.map((d) => [d.id, d]));
    const totals = new Map<string, { name: string; kind: string | null; amount: number; count: number }>();
    let grandTotal = 0;

    for (const detail of details) {
      const seenThisPayday = new Set<string>();
      for (const item of detail.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        const dest = item.destinationId ? destMap.get(item.destinationId) : undefined;
        const key = dest ? `d:${dest.id}` : `n:${item.name.trim().toLowerCase()}`;
        const label = dest ? dest.name : item.name.trim() || "Unassigned";
        const prev = totals.get(key) ?? {
          name: label,
          kind: dest ? (dest.kind === "BILLER" ? "Biller" : "Account") : null,
          amount: 0,
          count: 0,
        };
        prev.amount += effectiveItemAmount(item);
        if (!seenThisPayday.has(key)) {
          prev.count += 1;
          seenThisPayday.add(key);
        }
        totals.set(key, prev);
        grandTotal += effectiveItemAmount(item);
      }
    }

    const sorted = Array.from(totals.values()).sort((a, b) => b.amount - a.amount);
    const max = sorted[0]?.amount ?? 1;
    return sorted.map((r) => ({
      ...r,
      barPct: Math.max(4, Math.round((r.amount / max) * 100)),
      sharePct: grandTotal > 0 ? Math.round((r.amount / grandTotal) * 1000) / 10 : 0,
    }));
  }, [details, destinations]);

  if (allRows.length === 0) return null;
  const canExpand = allRows.length > 4;
  const rows = allRows.slice(0, 4);

  const renderRow = (
    row: (typeof allRows)[number],
    idx: number,
    animate: boolean,
  ) => (
    <div key={`${row.name}-${idx}`} className="space-y-2">
      <div className="flex items-baseline justify-between gap-3 text-[13px]">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate font-medium text-[var(--ink)]">
            {row.name}
          </span>
          {row.kind && (
            <span className="shrink-0 text-[11px] text-[var(--ink-muted)]">
              {row.kind}
            </span>
          )}
        </div>
        <div className="flex shrink-0 items-baseline gap-2">
          <span className="tabular text-[11.5px] text-[var(--ink-muted)]">
            {row.sharePct}%
          </span>
          <span className="tabular font-semibold text-[var(--ink)]">
            {formatMoney(row.amount, currency)}
          </span>
        </div>
      </div>
      <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
        <motion.div
          initial={animate ? { width: 0 } : false}
          animate={{ width: `${row.barPct}%` }}
          transition={{
            duration: 0.58,
            delay: animate ? 0.14 + idx * 0.055 : 0,
            ease: CALM_EASE,
          }}
          className="h-full rounded-full"
          style={{
            backgroundColor: idx === 0 ? "var(--accent)" : "var(--positive-bar)",
            opacity: idx === 0 ? 0.92 : Math.max(0.35, 0.8 - idx * 0.1),
          }}
        />
      </div>
    </div>
  );

  return (
    <>
      <motion.section
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.42, delay: 0.18, ease: CALM_EASE }}
        className="surface-card flex min-w-0 flex-col justify-between space-y-5 overflow-hidden p-6"
      >
        <div className="space-y-5">
          <div className="flex items-baseline justify-between gap-2">
            <div className="flex items-center gap-2">
              <p className="text-[15px] font-semibold text-[var(--ink)]">
                Top destinations
              </p>
              {canExpand && (
                <button
                  type="button"
                  onClick={() => setExpanded(true)}
                  className="tabular rounded-full bg-[var(--bg-subtle)] px-2 py-0.5 text-[11px] font-semibold text-[var(--ink-secondary)] transition hover:bg-[var(--bg-hover)] hover:text-[var(--ink)]"
                >
                  4 of {allRows.length}
                </button>
              )}
            </div>
            <p className="text-[12px] text-[var(--ink-muted)]">
              Across {details.length} {details.length === 1 ? "payday" : "paydays"}
            </p>
          </div>

          <div className="space-y-4">
            {rows.map((row, idx) => renderRow(row, idx, true))}
          </div>
        </div>

        {canExpand && (
          <button
            type="button"
            onClick={() => setExpanded(true)}
            className="w-full rounded-full bg-[var(--bg-subtle)] py-2 text-[12px] font-semibold text-[var(--ink-secondary)] transition hover:bg-[var(--bg-hover)] hover:text-[var(--ink)]"
          >
            Show all {allRows.length} destinations
          </button>
        )}
      </motion.section>

      <ResponsiveSheet
        open={expanded}
        onOpenChange={setExpanded}
        title="All destinations"
        description={`${allRows.length} destinations across ${details.length} ${details.length === 1 ? "payday" : "paydays"}`}
      >
        <div className="space-y-4">
          {allRows.map((row, idx) => renderRow(row, idx, false))}
        </div>
      </ResponsiveSheet>
    </>
  );
}


export function MonthlyTotalsCard({
  points,
  authoritativeMonths,
  currency,
  maxMonths,
}: {
  points: PaydayChartPoint[];
  /** Authoritative backend monthly summary rows when available; avoids client recomputation. */
  authoritativeMonths?: HistoryMonthlyTotal[];
  currency: string;
  /** Keep only the latest N months; omit to show every month in `points`. */
  maxMonths?: number;
}) {
  const months = useMemo(() => {
    const base = authoritativeMonths
      ? authoritativeMonths.map((m) => ({
          key: m.key,
          label: m.label,
          received: m.received,
          routed: m.checkedAllocations,
          free: m.free,
          freeUnknown: m.free === null,
          count: m.paydayCount,
        }))
      : buildMonthlyTotals(points, maxMonths);
    const list =
      authoritativeMonths && maxMonths !== undefined ? base.slice(-Math.max(0, maxMonths)) : base;
    const maxVal = list.reduce((m, r) => Math.max(m, r.received, r.routed), 1);
    return { list, maxVal };
  }, [points, authoritativeMonths, maxMonths]);

  if (months.list.length === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.16, ease: CALM_EASE }}
      className="surface-card min-w-0 space-y-4 p-5"
    >
      <div className="flex items-baseline justify-between gap-2">
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Monthly totals
        </p>
        <p className="text-[11.5px] text-[var(--ink-muted)]">
          Received vs routed
        </p>
      </div>

      <div
        className={
          months.list.length > 6 ? "grid gap-x-8 gap-y-3 md:grid-cols-2" : "grid gap-y-3"
        }
      >
        {months.list.map((m, idx) => {
          const recPct = Math.max(4, Math.round((m.received / months.maxVal) * 100));
          const routedPct = m.received > 0 ? Math.min(100, Math.round((m.routed / m.received) * 100)) : 0;
          const freeLabel = m.freeUnknown || m.free === null
            ? "Unavailable"
            : `${compactMoney(m.free, currency)} free`;
          return (
            <div key={m.key} className="space-y-1.5">
              <div className="flex items-baseline justify-between gap-2 text-[12.5px]">
                <span className="font-semibold text-[var(--ink)]">{m.label}</span>
                <span className="tabular text-[11.5px] text-[var(--ink-muted)]">
                  {freeLabel} ·{" "}
                  <strong className="font-semibold text-[var(--ink)]">
                    {compactMoney(m.received, currency)}
                  </strong>
                </span>
              </div>
              <div className="h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <motion.div
                  initial={{ width: 0 }}
                  animate={{ width: `${recPct}%` }}
                  transition={{ duration: 0.55, delay: 0.1 + idx * 0.06, ease: CALM_EASE }}
                  className="h-full overflow-hidden rounded-full bg-[var(--bg-hover)]"
                >
                  <div
                    className="h-full rounded-full bg-[var(--accent)] opacity-85"
                    style={{ width: `${routedPct}%` }}
                  />
                </motion.div>
              </div>
            </div>
          );
        })}
      </div>
    </motion.section>
  );
}

