import assert from "node:assert/strict";
import { test } from "node:test";
import { parseTobyPref, readTobyPref, TOBY_PREF_KEY } from "./toby-pref.ts";

const store = (value: string | null) => ({
  getItem: (k: string) => (k === TOBY_PREF_KEY ? value : "unrelated"),
});

test("Toby is off by default", () => {
  assert.equal(parseTobyPref(null), false);
  assert.equal(parseTobyPref(undefined), false);
  assert.equal(parseTobyPref(""), false);
  assert.equal(readTobyPref(store(null)), false);
  assert.equal(readTobyPref(null), false);
});

test("only an explicit opt-in turns Toby on", () => {
  assert.equal(readTobyPref(store("1")), true);
  assert.equal(readTobyPref(store("true")), true);
  assert.equal(readTobyPref(store("0")), false);
  assert.equal(readTobyPref(store("false")), false);
  assert.equal(readTobyPref(store("yes")), false);
});

test("a throwing storage (private mode, blocked cookies) falls back to off", () => {
  const broken = {
    getItem: () => {
      throw new Error("denied");
    },
  };
  assert.equal(readTobyPref(broken), false);
});

test("with no window the preference reads off", () => {
  assert.equal(readTobyPref(), false);
});
