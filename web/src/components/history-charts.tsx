"use client";

import { motion } from "motion/react";
import { useEffect, useId, useMemo, useState } from "react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { effectiveItemAmount, formatMoney, formatShortDate } from "@/lib/api";
import { buildLineGeometry, bulletScale } from "@/lib/chart-geometry";
import { barGapPx, planBarLabels } from "@/lib/chart-labels";
import { buildMonthlyTotals } from "@/lib/insights-year";
import {
  basicPerPayday,
  buildThirteenthSchedule,
  collectBasicRows,
  collectThirteenthSlips,
  is13thNote,
  planNextThirteenth,
  THIRTEENTH_LABEL,
} from "@/lib/thirteenth";
import type { Destination, HistoryMonthlyTotal, Payday, PaydayDetail, Settings, TemplateItem } from "@/lib/types";

export interface PaydayChartPoint {
  payday: Payday;
  received: number;
  routed: number;
  free: number;
  bonus13th?: number;
  label: string;
  hasRouting?: boolean;
  freeUnknown?: boolean;
}

export interface AllocationSegment {
  name: string;
  amount: number;
  pct: number;
  color: string;
  opacity?: number;
}

/** Height of the line chart's plot area; labels sit below it. */
const PLOT_H = 160;

const CALM_EASE: [number, number, number, number] = [0.22, 1, 0.36, 1];

/** Width of a chart's bar row, so x-axis labels can be thinned to what actually fits. */
function useElementWidth() {
  const [el, setEl] = useState<HTMLElement | null>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    if (!el) return;
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(el);
    return () => observer.disconnect();
  }, [el]);
  return [setEl, width] as const;
}

/** Label printed under a bar. Absolutely centred so a wide label never pushes its neighbours. */
function BarLabel({
  text,
  selected,
  visible,
}: {
  text: string;
  selected: boolean;
  visible: boolean;
}) {
  return (
    <span aria-hidden="true" className="relative block h-4 w-full">
      {visible && (
        <span
          data-axis-label=""
          className={`tabular absolute top-0 left-1/2 -translate-x-1/2 whitespace-nowrap rounded-full px-2 py-0.5 text-[10px] leading-3 font-semibold transition-colors sm:text-[10.5px] ${
            selected
              ? "bg-[var(--bg-subtle)] text-[var(--ink)]"
              : "text-[var(--ink-muted)] group-hover:text-[var(--ink-secondary)]"
          }`}
        >
          {text}
        </span>
      )}
    </span>
  );
}

// Calm tonal ramp derived from the active theme so charts feel peaceful on all 42 palettes.
const SEGMENT_STYLES: Array<{ color: string; opacity: number }> = [
  { color: "var(--accent)", opacity: 0.92 },
  { color: "var(--positive-bar)", opacity: 0.88 },
  { color: "var(--positive-bar)", opacity: 0.56 },
  { color: "var(--ink-muted)", opacity: 0.62 },
  { color: "var(--ink-muted)", opacity: 0.36 },
];

function compactMoney(cents: number, currency: string): string {
  const symMap: Record<string, string> = {
    PHP: "₱",
    USD: "$",
    EUR: "€",
    GBP: "£",
    JPY: "¥",
    SGD: "S$",
    AUD: "A$",
    CAD: "C$",
  };
  const sym = symMap[currency] ?? `${currency} `;
  const val = Math.abs(cents) / 100;
  const sign = cents < 0 ? "-" : "";
  if (val >= 1_000_000) return `${sign}${sym}${(val / 1_000_000).toFixed(1).replace(/\.0$/, "")}M`;
  if (val >= 1_000) return `${sign}${sym}${(val / 1_000).toFixed(val >= 10_000 ? 0 : 1).replace(/\.0$/, "")}k`;
  return `${sign}${sym}${Math.round(val)}`;
}

