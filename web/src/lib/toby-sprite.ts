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
  sleep: { row: 0, frames: 7 },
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
