import { test } from "node:test";
import assert from "node:assert/strict";
import { compareStable, serverUpdate } from "./updates.ts";

test("compare stable tags numerically and distinguish a newer installation", () => {
  assert.equal(compareStable("v0.10.0", "0.9.99"), 1);
  assert.equal(compareStable("v0.8.49", "0.8.49"), 0);
  assert.equal(compareStable("v1.0.0", "2.0.0"), -1);
  for (const tag of ["v0.9.0-beta", "01.1.2", "v1.1", "", "1.0.0/path"]) {
    assert.equal(compareStable(tag, "0.8.49"), null);
  }
});

test("release checks send no credentials and fail closed on missing release data", async t => {
  let status = 200;
  t.mock.method(globalThis, "fetch", async (url: string, options: RequestInit) => {
    assert.equal(options.credentials, "omit");
    assert.equal(options.referrerPolicy, "no-referrer");
    return url.startsWith("/") ? Response.json({version:"0.8.49"}) : Response.json({tag_name:"v0.8.50"}, {status});
  });
  assert.equal((await serverUpdate())?.order, 1);
  status = 503;
  await assert.rejects(serverUpdate());
});