function buildSmoothPath(coords: Array<{ x: number; y: number }>): string {
  if (coords.length === 0) return "";
  if (coords.length === 1) return `M ${coords[0].x.toFixed(1)} ${coords[0].y.toFixed(1)}`;
  let d = `M ${coords[0].x.toFixed(1)} ${coords[0].y.toFixed(1)}`;
  for (let i = 0; i < coords.length - 1; i++) {
    const p0 = coords[i];
    const p1 = coords[i + 1];
    const midX = (p0.x + p1.x) / 2;
    d += ` C ${midX.toFixed(1)} ${p0.y.toFixed(1)}, ${midX.toFixed(1)} ${p1.y.toFixed(1)}, ${p1.x.toFixed(1)} ${p1.y.toFixed(1)}`;
  }
  return d;
}

export function buildAllocationSegments(
  details: PaydayDetail[],
  totalReceived: number,
  maxTop = 4,
  destinations: Destination[] = [],
): AllocationSegment[] {
  const destMap = new Map(destinations.map((d) => [d.id, d]));
  const totals = new Map<string, { name: string; amount: number }>();
  let routedSum = 0;

  for (const detail of details) {
    for (const item of detail.items) {
      if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
      const dest = item.destinationId ? destMap.get(item.destinationId) : undefined;
      const trimmedName = item.name.trim() || "Other";
      const key = dest ? `d:${dest.id}` : `n:${trimmedName.toLowerCase()}`;
      const label = dest ? dest.name : trimmedName;
      const prev = totals.get(key);
      if (prev) {
        prev.amount += effectiveItemAmount(item);
      } else {
        totals.set(key, { name: label, amount: effectiveItemAmount(item) });
      }
      routedSum += effectiveItemAmount(item);
    }
  }

  const base = Math.max(totalReceived, routedSum, 1);
  const sorted = Array.from(totals.values()).sort((a, b) => b.amount - a.amount);

  const segments: AllocationSegment[] = [];
  const top = sorted.slice(0, maxTop);
  const rest = sorted.slice(maxTop).reduce((sum, entry) => sum + entry.amount, 0);

  top.forEach(({ name, amount }, idx) => {
    const style = SEGMENT_STYLES[idx % SEGMENT_STYLES.length];
    segments.push({
      name,
      amount,
      pct: Math.round((amount / base) * 1000) / 10,
      color: style.color,
      opacity: style.opacity,
    });
  });

  if (rest > 0) {
    segments.push({
      name: "Other allocated",
      amount: rest,
      pct: Math.round((rest / base) * 1000) / 10,
      color: SEGMENT_STYLES[4].color,
      opacity: SEGMENT_STYLES[4].opacity,
    });
  }

  const free = Math.max(0, totalReceived - routedSum);
  if (free > 0) {
    segments.push({
      name: "Kept free",
      amount: free,
      pct: Math.round((free / base) * 1000) / 10,
      color: "var(--bg-hover)",
      opacity: 1,
    });
  }

  return segments;
}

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

