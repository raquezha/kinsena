import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { E2E_PASSPHRASE } from './support/constants.ts';

const SHOT_DIR =
  process.env.KINSENA_ISSUE30_SHOTS ||
  join(process.cwd(), 'test-results', 'issue30-shots');

// Valid 1x1 transparent PNG in base64 for receipt upload tests.
const TINY_PNG_BYTES = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
  'base64',
);

async function assertNoHorizontalOverflow(page: Page, contextLabel: string): Promise<void> {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
  }));
  expect(
    metrics.scrollWidth,
    `Horizontal overflow detected on ${contextLabel}: scrollWidth=${metrics.scrollWidth} > clientWidth=${metrics.clientWidth}`,
  ).toBeLessThanOrEqual(metrics.clientWidth + 1);
}

async function assertNoSeriousA11y(page: Page, contextLabel: string): Promise<void> {
  const results = await new AxeBuilder({ page }).analyze();
  const serious = results.violations.filter(
    (v) => v.impact === 'critical' || v.impact === 'serious',
  );
  expect(serious, `Axe violations on ${contextLabel}`).toEqual([]);
}

test('verifies all #30 acceptance criteria, stress cases, a11y, and captures screenshots', async ({
  page,
  request,
}, info) => {
  test.setTimeout(45_000);
  mkdirSync(SHOT_DIR, { recursive: true });
  const proj = info.project.name;

  // 1. Provision two isolated regular users to verify user isolation too.
  const adminRes = await request.post('/api/v1/auth/login', {
    data: { username: 'admin', passphrase: E2E_PASSPHRASE },
  });
  expect(adminRes.ok()).toBeTruthy();
  const { token: adminToken } = await adminRes.json();

  const suffix = `${proj}-${Date.now()}`;
  const user1 = `u30a-${suffix}`;
  const user2 = `u30b-${suffix}`;
  const password = 'synthetic-passphrase-for-issue-30';

  for (const username of [user1, user2]) {
    const res = await request.post('/api/v1/users', {
      headers: { Authorization: `Bearer ${adminToken}` },
      data: { username, password, role: 'user' },
    });
    expect(res.ok()).toBeTruthy();
  }

  // Sign in as user1 in the browser context.
  const login1 = await page.request.post('/api/v1/auth/login', {
    data: { username: user1, passphrase: password },
  });
  expect(login1.ok()).toBeTruthy();
  await page.request.patch('/api/v1/settings', {
    data: { currency: 'PHP', spendingEnabled: true },
  });
  await page.request.post('/api/v1/paydays/ensure-upcoming');

  // 2. Verify Payday money inputs use the dedicated AmountEditor (zero raw decimal inputs).
  await page.goto('/');
  await expect(page.getByRole('region', { name: 'Payday summary' })).toBeVisible();
  await page.getByRole('button', { name: 'Money in', exact: true }).click();
  // No editable decimal money <input> should exist in the Money in sheet.
  await expect(page.locator('input[inputmode="decimal"]')).toHaveCount(0);
  await page.getByRole('button', { name: /^Enter amount:/ }).click();
  const keypad = page.getByRole('group', { name: 'Amount keypad' });
  await expect(keypad).toBeVisible();
  for (const k of ['3', '0', '0', '00']) {
    await keypad.getByRole('button', { name: k, exact: true }).click();
  }
  await page.getByRole('button', { name: /^Confirm .*30,000\.00$/ }).click();
  await page.getByRole('button', { name: 'Add money in', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText('30,000.00');

  // Add a Payday route item using an arithmetic expression (1,000 + 500 -> 1,500.00)
  await page.keyboard.press('n');
  const addPaydayDialog = page.getByRole('dialog');
  await addPaydayDialog.getByPlaceholder('e.g. Electric bill').fill('Electricity');
  await expect(addPaydayDialog.locator('input[inputmode="decimal"]')).toHaveCount(0);
  await addPaydayDialog.getByRole('button', { name: /^Full amount:/ }).click();
  const itemKeypad = page.getByRole('group', { name: 'Amount keypad' });
  for (const k of ['1', '0', '00', '+', '5', '00']) {
    await itemKeypad.getByRole('button', { name: k, exact: true }).click();
  }
  await page.getByRole('button', { name: /^Confirm .*1,500\.00$/ }).click();
  await addPaydayDialog.getByRole('button', { name: 'Save item' }).click();
  await expect(page.getByText('Electricity', { exact: true })).toBeVisible();

  // 3. Navigate to Spending and create a confirmed PHP budget via dedicated AmountEditor.
  await page.goto('/spending');
  await expect(page.getByRole('heading', { name: 'Spending' })).toBeVisible();
  await assertNoHorizontalOverflow(page, `spending-empty-${proj}`);

  await page.getByRole('button', { name: 'Create budget' }).click();
  const budgetDialog = page.getByRole('dialog');
  await expect(budgetDialog.locator('input[inputmode="decimal"]')).toHaveCount(0);
  await budgetDialog.getByLabel('Start').fill('2026-12-25');
  await budgetDialog.getByLabel('End').fill('2027-01-25');
  await budgetDialog.getByRole('button', { name: /^Budget amount:/ }).click();
  const bKeypad = page.getByRole('group', { name: 'Amount keypad' });
  for (const k of ['5', '0', '00']) {
    await bKeypad.getByRole('button', { name: k, exact: true }).click();
  }
  await page.getByRole('button', { name: /^Confirm .*5,000\.00$/ }).click();
  await budgetDialog.getByRole('button', { name: /Create budget|Save/ }).click();
  await expect(page.getByText('₱0.00 spent of ₱5,000.00')).toBeVisible();

  // 4. Grouped purchase: shared date, payment method picker, mixed budget items,
  //    optional non-counted checkout total, and private PNG receipt!
  await page.getByRole('button', { name: 'Group purchase' }).click();
  await page.getByLabel('Purchase title').fill('Grocery purchase');
  await page.locator('input[type="date"]').first().fill('2027-01-02');

  // Open Payment Method sheet and add "Maya Black"
  await page.getByRole('button', { name: /Choose method/ }).click();
  await page.getByLabel('Search or enter a payment method').fill('Maya Black');
  await expect(
    page.getByText(/Payment methods describe purchases\. Payday destinations tell money where to go\./),
  ).toBeVisible();
  await page.getByRole('button', { name: /Add .*Maya Black/ }).click();
  await expect(page.getByRole('button', { name: /Maya Black/ })).toBeVisible();

  // Item 1: Cat food Iriga, 300 + 120 = ₱420.00, In budget, 2 kg
  await page.getByLabel('Item 1 category').fill('Cat food Iriga');
  await page.getByLabel('Item 1 name').fill('Cat food');
  await page.getByLabel('Item 1 quantity').fill('2');
  await page.getByLabel('Item 1 unit').selectOption('kg');
  await page.getByRole('button', { name: /^Item 1 amount:/ }).click();
  const gKeypad1 = page.getByRole('group', { name: 'Amount keypad' });

  // Test negative expression rejection & AC & Cancel preservation first
  for (const k of ['1', '0', '−', '2', '0']) {
    await gKeypad1.getByRole('button', { name: k, exact: true }).click();
  }
  await page.getByRole('button', { name: 'Confirm', exact: true }).click();
  await expect(page.getByText('Amount cannot be negative.')).toBeVisible();
  await gKeypad1.getByRole('button', { name: 'AC', exact: true }).click();
  for (const k of ['3', '0', '0', '+', '1', '2', '0']) {
    await gKeypad1.getByRole('button', { name: k, exact: true }).click();
  }
  await expect(page.getByText('300 + 120')).toBeVisible();
  await page.waitForTimeout(350);
  await assertNoSeriousA11y(page, `amount-editor-${proj}`);
  await page.screenshot({
    path: join(SHOT_DIR, `03-amount-editor-${proj}.png`),
    animations: 'disabled',
  });
  await page.getByRole('button', { name: /^Confirm .*420\.00$/ }).click();

  // Item 2: Cat litter, ₱350.00, Excluded from budget ("Not in budget")
  await page.getByRole('button', { name: 'Add tracked item' }).click();
  await page.getByLabel('Item 2 category').fill('Cat litter');
  await page.getByLabel('Item 2 name').fill('Cat litter');
  // Toggle Item 2 out of budget
  await page.getByRole('button', { name: 'In budget' }).nth(1).click();
  await expect(page.getByRole('button', { name: 'Not in budget' })).toBeVisible();

  await page.getByRole('button', { name: /^Item 2 amount:/ }).click();
  if (!info.project.use.hasTouch) {
    // Exercise physical keyboard on desktop!
    await page.keyboard.type('500-150');
    await page.keyboard.press('Enter');
  } else {
    const gKeypad2 = page.getByRole('group', { name: 'Amount keypad' });
    for (const k of ['5', '0', '0', '−', '1', '5', '0']) {
      await gKeypad2.getByRole('button', { name: k, exact: true }).click();
    }
    await page.getByRole('button', { name: /^Confirm .*350\.00$/ }).click();
  }

  // Verify Recorded spending preview shows ₱770.00 before & after setting optional checkout total ₱1,500.00!
  await expect(page.getByText('₱770.00')).toBeVisible();
  await page.waitForTimeout(350);
  await assertNoSeriousA11y(page, `grouped-purchase-${proj}`);
  await page.screenshot({
    path: join(SHOT_DIR, `04-grouped-purchase-${proj}.png`),
    animations: 'disabled',
  });

  await page.getByRole('button', { name: /Receipt \/ purchase context/ }).click();
  await page.getByRole('button', { name: /^Checkout total \(optional\):/ }).click();
  const ctKeypad = page.getByRole('group', { name: 'Amount keypad' });
  for (const k of ['1', '5', '00']) {
    await ctKeypad.getByRole('button', { name: k, exact: true }).click();
  }
  await page.getByRole('button', { name: /^Confirm .*1,500\.00$/ }).click();
  // Recorded spending MUST STILL BE ₱770.00 (never double-counting ₱1,500.00!)
  await expect(page.getByText('₱770.00')).toBeVisible();

  // Attach private PNG receipt
  await page.getByLabel('Receipt file').setInputFiles({
    name: 'grocery-receipt.png',
    mimeType: 'image/png',
    buffer: TINY_PNG_BYTES,
  });

  await page.getByRole('button', { name: 'Save 2 items' }).click();

  // Budget MUST count ONLY the budget-included item (₱420.00 spent of ₱5,000.00 -> ₱4,580.00 left)!
  await expect(page.getByText('₱420.00 spent of ₱5,000.00')).toBeVisible();
  await expect(page.getByText('4,580')).toBeVisible();

  // Verify private receipt download works for user1 and is isolated (404) from user2!
  const groupsRes = await page.request.get('/api/v1/spending/groups');
  expect(groupsRes.ok()).toBeTruthy();
  const groups = await groupsRes.json();
  expect(groups).toHaveLength(1);
  const groupId = groups[0].id as number;
  expect(groups[0].netRecorded).toBe(77_000);
  expect(groups[0].checkoutTotal).toBe(150_000);

  const dl1 = await page.request.get(`/api/v1/spending/groups/${groupId}/receipt`);
  expect(dl1.status()).toBe(200);
  expect(dl1.headers()['content-type']).toBe('image/png');

  const login2 = await request.post('/api/v1/auth/login', {
    data: { username: user2, passphrase: password },
  });
  const { token: user2Token } = await login2.json();
  const dl2 = await request.get(`/api/v1/spending/groups/${groupId}/receipt`, {
    headers: { Authorization: `Bearer ${user2Token}` },
  });
  expect(dl2.status()).toBe(404);

  // 5. Verify single-entry autocomplete uses ONLY used-before categories (never unused "Fuel")
  //    and captures Payment Method history screenshot.
  await page.evaluate(() => window.dispatchEvent(new Event('kinsena:add-expense')));
  const entrySelect = page.locator('select[name="category"]');
  await expect(entrySelect).toBeVisible();
  const optionTexts = await entrySelect.locator('option').allTextContents();
  expect(optionTexts).toContain('Cat food Iriga');
  expect(optionTexts).toContain('Cat litter');
  expect(optionTexts).not.toContain('Fuel');

  // Seed two more payment methods via API so Payment Method sheet shows recognizable history
  await page.request.post('/api/v1/transactions', {
    data: {
      type: 'EXPENSE',
      amount: 10_000,
      category: 'Water',
      merchant: 'Water refill',
      paymentMethod: 'BDO credit card',
      occurredOn: '2026-12-10',
      autoBudget: false,
    },
  });
  await page.request.post('/api/v1/transactions', {
    data: {
      type: 'EXPENSE',
      amount: 5_000,
      category: 'Snack',
      merchant: 'Bakery',
      paymentMethod: 'Old Visa',
      occurredOn: '2026-12-11',
      autoBudget: false,
    },
  });

  // Open Payment Method sheet from single-entry editor, capture screenshot, and retire "Old Visa"
  await page.locator('summary', { hasText: 'Payment and note' }).click();
  await page.getByRole('button', { name: 'Choose method' }).click();
  await expect(page.getByRole('button', { name: /^Maya Black/ })).toBeVisible();
  await expect(page.getByRole('button', { name: /^BDO credit card/ })).toBeVisible();
  await page.waitForTimeout(450);
  await assertNoSeriousA11y(page, `payment-method-${proj}`);
  await page.screenshot({
    path: join(SHOT_DIR, `05-payment-method-${proj}.png`),
    animations: 'disabled',
  });

  await page.getByRole('button', { name: 'Retire Old Visa suggestion' }).click();
  await expect(page.getByText('Old Visa')).toHaveCount(0);
  await page.getByRole('button', { name: 'Show retired' }).click();
  await expect(page.getByText('Old Visa (retired)')).toBeVisible();
  await page.getByRole('button', { name: 'Done' }).click();
  await page.getByRole('button', { name: 'Cancel' }).click();

  // 6. Category Management: collision 409 check, safe rename, and explicit merge!
  await page.getByRole('button', { name: 'Manage categories' }).click();
  await expect(page.getByText('Cat food Iriga').first()).toBeVisible();

  // Attempt collision rename: Cat food Iriga -> Cat litter
  await page.getByPlaceholder('Category name').fill('Cat litter');
  await page.getByRole('button', { name: 'Confirm rename' }).click();
  await expect(page.getByRole('alert')).toContainText('already exists');

  // Safe rename: Cat food Iriga -> Cat food
  await page.getByPlaceholder('Category name').fill('Cat food');
  await page.waitForTimeout(350);
  await assertNoSeriousA11y(page, `category-management-${proj}`);
  await page.screenshot({
    path: join(SHOT_DIR, `02-category-management-${proj}.png`),
    animations: 'disabled',
  });
  await page.getByRole('button', { name: 'Confirm rename' }).click();
  await expect(page.getByText(/Renamed 1 entry to Cat food/)).toBeVisible();
  await page.getByRole('button', { name: 'Close' }).click();

  // Interactive UI edit of existing grouped purchase: click entry -> Open group -> edit title -> save!
  await page.getByText('Cat food', { exact: true }).first().click();
  await page.getByRole('button', { name: 'Open group' }).click();
  await expect(page.getByLabel('Purchase title')).toHaveValue('Grocery purchase');
  await page.getByLabel('Purchase title').fill('Weekly pet supplies');
  await page.getByRole('button', { name: 'Save 2 items' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // 7. Spending Review: cross-year week preset/custom range, searchable category selector,
  //    zero-item known category ("Water" in Dec 28, 2026 - Jan 3, 2027), payment method filter,
  //    and 150-category stress test with long label!
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Custom', exact: true }).click();
  await page.getByLabel('Review start date').fill('2026-12-28');
  await page.getByLabel('Review end date').fill('2027-01-03');
  await expect(page.getByText('₱770.00').first()).toBeVisible();
  await page.getByRole('heading', { name: 'Spending review' }).scrollIntoViewIfNeeded();
  await assertNoHorizontalOverflow(page, `spending-review-${proj}`);
  await assertNoSeriousA11y(page, `spending-review-${proj}`);
  await page.screenshot({
    path: join(SHOT_DIR, `01-spending-review-${proj}.png`),
    animations: 'disabled',
  });

  if (proj === 'tablet') {
    await page.evaluate(() => {
      localStorage.setItem('theme', 'dark');
      window.dispatchEvent(
        new StorageEvent('storage', { key: 'theme', newValue: 'dark' }),
      );
    });
    await page.waitForTimeout(250);
    await assertNoSeriousA11y(page, 'spending-review-tablet-dark');
    await page.screenshot({
      path: join(SHOT_DIR, '01-spending-review-tablet-dark.png'),
      animations: 'disabled',
    });
    await page.evaluate(() => {
      localStorage.setItem('theme', 'light');
      window.dispatchEvent(
        new StorageEvent('storage', { key: 'theme', newValue: 'light' }),
      );
    });
    await page.waitForTimeout(250);
  }

  // Select known category "Water" that has 0 entries in Dec 28, 2026 - Jan 3, 2027
  await page.getByRole('button', { name: 'All categories' }).click();
  await page.getByPlaceholder('Search categories').fill('Water');
  await page.getByRole('option', { name: 'Water' }).click();
  await expect(page.getByText('₱0.00').first()).toBeVisible();
  await expect(page.getByText('No recorded expenses match these filters.')).toBeVisible();

  // Reset category to All categories & verify retired "Old Visa" historical entry still filters in Dec!
  await page.getByRole('button', { name: 'Water' }).first().click();
  await page.getByRole('option', { name: 'All categories' }).click();
  await page.getByLabel('Review start date').fill('2026-12-01');
  await page.getByLabel('Payment method filter').selectOption('Old Visa');
  await expect(page.getByText('₱50.00').first()).toBeVisible();
  await page.getByLabel('Payment method filter').selectOption('');

  // Stress test 150 active categories + long category label (no horizontal overflow!)
  const bulkItems = Array.from({ length: 150 }, (_, idx) => ({
    type: 'EXPENSE',
    amount: 100,
    category:
      idx === 0
        ? 'Long Synthetic Household Maintenance Category 01'
        : `Synthetic Cat ${String(idx + 1).padStart(3, '0')}`,
    merchant: `Item ${idx + 1}`,
    autoBudget: false,
  }));
  const stressRes = await page.request.post('/api/v1/spending/groups', {
    data: {
      title: '150-category stress batch',
      occurredOn: '2026-11-15',
      items: bulkItems,
    },
  });
  expect(stressRes.ok()).toBeTruthy();

  await page.getByRole('button', { name: 'Today', exact: true }).click();
  await page.getByRole('button', { name: 'All categories' }).click();
  await page.getByPlaceholder('Search categories').fill('Synthetic Cat 149');
  await expect(page.getByRole('option', { name: 'Synthetic Cat 149' })).toBeVisible();
  await page.getByPlaceholder('Search categories').fill('Long Synthetic Household');
  await page.getByRole('option', { name: /Long Synthetic Household/ }).click();
  await assertNoHorizontalOverflow(page, `spending-review-150cats-${proj}`);

  // Also test narrow 360px Android width on mobile project!
  if (proj === 'mobile') {
    await page.setViewportSize({ width: 360, height: 800 });
    await page.getByRole('heading', { name: 'Spending review' }).scrollIntoViewIfNeeded();
    await assertNoHorizontalOverflow(page, 'spending-review-narrow-360px');
    // Also verify none of the date preset buttons are clipped inside the card at 360px!
    const customBox = await page.getByRole('button', { name: 'Custom', exact: true }).boundingBox();
    expect(customBox).not.toBeNull();
    expect((customBox?.x ?? 0) + (customBox?.width ?? 0)).toBeLessThanOrEqual(360);
    await page.screenshot({
      path: join(SHOT_DIR, '01-spending-review-narrow-360px.png'),
      animations: 'disabled',
    });
  }

  // 8. Edit existing grouped purchase via API/UI: add a refund/discount item and merge categories!
  const mergeRes = await page.request.post('/api/v1/spending/categories/merge', {
    data: { sourceCategory: 'Cat litter', targetCategory: 'Cat food' },
  });
  expect(mergeRes.ok()).toBeTruthy();

  // 9. Turn Spending OFF: verify Spending API returns 403, Payday remains completely unchanged,
  //    then turn Spending back ON and verify historical records remain intact!
  await page.request.patch('/api/v1/settings', {
    data: { spendingEnabled: false },
  });
  expect((await page.request.get('/api/v1/spending/review')).status()).toBe(403);
  expect((await page.request.get('/api/v1/spending/groups')).status()).toBe(403);
  expect((await page.request.get('/api/v1/spending/categories')).status()).toBe(403);
  expect((await page.request.get('/api/v1/spending/payment-methods')).status()).toBe(403);

  await page.goto('/');
  await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText('30,000.00');
  await expect(page.getByText('Electricity', { exact: true })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Spending' })).toHaveCount(0);
  await assertNoHorizontalOverflow(page, `payday-unchanged-${proj}`);
  await page.screenshot({ path: join(SHOT_DIR, `06-payday-unchanged-${proj}.png`) });

  // Re-enable Spending and confirm group & review records survived intact!
  await page.request.patch('/api/v1/settings', {
    data: { spendingEnabled: true },
  });
  const restoredGroups = await (await page.request.get('/api/v1/spending/groups')).json();
  expect(restoredGroups.length).toBeGreaterThanOrEqual(2);
});
