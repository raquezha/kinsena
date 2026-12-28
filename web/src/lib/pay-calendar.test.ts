import assert from "node:assert/strict";
import test from "node:test";
import { buildYearSchedule } from "./pay-calendar.ts";
import type { PayRule } from "./types.ts";

const RULE: PayRule = {
  daysOfMonth: [15, 30],
  shiftOnNonWorking: true,
  shift: "PREVIOUS",
  shortMonthPolicy: "LAST_DAY",
  weekendDays: [0, 6],
  includeNationalHolidays: true,
  includeLocalHolidays: true,
};

test("buildYearSchedule matches historical shifted Friday rows stored under payDate", () => {
  const byDate = new Map([
    ["2026-02-13", { id: 25, payDate: "2026-02-13", isClosed: true }],
    ["2026-02-27", { id: 24, payDate: "2026-02-27", isClosed: true }],
    ["2026-05-29", { id: 18, payDate: "2026-05-29", isClosed: true }],
    ["2026-08-14", { id: 12, payDate: "2026-08-14", isClosed: true }],
  ]);

  const slots = buildYearSchedule(2026, RULE, [], byDate);
  const feb15 = slots.find((s) => s.scheduledDate === "2026-02-15");
  const feb28 = slots.find((s) => s.scheduledDate === "2026-02-28");
  const may30 = slots.find((s) => s.scheduledDate === "2026-05-30");
  const aug15 = slots.find((s) => s.scheduledDate === "2026-08-15");

  assert.equal(feb15?.paydayId, 25);
  assert.equal(feb15?.locked, true);
  assert.equal(feb15?.shifted, true);
  assert.equal(feb28?.paydayId, 24);
  assert.equal(may30?.paydayId, 18);
  assert.equal(aug15?.paydayId, 12);
});

test("buildYearSchedule matches off-by-one month-end rows without false weekend reason", () => {
  const byDate = new Map([
    ["2026-03-31", { id: 22, payDate: "2026-03-31", isClosed: true }],
    ["2026-07-31", { id: 13, payDate: "2026-07-31", isClosed: true }],
    ["2026-08-31", { id: 11, payDate: "2026-08-31", isClosed: true }],
  ]);

  const slots = buildYearSchedule(2026, RULE, [], byDate);
  const mar30 = slots.find((s) => s.scheduledDate === "2026-03-30");
  const jul30 = slots.find((s) => s.scheduledDate === "2026-07-30");
  const aug30 = slots.find((s) => s.scheduledDate === "2026-08-30");

  assert.equal(mar30?.paydayId, 22);
  assert.equal(mar30?.reason?.includes("weekend"), false);
  assert.equal(jul30?.paydayId, 13);
  assert.equal(jul30?.reason?.includes("weekend"), false);
  assert.equal(aug30?.paydayId, 11);
  assert.equal(aug30?.reason, "Scheduled Sun Aug 30");
});

test("buildYearSchedule includes off-cycle bonus paydays in chronological order", () => {
  const byDate = new Map([
    ["2026-06-04", { id: 17, payDate: "2026-06-04", isClosed: true }],
    ["2026-06-15", { id: 16, payDate: "2026-06-15", isClosed: true }],
    ["2026-06-30", { id: 15, payDate: "2026-06-30", isClosed: true }],
  ]);

  const slots = buildYearSchedule(2026, RULE, [], byDate);
  const june = slots.filter((s) => s.month === 6);

  assert.equal(slots.length, 25);
  assert.deepEqual(
    june.map((s) => s.paydayId),
    [17, 16, 15],
  );
  assert.equal(june[0]?.extra, true);
  assert.equal(june[0]?.locked, true);
});