export function CutoffCompareCard({
  points,
  currency,
}: {
  points: PaydayChartPoint[];
  currency: string;
}) {
  const stats = useMemo(() => {
    const groups = {
      MID_MONTH: { label: "Mid-month", count: 0, received: 0, routed: 0 },
      MONTH_END: { label: "Month-end", count: 0, received: 0, routed: 0 },
    };
    for (const pt of points) {
      if (pt.payday.cadence === "MID_MONTH") {
        groups.MID_MONTH.count += 1;
        groups.MID_MONTH.received += pt.received;
        groups.MID_MONTH.routed += pt.routed;
      } else if (pt.payday.cadence === "MONTH_END") {
        groups.MONTH_END.count += 1;
        groups.MONTH_END.received += pt.received;
        groups.MONTH_END.routed += pt.routed;
      }
    }
    const list = [groups.MID_MONTH, groups.MONTH_END]
      .filter((g) => g.count > 0)
      .map((g) => {
        const avgRec = Math.round(g.received / g.count);
        const avgRouted = Math.round(g.routed / g.count);
        const avgFree = Math.max(0, avgRec - avgRouted);
        const routedPct = avgRec > 0 ? Math.min(100, Math.round((avgRouted / avgRec) * 100)) : 0;
        return { ...g, avgRec, avgRouted, avgFree, routedPct };
      });
    const maxRec = list.reduce((m, g) => Math.max(m, g.avgRec), 1);
    return { list, maxRec };
  }, [points]);

  if (stats.list.length === 0) return null;

  const heavier =
    stats.list.length === 2
      ? stats.list[0].avgRouted === stats.list[1].avgRouted
        ? "Both cutoffs carry the same load."
        : stats.list[0].avgRouted > stats.list[1].avgRouted
          ? "Mid-month carries the heavier bill load."
          : "Month-end carries the heavier bill load."
      : `Average across ${stats.list[0].count} ${stats.list[0].count === 1 ? "payday" : "paydays"}.`;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.1, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Cutoff comparison
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          {heavier}
        </p>
      </div>

      <div className="space-y-3">
        {stats.list.map((g, idx) => (
          <div key={g.label} className="space-y-1.5">
            <div className="flex items-baseline justify-between gap-2 text-[12.5px]">
              <span className="font-semibold text-[var(--ink)]">{g.label}</span>
              <span className="tabular font-semibold text-[var(--ink)]">
                {compactMoney(g.avgRec, currency)}
                <span className="ml-1 text-[11px] font-normal text-[var(--ink-muted)]">avg</span>
              </span>
            </div>
            <div className="h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-hover)]">
              <motion.div
                initial={{ width: 0 }}
                animate={{
                  width: `${Math.max(4, Math.round((g.avgRec / stats.maxRec) * 100))}%`,
                }}
                transition={{ duration: 0.55, delay: 0.12 + idx * 0.08, ease: CALM_EASE }}
                className="relative h-full overflow-hidden rounded-full bg-[var(--bg-hover)]"
              >
                <div
                  className="h-full rounded-full bg-[var(--accent)]"
                  style={{ width: `${g.routedPct}%`, opacity: idx === 0 ? 0.9 : 0.72 }}
                />
              </motion.div>
            </div>
            <div className="flex items-center justify-between text-[11px] text-[var(--ink-muted)]">
              <span className="tabular">{compactMoney(g.avgRouted, currency)} allocated</span>
              <span className="tabular">{compactMoney(g.avgFree, currency)} free</span>
            </div>
          </div>
        ))}
      </div>
    </motion.section>
  );
}

export function AccountsVsBillersCard({
  details,
  destinations,
  currency,
}: {
  details: PaydayDetail[];
  destinations: Destination[];
  currency: string;
}) {
  const split = useMemo(() => {
    const destMap = new Map(destinations.map((d) => [d.id, d.kind]));
    let accounts = 0;
    let billers = 0;

    for (const detail of details) {
      for (const item of detail.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        const kind = item.destinationId ? destMap.get(item.destinationId) : undefined;
        if (kind === "ACCOUNT") accounts += effectiveItemAmount(item);
        else if (kind === "BILLER") billers += effectiveItemAmount(item);
      }
    }
    const total = accounts + billers;
    const accPct = total > 0 ? Math.round((accounts / total) * 100) : 0;
    const billPct = total > 0 ? 100 - accPct : 0;
    return { accounts, billers, total, accPct, billPct };
  }, [details, destinations]);

  if (split.total === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.14, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Accounts vs Billers
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          <span className="tabular font-semibold text-[var(--ink)]">{split.accPct}%</span> went to accounts you keep.
        </p>
      </div>

      <div className="space-y-3">
        <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full">
          {split.accounts > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.12, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.accPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--positive-bar)] opacity-85"
            />
          )}
          {split.billers > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.18, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.billPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--accent)] opacity-88"
            />
          )}
        </div>

        <div className="grid grid-cols-2 gap-3 text-[12px]">
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)] opacity-85" />
              Accounts
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.accounts, currency)}
            </p>
            <p className="tabular text-[11px] text-[var(--ink-muted)]">{split.accPct}% of routed</p>
          </div>
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent)] opacity-88" />
              Billers
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.billers, currency)}
            </p>
            <p className="tabular text-[11px] text-[var(--ink-muted)]">{split.billPct}% of routed</p>
          </div>
        </div>
      </div>
    </motion.section>
  );
}

