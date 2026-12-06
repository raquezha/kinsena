// Screenshots + smoke for Add to payday and post-create title edit.
// Run: npx playwright test e2e/payday-add-shots.test.ts --project=payday-add-shots
import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { clearToasts, markSalaryIn, sheet, signIn } from './support/app.ts';

const OUT = '.e2e-artifacts/payday-add-shots';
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

test('captures Add to payday and title edit sheets', async ({ page }) => {
	test.setTimeout(120_000);
	mkdirSync(OUT, { recursive: true });

	await page.setViewportSize(LAYOUTS[0]);
	await signIn(page);
	await expect(page.getByRole('heading', { level: 1, name: 'November 15' })).toBeVisible();

	// Seed expected salary so Add-to-payday has a baseline to bump.
	let cycle = await openThisPayday(page);
	await cycle.getByLabel('Expected salary').fill('75,000');
	await cycle.getByRole('button', { name: 'Save expected salary' }).click();
	await expect(page.getByRole('status')).toContainText('Expected salary saved');
	await expect(cycle).toBeHidden();
	await clearToasts(page);

	cycle = await openThisPayday(page);
	await expect(cycle.getByLabel('Title')).toBeVisible();
	await cycle.getByLabel('Title').scrollIntoViewIfNeeded();
	await shot(page, '01-mobile-this-payday-title');

	await cycle.getByLabel('Title').fill('13th month mid');
	await cycle.getByRole('button', { name: 'Save title' }).click();
	await expect(page.getByRole('status')).toContainText('Title saved');
	await expect(page.getByRole('heading', { level: 1, name: '13th month mid' })).toBeVisible();
	await expect(cycle).toBeHidden();
	await clearToasts(page);
	await shot(page, '02-mobile-title-saved');

	cycle = await openThisPayday(page);
	await cycle.getByRole('link', { name: 'Add to this payday' }).click();
	const addSheet = sheet(page, 'Add to payday');
	await expect(addSheet).toBeVisible();
	await expect(addSheet.getByText(/is currently ₱75,000\.00|has no salary set yet/)).toBeVisible();
	await shot(page, '03-mobile-add-to-payday');

	await expect(addSheet.getByLabel('Came from')).toHaveValue('salary');
	await addSheet.getByLabel('Amount to add').fill('25,000');
	await addSheet.getByLabel('Came from').fill('13th month');
	await addSheet.getByRole('button', { name: 'Add to salary' }).click();
	await expect(page.getByRole('status')).toContainText('Added to salary');
	await expect(addSheet).toBeHidden();
	await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText('₱100,000.00');
	await expect(page.getByText('+₱25,000.00 — 13th month')).toBeVisible();
	await clearToasts(page);
	await shot(page, '04-mobile-after-add-expected');

	// Create a one-off so the picker shows current + upcoming/other.
	cycle = await openThisPayday(page);
	await cycle.getByRole('link', { name: 'Add a one-off payday' }).click();
	const other = sheet(page, 'New payday');
	await expect(other).toBeVisible();
	await other.getByLabel('Title').fill('Bonus day');
	await other.getByLabel('Date', { exact: true }).fill('2026-11-20');
	await other.getByLabel(/Expected salary/).fill('10,000');
	await other.getByRole('button', { name: 'Create payday' }).click();
	await expect(page.getByRole('status')).toContainText('Payday added');
	await clearToasts(page);

	await page.goto('/');
	await expect(page.getByRole('navigation', { name: 'Paydays' }).getByRole('link')).toHaveCount(3);

	cycle = await openThisPayday(page);
	await cycle.getByRole('link', { name: 'Add to this payday' }).click();
	const multi = sheet(page, 'Add to payday');
	await expect(multi).toBeVisible();
	await expect(multi.getByRole('group', { name: 'Payday' })).toBeVisible();
	await shot(page, '05-mobile-add-to-payday-picker');

	await multi.getByRole('radio', { name: 'Bonus day' }).check();
	await expect(multi.getByText('Bonus day is currently ₱10,000.00')).toBeVisible();
	await expect(multi.getByLabel('Came from')).toHaveValue('salary');
	await multi.getByLabel('Amount to add').fill('5,000');
	await multi.getByLabel('Came from').fill('other job');
	await multi.getByRole('button', { name: 'Add to salary' }).click();
	await expect(page.getByRole('status')).toContainText('Added to salary');
	await clearToasts(page);

	// Switch to the one-off and confirm the bumped expected amount + source line.
	await page
		.getByRole('navigation', { name: 'Paydays' })
		.getByRole('link', { name: 'Bonus day' })
		.click();
	await expect(page.getByRole('heading', { level: 1, name: 'Bonus day' })).toBeVisible();
	await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText('₱15,000.00');
	await expect(page.getByText('+₱5,000.00 — other job')).toBeVisible();
	await shot(page, '06-mobile-bonus-day-bumped');

	// Received path: bump received salary on the renamed mid-month payday.
	await page
		.getByRole('navigation', { name: 'Paydays' })
		.getByRole('link', { name: '13th month mid' })
		.click();
	await markSalaryIn(page, '');
	await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText('₱100,000.00');

	cycle = await openThisPayday(page);
	await cycle.getByRole('link', { name: 'Add to this payday' }).click();
	const receivedAdd = sheet(page, 'Add to payday');
	await expect(receivedAdd).toBeVisible();
	await expect(receivedAdd.getByText('13th month mid is currently ₱100,000.00')).toBeVisible();
	await shot(page, '07-mobile-add-to-received');

	await receivedAdd.getByLabel('Amount to add').fill('13,000');
	// Leave Came from at default "salary".
	await receivedAdd.getByRole('button', { name: 'Add to salary' }).click();
	await expect(page.getByRole('status')).toContainText('Added to salary');
	await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText('₱113,000.00');
	await expect(page.getByText('+₱13,000.00 — salary')).toBeVisible();
	await clearToasts(page);
	await shot(page, '08-mobile-after-add-received');

	// Desktop: title field + add sheet with picker.
	await page.setViewportSize(LAYOUTS[1]);
	await page.goto('/');
	await expect(page.getByRole('heading', { level: 1, name: '13th month mid' })).toBeVisible();
	const desktopCycle = await openThisPayday(page);
	await desktopCycle.getByLabel('Title').scrollIntoViewIfNeeded();
	await shot(page, '09-desktop-this-payday-title');
	await desktopCycle.getByRole('link', { name: 'Add to this payday' }).click();
	await expect(sheet(page, 'Add to payday')).toBeVisible();
	await shot(page, '10-desktop-add-to-payday');
});
