"use client";

import { useEffect, useState } from "react";
import { effectiveItemAmount } from "@/lib/api";
import { currencySymbol } from "@/lib/currency";
import type { Destination, Payday, PaydayDetail } from "@/lib/types";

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
export const PLOT_H = 160;

export const CALM_EASE: [number, number, number, number] = [0.22, 1, 0.36, 1];

/** Width of a chart's bar row, so x-axis labels can be thinned to what actually fits. */
export function useElementWidth() {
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
export function BarLabel({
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
export const SEGMENT_STYLES: Array<{ color: string; opacity: number }> = [
  { color: "var(--accent)", opacity: 0.92 },
  { color: "var(--positive-bar)", opacity: 0.88 },
  { color: "var(--positive-bar)", opacity: 0.56 },
  { color: "var(--ink-muted)", opacity: 0.62 },
  { color: "var(--ink-muted)", opacity: 0.36 },
];

export function compactMoney(cents: number, currency: string): string {
  const sym = currencySymbol(currency);
  const val = Math.abs(cents) / 100;
  const sign = cents < 0 ? "-" : "";
  if (val >= 1_000_000) return `${sign}${sym}${(val / 1_000_000).toFixed(1).replace(/\.0$/, "")}M`;
  if (val >= 1_000) return `${sign}${sym}${(val / 1_000).toFixed(val >= 10_000 ? 0 : 1).replace(/\.0$/, "")}k`;
  return `${sign}${sym}${Math.round(val)}`;
}

export function buildSmoothPath(coords: Array<{ x: number; y: number }>): string {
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
      name: "Unallocated",
      amount: free,
      pct: Math.round((free / base) * 1000) / 10,
      color: "var(--bg-hover)",
      opacity: 1,
    });
  }

  return segments;
}