export function UpcomingReliefCard({
  templates,
  currency,
}: {
  templates: TemplateItem[];
  currency: string;
}) {
  const relief = useMemo(() => {
    const now = new Date();
    const active = templates
      .filter(
        (t) =>
          !t.isArchived &&
          t.isActive &&
          (t.installmentCount ?? 0) > 0 &&
          t.installmentsCompleted < (t.installmentCount ?? 0),
      )
      .map((t) => {
        const total = t.installmentCount ?? 1;
        const done = t.installmentsCompleted;
        const left = Math.max(0, total - done);
        const monthly =
          t.defaultAmount !== null
            ? t.installmentPerPayday
              ? t.defaultAmount * 2
              : t.defaultAmount
            : null;
        const monthsLeft = t.installmentPerPayday ? Math.ceil(left / 2) : left;
        const lastPayment = new Date(now.getFullYear(), now.getMonth() + monthsLeft, 1);
        return {
          template: t,
          total,
          done,
          left,
          monthly,
          monthsLeft,
          lastPaymentLabel: lastPayment.toLocaleDateString("en-US", {
            month: "short",
            year: "numeric",
          }),
          remaining: t.defaultAmount !== null ? left * t.defaultAmount : null,
          freeFromLabel: new Date(now.getFullYear(), now.getMonth() + monthsLeft + 1, 1).toLocaleDateString(
            "en-US",
            { month: "long", year: "numeric" },
          ),
        };
      })
      .sort((a, b) => a.left - b.left);
    const soonest = active[0] ?? null;
    return { soonest, others: active.slice(1, 4), extra: Math.max(0, active.length - 4) };
  }, [templates]);

  const { soonest, others, extra } = relief;
  if (!soonest) return null;

  const pipCount = Math.min(12, soonest.total);
  const filledPips = Math.round((soonest.done / soonest.total) * pipCount);
  const facts: Array<{ label: string; value: string }> = [
    { label: "Last payment", value: soonest.lastPaymentLabel },
    {
      label: "Payments left",
      value: `${soonest.left} ${soonest.left === 1 ? "payment" : "payments"}`,
    },
    ...(soonest.remaining !== null
      ? [{ label: "Remaining balance", value: formatMoney(soonest.remaining, currency) }]
      : []),
  ];

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.18, ease: CALM_EASE }}
      className="surface-card flex h-full flex-col gap-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Upcoming relief
        </p>
        <p className="font-display tabular mt-1 text-[24px] font-bold leading-tight text-[var(--ink)]">
          {soonest.monthly !== null ? `${compactMoney(soonest.monthly, currency)}/mo` : soonest.template.name}
        </p>
        <p className="mt-0.5 text-[12.5px] text-[var(--ink-secondary)]">
          {soonest.monthly !== null
            ? `frees up when ${soonest.template.name} ends.`
            : `${soonest.left} ${soonest.left === 1 ? "payment" : "payments"} left to go.`}
        </p>
      </div>

      <dl className="divide-y divide-[var(--line)] rounded-[14px] bg-[var(--bg-subtle)]/60 px-3.5 text-[12.5px]">
        {facts.map((f) => (
          <div key={f.label} className="flex items-center justify-between gap-3 py-2.5">
            <dt className="text-[var(--ink-muted)]">{f.label}</dt>
            <dd className="tabular font-semibold text-[var(--ink)]">{f.value}</dd>
          </div>
        ))}
      </dl>

      {soonest.monthly !== null && (
        <div className="rounded-[14px] bg-[var(--positive-soft)] px-3.5 py-3">
          <p className="text-[10.5px] font-semibold uppercase tracking-wide text-[var(--positive)]">
            Free from {soonest.freeFromLabel}
          </p>
          <p className="tabular mt-0.5 text-[14px] font-semibold text-[var(--ink)]">
            +{compactMoney(soonest.monthly, currency)}/mo
            <span className="font-normal text-[var(--ink-secondary)]">
              {" "}
              · {compactMoney(soonest.monthly * 12, currency)} a year
            </span>
          </p>
        </div>
      )}

      {others.length > 0 && (
        <div className="space-y-2">
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Also ending
          </p>
          <ul className="space-y-1.5 text-[12.5px]">
            {others.map((o) => (
              <li key={o.template.id} className="flex items-baseline justify-between gap-3">
                <span className="min-w-0 truncate text-[var(--ink-secondary)]">{o.template.name}</span>
                <span className="tabular shrink-0 text-[11.5px] text-[var(--ink-muted)]">
                  {o.lastPaymentLabel}
                  {o.monthly !== null && (
                    <span className="ml-2 font-semibold text-[var(--positive)]">
                      +{compactMoney(o.monthly, currency)}/mo
                    </span>
                  )}
                </span>
              </li>
            ))}
          </ul>
          {extra > 0 && (
            <p className="text-[11px] text-[var(--ink-muted)]">+{extra} more in Payoff timeline</p>
          )}
        </div>
      )}

      <div className="mt-auto space-y-2 pt-1">
        <div className="flex items-center gap-1" aria-hidden="true">
          {Array.from({ length: pipCount }).map((_, idx) => (
            <motion.span
              key={idx}
              initial={{ scale: 0.6, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              transition={{ duration: 0.25, delay: 0.16 + idx * 0.03 }}
              className={`h-2 flex-1 rounded-full ${
                idx < filledPips ? "bg-[var(--positive-bar)] opacity-85" : "bg-[var(--bg-hover)]"
              }`}
            />
          ))}
        </div>
        <div className="flex items-center justify-between text-[11px] text-[var(--ink-muted)]">
          <span className="tabular">
            {soonest.done} of {soonest.total} paid
          </span>
          <span className="tabular font-semibold text-[var(--ink-secondary)]">
            {soonest.left} left
          </span>
        </div>
      </div>
    </motion.section>
  );
}

