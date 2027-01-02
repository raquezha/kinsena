import assert from "node:assert/strict";
import test from "node:test";
import {
  formatDateRange,
  formatReadableDate,
  formatShortDate,
  localTodayIso,
  monthRange,
  presetDateRange,
  weekRangeMonday,
} from "./dates.ts";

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

test("formatReadableDate and formatDateRange format single dates and cross-month/year ranges", () => {
  assert.equal(formatReadableDate("2027-01-01"), "January 1, 2027");
  assert.equal(formatReadableDate("2027-01-01", { short: true }), "Jan 1, 2027");
  assert.equal(formatReadableDate("not-a-date"), "not-a-date");

  assert.equal(formatDateRange("", ""), "All recorded dates");
  assert.equal(formatDateRange("2027-01-01", ""), "From January 1, 2027");
  assert.equal(formatDateRange("", "2027-01-31"), "Through January 31, 2027");
  assert.equal(formatDateRange("2027-01-01", "2027-01-01"), "January 1, 2027");
  assert.equal(formatDateRange("2027-01-01", "2027-01-15"), "January 1 to 15, 2027");
  assert.equal(formatDateRange("2027-01-01", "2027-02-15"), "January 1 to February 15, 2027");
  assert.equal(
    formatDateRange("2026-11-28", "2027-01-05", { short: true }),
    "Nov 28, 2026 to Jan 5, 2027",
  );
  assert.equal(
    formatDateRange("2026-12-01", "2026-12-31", { short: true }),
    "Dec 1 to 31, 2026",
  );
});

test("weekRangeMonday and monthRange respect Monday start and month/year/leap boundaries", () => {
  // Saturday Jan 2, 2027 -> Mon Dec 28, 2026 to Sun Jan 3, 2027
  assert.deepEqual(weekRangeMonday("2027-01-02"), {
    start: "2026-12-28",
    end: "2027-01-03",
  });
  // Sunday Jan 3, 2027 -> Mon Dec 28, 2026 to Sun Jan 3, 2027
  assert.deepEqual(weekRangeMonday("2027-01-03"), {
    start: "2026-12-28",
    end: "2027-01-03",
  });
  // Monday Jan 4, 2027 -> Mon Jan 4, 2027 to Sun Jan 10, 2027
  assert.deepEqual(weekRangeMonday("2027-01-04"), {
    start: "2027-01-04",
    end: "2027-01-10",
  });

  // Leap year Feb 2028
  assert.deepEqual(monthRange("2028-02-14"), {
    start: "2028-02-01",
    end: "2028-02-29",
  });
  // Non-leap year Feb 2027
  assert.deepEqual(monthRange("2027-02-14"), {
    start: "2027-02-01",
    end: "2027-02-28",
  });

  assert.deepEqual(presetDateRange("today", "2027-01-02"), {
    start: "2027-01-02",
    end: "2027-01-02",
  });
});
