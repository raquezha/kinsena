// Usage: PLAYWRIGHT_MODULE=/absolute/path/to/playwright node web-runtime.cjs CONNECTION_JSON OUTPUT
const assert = require("node:assert/strict");
const { mkdir, readFile, writeFile } = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");

async function main() {
  const [connection, output] = process.argv.slice(2);
  const compareOnly = process.argv.includes("--compare-only");
  const checkDisabled = process.argv.includes("--verify-disabled");
  const fixture = JSON.parse(await readFile(connection));
  assert.match(fixture.base, /^http:\/\/127\.0\.0\.1:\d+$/);
  await mkdir(output, { recursive: true });
  const browser = await chromium.launch();
  const results = [];
  const date = new Date();
  const today = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
  const paydayId = fixture.ids.lifecycle;
  const url = (suffix) => `${fixture.base}${suffix}`;
  const money = (value) => `${value < 0 ? "-" : ""}₱${(Math.abs(value) / 100).toLocaleString("en-US", { minimumFractionDigits: 2 })}`;
  let token;
  async function api(method, endpoint, data) {
    const response = await fetch(url(`/api/v1${endpoint}`), {
      method, headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
      body: data === undefined ? undefined : JSON.stringify(data),
    });
    const text = await response.text();
    assert.ok(response.ok, `${method} ${endpoint}: ${response.status} ${text}`);
    return text ? JSON.parse(text) : null;
  }
  const state = async () => ({
    payday: await api("GET", `/paydays/${paydayId}`),
    history: await api("GET", "/history/summary"),
    budgets: await api("GET", "/spending/budgets"),
    transactions: await api("GET", "/transactions"),
  });
  const png = (page, name) => page.screenshot({ path: path.join(output, `${name}.png`), animations: "disabled" });

  try {
    token = (await api("POST", "/auth/login", { username: fixture.username, passphrase: fixture.password })).token;
    if (compareOnly) {
      const auth = async (page, username, password, landing) => {
        await page.goto(url("/login"));
        await page.locator('[autocomplete="username"]').fill(username);
        await page.locator('[autocomplete="current-password"]').fill(password);
        await page.getByRole("button", { name: "Sign in", exact: true }).click();
        await page.waitForURL((actual) =>
          actual.origin === fixture.base && actual.pathname.replace(/\/$/, "") === landing.replace(/\/$/, ""));
      };
      for (const [platform, width, height] of [
        ["mobile", 390, 844], ["tablet", 820, 1024], ["desktop", 1440, 1000],
      ]) {
        const page = await browser.newPage({ viewport: { width, height }, reducedMotion: "reduce" });
        await auth(page, fixture.username, fixture.password, "/");
        await page.goto(url("/spending"));
        const apiBudget = (await api("GET", "/spending/budgets")).find((b) => b.id === fixture.ids.budget);
        const remaining = money(apiBudget.amount - apiBudget.netSpent);
        await page.getByText(remaining, { exact: true }).first().waitFor();
        await page.getByText(/Fixture card/).first().waitFor();
        await png(page, `web-${platform}-spending`);
        results.push({ platform, apiBudget, renderedRemaining: remaining });
        await page.close();
        const admin = await browser.newPage({ viewport: { width, height }, reducedMotion: "reduce" });
        await auth(admin, "admin", fixture.adminPassword, "/admin");
        await admin.getByText("phase1", { exact: true }).filter({ visible: true }).first().waitFor();
        await png(admin, `web-${platform}-admin`);
        await admin.close();
      }
      if (checkDisabled) {
        await api("PATCH", "/settings", { spendingEnabled: false });
        try {
          for (const [platform, width, height] of [
            ["mobile", 390, 844], ["tablet", 820, 1024], ["desktop", 1440, 1000],
          ]) {
            const page = await browser.newPage({ viewport: { width, height }, reducedMotion: "reduce" });
            await auth(page, fixture.username, fixture.password, "/");
            await page.getByRole("button", { name: "Fixture lifecycle", exact: true }).waitFor();
            assert.equal(await page.getByRole("link", { name: "Spending", exact: true }).count(), 0);
            await png(page, `web-${platform}-spending-disabled`);
            results.push({ platform, disabledNavigation: true });
            await page.close();
          }
        } finally {
          await api("PATCH", "/settings", { spendingEnabled: true });
        }
      }
      return;
    }

    const bill = await api("POST", `/paydays/${paydayId}/items`, { name: "Fixture electricity", fullAmount: "75" });
    const link = async (item) => api("POST", `/items/${bill.id}/pay`, {
      actualAmount: 8100, expectedRevision: item.revision, recordTransaction: true,
      txType: "EXPENSE", paymentMethod: "Fixture card", occurredOn: today, category: "Bills",
    });
    await link(bill);
    for (const [platform, width, height, choice] of [
      ["mobile", 390, 844, "Cancel"],
      ["tablet", 820, 1024, "Uncheck and remove expense"],
      ["desktop", 1440, 1000, "Uncheck only (keep expense)"],
    ]) {
      const ordinary = await api("POST", `/paydays/${paydayId}/items`, { name: `One tap ${platform}`, fullAmount: "25" });
      const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce",
        colorScheme: platform === "tablet" ? "dark" : "light" });
      const page = await context.newPage();
      await page.goto(url("/login"));
      await page.getByRole("button", { name: "Sign in", exact: true }).waitFor();
      await png(page, `web-${platform}-login`);
      await page.locator('[autocomplete="username"]').fill(fixture.username);
      await page.locator('[autocomplete="current-password"]').fill(fixture.password);
      await page.getByRole("button", { name: "Sign in", exact: true }).click();
      await page.waitForURL(url("/"));
      await page.getByRole("button", { name: "Fixture lifecycle", exact: true }).click();
      const ordinaryCheck = page.getByRole("button", { name: `Check off One tap ${platform}`, exact: true });
      await ordinaryCheck.waitFor();
      const ordinaryBefore = await state();
      const ordinaryResponse = page.waitForResponse((r) => r.url().endsWith(`/items/${ordinary.id}/done`) && r.request().method() === "PUT");
      await ordinaryCheck.click();
      assert.ok((await ordinaryResponse).ok());
      await page.getByRole("button", { name: `Unmark One tap ${platform}`, exact: true }).waitFor();
      assert.equal(await page.getByRole("dialog").count(), 0);
      const ordinaryAfter = await state();
      assert.equal(ordinaryAfter.payday.items.find((item) => item.id === ordinary.id).isDone, true);
      assert.equal(ordinaryAfter.transactions.length, ordinaryBefore.transactions.length);
      await png(page, `web-${platform}-one-tap`);
      results.push({ platform, choice: "One-tap check", before: ordinaryBefore, after: ordinaryAfter });
      const optional = await api("POST", `/paydays/${paydayId}/items`, { name: `Optional payment ${platform}`, fullAmount: "10" });
      await page.reload();
      await page.getByRole("button", { name: "Fixture lifecycle", exact: true }).click();
      await page.getByRole("button", { name: new RegExp(`Optional payment ${platform}`) }).first().click();
      const itemSheet = page.getByRole("dialog", { name: `Optional payment ${platform}` });
      await itemSheet.getByRole("button", { name: "Record payment", exact: true }).click();
      const paymentSheet = page.getByRole("dialog", { name: `Record payment for Optional payment ${platform}` });
      await paymentSheet.waitFor();
      const optionalBefore = await state();
      const paymentResponse = page.waitForResponse((r) => r.url().endsWith(`/items/${optional.id}/pay`) && r.request().method() === "POST");
      await paymentSheet.getByRole("button", { name: "Confirm payment", exact: true }).click();
      assert.ok((await paymentResponse).ok());
      await paymentSheet.waitFor({ state: "hidden" });
      const optionalAfter = await state();
      assert.ok(optionalAfter.payday.items.find((item) => item.id === optional.id).linkedTransactionId);
      results.push({ platform, choice: "Optional payment", before: optionalBefore, after: optionalAfter });
      const checked = page.getByRole("button", { name: "Unmark Fixture electricity", exact: true });
      await checked.waitFor();
      const before = await state();
      const itemBefore = before.payday.items.find((item) => item.id === bill.id);
      assert.equal(itemBefore.actualPaidAmount, 8100);
      assert.equal(itemBefore.paymentMethod, "Fixture card");
      await checked.click();
      const dialog = page.getByRole("dialog", { name: "Uncheck Fixture electricity?" });
      await dialog.waitFor();
      const rect = await dialog.boundingBox();
      if (platform === "mobile") {
        assert.ok(await dialog.getAttribute("data-vaul-drawer") !== null);
      } else if (platform === "tablet") {
        assert.ok(Math.abs(rect.x + rect.width / 2 - width / 2) < 4);
      } else {
        assert.ok(Math.abs(rect.x + rect.width - width + 12) < 4);
      }
      await png(page, `web-${platform}-linked-expense`);
      const response = choice === "Cancel" ? null : page.waitForResponse(
        (r) => r.url().endsWith(`/items/${bill.id}/undo-pay`) && r.request().method() === "POST");
      await dialog.getByRole("button", { name: choice, exact: true }).click();
      if (response) assert.ok((await response).ok());
      await dialog.waitFor({ state: "hidden" });
      const after = await state();
      const itemAfter = after.payday.items.find((item) => item.id === bill.id);
      const linked = after.transactions.find((entry) => entry.id === itemBefore.linkedTransactionId);
      assert.equal(itemAfter.isDone, choice === "Cancel");
      if (choice.startsWith("Uncheck and remove")) {
        assert.equal(linked, undefined);
      } else if (choice.startsWith("Uncheck only")) {
        assert.equal(linked.routeItemId, null);
        assert.equal(linked.paymentMethod, "Fixture card");
        assert.equal(itemAfter.hasKeptExpense, true);
      } else {
        assert.equal(linked.routeItemId, bill.id);
        assert.equal(after.history.checkedAllocationTotal, before.history.checkedAllocationTotal);
      }
      results.push({ platform, choice, before, after });
      if (choice.startsWith("Uncheck and remove")) await link(itemAfter);
      if (choice.startsWith("Uncheck only")) {
        await page.getByRole("button", { name: "Check off Fixture electricity", exact: true }).click();
        await checked.waitFor();
        assert.equal(await page.getByRole("dialog").count(), 0);
        const rechecked = await state();
        assert.equal(rechecked.transactions.length, after.transactions.length);
        assert.equal(rechecked.payday.items.find((item) => item.id === bill.id).linkedTransactionId ?? null, null);
        results.push({ platform, choice: "Recheck without duplicate", before: after, after: rechecked });
      }

      await page.goto(url("/history"));
      const total = money((await api("GET", "/history/summary")).receivedTotal);
      await page.getByText(total, { exact: true }).first().waitFor();
      await png(page, `web-${platform}-history`);
      const nav = page.getByRole("navigation", { name: "Navigation" });
      if (platform !== "desktop") {
        const beforeScroll = await nav.boundingBox();
        assert.ok(beforeScroll.y > height - 90);
        const title = page.getByRole("heading", { name: "History", exact: true });
        const header = await title.boundingBox();
        const scrolled = await page.evaluate(() => { window.scrollTo(0, 220); return window.scrollY; });
        if (scrolled > 0) {
          assert.ok(Math.abs((await nav.boundingBox()).y - beforeScroll.y) < 2);
          assert.ok((await title.boundingBox()).y < header.y);
        }
        results.push({ platform, floatingNavigation: true, nonStickyHeader: scrolled > 0 });
      }
      await page.getByRole("button", { name: "Insights", exact: true }).click();
      const monthCard = page.locator("section").filter({ has: page.getByText("Monthly totals", { exact: true }) }).last();
      await monthCard.waitFor();
      const selectedYear = page.getByRole("group", { name: "Filter insights by year" });
      const previous = String(date.getFullYear() - 1);
      const current = String(date.getFullYear());
      await selectedYear.getByRole("button", { name: previous, exact: true }).click();
      const prior = await api("GET", `/history/summary?year=${previous}`);
      for (const month of prior.monthlyTotals) {
        await monthCard.getByText(month.label, { exact: true }).waitFor();
      }
      await monthCard.getByText(/-₱200 free/).waitFor();
      await monthCard.getByText(/₱0 free/).waitFor();
      await monthCard.scrollIntoViewIfNeeded();
      await png(page, `web-${platform}-insights`);
      await selectedYear.getByRole("button", { name: current, exact: true }).click();
      assert.equal(await selectedYear.getByRole("button", { name: current, exact: true }).getAttribute("aria-pressed"), "true");
      results.push({ platform, selectedYear: previous, monthlyTotals: prior.monthlyTotals,
        yearSwitchedBack: current });

      await page.goto(url("/settings"));
      const choices = page.getByRole("group", { name: "Color palettes" }).getByRole("button");
      const palettes = [];
      for (const mode of ["light", "dark"]) {
        await page.getByRole("button", { name: mode === "light" ? "Light" : "Dark", exact: true }).click();
        await page.getByRole("button", { name: /^Color palette:/ }).click();
        await choices.first().waitFor();
        assert.equal(await choices.count(), 42);
        for (const choice of await choices.all()) {
          await choice.click();
          assert.equal(await choice.getAttribute("aria-pressed"), "true");
          palettes.push(await page.evaluate(() => ({
            id: document.documentElement.dataset.palette,
            accent: getComputedStyle(document.documentElement).getPropertyValue("--accent"),
            mode: document.documentElement.classList.contains("dark") ? "dark" : "light",
          })));
        }
        assert.equal(new Set(palettes.filter((p) => p.mode === mode).map((p) => p.id)).size, 42);
        await png(page, `web-${platform}-palette-${mode}`);
        await page.getByRole("dialog", { name: "Color palette" }).getByRole("button", { name: "Close", exact: true }).click();
      }
      results.push({ platform, palettes });
      await context.close();
    }
  } finally {
    await browser.close();
    await writeFile(path.join(output, "web-results.json"), JSON.stringify(results, null, 2) + "\n");
  }
}

main().catch((error) => { console.error(error); process.exitCode = 1; });