export function InstallmentProgressCard({
  templates,
  currency,
}: {
  templates: TemplateItem[];
  currency: string;
}) {
  const installments = useMemo(
    () =>
      templates
        .filter((t) => !t.isArchived && t.isActive && (t.installmentCount ?? 0) > 0)
        .map((t) => {
          const remaining = Math.max(0, (t.installmentCount ?? 0) - t.installmentsCompleted);
          // Same order as Payoff timeline, so rows line up across the Goals row.
          return { t, monthsLeft: t.installmentPerPayday ? Math.ceil(remaining / 2) : remaining };
        })
        .sort((a, b) => a.monthsLeft - b.monthsLeft)
        .map((x) => x.t),
    [templates],
  );

  if (installments.length === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.24, ease: CALM_EASE }}
      className="surface-card flex h-full min-w-0 flex-col gap-4 overflow-hidden p-5"
    >
      <div className="flex items-baseline justify-between gap-2">
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Installment progress
        </p>
        <p className="tabular text-[11px] text-[var(--ink-muted)]">
          {installments.length} active
        </p>
      </div>

      <div className="space-y-3.5">
        {installments.map((t, idx) => {
          const total = t.installmentCount ?? 1;
          const done = Math.min(total, t.installmentsCompleted);
          const left = Math.max(0, total - done);
          const pct = Math.round((done / total) * 100);
          const remaining = t.defaultAmount !== null ? left * t.defaultAmount : null;

          return (
            <div key={t.id} className="space-y-1.5">
              <div className="flex items-baseline justify-between gap-3 text-[12.5px]">
                <span className="truncate font-semibold text-[var(--ink)]">{t.name}</span>
                <span className="tabular shrink-0 text-[11.5px] font-semibold text-[var(--ink-secondary)]">
                  {done} of {total} paid
                </span>
              </div>
              <div className="h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <motion.div
                  initial={{ width: 0 }}
                  animate={{ width: `${Math.max(done > 0 ? 4 : 0, pct)}%` }}
                  transition={{
                    duration: 0.62,
                    delay: 0.16 + idx * 0.06,
                    ease: CALM_EASE,
                  }}
                  className="h-full rounded-full bg-[var(--positive-bar)]"
                  style={{ opacity: left === 0 ? 0.95 : 0.78 }}
                />
              </div>
              <div className="flex items-center justify-between text-[11px] text-[var(--ink-muted)]">
                <span className="tabular">{pct}% complete</span>
                {remaining !== null && left > 0 ? (
                  <span className="tabular">{formatMoney(remaining, currency)} left</span>
                ) : left === 0 ? (
                  <span className="font-semibold text-[var(--positive)]">Paid off</span>
                ) : null}
              </div>
            </div>
          );
        })}
      </div>
    </motion.section>
  );
}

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
          Decision habits
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          <span className="tabular font-semibold text-[var(--ink)]">{habits.fullPct}%</span> of bills were paid in full.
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

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.24, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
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

