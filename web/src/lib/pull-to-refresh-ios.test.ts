import assert from "node:assert/strict";
import { test } from "node:test";
import { isIOSDevice } from "../lib/ios-device.ts";

test("detects iPhone and iPad", () => {
  assert.equal(
    isIOSDevice({ userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148" }),
    true,
  );
  assert.equal(isIOSDevice({ userAgent: "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X)", platform: "iPad" }), true);
  assert.equal(isIOSDevice({ userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", platform: "MacIntel", maxTouchPoints: 5 }), true);
});

test("does not treat Android, desktop Mac, or desktop Chrome as iOS", () => {
  assert.equal(isIOSDevice({ userAgent: "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 Chrome/140 Mobile Safari/537.36", platform: "Linux armv8l", maxTouchPoints: 5 }), false);
  assert.equal(isIOSDevice({ userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", platform: "MacIntel", maxTouchPoints: 0 }), false);
  assert.equal(isIOSDevice({ userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)", platform: "Win32", maxTouchPoints: 0 }), false);
});
