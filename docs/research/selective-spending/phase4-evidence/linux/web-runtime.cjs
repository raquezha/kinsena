// Authenticated Playwright runtime verification for Phase 4 (mobile, tablet, desktop + 2-user isolation).
const assert = require("node:assert/strict");
const { mkdir, readFile, writeFile } = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "/home/raquezha/RQZ/personal/kinsena/node_modules/playwright/index.js");

async function main() {
  const [connection, output] = process.argv.slice(2);
  const fixture = JSON.parse(await readFile(connection, "utf8"));
  assert.match(fixture.base, /^http:\/\/127\.0\.0\.1:\d+$/);
  await mkdir(output, { recursive: true });

  const browser = await chromium.launch();
  const httpTrace = [];
  const results = [];
  const url = (suffix) => `${fixture.base}${suffix}`;
  const png = (page, name) =>
    page.screenshot({ path: path.join(output, `${name}.png`), animations: "disabled" });

  let token;
  async function api(method, endpoint, data) {
    const response = await fetch(url(`/api/v1${endpoint}`), {
      method,
      headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
      body: data === undefined ? undefined : JSON.stringify(data),
    });
    const text = await response.text();
    assert.ok(response.ok, `${method} ${endpoint}: ${response.status} ${text}`);
    return text ? JSON.parse(text) : null;
  }

  async function signInPage(page, username, password) {
    await page.goto(url("/login"));
    await page.locator('[autocomplete="username"]').fill(username);
    await page.locator('[autocomplete="current-password"]').fill(password);
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.waitForURL((actual) => actual.origin === fixture.base && actual.pathname.replace(/\/$/, "") === "");
  }

  try {
    token = (await api("POST", "/auth/login", { username: fixture.username, passphrase: fixture.password })).token;
    const beforeSnapshot = {
      reviewPhp: await api("GET", "/spending/review?currency=PHP"),
      reviewUsd: await api("GET", "/spending/review?currency=USD"),
      transactions: await api("GET", "/transactions"),
    };

    // 1. Mobile, Tablet, Desktop Review + History verification
    for (const [platform, width, height] of [
      ["mobile", 390, 844],
      ["tablet", 820, 1024],
      ["desktop", 1440, 1000],
    ]) {
      const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
      const page = await context.newPage();
      if (platform === "desktop") {
        page.on("response", async (res) => {
          const u = res.url();
          if (u.includes("/api/v1/spending/review") || u.includes("/api/v1/transactions")) {
            httpTrace.push({
              method: res.request().method(),
              url: u.replace(fixture.base, ""),
              status: res.status(),
            });
          }
        });
      }

      await signInPage(page, fixture.username, fixture.password);
      await page.goto(url("/spending"));
      await page.getByRole("button", { name: "Review", exact: true }).click();
      await page.getByText("Recorded expenses").first().waitFor();
      await page.getByText("Budget spending").first().waitFor();
      await page.getByText(/Meralco Dec|Electricity/i).first().waitFor();
      await png(page, `web-${platform}-review-light`);

      // Test currency switcher on desktop (PHP -> USD -> PHP)
      if (platform === "desktop") {
        await page.getByLabel("Review currency").selectOption("USD");
        await page.getByText("$50.00").first().waitFor();
        await png(page, "web-desktop-review-usd");
        await page.getByLabel("Review currency").selectOption("PHP");
        await page.getByText("Electricity").first().waitFor();

        // Category filter -> Electricity (shows 3+ measured months & trend)
        await page.getByRole("button", { name: "Electricity", exact: true }).first().click();
        await page.getByText(/multi-month|Recorded usage/i).first().waitFor();
        await png(page, "web-desktop-review-electricity");

        // Open category drill-down ResponsiveSheet
        await page.getByRole("button", { name: /Electricity/i }).last().click();
        await page.getByText("Meralco Dec").first().waitFor();
        await png(page, "web-desktop-review-sheet");
        await page.keyboard.press("Escape");

        // Dark mode check
        await page.evaluate(() => document.documentElement.classList.add("dark"));
        await png(page, "web-desktop-review-dark");
        await page.evaluate(() => document.documentElement.classList.remove("dark"));

        // History page labels (Insights tab)
        await page.goto(url("/history"));
        await page.getByRole("button", { name: "Insights", exact: true }).click();
        await page.waitForTimeout(1000);
        await png(page, "web-desktop-history-labels");
      }

      await context.close();
    }

    // 2. Two-user session isolation on Web
    const isoCtx = await browser.newContext({ viewport: { width: 1280, height: 900 }, reducedMotion: "reduce" });
    const isoPage = await isoCtx.newPage();
    await signInPage(isoPage, fixture.username, fixture.password);
    await isoPage.goto(url("/spending"));
    await isoPage.getByRole("button", { name: "Review", exact: true }).click();
    await isoPage.getByText("Electricity").first().waitFor();

    // Sign out via Settings / logout button and sign in as User B
    await isoPage.goto(url("/settings"));
    await isoPage.getByRole("button", { name: /Log out|Sign out/i }).click();
    await isoPage.waitForURL((actual) => actual.pathname.startsWith("/login"));
    await signInPage(isoPage, fixture.usernameB, fixture.passwordB);
    await isoPage.goto(url("/spending"));
    await isoPage.getByText("UserB Secret").first().waitFor();
    await isoPage.getByRole("button", { name: "Review", exact: true }).click();
    await isoPage.getByText("UserB Secret").first().waitFor();
    assert.equal(await isoPage.getByText("Meralco Dec").count(), 0);
    assert.equal(await isoPage.getByText("Old Utility").count(), 0);
    await png(isoPage, "web-desktop-userb-isolation");
    await isoCtx.close();

    results.push({
      action: "Web mobile/tablet/desktop Review + History + Two-user isolation",
      beforeReviewPhpCount: beforeSnapshot.reviewPhp.recordCount,
      beforeReviewUsdCount: beforeSnapshot.reviewUsd.recordCount,
      hasMixedCurrencies: beforeSnapshot.reviewPhp.hasMixedCurrencies,
      multiMonthExcludedCount: beforeSnapshot.reviewPhp.multiMonthExcludedCount,
      isolatedUserBVerified: true,
    });

    await writeFile(path.join(output, "web-http-trace.json"), JSON.stringify(httpTrace, null, 2) + "\n");
    await writeFile(path.join(output, "web-results.json"), JSON.stringify(results, null, 2) + "\n");
  } finally {
    await browser.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
