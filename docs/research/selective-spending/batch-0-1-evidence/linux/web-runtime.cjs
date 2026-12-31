// Authenticated Playwright runtime verification for Batch 0 & 1 (mobile, tablet, desktop).
const assert = require("node:assert/strict");
const { mkdir, readFile, writeFile } = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "/home/raquezha/RQZ/personal/kinsena/node_modules/playwright/index.js");

async function main() {
  const [phase, baseUrl, username, password, output] = process.argv.slice(2);
  assert.ok(phase === "phase1" || phase === "phase2", `Invalid phase: ${phase}`);
  assert.match(baseUrl, /^http:\/\/127\.0\.0\.1:\d+$/);
  await mkdir(output, { recursive: true });

  const browser = await chromium.launch();
  const httpTrace = [];
  const results = [];
  const url = (suffix) => `${baseUrl}${suffix}`;
  const png = (page, name) =>
    page.screenshot({ path: path.join(output, `${name}.png`), animations: "disabled" });

  async function signInPage(page) {
    await page.goto(url("/login"));
    await page.locator('[autocomplete="username"]').fill(username);
    await page.locator('[autocomplete="current-password"]').fill(password);
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.waitForURL((actual) => actual.origin === baseUrl && actual.pathname.replace(/\/$/, "") === "");
  }

  function attachTrace(page, label) {
    page.on("response", (res) => {
      const u = res.url();
      if (u.includes("/api/v1/spending") || u.includes("/api/v1/transactions") || u.includes("/api/v1/paydays")) {
        httpTrace.push({
          label,
          method: res.request().method(),
          url: u.replace(baseUrl, ""),
          status: res.status(),
        });
      }
    });
  }

  try {
    if (phase === "phase1") {
      // Capture legacy budget before confirmation on mobile, tablet, and desktop
      for (const [platform, width, height] of [
        ["mobile", 390, 844],
        ["tablet", 820, 1024],
        ["desktop", 1440, 1000],
      ]) {
        const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
        const page = await context.newPage();
        attachTrace(page, `phase1-${platform}`);
        await signInPage(page);
        await page.goto(url("/spending"));
        await page.getByText("Unavailable").first().waitFor();
        await page.getByText(/Recorded separately:/i).first().waitFor();
        await page.getByRole("button", { name: "Confirm currency", exact: true }).waitFor();
        await png(page, `web-${platform}-legacy-before-confirm`);

        // Also check Payday page works before legacy budget confirmation
        if (platform === "desktop") {
          await page.goto(url("/"));
          await page.getByText(/Internet Bill|Payday/i).first().waitFor();
          results.push({ check: "payday-visible-before-budget-confirm", ok: true });
        }

        // Confirm currency on desktop in Phase 1
        if (platform === "desktop") {
          await page.goto(url("/spending"));
          await page.getByLabel("Confirm budget currency").selectOption("PHP");
          await png(page, "web-desktop-confirm-interaction");
          await page.getByRole("button", { name: "Confirm currency", exact: true }).click();
          await page.getByText(/spent of/i).first().waitFor();
          await page.getByText(/1 entry in another currency excluded from this budget total\./i).first().waitFor();
          await png(page, "web-desktop-confirmed-budget");
          results.push({ check: "desktop-confirm-currency-php", ok: true });
        }
        await context.close();
      }
    } else {
      // Phase 2: after backend restart, verify confirmation persisted + mixed-currency + sheets
      for (const [platform, width, height] of [
        ["mobile", 390, 844],
        ["tablet", 820, 1024],
        ["desktop", 1440, 1000],
      ]) {
        const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
        const page = await context.newPage();
        attachTrace(page, `phase2-${platform}`);
        await signInPage(page);
        await page.goto(url("/spending"));

        // Confirmed budget persists after restart
        await page.getByText(/spent of/i).first().waitFor();
        await page.getByText(/entries in another currency excluded from this budget total\.|entry in another currency excluded from this budget total\./i).first().waitFor();
        // Verify mixed-currency Spending entries ($ and ₱) are rendered
        await page.getByText("Legacy Groceries").first().waitFor();
        await page.getByText("Legacy Cloud").first().waitFor();
        await png(page, `web-${platform}-confirmed-mixed-entries`);

        // Open Recap sheet/dialog to verify mobile bottom sheet, tablet dialog, desktop sheet
        await page.getByRole("button", { name: "Recap", exact: true }).click();
        await page.getByText(/Legacy Mixed Budget recap|Spending recap/i).first().waitFor();
        await png(page, `web-${platform}-recap-sheet`);
        await page.keyboard.press("Escape");

        // Open Add expense sheet on mobile/tablet/desktop to verify responsive form sheet
        await page.getByRole("button", { name: "Add expense", exact: true }).first().click();
        await page.getByText("Add expense").first().waitFor();
        await png(page, `web-${platform}-add-expense-sheet`);
        await page.keyboard.press("Escape");

        results.push({ check: `phase2-${platform}-persisted-and-sheets`, ok: true });
        await context.close();
      }
    }

    await writeFile(path.join(output, `web-${phase}-results.json`), JSON.stringify({ results, httpTrace }, null, 2));
  } finally {
    await browser.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
