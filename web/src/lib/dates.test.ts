import assert from "node:assert/strict";
import test from "node:test";
import { formatShortDate, localTodayIso } from "./dates.ts";

test("localTodayIso uses local calendar date fields instead of UTC", () => {
  // Construct local date explicitly at 23:55 and 00:05 to verify no UTC shift.
  const lateNight = new Date(2027, 0, 31, 23, 55, 0);
  const earlyMorning = new Date(2027, 1, 1, 0, 5, 0);
  const leapDay = new Date(2028, 1, 29, 12, 0, 0);

  assert.equal(localTodayIso(lateNight), "2027-01-31");
  assert.equal(localTodayIso(earlyMorning), "2027-02-01");
  assert.equal(localTodayIso(leapDay), "2028-02-29");
});

test("formatShortDate formats calendar ISO strings without timezone rollback", () => {
  assert.equal(formatShortDate("2027-01-01"), "Jan 1");
  assert.equal(formatShortDate("2027-12-31"), "Dec 31");
  assert.equal(formatShortDate("2028-02-29"), "Feb 29");
  assert.equal(formatShortDate("invalid"), "invalid");
});
