import assert from "node:assert/strict";
import { test } from "node:test";
import { buildLineGeometry, bulletScale } from "./chart-geometry.ts";

const finite = (n: number) => Number.isFinite(n);

test("line points sit in the middle of equal columns", () => {
  const { points } = buildLineGeometry([10, 20, 30, 40], 400, 160);
  assert.deepEqual(points.map((p) => p.x), [50, 150, 250, 350]);
});

test("higher values sit higher and stay inside the box", () => {
  const { points } = buildLineGeometry([10, 40, 25], 300, 160);
  assert.ok(points[1].y < points[2].y && points[2].y < points[0].y);
  for (const p of points) assert.ok(p.y >= 0 && p.y <= 160);
});

test("one payday is a single centred dot", () => {
  const { points } = buildLineGeometry([500], 320, 160);
  assert.equal(points.length, 1);
  assert.equal(points[0].x, 160);
  assert.ok(finite(points[0].y));
});

test("equal values make a flat centred line", () => {
  const { points, yOf } = buildLineGeometry([7, 7, 7], 300, 160, 14, 10);
  assert.equal(new Set(points.map((p) => p.y)).size, 1);
  assert.equal(points[0].y, 82);
  assert.equal(yOf(7), 82);
});

test("average line uses the same scale as the points", () => {
  const { points, yOf } = buildLineGeometry([10, 30], 200, 100);
  assert.equal(yOf(10), points[0].y);
  assert.equal(yOf(30), points[1].y);
  assert.ok(yOf(20) > points[1].y && yOf(20) < points[0].y);
});

test("bad input never produces NaN", () => {
  const g = buildLineGeometry([Number.NaN, 5], 0, 0);
  for (const p of g.points) assert.ok(finite(p.x) && finite(p.y));
  assert.equal(buildLineGeometry([], 100, 100).points.length, 0);
});

test("bullet track fits the larger of target and prior pace", () => {
  const s = bulletScale(2000, 4000, 5000);
  assert.equal(s.max, 5000);
  assert.equal(s.earnedPct, 40);
  assert.equal(s.targetPct, 80);
  assert.equal(s.priorPct, 100);
});

test("bullet with nothing earned has an empty fill and a target tick", () => {
  const s = bulletScale(0, 3000, null);
  assert.equal(s.earnedPct, 0);
  assert.equal(s.targetPct, 100);
  assert.equal(s.priorPct, null);
});

test("bullet ignores a prior pace equal to the target and survives zeros", () => {
  assert.equal(bulletScale(10, 100, 100).priorPct, null);
  const z = bulletScale(0, 0, null);
  assert.ok(finite(z.earnedPct) && finite(z.targetPct));
});