export function RecurringVsOneOffCard({
  details,
  currency,
}: {
  details: PaydayDetail[];
  currency: string;
}) {
  const split = useMemo(() => {
    let recurring = 0;
    let oneOff = 0;
    for (const d of details) {
      for (const item of d.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        if (item.templateId !== null) recurring += effectiveItemAmount(item);
        else oneOff += effectiveItemAmount(item);
      }
    }
    const total = recurring + oneOff;
    const recPct = total > 0 ? Math.round((recurring / total) * 100) : 0;
    const onePct = total > 0 ? 100 - recPct : 0;
    return { recurring, oneOff, total, recPct, onePct };
  }, [details]);

  if (split.total === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.18, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Recurring vs one-off
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          <span className="tabular font-semibold text-[var(--ink)]">{split.recPct}%</span> of routed money is predictable.
        </p>
      </div>

      <div className="space-y-3">
        <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full">
          {split.recurring > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.12, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.recPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--accent)] opacity-90"
            />
          )}
          {split.oneOff > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.18, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.onePct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--warning)] opacity-80"
            />
          )}
        </div>

        <div className="grid grid-cols-2 gap-3 text-[12px]">
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent)] opacity-90" />
              Recurring
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.recurring, currency)}
            </p>
          </div>
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--warning)] opacity-80" />
              One-off
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.oneOff, currency)}
            </p>
          </div>
        </div>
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

