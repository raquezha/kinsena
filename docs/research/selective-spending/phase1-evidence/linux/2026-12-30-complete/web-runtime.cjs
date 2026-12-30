// Usage: PLAYWRIGHT_MODULE=/path/to/playwright node web-runtime.cjs CONNECTION_JSON OUTPUT --platform mobile|tablet|desktop
const assert = require("node:assert/strict");
const { mkdir, readFile, writeFile } = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");

const VIEWPORTS = {
  mobile: [390, 844, "light"],
  tablet: [820, 1024, "dark"],
  desktop: [1440, 1000, "light"],
};

async function main() {
  const args = process.argv.slice(2);
  const [connection, output] = args;
  const platIdx = args.indexOf("--platform");
  const platform = platIdx >= 0 ? args[platIdx + 1] : "desktop";
  assert.ok(VIEWPORTS[platform], `Unknown platform: ${platform}`);
  const [width, height, initialScheme] = VIEWPORTS[platform];

  const fixture = JSON.parse(await readFile(connection, "utf8"));
  assert.match(fixture.base, /^http:\/\/127\.0\.0\.1:\d+$/);
  await mkdir(output, { recursive: true });
  const browser = await chromium.launch();
  const results = [];
  const date = new Date();
  const current = String(date.getFullYear());
  const previous = String(date.getFullYear() - 1);
  const paydayId = fixture.ids.lifecycle;
  const url = (suffix) => `${fixture.base}${suffix}`;
  const money = (value) =>
    `${value < 0 ? "-" : ""}₱${(Math.abs(value) / 100).toLocaleString("en-US", {
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    })}`;
  let token;

  async function api(method, endpoint, data) {
    const response = await fetch(url(`/api/v1${endpoint}`), {
      method,
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
      body: data === undefined ? undefined : JSON.stringify(data),
    });
    const text = await response.text();
    assert.ok(response.ok, `${method} ${endpoint}: ${response.status} ${text}`);
    return text ? JSON.parse(text) : null;
  }

  const state = async () => ({
    payday: await api("GET", `/paydays/${paydayId}`),
    history: await api("GET", "/history/summary"),
    defaults: await api("GET", "/defaults"),
    budgets: await api("GET", "/spending/budgets"),
    transactions: await api("GET", "/transactions"),
    settings: await api("GET", "/settings"),
  });

  const png = (page, name) =>
    page.screenshot({ path: path.join(output, `${name}.png`), animations: "disabled" });

  try {
    token = (
      await api("POST", "/auth/login", {
        username: fixture.username,
        passphrase: fixture.password,
      })
    ).token;

    const context = await browser.newContext({
      viewport: { width, height },
      reducedMotion: "reduce",
      colorScheme: initialScheme,
    });
    const page = await context.newPage();

    // 1. Login
    await page.goto(url("/login"));
    await page.getByRole("button", { name: "Sign in", exact: true }).waitFor();
    await png(page, `web-${platform}-login`);
    await page.locator('[autocomplete="username"]').fill(fixture.username);
    await page.locator('[autocomplete="current-password"]').fill(fixture.password);
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.waitForURL(url("/"));

    await page.getByRole("button", { name: "Fixture lifecycle", exact: true }).click();

    // 2. One-tap routing with Spending enabled
    const ordinaryBefore = await state();
    const ordinaryCheck = page.getByRole("button", {
      name: "Check off Fixture ordinary",
      exact: true,
    });
    await ordinaryCheck.waitFor();
    const ordinaryResp = page.waitForResponse(
      (r) =>
        r.url().endsWith(`/items/${fixture.ids.ordinaryItem}/done`) &&
        r.request().method() === "PUT"
    );
    await ordinaryCheck.click();
    assert.ok((await ordinaryResp).ok());
    await page
      .getByRole("button", { name: "Unmark Fixture ordinary", exact: true })
      .waitFor();
    assert.equal(await page.getByRole("dialog").count(), 0);
    const ordinaryAfter = await state();
    assert.equal(
      ordinaryAfter.payday.items.find((i) => i.id === fixture.ids.ordinaryItem).isDone,
      true
    );
    assert.equal(ordinaryAfter.transactions.length, ordinaryBefore.transactions.length);
    await png(page, `web-${platform}-one-tap`);
    results.push({ platform, step: "One-tap check (Spending on)", before: ordinaryBefore, after: ordinaryAfter });

    // 3. Optional payment recording with payment method
    const optItem = await api("POST", `/paydays/${paydayId}/items`, {
      name: `Optional payment ${platform}`,
      fullAmount: "43",
    });
    await page.reload();
    await page.getByRole("button", { name: "Fixture lifecycle", exact: true }).click();
    await page
      .getByRole("button", { name: new RegExp(`^Optional payment ${platform}`) })
      .first()
      .click();
    const itemSheet = page.getByRole("dialog", { name: `Optional payment ${platform}` });
    await itemSheet.getByRole("button", { name: "Record payment", exact: true }).click();
    const paySheet = page.getByRole("dialog", {
      name: `Record payment for Optional payment ${platform}`,
    });
    await paySheet.waitFor();
    const pmInput = paySheet.locator('input[placeholder*="Card"], input[placeholder*="Cash"]').first();
    if (await pmInput.count()) {
      await pmInput.fill("Fixture card");
    }
    const optBefore = await state();
    const payResp = page.waitForResponse(
      (r) => r.url().endsWith(`/items/${optItem.id}/pay`) && r.request().method() === "POST"
    );
    await paySheet.getByRole("button", { name: "Confirm payment", exact: true }).click();
    assert.ok((await payResp).ok());
    await paySheet.waitFor({ state: "hidden" });
    const optAfter = await state();
    const optAfterItem = optAfter.payday.items.find((i) => i.id === optItem.id);
    assert.ok(optAfterItem.linkedTransactionId);
    results.push({ platform, step: "Optional payment recording", before: optBefore, after: optAfter });

    // 4. All three linked-expense undo choices: Cancel, Keep + Recheck, Remove + Check
    const unmarkBtn = page.getByRole("button", {
      name: `Unmark Optional payment ${platform}`,
      exact: true,
    });
    await unmarkBtn.waitFor();

    // 4a. Cancel
    const cancelBefore = await state();
    await unmarkBtn.click();
    const undoDialog = page.getByRole("dialog", {
      name: `Uncheck Optional payment ${platform}?`,
    });
    await undoDialog.waitFor();
    const rect = await undoDialog.boundingBox();
    if (platform === "mobile") {
      assert.ok((await undoDialog.getAttribute("data-vaul-drawer")) !== null);
    } else if (platform === "tablet") {
      assert.ok(Math.abs(rect.x + rect.width / 2 - width / 2) < 4);
    } else {
      assert.ok(Math.abs(rect.x + rect.width - width + 12) < 4);
    }
    await png(page, `web-${platform}-linked-expense`);
    await undoDialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await undoDialog.waitFor({ state: "hidden" });
    const cancelAfter = await state();
    assert.equal(cancelAfter.payday.items.find((i) => i.id === optItem.id).isDone, true);
    results.push({ platform, step: "Linked-expense Cancel", before: cancelBefore, after: cancelAfter });

    // 4b. Keep expense + Recheck without duplicate
    const keepBefore = await state();
    const keptTxId = keepBefore.payday.items.find((i) => i.id === optItem.id).linkedTransactionId;
    await unmarkBtn.click();
    await undoDialog.waitFor();
    const keepResp = page.waitForResponse(
      (r) => r.url().endsWith(`/items/${optItem.id}/undo-pay`) && r.request().method() === "POST"
    );
    await undoDialog
      .getByRole("button", { name: "Uncheck only (keep expense)", exact: true })
      .click();
    assert.ok((await keepResp).ok());
    await undoDialog.waitFor({ state: "hidden" });
    const keepAfter = await state();
    const keptItem = keepAfter.payday.items.find((i) => i.id === optItem.id);
    assert.equal(keptItem.isDone, false);
    assert.equal(keptItem.hasKeptExpense, true);
    assert.equal(
      keepAfter.transactions.find((t) => t.id === keptTxId).routeItemId,
      null
    );
    results.push({ platform, step: "Linked-expense Keep", before: keepBefore, after: keepAfter });

    await page
      .getByRole("button", { name: `Check off Optional payment ${platform}`, exact: true })
      .click();
    await unmarkBtn.waitFor();
    assert.equal(await page.getByRole("dialog").count(), 0);
    const recheckAfter = await state();
    assert.equal(recheckAfter.transactions.length, keepAfter.transactions.length);
    assert.equal(
      recheckAfter.payday.items.find((i) => i.id === optItem.id).linkedTransactionId ?? null,
      null
    );
    results.push({ platform, step: "Recheck without duplicate", before: keepAfter, after: recheckAfter });

    // 4c. Remove expense on second item
    const remItem = await api("POST", `/paydays/${paydayId}/items`, {
      name: `Remove payment ${platform}`,
      fullAmount: "75",
    });
    await page.reload();
    await page.getByRole("button", { name: "Fixture lifecycle", exact: true }).click();
    await page
      .getByRole("button", { name: new RegExp(`^Remove payment ${platform}`) })
      .first()
      .click();
    const remItemSheet = page.getByRole("dialog", { name: `Remove payment ${platform}` });
    await remItemSheet.getByRole("button", { name: "Record payment", exact: true }).click();
    const remPaySheet = page.getByRole("dialog", {
      name: `Record payment for Remove payment ${platform}`,
    });
    await remPaySheet.getByRole("button", { name: "Confirm payment", exact: true }).click();
    await remPaySheet.waitFor({ state: "hidden" });

    const remBefore = await state();
    const remTxId = remBefore.payday.items.find((i) => i.id === remItem.id).linkedTransactionId;
    await page
      .getByRole("button", { name: `Unmark Remove payment ${platform}`, exact: true })
      .click();
    const remUndo = page.getByRole("dialog", {
      name: `Uncheck Remove payment ${platform}?`,
    });
    await remUndo.waitFor();
    const remResp = page.waitForResponse(
      (r) => r.url().endsWith(`/items/${remItem.id}/undo-pay`) && r.request().method() === "POST"
    );
    await remUndo
      .getByRole("button", { name: "Uncheck and remove expense", exact: true })
      .click();
    assert.ok((await remResp).ok());
    await remUndo.waitFor({ state: "hidden" });
    const remAfter = await state();
    assert.equal(remAfter.payday.items.find((i) => i.id === remItem.id).isDone, false);
    assert.equal(
      remAfter.transactions.find((t) => t.id === remTxId),
      undefined
    );
    results.push({ platform, step: "Linked-expense Remove", before: remBefore, after: remAfter });

    await page
      .getByRole("button", { name: `Check off Remove payment ${platform}`, exact: true })
      .click();
    await page
      .getByRole("button", { name: `Unmark Remove payment ${platform}`, exact: true })
      .waitFor();

    // 5. Installment advancement and reversal
    const instBefore = await state();
    assert.equal(
      instBefore.defaults.find((d) => d.id === fixture.ids.installmentTemplate)
        .installmentsCompleted,
      0
    );
    await page.getByRole("button", { name: "Check off Fixture installment", exact: true }).click();
    await page.getByRole("button", { name: "Unmark Fixture installment", exact: true }).waitFor();
    const instAdvanced = await state();
    assert.equal(
      instAdvanced.defaults.find((d) => d.id === fixture.ids.installmentTemplate)
        .installmentsCompleted,
      1
    );
    await page.getByRole("button", { name: "Unmark Fixture installment", exact: true }).click();
    await page.getByRole("button", { name: "Check off Fixture installment", exact: true }).waitFor();
    const instReversed = await state();
    assert.equal(
      instReversed.defaults.find((d) => d.id === fixture.ids.installmentTemplate)
        .installmentsCompleted,
      0
    );
    await page.getByRole("button", { name: "Check off Fixture installment", exact: true }).click();
    await page.getByRole("button", { name: "Unmark Fixture installment", exact: true }).waitFor();
    results.push({
      platform,
      step: "Installment advancement and reversal",
      before: instBefore,
      advanced: instAdvanced,
      reversed: instReversed,
    });

    // 6. Full Payday lifecycle: Finish -> Reopen -> Add forgotten -> Check -> Finish again
    const finishBefore = await state();
    await page.getByRole("button", { name: /Finish payday/ }).first().click();
    const finishDialog = page.getByRole("dialog", { name: /Finish/i });
    await finishDialog.waitFor();
    await finishDialog.getByRole("button", { name: "Confirm and finish", exact: true }).click();
    await finishDialog.waitFor({ state: "hidden" });
    const finishAfter = await state();
    assert.equal(finishAfter.payday.payday.isClosed, true);
    results.push({ platform, step: "Finish payday", before: finishBefore, after: finishAfter });

    await page.goto(url("/history"));
    await page.getByRole("button", { name: /Fixture lifecycle/ }).first().click();
    const reopenBtn = page.getByRole("button", { name: "Reopen payday", exact: true });
    await reopenBtn.waitFor();
    const reopenBefore = await state();
    const reopenResp = page.waitForResponse(
      (r) => r.url().endsWith(`/paydays/${paydayId}/reopen`) && r.request().method() === "POST"
    );
    await reopenBtn.click();
    assert.ok((await reopenResp).ok());
    await page.goto(url("/"));
    await page.getByRole("button", { name: "Fixture lifecycle", exact: true }).click();
    const reopenAfter = await state();
    assert.equal(reopenAfter.payday.payday.isClosed, false);
    assert.equal(
      reopenAfter.history.receivedTotal,
      reopenBefore.history.receivedTotal
    );
    assert.equal(
      reopenAfter.history.checkedAllocationTotal,
      reopenBefore.history.checkedAllocationTotal
    );
    results.push({ platform, step: "Reopen payday", before: reopenBefore, after: reopenAfter });

    // Add forgotten item & check & finish again
    await page.getByRole("button", { name: /^(Add item|Quick add item)$/ }).first().click();
    const addDialog = page.getByRole("dialog", { name: /Add/i });
    await addDialog.waitFor();
    await addDialog.locator("input").first().fill("Fixture forgotten");
    await addDialog.locator("input").nth(1).fill("25");
    await addDialog.getByRole("button", { name: "Save item", exact: true }).click();
    await addDialog.waitFor({ state: "hidden" });
    await page.getByRole("button", { name: "Check off Fixture forgotten", exact: true }).click();
    await page.getByRole("button", { name: "Unmark Fixture forgotten", exact: true }).waitFor();
    await page.getByRole("button", { name: /Finish payday/ }).first().click();
    const finish2 = page.getByRole("dialog", { name: /Finish/i });
    await finish2.getByRole("button", { name: "Confirm and finish", exact: true }).click();
    await finish2.waitFor({ state: "hidden" });
    const reclosedAfter = await state();
    assert.equal(reclosedAfter.payday.payday.isClosed, true);
    results.push({ platform, step: "Add forgotten item and reclose", after: reclosedAfter });

    // 7. History + Insights + Stale-response protection + Unknown/zero/negative
    await page.goto(url("/history"));
    const histSummary = await api("GET", "/history/summary");
    await page.getByText(money(histSummary.receivedTotal), { exact: true }).first().waitFor();
    await png(page, `web-${platform}-history`);

    let detailDelayedSeen = false;
    await page.route("**/api/v1/paydays/*", async (route) => {
      const reqUrl = route.request().url();
      if (!detailDelayedSeen && /\/api\/v1\/paydays\/\d+$/.test(reqUrl)) {
        detailDelayedSeen = true;
        await new Promise((r) => setTimeout(r, 1200));
      }
      await route.continue().catch(() => {});
    });
    await page.getByRole("button", { name: "Insights", exact: true }).click();
    const monthCard = page
      .locator("section")
      .filter({ has: page.getByText("Monthly totals", { exact: true }) })
      .last();
    await monthCard.waitFor();
    await page.getByRole("button", { name: "Overview", exact: true }).click();
    await page.getByRole("button", { name: "Insights", exact: true }).click();
    await monthCard.waitFor();
    await page.getByText(money(histSummary.receivedTotal), { exact: true }).first().waitFor();
    await page.unroute("**/api/v1/paydays/*");
    await new Promise((r) => setTimeout(r, 1600));
    assert.ok(detailDelayedSeen, "Delayed payday detail route did not fire");

    const yearGroup = page.getByRole("group", { name: "Filter insights by year" });
    await yearGroup.getByRole("button", { name: previous, exact: true }).click();
    assert.equal(
      await yearGroup.getByRole("button", { name: previous, exact: true }).getAttribute("aria-pressed"),
      "true"
    );
    const prior = await api("GET", `/history/summary?year=${previous}`);
    for (const month of prior.monthlyTotals) {
      await monthCard.getByText(month.label, { exact: true }).waitFor();
    }
    await monthCard.getByText(/-₱200 free/).waitFor();
    await monthCard.getByText(/₱0 free/).waitFor();
    await monthCard.scrollIntoViewIfNeeded();
    await png(page, `web-${platform}-insights`);
    results.push({
      platform,
      step: "History year switch + stale response + unknown/zero/negative",
      priorSummary: prior,
    });

    // 8. Spending entry, payment method, and tri-state budget participation
    await page.goto(url("/spending"));
    const addSpendingEntry = async (merchant, amount, modeValue, paymentMethod) => {
      await page.getByRole("button", { name: /Add expense/ }).first().click();
      const sheet = page.getByRole("dialog", { name: "Add expense" });
      await sheet.waitFor();
      await sheet.locator('input[name="amount"]').fill(amount);
      await sheet.locator('input[name="merchant"]').fill(merchant);
      await sheet.getByText("Payment and note", { exact: true }).click();
      await sheet.locator('select[name="budgetParticipation"]').selectOption(modeValue);
      await sheet.locator('input[name="payment"]').fill(paymentMethod);
      await sheet.locator('button[type="submit"]').click();
      await sheet.waitFor({ state: "hidden" });
    };

    const spBefore = await state();
    await addSpendingEntry("Web auto coffee", "120", "auto", "Web Visa");
    await addSpendingEntry("Web excluded snack", "50", "excluded", "Web Cash");
    await addSpendingEntry(
      "Web specific lunch",
      "80",
      String(fixture.ids.budget),
      "Web Debit"
    );
    const spAfter = await state();
    const budgetAfter = spAfter.budgets.find((b) => b.id === fixture.ids.budget);
    assert.equal(budgetAfter.netSpent - spBefore.budgets[0].netSpent, 20000);
    const excludedTx = spAfter.transactions.find((t) => t.merchant === "Web excluded snack");
    assert.equal(excludedTx.budgetId, null);
    assert.equal(excludedTx.paymentMethod, "Web Cash");
    await page.getByText(money(budgetAfter.amount - budgetAfter.netSpent), { exact: true }).first().waitFor();
    await png(page, `web-${platform}-spending`);
    results.push({ platform, step: "Spending entry + payment method + tri-state budget", before: spBefore, after: spAfter });

    // 9. Spending disabled & re-enabled + one-tap check while disabled
    await page.goto(url("/settings"));
    const spendingSwitch = page.getByRole("switch", { name: "Spending" });
    await spendingSwitch.click();
    await page.waitForFunction(() => !document.querySelector('a[href="/spending"]'));
    await png(page, `web-${platform}-spending-disabled`);
    await page.goto(url("/"));
    await page.getByRole("button", { name: "Fixture disabled", exact: true }).filter({ visible: true }).first().click();
    await page.getByRole("button", { name: "Check off Fixture disabled check", exact: true }).click();
    await page.getByRole("button", { name: "Unmark Fixture disabled check", exact: true }).waitFor();
    await page.goto(url("/settings"));
    await page.getByRole("switch", { name: "Spending" }).click();
    const spReenabled = await state();
    assert.equal(spReenabled.settings.spendingEnabled, true);
    results.push({ platform, step: "Spending off/on + one-tap disabled", after: spReenabled });

    // 10. Light & dark palettes (all 42)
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
        palettes.push(
          await page.evaluate(() => ({
            id: document.documentElement.dataset.palette,
            mode: document.documentElement.classList.contains("dark") ? "dark" : "light",
          }))
        );
      }
      assert.equal(new Set(palettes.filter((p) => p.mode === mode).map((p) => p.id)).size, 42);
      await png(page, `web-${platform}-palette-${mode}`);
      await page
        .getByRole("dialog", { name: "Color palette" })
        .getByRole("button", { name: "Close", exact: true })
        .click();
    }
    results.push({ platform, step: "42 palettes light & dark", count: palettes.length });

    await context.close();
  } finally {
    await browser.close();
    await writeFile(
      path.join(output, `web-${platform}-results.json`),
      JSON.stringify(results, null, 2) + "\n"
    );
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
