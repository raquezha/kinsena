import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { addDefault, addItem, nav, openItem, row, sheet, signIn } from './support/app.ts';

async function expectNoSeriousViolations(page: Page, where: string): Promise<void> {
	const results = await new AxeBuilder({ page }).analyze();
	const serious = results.violations.filter(
		(violation) => violation.impact === 'critical' || violation.impact === 'serious'
	);
	expect(serious, where).toEqual([]);
}

test.describe.configure({ mode: 'serial' });

test.beforeEach(async ({ page }) => {
	await signIn(page);
});

test('copies defaults into the upcoming payday and tracks planned amounts', async ({ page }) => {
	await addDefault(page, 'Rent', '12,000');
	await addDefault(page, 'Electricity');
	await page.goto('/');
	// EVERY monthly total splits across mid + end (₱12,000 → ₱6,000 here).
	await expect(row(page, 'Rent')).toContainText('₱6,000.00');
	await expect(row(page, 'Electricity')).toContainText('Set amount');
	await expect(page.getByRole('note')).toContainText('1 amount missing');

	await addItem(page, 'Groceries', '10,538.91 + 3403');
	await expect(row(page, 'Groceries')).toContainText('₱13,941.91');
	const summary = page.getByRole('region', { name: 'Payday summary' });
	await expect(summary).toContainText('₱19,941.91');
});

test('enters routing mode, decides amounts, and marks items routed with undo', async ({ page }) => {
	test.setTimeout(60_000);
	await page.getByRole('link', { name: 'Add money in' }).first().click();
	const dialog = sheet(page, 'Add money in');
	await dialog.getByRole('radio', { name: 'Other' }).check();
	await dialog.getByLabel('Amount').fill('30,000');
	await dialog.getByLabel('What was it?').fill('13th month pay');
	await dialog.getByRole('button', { name: 'Add money in' }).click();
	const plan = sheet(page, 'Proposed split');
	await expect(plan).toBeVisible();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText('Money in');
	await expect(plan.getByText(/Full:|Minimum:|Skip:/).first()).toBeVisible();
	for (const scheme of ['light', 'dark'] as const) {
		await page.emulateMedia({ colorScheme: scheme });
		await expectNoSeriousViolations(page, `proposed split (${scheme})`);
	}
	const rentChoices = plan.getByRole('group', { name: 'Decision for Rent' });
	await rentChoices.getByRole('button', { name: 'Skip' }).click();
	await expect(plan.getByText('Skip: set by you')).toBeVisible();
	await rentChoices.getByRole('button', { name: 'Pay full' }).click();
	await expect(plan.getByText('Full: set by you')).toBeVisible();
	await plan.getByRole('button', { name: 'Approve all' }).click();
	await expect(plan).toBeHidden();
	await expect(page.getByRole('status')).toContainText('Plan approved');
	// Decision chips live in the item sheet — cards stay uniform for drag.
	const rentSheet = await openItem(page, 'Rent');
	await expect(rentSheet.getByRole('button', { name: 'Pay full' })).toHaveClass(/active/);
	await rentSheet.getByRole('link', { name: 'Close' }).click();
	await expect(rentSheet).toBeHidden();
	await expect(page.getByRole('region', { name: 'Payday summary' })).toContainText(/remaining/i);
	await expect(
		page.getByRole('region', { name: 'Payday summary' }).getByText('Left to route')
	).toBeVisible();
	if (test.info().project.name !== 'desktop') {
		const progress = page.getByLabel('Routing progress');
		await expect(progress).toBeVisible();
		await expect(progress).toContainText(/remaining/i);
		await expect(progress).toContainText('Left to route');
	}

	await page.getByRole('button', { name: /^(Pay full and )?Mark Rent routed$/i }).click();
	await expect(page.getByRole('region', { name: /^Routed/ })).toContainText('Rent');
	const undo = page.getByRole('status').getByRole('button', { name: 'Undo' }).last();
	await undo.focus();
	await page.waitForTimeout(16_000);
	await expect(undo).toBeVisible();
	await undo.click();
	await expect(
		page.getByRole('button', { name: /^(Pay full and )?Mark Rent routed$/i })
	).toBeVisible();

	if (!test.info().project.use.hasTouch) {
		await page.getByRole('button', { name: /^(Pay full and )?Mark Rent routed$/i }).click();
		await expect(page.getByRole('region', { name: /^Routed/ })).toContainText('Rent');
		await page.keyboard.press('Control+z');
		await expect(
			page.getByRole('button', { name: /^(Pay full and )?Mark Rent routed$/i })
		).toBeVisible();
	}

	const electricSheet = await openItem(page, 'Electricity');
	await electricSheet.getByLabel('Full amount').fill('2,450.5');
	await electricSheet.getByRole('button', { name: 'Save' }).click();
	await expect(electricSheet).toBeHidden();
	await expect(row(page, 'Electricity')).toContainText('₱2,450.50');
	await expect(page.getByRole('note')).toHaveCount(0);

	await page.reload();
	await expect(row(page, 'Electricity')).toContainText('₱2,450.50');

	const varianceSheet = await openItem(page, 'Electricity');
	await varianceSheet.getByRole('button', { name: 'Custom' }).click();
	const customDialog = sheet(page, 'Custom amount');
	await expect(customDialog).toBeVisible();
	await customDialog.getByLabel('Amount').fill('2,000');
	await customDialog.getByRole('button', { name: 'Save' }).click();
	await expect(customDialog).toBeHidden();
	await expect(row(page, 'Electricity')).toContainText('₱450.50 under full');
	await expect(row(page, 'Rent')).not.toContainText(/under full|over full/);

	const resetSheet = await openItem(page, 'Electricity');
	await resetSheet.getByRole('button', { name: 'Pay full' }).click();
	await expect(resetSheet).toBeHidden();
	await expect(row(page, 'Electricity')).toContainText('₱2,450.50');
	await expect(row(page, 'Electricity')).not.toContainText(/under full|over full/);
});

