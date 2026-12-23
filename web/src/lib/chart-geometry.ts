/** Pure geometry for the Payday line chart and the 13th month bullet bar. */

export interface LinePoint {
  x: number;
  y: number;
}

export interface LineGeometry {
  points: LinePoint[];
  /** y of a value on the same scale as the points, e.g. the average line. */
  yOf: (value: number) => number;
}

/**
 * Maps values to x/y inside a width x height box. Each point sits at the centre of its own
 * equal-width column, so full-height hit targets line up with the dots. The y domain is padded
 * so the line never touches the edges; equal values (or a single value) sit on the middle.
 */
export function buildLineGeometry(
  values: number[],
  width: number,
  height: number,
  padTop = 14,
  padBottom = 10,
): LineGeometry {
  const w = Number.isFinite(width) && width > 0 ? width : 1;
  const h = Number.isFinite(height) && height > 0 ? height : 1;
  const safe = values.map((v) => (Number.isFinite(v) ? v : 0));
  const lo = safe.length ? Math.min(...safe) : 0;
  const hi = safe.length ? Math.max(...safe) : 0;
  const span = hi - lo;
  const top = Math.min(padTop, h / 2);
  const bottom = Math.min(padBottom, h / 2);
  const inner = Math.max(0, h - top - bottom);
  const yOf = (value: number) => {
    if (span <= 0) return top + inner / 2;
    const t = (Math.min(hi, Math.max(lo, value)) - lo) / span;
    return top + (1 - t) * inner;
  };
  const n = safe.length;
  const points = safe.map((v, i) => ({ x: ((i + 0.5) / n) * w, y: yOf(v) }));
  return { points, yOf };
}

export interface BulletScale {
  /** Track maximum: the larger of the target and the prior-pace reference (and earned). */
  max: number;
  earnedPct: number;
  targetPct: number;
  /** Null unless a different prior-pace reference was given. */
  priorPct: number | null;
}

const clampPct = (v: number) => Math.min(100, Math.max(0, v));

export function bulletScale(earned: number, target: number, prior: number | null): BulletScale {
  const e = Number.isFinite(earned) ? Math.max(0, earned) : 0;
  const t = Number.isFinite(target) ? Math.max(0, target) : 0;
  const p = prior !== null && Number.isFinite(prior) && prior > 0 && prior !== t ? prior : null;
  const max = Math.max(e, t, p ?? 0, 1);
  return {
    max,
    earnedPct: clampPct((e / max) * 100),
    targetPct: clampPct((t / max) * 100),
    priorPct: p === null ? null : clampPct((p / max) * 100),
  };
}
