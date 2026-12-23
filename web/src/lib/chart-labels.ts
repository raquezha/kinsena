/**
 * Picks which x-axis labels to render so they never collide, touch, or hang off the chart.
 *
 * Every bar keeps its own tap target; only the printed labels are thinned. The selected bar
 * keeps its label when it fits, then labels are placed from the newest bar backwards so the latest
 * payday stays readable, each at least `slotsPerLabel` bars away from the previous one.
 * `allowed` can veto indexes (labels that would stick out past the chart edge).
 */
export function pickVisibleLabels(
  count: number,
  slotsPerLabel: number,
  selectedIndex: number | null,
  allowed?: (idx: number) => boolean,
): Set<number> {
  const visible = new Set<number>();
  if (count <= 0) return visible;
  const gap = Math.max(1, Math.ceil(slotsPerLabel));
  const ok = (idx: number) => (allowed ? allowed(idx) : true);
  const far = (idx: number) => {
    for (const v of visible) if (Math.abs(v - idx) < gap) return false;
    return true;
  };
  if (selectedIndex !== null && selectedIndex >= 0 && selectedIndex < count && ok(selectedIndex)) {
    visible.add(selectedIndex);
  }
  for (let idx = count - 1; idx >= 0; idx--) {
    if (ok(idx) && far(idx)) visible.add(idx);
  }
  return visible;
}

/** Breathing room kept between two printed labels, in px. */
export const LABEL_MIN_GAP_PX = 8;

/** How many bar slots one label needs, given the chart width and a label's rendered width. */
export function slotsPerLabelFor(
  chartWidth: number,
  count: number,
  labelWidth: number,
  minGap = LABEL_MIN_GAP_PX,
): number {
  if (count <= 0 || chartWidth <= 0) return 1;
  const slot = chartWidth / count;
  return Math.max(1, Math.ceil((labelWidth + Math.max(0, minGap)) / slot));
}

/**
 * Rendered width of the widest label in px, padding included. Deliberately a little generous
 * (6.8px per character at 10.5px semibold, plus the pill's 16px of padding) so labels never
 * under-reserve their space.
 */
export function labelWidthPx(labels: readonly string[]): number {
  const longest = labels.reduce((m, l) => Math.max(m, l.length), 0);
  return Math.ceil(longest * 6.8 + 16);
}

/** Bar gap in px for `count` bars in `chartWidth`: roomy for a few bars, hairline for many, never negative. */
export function barGapPx(chartWidth: number, count: number): number {
  if (count <= 1 || chartWidth <= 0) return 0;
  const slot = chartWidth / count;
  const max = chartWidth >= 560 ? 12 : 6;
  return Math.max(1, Math.min(max, Math.round(slot * 0.34)));
}

/** Bar width in px that results from `barGapPx` (bars are capped at 42px wide by the chart). */
export function barWidthPx(chartWidth: number, count: number): number {
  if (count <= 0 || chartWidth <= 0) return 0;
  const gap = barGapPx(chartWidth, count);
  return Math.min(42, Math.max(0, (chartWidth - gap * (count - 1)) / count));
}

/**
 * Plan the x-axis for a bar chart: which labels print, given the measured chart width.
 * Labels are centred on their bar, so an index is only eligible when its label stays within
 * `overhang` px of the chart's edges (0 by default, so nothing ever sticks out of the bar row).
 */
export function planBarLabels(opts: {
  chartWidth: number;
  labels: readonly string[];
  selectedIndex: number | null;
  overhang?: number;
}): Set<number> {
  const { labels, selectedIndex } = opts;
  const count = labels.length;
  const width = opts.chartWidth > 0 ? opts.chartWidth : 320;
  const overhang = opts.overhang ?? 0;
  const lw = labelWidthPx(labels);
  const slot = width / Math.max(1, count);
  const fits = (idx: number) => {
    const center = slot * (idx + 0.5);
    return center - lw / 2 >= -overhang && center + lw / 2 <= width + overhang;
  };
  const picked = pickVisibleLabels(count, slotsPerLabelFor(width, count, lw), selectedIndex, fits);
  if (picked.size === 0 && count > 0) picked.add(count - 1);
  return picked;
}
