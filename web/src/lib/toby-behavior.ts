import { tobyCycleDurationMs, type TobyMood } from "./toby-sprite.ts";

/** How long Toby lies still before one brief idle beat (randomised so it feels alive, not scripted). */
export const TOBY_IDLE_MIN_MS = 20_000;
export const TOBY_IDLE_MAX_MS = 35_000;

export type TobyAnim = { mood: TobyMood; fps: number; cycles: number };

/** One-cycle idle beats, each roughly 2s long. */
export const TOBY_IDLE_ANIMS: readonly TobyAnim[] = [
  { mood: "look", fps: 3, cycles: 1 },
  { mood: "ears", fps: 4, cycles: 1 },
  { mood: "tilt", fps: 3, cycles: 1 },
];
export const TOBY_CLICK_ANIM: TobyAnim = { mood: "tap", fps: 5, cycles: 2 }; // ~2.4s
export const TOBY_DRAG_ANIM: TobyAnim = { mood: "hop", fps: 9, cycles: Infinity }; // only while held
export const TOBY_DROP_ANIM: TobyAnim = { mood: "wave", fps: 3.5, cycles: 1 }; // ~1.1s settle beat
export const TOBY_HOME_ANIM: TobyAnim = { mood: "tilt", fps: 5, cycles: 1 }; // ~1.2s

export type TobyPhase = "resting" | "idle" | "clicked" | "dragging" | "settling";
export type TobyState = { phase: TobyPhase; anim: TobyAnim | null; epoch: number };
export type TobyEvent =
  | { type: "idle"; anim: TobyAnim }
  | { type: "click" }
  | { type: "dragStart" }
  | { type: "drop" }
  | { type: "dockHome" }
  | { type: "done" };

export const TOBY_INITIAL: TobyState = { phase: "resting", anim: null, epoch: 0 };

/** Random wait before the next idle beat. `rand` is injectable for tests. */
export function tobyIdleDelayMs(rand: () => number = Math.random): number {
  const r = Math.min(0.999999, Math.max(0, rand()));
  return Math.round(TOBY_IDLE_MIN_MS + r * (TOBY_IDLE_MAX_MS - TOBY_IDLE_MIN_MS));
}

export function tobyPickIdle(rand: () => number = Math.random): TobyAnim {
  const r = Math.min(0.999999, Math.max(0, rand()));
  return TOBY_IDLE_ANIMS[Math.floor(r * TOBY_IDLE_ANIMS.length)];
}

/** Whether the phase is an active animation (anything but lying still). */
export function tobyIsActive(phase: TobyPhase): boolean {
  return phase !== "resting";
}

/** Pure transition function. `epoch` bumps on every new animation so stale completions are ignored. */
export function tobyReduce(s: TobyState, e: TobyEvent): TobyState {
  const next = (phase: TobyPhase, anim: TobyAnim | null): TobyState => ({ phase, anim, epoch: s.epoch + 1 });
  switch (e.type) {
    case "dragStart":
      return next("dragging", TOBY_DRAG_ANIM);
    case "drop":
      return s.phase === "dragging" ? next("settling", TOBY_DROP_ANIM) : s;
    case "click":
      return s.phase === "dragging" ? s : next("clicked", TOBY_CLICK_ANIM);
    case "dockHome":
      return s.phase === "dragging" ? s : next("settling", TOBY_HOME_ANIM);
    case "idle":
      return s.phase === "resting" ? next("idle", e.anim) : s;
    case "done":
      return s.phase === "resting" || s.phase === "dragging" ? s : next("resting", null);
  }
}

/** Longest an active beat should last, for sanity checks and fallbacks. */
export function tobyAnimMs(a: TobyAnim): number {
  return tobyCycleDurationMs(a.mood, a.fps, a.cycles);
}
