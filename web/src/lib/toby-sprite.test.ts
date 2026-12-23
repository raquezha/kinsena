import assert from "node:assert/strict";
import { test } from "node:test";
import {
  TOBY_COLS,
  TOBY_MOODS,
  TOBY_ROWS,
  tobyBackgroundPosition,
  tobyFrameIndex,
  tobyWidth,
  type TobyMood,
} from "./toby-sprite.ts";

const EXPECTED: Record<TobyMood, [number, number]> = {
  sleep: [0, 6], // frame 6 (sitting) is excluded from the lying-down loop
  "walk-right": [1, 8],
  "walk-left": [2, 8],
  wave: [3, 4],
  hop: [4, 5],
  ears: [5, 8],
  look: [6, 6],
  tap: [7, 6],
  tilt: [8, 6],
  "peek-right": [9, 8],
  "peek-left": [10, 8],
};

test("every mood maps to its row and verified non-empty frame count", () => {
  for (const [mood, [row, frames]] of Object.entries(EXPECTED)) {
    assert.deepEqual(TOBY_MOODS[mood as TobyMood], { row, frames });
  }
});

test("frame index always stays inside the mood's non-empty frames", () => {
  for (const mood of Object.keys(TOBY_MOODS) as TobyMood[]) {
    const { frames } = TOBY_MOODS[mood];
    for (let tick = -20; tick < 200; tick++) {
      const i = tobyFrameIndex(mood, tick);
      assert.ok(Number.isInteger(i) && i >= 0 && i < frames, `${mood} tick ${tick} -> ${i}`);
      assert.ok(i < TOBY_COLS);
    }
    assert.equal(tobyFrameIndex(mood, frames), 0);
    assert.equal(tobyFrameIndex(mood, Number.NaN), 0);
  }
});

test("background positions land exactly on grid cells", () => {
  for (const mood of Object.keys(TOBY_MOODS) as TobyMood[]) {
    const { row, frames } = TOBY_MOODS[mood];
    for (let tick = 0; tick < frames; tick++) {
      const [x, y] = tobyBackgroundPosition(mood, tick).split(" ").map((v) => parseFloat(v));
      assert.ok(Math.abs((x / 100) * (TOBY_COLS - 1) - tick) < 1e-3);
      assert.ok(Math.abs((y / 100) * (TOBY_ROWS - 1) - row) < 1e-3);
    }
  }
});

test("width keeps the frame aspect ratio", () => {
  assert.equal(tobyWidth(208), 192);
  assert.equal(tobyWidth(104), 96);
});