test('rejects an invalid amount without closing the editor', async ({ page }) => {
	const dialog = await openItem(page, 'Groceries');
	await dialog.getByLabel('Full amount').fill('abc');
	await dialog.getByRole('button', { name: 'Save' }).click();
	await expect(dialog.getByRole('alert')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(dialog).toBeHidden();
});

test('skips an item and offers to move it to the next payday', async ({ page }) => {
	const itemSheet = await openItem(page, 'Groceries');
	await itemSheet.getByRole('button', { name: 'Skip' }).click();
	const dialog = sheet(page, /Skip Groceries/);
	await expect(dialog).toBeVisible();
	await dialog.getByRole('button', { name: 'Skip this payday' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('region', { name: /^Skipped/ })).toContainText('Groceries');
});

test('deletes an item and restores it with undo', async ({ page }) => {
	const dialog = await openItem(page, 'Electricity');
	await dialog.getByRole('button', { name: 'Delete' }).click();
	await dialog.getByRole('button', { name: 'Yes, delete item' }).click();
	await expect(row(page, 'Electricity')).toHaveCount(0);
	await page.getByRole('status').getByRole('button', { name: 'Undo' }).last().click();
	await expect(row(page, 'Electricity')).toContainText('₱2,450.50');
	await page.reload();
	await expect(row(page, 'Electricity')).toBeVisible();
});

test('finishes a payday into read-only history and reopens it', async ({ page }) => {
	test.setTimeout(60_000);
	await page.getByRole('link', { name: /Salary, note and finish/i }).click();
	const cycle = sheet(page, 'This payday');
	await cycle.getByRole('button', { name: 'Finish payday' }).click();
	const review = sheet(page, 'Before you finish');
	await expect(review).toBeVisible();
	await expect(cycle).toBeHidden();
	await expect(review.getByText('Groceries')).toBeVisible();
	await expect(review.getByRole('button', { name: 'Move to next payday' }).first()).toBeVisible();
	for (const scheme of ['light', 'dark'] as const) {
		await page.emulateMedia({ colorScheme: scheme });
		await expectNoSeriousViolations(page, `finish check (${scheme})`);
	}
	await review.getByRole('button', { name: 'Finish anyway' }).click();
	await review.getByRole('button', { name: 'Yes, finish anyway' }).click();
	await expect(review).toBeHidden();
	await nav(page, 'History').click();
	await expect(page.getByRole('button', { name: /Copy .* summary/ })).toBeVisible();
	await page.getByRole('button', { name: 'Activity log' }).click();
	const activity = page.getByRole('dialog', { name: 'Activity log' });
	await expect(activity.getByText(/^Finished /).first()).toBeVisible();
	await activity.getByRole('link', { name: 'Close' }).click();
	const openStatement = page.getByRole('button', {
		name: /Open statement for (November 15|October 15)/
	});
	await openStatement.click();
	const ledger = page.getByRole('region', { name: /Statement for (November 15|October 15)/ });
	await expect(ledger.getByText('Rent', { exact: true })).toBeVisible();
	// Reopen navigates away and remounts the sheet — wait for URL with the click.
	await Promise.all([
		page.waitForURL(/\/$/),
		ledger.getByRole('button', { name: 'Reopen payday' }).click()
	]);
	await expect(
		page.getByRole('heading', { level: 1, name: /November 15|October 15/ })
	).toBeVisible();
});

test('changes the currency symbol', async ({ page }) => {
	await nav(page, 'Settings').click();
	await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible();
	await page.getByRole('radio', { name: /\$ USD/ }).check();
	await expect(page.getByRole('status')).toContainText('Currency updated');
	await nav(page, 'Active').click();
	await expect(row(page, 'Rent')).toContainText('$6,000.00');
});
