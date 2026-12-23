import assert from "node:assert/strict";
import { test } from "node:test";
import {
  TOBY_CLICK_ANIM,
  TOBY_DROP_ANIM,
  TOBY_IDLE_ANIMS,
  TOBY_IDLE_MAX_MS,
  TOBY_IDLE_MIN_MS,
  TOBY_INITIAL,
  tobyAnimMs,
  tobyIdleDelayMs,
  tobyIsActive,
  tobyPickIdle,
  tobyReduce,
  type TobyEvent,
  type TobyState,
} from "./toby-behavior.ts";
import { TOBY_MOODS, TOBY_REST, tobyCycleDurationMs, tobyFrameAt, tobyTotalSteps } from "./toby-sprite.ts";

const run = (events: TobyEvent[], from: TobyState = TOBY_INITIAL) => events.reduce(tobyReduce, from);

test("Toby starts resting, lying still on the curled-up sleep frame", () => {
  assert.equal(TOBY_INITIAL.phase, "resting");
  assert.equal(TOBY_INITIAL.anim, null);
  assert.equal(tobyIsActive("resting"), false);
  assert.equal(TOBY_REST.mood, "sleep");
  assert.equal(TOBY_REST.frame, 0);
  // the sleep loop never includes the sitting frame
  assert.equal(TOBY_MOODS.sleep.frames, 6);
});

test("idle delay is 20-35s and randomised", () => {
  assert.equal(tobyIdleDelayMs(() => 0), TOBY_IDLE_MIN_MS);
  assert.ok(tobyIdleDelayMs(() => 1) <= TOBY_IDLE_MAX_MS);
  assert.ok(tobyIdleDelayMs(() => 0.5) > TOBY_IDLE_MIN_MS);
  for (let i = 0; i < 200; i++) {
    const d = tobyIdleDelayMs();
    assert.ok(d >= 20_000 && d <= 35_000, String(d));
  }
});

test("idle beats are one finite cycle of about 1.5-2.5s", () => {
  for (const a of TOBY_IDLE_ANIMS) {
    assert.equal(a.cycles, 1);
    const ms = tobyAnimMs(a);
    assert.ok(ms >= 1500 && ms <= 2500, `${a.mood} ${ms}ms`);
  }
  assert.ok(TOBY_IDLE_ANIMS.includes(tobyPickIdle(() => 0.99)));
});

test("click and drop beats are finite with the requested durations", () => {
  const click = tobyAnimMs(TOBY_CLICK_ANIM);
  assert.ok(click >= 2000 && click <= 3000, String(click));
  const drop = tobyAnimMs(TOBY_DROP_ANIM);
  assert.ok(drop >= 1000 && drop <= 1500, String(drop));
});

test("finite animations hold their rest frame instead of wrapping", () => {
  const { frames } = TOBY_MOODS.look;
  assert.equal(tobyTotalSteps("look", 1), frames);
  assert.equal(tobyFrameAt("look", frames - 1, { cycles: 1 }), frames - 1);
  assert.equal(tobyFrameAt("look", frames, { cycles: 1 }), frames - 1);
  assert.equal(tobyFrameAt("look", frames + 3, { cycles: 1, restFrame: 0 }), 0);
  assert.equal(tobyFrameAt("look", frames + 3), 3); // endless still wraps
  assert.equal(tobyTotalSteps("look", Infinity), Infinity);
  assert.equal(tobyCycleDurationMs("look", 3, Infinity), Infinity);
  assert.equal(tobyCycleDurationMs("look", 3, 1), 2000);
});

test("idle plays one beat, then settles back to resting on done", () => {
  const anim = TOBY_IDLE_ANIMS[0];
  const idle = run([{ type: "idle", anim }]);
  assert.equal(idle.phase, "idle");
  assert.equal(idle.anim, anim);
  assert.equal(run([{ type: "idle", anim }, { type: "done" }]).phase, "resting");
  // idle only starts from resting
  const clicked = run([{ type: "click" }]);
  assert.equal(tobyReduce(clicked, { type: "idle", anim }).phase, "clicked");
});

test("click wakes Toby, then he settles; a new click restarts the beat", () => {
  const s1 = run([{ type: "click" }]);
  assert.equal(s1.phase, "clicked");
  assert.equal(s1.anim, TOBY_CLICK_ANIM);
  const s2 = tobyReduce(s1, { type: "click" });
  assert.equal(s2.phase, "clicked");
  assert.ok(s2.epoch > s1.epoch);
  assert.equal(tobyReduce(s2, { type: "done" }).phase, "resting");
});

test("drag animates until dropped, then a short settle, then rest", () => {
  const d = run([{ type: "dragStart" }]);
  assert.equal(d.phase, "dragging");
  assert.equal(d.anim?.cycles, Infinity);
  // clicks, idle and done cannot interrupt a drag in progress
  assert.equal(tobyReduce(d, { type: "click" }), d);
  assert.equal(tobyReduce(d, { type: "done" }), d);
  assert.equal(tobyReduce(d, { type: "dockHome" }), d);
  const settling = tobyReduce(d, { type: "drop" });
  assert.equal(settling.phase, "settling");
  assert.equal(settling.anim, TOBY_DROP_ANIM);
  assert.equal(tobyReduce(settling, { type: "done" }).phase, "resting");
});

test("dragging out of any phase works, and done when already resting is a no-op", () => {
  assert.equal(run([{ type: "click" }, { type: "dragStart" }]).phase, "dragging");
  assert.equal(run([{ type: "dockHome" }, { type: "dragStart" }]).phase, "dragging");
  assert.equal(tobyReduce(TOBY_INITIAL, { type: "done" }), TOBY_INITIAL);
  assert.equal(tobyReduce(TOBY_INITIAL, { type: "drop" }), TOBY_INITIAL);
});

test("every non-drag animation is finite", () => {
  for (const e of [{ type: "click" }, { type: "dockHome" }] as TobyEvent[]) {
    assert.ok(Number.isFinite(tobyAnimMs(tobyReduce(TOBY_INITIAL, e).anim!)));
  }
});