export function CashFlowForecastCard({
  points,
  details,
  templates,
  settings,
  currency,
}: {
  points: PaydayChartPoint[];
  details: PaydayDetail[];
  templates: TemplateItem[];
  settings: Settings | null;
  currency: string;
}) {
  const [thirteenthChoice, setThirteenthChoice] = useState<
    "off" | "auto" | "full" | "half" | null
  >(null);

  const forecast = useMemo(() => {
    // 1. Historical fallbacks for income and variable bills
    const midHist = points.filter((p) => p.payday.cadence === "MID_MONTH");
    const endHist = points.filter((p) => p.payday.cadence === "MONTH_END");
    const avgAll =
      points.length > 0
        ? Math.round(points.reduce((s, p) => s + p.received, 0) / points.length)
        : 0;
    const avgMid =
      midHist.length > 0
        ? Math.round(midHist.reduce((s, p) => s + p.received, 0) / midHist.length)
        : avgAll;
    const avgEnd =
      endHist.length > 0
        ? Math.round(endHist.reduce((s, p) => s + p.received, 0) / endHist.length)
        : avgAll;

    const monthlyIncome =
      (settings?.midMonthSalary ?? avgMid) + (settings?.monthEndSalary ?? avgEnd);

    // Learn the 13th month pattern from logged slips. Each installment equals the basic pay
    // earned in its period divided by 12, which is one payday of basic pay for a half year.
    const slips = collectThirteenthSlips(details);
    const hasHistory = slips.length > 0;
    const thirteenthMode = thirteenthChoice ?? (hasHistory ? "auto" : "off");
    const plan = planNextThirteenth(slips, collectBasicRows(details));
    const estimate = plan.estimate;
    // Free cash is net, so the forecast uses the estimated net installment when it is knowable.
    const estInstallment = estimate
      ? (estimate.estNet ?? estimate.estGross)
      : Math.round(monthlyIncome / 2);
    const schedule = estimate ? plan.schedule : buildThirteenthSchedule(slips, estInstallment);
    const { latestYear, slotMonths, loggedKeys, loggedLatestYear } = schedule;
    const nextSlot = schedule.nextSlot
      ? { ...schedule.nextSlot, amount: estInstallment }
      : null;

    const estFull13th = monthlyIncome;

    const bonusFor = (year: number, monthIndex: number): number => {
      if (thirteenthMode === "auto") {
        return slotMonths.has(monthIndex) && !loggedKeys.has(`${year}-${monthIndex}`)
          ? estInstallment
          : 0;
      }
      if (thirteenthMode === "full") return monthIndex === 11 ? estFull13th : 0;
      if (thirteenthMode === "half") {
        return monthIndex === 11 || monthIndex === 4 ? Math.round(estFull13th / 2) : 0;
      }
      return 0;
    };

    const itemAvgs = new Map<string, number>();
    const itemCounts = new Map<string, number>();
    for (const d of details) {
      for (const item of d.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        const k = item.name.trim().toLowerCase();
        itemAvgs.set(k, (itemAvgs.get(k) ?? 0) + effectiveItemAmount(item));
        itemCounts.set(k, (itemCounts.get(k) ?? 0) + 1);
      }
    }

    const activeTemplates = templates.filter((t) => !t.isArchived && t.isActive);
    const now = new Date();
    const months = [1, 2, 3].map((offset) => {
      const dt = new Date(now.getFullYear(), now.getMonth() + offset, 1);
      const monthIndex = dt.getMonth(); // 0 = Jan, 11 = Dec
      const label = dt.toLocaleDateString("en-US", { month: "short", year: "2-digit" });

      const bonus13th = bonusFor(dt.getFullYear(), monthIndex);

      const income = monthlyIncome + bonus13th;
      let bills = 0;

      for (const t of activeTemplates) {
        const unit =
          t.defaultAmount !== null
            ? t.defaultAmount
            : (() => {
                const k = t.name.trim().toLowerCase();
                const c = itemCounts.get(k) ?? 0;
                return c > 0 ? Math.round((itemAvgs.get(k) ?? 0) / c) : 0;
              })();

        if (unit <= 0) continue;

        if ((t.installmentCount ?? 0) > 0) {
          const remaining = Math.max(0, (t.installmentCount ?? 0) - t.installmentsCompleted);
          if (t.installmentPerPayday) {
            const consumedBefore = 2 * (offset - 1);
            const paymentsThisMonth = Math.max(0, Math.min(2, remaining - consumedBefore));
            bills += paymentsThisMonth * unit;
          } else {
            if (offset <= remaining) bills += unit;
          }
        } else {
          bills += unit;
        }
      }

      const free = income - bills;
      return { offset, label, income, bills, free, bonus13th };
    });

    const maxIncome = Math.max(...months.map((m) => Math.max(m.income, m.bills)), 1);
    const totalFree = months.reduce((s, m) => s + m.free, 0);
    return {
      months,
      maxIncome,
      totalFree,
      monthlyIncome,
      hasHistory,
      thirteenthMode,
      estFull13th,
      estInstallment,
      estimate,
      nextSlot,
      loggedLatestYear,
      latestYear,
    };
  }, [points, details, templates, settings, thirteenthChoice]);
  const thirteenthMode = forecast.thirteenthMode;

  if (forecast.monthlyIncome <= 0 && forecast.months.every((m) => m.bills === 0)) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.12, ease: CALM_EASE }}
      className="surface-card flex h-full flex-col gap-4 p-5"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Next 3 months forecast
          </p>
          <p className="font-display tabular mt-0.5 text-[24px] font-bold leading-tight text-[var(--ink)]">
            {forecast.totalFree >= 0
              ? compactMoney(forecast.totalFree, currency)
              : `-${compactMoney(Math.abs(forecast.totalFree), currency)}`}
          </p>
          <p className="text-[12px] text-[var(--ink-muted)]">
            projected free cash from expected salary minus active defaults.
          </p>
        </div>

        <div className="inline-flex items-center rounded-full bg-[var(--bg-subtle)] p-0.5 text-[11px] font-semibold">
          {(forecast.hasHistory
            ? ([
                { id: "off", label: "No 13th" },
                { id: "auto", label: "From my slips" },
              ] as const)
            : ([
                { id: "off", label: "No 13th" },
                { id: "half", label: "1/2" },
                { id: "full", label: "Full" },
              ] as const)
          ).map((opt) => (
              <button
                key={opt.id}
                type="button"
                aria-pressed={thirteenthMode === opt.id}
                onClick={() => setThirteenthChoice(opt.id)}
                className={`rounded-full px-2.5 py-1 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] ${
                  thirteenthMode === opt.id
                    ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                    : "text-[var(--ink-secondary)] hover:text-[var(--ink)]"
                }`}
              >
                {opt.label}
              </button>
          ))}
        </div>
      </div>

      <div className="space-y-3">
        {forecast.months.map((m, idx) => {
          const billPct = Math.min(100, Math.round((m.bills / forecast.maxIncome) * 100));
          const freePct = Math.max(0, Math.min(100 - billPct, Math.round((Math.max(0, m.free) / forecast.maxIncome) * 100)));
          return (
            <div key={m.label} className="space-y-1.5">
              <div className="flex items-baseline justify-between gap-2 text-[12.5px]">
                <span className="font-semibold text-[var(--ink)]">
                  {m.label}
                  {m.bonus13th > 0 && (
                    <span className="ml-1.5 text-[10.5px] font-medium text-[var(--positive)]">
                      +{compactMoney(m.bonus13th, currency)} 13th
                    </span>
                  )}
                </span>
                <span className="tabular text-[11.5px] text-[var(--ink-muted)]">
                  {compactMoney(m.bills, currency)} bills ·{" "}
                  <strong className={`font-semibold ${m.free >= 0 ? "text-[var(--positive)]" : "text-[var(--warning)]"}`}>
                    {m.free >= 0 ? `${compactMoney(m.free, currency)} free` : `${compactMoney(Math.abs(m.free), currency)} short`}
                  </strong>
                </span>
              </div>
              <div className="flex h-2.5 w-full gap-1 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <motion.div
                  initial={{ width: 0 }}
                  animate={{ width: `${Math.max(m.bills > 0 ? 4 : 0, billPct)}%` }}
                  transition={{ duration: 0.5, delay: 0.1 + idx * 0.06, ease: CALM_EASE }}
                  className="h-full rounded-full bg-[var(--accent)] opacity-85"
                />
                {freePct > 0 && (
                  <motion.div
                    initial={{ width: 0 }}
                    animate={{ width: `${freePct}%` }}
                    transition={{ duration: 0.5, delay: 0.16 + idx * 0.06, ease: CALM_EASE }}
                    className="h-full rounded-full bg-[var(--positive-bar)] opacity-65"
                  />
                )}
              </div>
            </div>
          );
        })}
      </div>

      {thirteenthMode !== "off" && (
        <div className="mt-auto border-t border-[var(--line)] pt-3 text-[11px] text-[var(--ink-muted)]">
          {thirteenthMode === "auto" ? (
            forecast.nextSlot ? (
              <p className="tabular">
                Next 13th month: {forecast.nextSlot.label},{" "}
                <strong className="font-semibold text-[var(--positive)]">
                  +{compactMoney(forecast.nextSlot.amount, currency)}
                </strong>{" "}
                {forecast.estimate?.netBasis === "tax-free"
                  ? "est. (tax-free)"
                  : forecast.estimate?.estNet != null
                    ? "est. net"
                    : "est."}
                {forecast.estimate && forecast.estimate.estNet !== forecast.estimate.estGross && (
                  <>
                    {" "}
                    <span className="whitespace-nowrap">
                      (~{compactMoney(forecast.estimate.estGross, currency)} gross at latest basic)
                    </span>
                  </>
                )}
              </p>
            ) : (
              <p>No 13th month installment left in the next 12 months.</p>
            )
          ) : (
            <p className="tabular">
              Est. {thirteenthMode === "half" ? "1/2 split in May and December" : "December payout"}{" "}
              based on {compactMoney(forecast.estFull13th, currency)}/mo. Log a 13th month slip to
              learn your real schedule.
            </p>
          )}
        </div>
      )}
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

