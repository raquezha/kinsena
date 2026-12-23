/** Toby sprite sheet: 8 columns x 11 rows, each frame 192x208 in the source art. */
export const TOBY_COLS = 8;
export const TOBY_ROWS = 11;
export const TOBY_FRAME_W = 192;
export const TOBY_FRAME_H = 208;

export type TobyMood =
  | "sleep"
  | "walk-right"
  | "walk-left"
  | "wave"
  | "hop"
  | "ears"
  | "look"
  | "tap"
  | "tilt"
  | "peek-right"
  | "peek-left";

/** Sheet row and number of non-empty frames in it (verified against the alpha channel). */
export const TOBY_MOODS: Record<TobyMood, { row: number; frames: number }> = {
  // Frames 0-5 are the curled-up, lying-down loop; frame 6 is a sitting pose, so it is not part of the loop.
  sleep: { row: 0, frames: 6 },
  "walk-right": { row: 1, frames: 8 },
  "walk-left": { row: 2, frames: 8 },
  wave: { row: 3, frames: 4 },
  hop: { row: 4, frames: 5 },
  ears: { row: 5, frames: 8 },
  look: { row: 6, frames: 6 },
  tap: { row: 7, frames: 6 },
  tilt: { row: 8, frames: 6 },
  "peek-right": { row: 9, frames: 8 },
  "peek-left": { row: 10, frames: 8 },
};

/** Frame index within a mood, wrapped into [0, frames) so a blank cell is never shown. */
export function tobyFrameIndex(mood: TobyMood, tick: number): number {
  const { frames } = TOBY_MOODS[mood];
  if (!Number.isFinite(tick)) return 0;
  const i = Math.floor(tick) % frames;
  return i < 0 ? i + frames : i;
}

/**
 * CSS background-position percentages for a cell. With background-size N00%, the offset for
 * index i of n cells is i / (n - 1) * 100%.
 */
export function tobyBackgroundPosition(mood: TobyMood, tick: number): string {
  const { row } = TOBY_MOODS[mood];
  const col = tobyFrameIndex(mood, tick);
  const x = (col / (TOBY_COLS - 1)) * 100;
  const y = (row / (TOBY_ROWS - 1)) * 100;
  return `${x.toFixed(4)}% ${y.toFixed(4)}%`;
}

/** Width for a given height, keeping the 192:208 frame aspect ratio. */
export function tobyWidth(height: number): number {
  return Math.round((height * TOBY_FRAME_W) / TOBY_FRAME_H);
}

/** Frame shown for a lying-down resting Toby: the curled-up first frame of the sleep row. */
export const TOBY_REST = { mood: "sleep" as TobyMood, frame: 0 };

/** Total animation steps for a number of cycles (Infinity stays Infinity). */
export function tobyTotalSteps(mood: TobyMood, cycles: number): number {
  if (!(cycles > 0)) return 0;
  return cycles * TOBY_MOODS[mood].frames;
}

/** Wall-clock length of a finite animation in ms (Infinity for endless ones). */
export function tobyCycleDurationMs(mood: TobyMood, fps: number, cycles: number): number {
  const total = tobyTotalSteps(mood, cycles);
  if (!Number.isFinite(total)) return Infinity;
  return Math.round((total / Math.max(1, fps)) * 1000);
}

/**
 * Frame for a step of a (possibly finite) animation. Once the steps run out the animation holds
 * `restFrame` (default: its last frame), so a finished cycle never wraps back around.
 */
export function tobyFrameAt(
  mood: TobyMood,
  step: number,
  opts: { cycles?: number; restFrame?: number } = {},
): number {
  const { frames } = TOBY_MOODS[mood];
  const total = tobyTotalSteps(mood, opts.cycles ?? Infinity);
  if (step >= total) {
    const rest = opts.restFrame ?? frames - 1;
    return tobyFrameIndex(mood, rest);
  }
  return tobyFrameIndex(mood, step);
}
