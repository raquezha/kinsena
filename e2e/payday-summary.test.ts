import { expect, test } from '@playwright/test';
import { E2E_PASSPHRASE } from './support/constants.ts';

// A dedicated disposable user prevents other checklist suites from affecting this fixture.
test('payday plan and checklist progress stay distinct from recorded income', async ({ page, request }, info) => {
  const username = 'payday-test-' + info.project.name + '-' + Date.now();
  const password = 'fixture-only-passphrase';
  const admin = await request.post('/api/v1/auth/login', {
    data: { username: 'admin', passphrase: E2E_PASSPHRASE }
  });
  expect(admin.ok()).toBeTruthy();
  const { token } = await admin.json();
  const created = await request.post('/api/v1/users', {
    headers: { Authorization: 'Bearer ' + token },
    data: { username, password, role: 'user' }
  });
  expect(created.ok()).toBeTruthy();
  const session = await page.request.post('/api/v1/auth/login', {
    data: { username, passphrase: password }
  });
  expect(session.ok()).toBeTruthy();
  expect((await page.request.patch('/api/v1/settings', {
    data: { currency: 'PHP', spendingEnabled: false }
  })).ok()).toBeTruthy();
  const upcoming = await page.request.post('/api/v1/paydays/ensure-upcoming');
  expect(upcoming.ok()).toBeTruthy();
  const [cycle] = await upcoming.json();
  for (const [name, amount] of [['Internet', '2500'], ['Rent share', '4000'], ['Groceries', '6000']]) {
    const result = await page.request.post('/api/v1/paydays/' + cycle.id + '/items', {
      data: { name, fullAmount: amount }
    });
    expect(result.ok()).toBeTruthy();
  }

  await page.goto('/');
  const summary = page.getByRole('region', { name: 'Payday summary' });
  await expect(summary).toContainText('12,500');
  await expect(summary).toContainText('No money in recorded yet');
  await expect(summary).toContainText('0 of 3 checked off');

  expect((await page.request.post('/api/v1/paydays/' + cycle.id + '/incomes', {
    data: { source: 'SALARY', amount: '12000' }
  })).ok()).toBeTruthy();
  await page.getByRole('button', { name: 'Refresh', exact: true }).click();
  await expect(summary).toContainText('500.00 above');
  await expect(summary).toContainText('12,000.00');
  await expect(summary).not.toContainText(/Short of bills|-₱500/i);

  await page.getByRole('button', { name: 'Check off Internet', exact: true }).click();
  await expect(summary).toContainText('1 of 3 checked off');
  await expect(summary).toContainText('10,000');
  await expect(summary).toContainText('500.00 above');
  await expect(summary.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '1');

  await page.getByText('Internet', { exact: true }).click();
  await expect(page.getByText('Unmark this item before skipping it.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Skip this payday' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.getByRole('searchbox', { name: 'Search bills' }).fill('Internet');
  await expect(page.getByText('Internet', { exact: true })).toBeVisible();
  await expect(page.getByText(/No items match/)).toHaveCount(0);
  await expect(summary).toContainText('1 of 3 checked off');
  await page.getByRole('button', { name: 'Clear search' }).click();

  await page.getByRole('button', { name: 'Hide amounts' }).click();
  await expect(summary).not.toContainText(/12,500|12,000|10,000|500\.00/);
  await expect(summary).toContainText('1 of 3 checked off');
  await page.getByRole('button', { name: 'Show amounts' }).click();

  await page.getByRole('button', { name: 'Check off Rent share', exact: true }).click();
  await page.getByRole('button', { name: 'Check off Groceries', exact: true }).click();
  await expect(summary).toContainText('All 3 items checked off');
  await expect(summary).toContainText('500.00 above');
  await expect(page.getByRole('button', { name: 'Finish payday', exact: true }).first()).toBeVisible();

  await page.getByRole('button', { name: 'Unmark Internet', exact: true }).click();
  await expect(summary).toContainText('2 of 3 checked off');
  await expect(summary).toContainText('2,500');
  await page.reload();
  await expect(summary).toContainText('2 of 3 checked off');

  // The server commits a new income but the response never reaches the browser.
  // Reconciliation must find the new entry, not blindly submit it a second time.
  let lostResponse = false;
  await page.route('**/api/v1/paydays/*/incomes', async route => {
    if (!lostResponse && route.request().method() === 'POST') {
      const response = await route.fetch();
      expect(response.ok()).toBeTruthy();
      lostResponse = true;
      await route.abort('failed');
    } else await route.continue();
  });
  await page.getByRole('button', { name: 'Money in', exact: true }).click();
  await page.getByRole('button', { name: 'Other', exact: true }).click();
  await page.getByRole('button', { name: /^Enter amount:/ }).click();
  const keypad = page.getByRole('group', { name: 'Amount keypad' });
  await keypad.getByRole('button', { name: '1', exact: true }).click();
  await keypad.getByRole('button', { name: '0', exact: true }).click();
  await keypad.getByRole('button', { name: '00', exact: true }).click();
  await page.getByRole('button', { name: /^Confirm .*1,000\.00$/ }).click();
  await page.getByPlaceholder('e.g. 13th month pay').fill('Fixture extra income');
  await page.getByRole('button', { name: 'Add money in', exact: true }).click();
  await expect(summary).toContainText('13,000.00');
  expect(lostResponse).toBeTruthy();
  const detail = await (await page.request.get('/api/v1/paydays/' + cycle.id)).json();
  expect(detail.incomes.filter((income: { note: string }) => income.note === 'Fixture extra income')).toHaveLength(1);
});
