/**
 * Picks which x-axis labels to render so they never collide.
 *
 * Every bar keeps its own tap target; only the printed labels are thinned. The selected bar
 * always keeps its label, then labels are placed from the newest bar backwards so the latest
 * payday stays readable, each at least `slotsPerLabel` bars away from the previous one.
 */
export function pickVisibleLabels(
  count: number,
  slotsPerLabel: number,
  selectedIndex: number | null,
): Set<number> {
  const visible = new Set<number>();
  if (count <= 0) return visible;
  const gap = Math.max(1, Math.ceil(slotsPerLabel));
  const far = (idx: number) => {
    for (const v of visible) if (Math.abs(v - idx) < gap) return false;
    return true;
  };
  if (selectedIndex !== null && selectedIndex >= 0 && selectedIndex < count) {
    visible.add(selectedIndex);
  }
  for (let idx = count - 1; idx >= 0; idx--) {
    if (far(idx)) visible.add(idx);
  }
  return visible;
}

/** How many bar slots one label needs, given the chart width and a label's rendered width. */
export function slotsPerLabelFor(chartWidth: number, count: number, labelWidth: number): number {
  if (count <= 0 || chartWidth <= 0) return 1;
  const slot = chartWidth / count;
  return Math.max(1, Math.ceil(labelWidth / slot));
}
