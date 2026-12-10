// Money in: 13th month before salary unlocks routing; per-entry remove; title edit.
// Run: npx playwright test e2e/money-in-shots.test.ts --project=money-in-shots
import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { addItem, clearToasts, markRouted, row, sheet, signIn } from './support/app.ts';

const OUT = '.e2e-artifacts/money-in-shots';
const LAYOUTS = [
	{ name: 'mobile', width: 390, height: 844 },
	{ name: 'desktop', width: 1440, height: 900 }
] as const;

async function shot(page: Page, name: string): Promise<void> {
	await clearToasts(page);
	await page.waitForTimeout(250);
	await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: false, animations: 'disabled' });
}

async function openThisPayday(page: Page) {
	await page.getByRole('link', { name: 'Salary, note and finish' }).click();
	const dialog = sheet(page, 'This payday');
	await expect(dialog).toBeVisible();
	return dialog;
}

async function openMoneyIn(page: Page) {
	await page.getByRole('link', { name: 'Add money in' }).first().click();
	const dialog = sheet(page, 'Add money in');
	await expect(dialog).toBeVisible();
	return dialog;
}

const status = (page: Page) => page.locator('.cycle-header .date');
const summary = (page: Page) => page.getByRole('region', { name: 'Payday summary' });

test('13th month before salary switches the list to routing', async ({ page }) => {
	test.setTimeout(120_000);
	mkdirSync(OUT, { recursive: true });

	await page.setViewportSize(LAYOUTS[0]);
	await signIn(page);
	await expect(page.getByRole('heading', { level: 1, name: 'November 15' })).toBeVisible();
	await expect(status(page)).toHaveText('Upcoming');

	let cycle = await openThisPayday(page);
	await cycle.getByLabel('Expected salary').fill('75,000');
	await cycle.getByRole('button', { name: 'Save expected salary' }).click();
	await expect(page.getByRole('status')).toContainText('Expected salary saved');
	await clearToasts(page);

	await addItem(page, 'Rent', '10,000');
	await addItem(page, 'Load', '500');
	await expect(page.getByRole('heading', { name: /^Planned/ })).toBeVisible();
	await expect(row(page, 'Rent').getByRole('button', { name: /routed/i })).toHaveCount(0);
	await page.evaluate(() => window.scrollTo(0, 0));
	await shot(page, '01-mobile-upcoming-planned');

	// Salary is the default source and prefills only the expected salary.
	let money = await openMoneyIn(page);
	await expect(money.getByRole('radio', { name: 'Salary' })).toBeChecked();
	await expect(money.getByLabel('Amount')).toHaveValue('75,000.00');
	await shot(page, '02-mobile-money-in-salary-default');

	// Switching to Other clears the salary prefill so it cannot double count.
	await expect(money.getByRole('radio')).toHaveCount(2);
	await money.getByRole('radio', { name: 'Other' }).check();
	await expect(money.getByLabel('Amount')).toHaveValue('');
	await money.getByLabel('Amount').fill('30,000');
	await money.getByLabel('What was it?').fill('13th month');
	await shot(page, '03-mobile-money-in-other-13th-month');
	await money.getByRole('button', { name: 'Add money in' }).click();

	// First money in opens the proposed split, like salary did.
	const plan = sheet(page, 'Proposed split');
	await expect(plan).toBeVisible();
	await plan.getByRole('button', { name: /^(Reject|Close)$/ }).click();
	await expect(plan).toBeHidden();

	await expect(status(page)).toHaveText('Money in');
	await expect(page.getByRole('heading', { name: /^To route/ })).toBeVisible();
	await expect(summary(page)).toContainText('13th month');
	await expect(summary(page)).toContainText('₱30,000.00');
	await expect(summary(page)).toContainText('Salary pending');
	await expect(summary(page)).toContainText('₱75,000.00');
	await page.evaluate(() => window.scrollTo(0, 0));
	await shot(page, '04-mobile-routing-before-salary');

	await markRouted(page, 'Rent');
	await expect(page.getByRole('heading', { name: /^Routed/ })).toBeVisible();
	await expect(summary(page)).toContainText('₱20,000.00');
	await shot(page, '05-mobile-routed-from-13th-month');

	// Salary arrives later: default flips back to Salary with the expected prefill.
	money = await openMoneyIn(page);
	await expect(money.getByRole('region', { name: 'Money in so far' })).toContainText('13th month');
	await expect(money.getByRole('radio', { name: 'Salary' })).toBeChecked();
	await expect(money.getByLabel('Amount')).toHaveValue('75,000.00');
	await money.getByRole('button', { name: 'Add money in' }).click();
	await expect(page.getByRole('status')).toContainText('Salary added');
	await expect(money).toBeHidden();
	await expect(summary(page)).not.toContainText('Salary pending');
	await expect(summary(page)).toContainText('₱95,000.00');
	await page.evaluate(() => window.scrollTo(0, 0));
	await shot(page, '06-mobile-salary-in-breakdown');

	// Remove one entry; the payday stays in routing while money remains.
	money = await openMoneyIn(page);
	await expect(money.getByRole('radio', { name: 'Other' })).toBeChecked();
	await expect(money.getByLabel('Amount')).toHaveValue('');
	const entries = money.getByRole('region', { name: 'Money in so far' });
	await expect(entries.getByRole('listitem').filter({ hasText: '13th month' })).toHaveCount(1);
	await expect(entries.getByRole('listitem')).toHaveCount(2);
	await shot(page, '07-mobile-money-in-entries');
	await entries
		.getByRole('listitem')
		.filter({ hasText: '13th month' })
		.getByRole('button', { name: 'Remove' })
		.click();
	await entries.getByRole('button', { name: 'Yes, remove' }).click();
	await expect(page.getByRole('status')).toContainText('Removed 13th month');
	await expect(entries.getByRole('listitem')).toHaveCount(1);
	await expect(money.getByText('back to Upcoming')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(money).toBeHidden();
	await expect(status(page)).toHaveText('Money in');
	await expect(summary(page)).not.toContainText('13th month');

	// Title edit still lives in This payday.
	cycle = await openThisPayday(page);
	await expect(cycle.getByText(/pay date is fixed/)).toBeVisible();
	await cycle.getByLabel('Title').fill('13th month mid');
	await cycle.getByRole('button', { name: 'Save title' }).click();
	await expect(page.getByRole('heading', { level: 1, name: '13th month mid' })).toBeVisible();
	await clearToasts(page);

	await page.setViewportSize(LAYOUTS[1]);
	await page.goto('/');
	await expect(page.getByRole('heading', { level: 1, name: '13th month mid' })).toBeVisible();
	await openMoneyIn(page);
	await shot(page, '08-desktop-money-in');
});

test('removing the last entry returns the payday to Upcoming', async ({ page }) => {
	await page.setViewportSize(LAYOUTS[0]);
	await signIn(page);
	// The first payday has salary in from the previous test; use the month-end payday.
	await page
		.getByRole('navigation', { name: 'Paydays' })
		.getByRole('link', { name: /November 30/ })
		.click();
	await expect(status(page)).toHaveText('Upcoming');
	const money = await openMoneyIn(page);
	await money.getByRole('radio', { name: 'Other' }).check();
	await money.getByLabel('Amount').fill('2,500');
	await money.getByLabel('What was it?').fill('Sales');
	await money.getByRole('button', { name: 'Add money in' }).click();
	const plan = sheet(page, 'Proposed split');
	await expect(plan).toBeVisible();
	await plan.getByRole('button', { name: /^(Reject|Close)$/ }).click();
	await expect(status(page)).toHaveText('Money in');

	const again = await openMoneyIn(page);
	await again.getByRole('button', { name: 'Remove' }).click();
	await again.getByRole('button', { name: 'Yes, remove' }).click();
	await expect(page.getByRole('status')).toContainText('back to Upcoming');
	await page.keyboard.press('Escape');
	await expect(status(page)).toHaveText('Upcoming');
});
