import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { clearToasts, sheet, signIn } from './support/app.ts';

test.beforeEach(async ({ page }) => {
	await signIn(page);
});

async function openAdd(page: Page): Promise<Locator> {
	await page.goto('/defaults');
	await page.getByRole('link', { name: 'Add item' }).click();
	const dialog = sheet(page, 'New saved item');
	await expect(dialog).toBeVisible();
	return dialog;
}

async function openEdit(page: Page, name: string): Promise<Locator> {
	await page.goto('/defaults');
	await page.getByRole('link', { name: `Edit ${name}`, exact: true }).click();
	const dialog = sheet(page, name);
	await expect(dialog).toBeVisible();
	return dialog;
}

async function save(page: Page, dialog: Locator, button: string): Promise<void> {
	await dialog.getByRole('button', { name: button }).click();
	await expect(dialog).toBeHidden();
	await clearToasts(page);
}

function previewRow(dialog: Locator, label: string): Locator {
	return dialog.getByRole('row', { name: new RegExp(`^${label}`) });
}

async function remove(page: Page, name: string): Promise<void> {
	const dialog = await openEdit(page, name);
	await dialog.getByRole('button', { name: 'Remove from defaults' }).click();
	await dialog.getByRole('button', { name: 'Yes, remove it' }).click();
	await expect(dialog).toBeHidden();
}

test('enters Every payday amounts per payday and previews each payday', async ({ page }) => {
	test.setTimeout(90_000);
	const add = await openAdd(page);

	// Per payday is the default for Every payday.
	await expect(add.getByRole('radio', { name: 'Per payday' })).toBeChecked();
	await expect(add.getByRole('textbox', { name: /^Amount per payday/ })).toBeVisible();
	await expect(add.getByText('Type an amount to see what lands on each payday.')).toBeVisible();

	await add.getByLabel('Name').fill('UX Internet');
	await add.getByRole('textbox', { name: /^Amount per payday/ }).fill('1,000');
	await expect(previewRow(add, 'Mid-month')).toContainText(/[₱$]1,000\.00/);
	await expect(previewRow(add, 'Month-end')).toContainText(/[₱$]1,000\.00/);
	await expect(previewRow(add, 'Per month')).toContainText(/[₱$]2,000\.00/);
	await expect(add.getByRole('columnheader', { name: 'Minimum' })).toHaveCount(0);

	await add.getByRole('textbox', { name: /^Minimum per payday/ }).fill('250');
	await expect(add.getByRole('columnheader', { name: 'Minimum' })).toBeVisible();
	await expect(previewRow(add, 'Mid-month')).toContainText(/[₱$]250\.00/);
	await expect(previewRow(add, 'Per month')).toContainText(/[₱$]500\.00/);

	// Switching to per month keeps the typed numbers and re-splits them.
	await add.getByRole('radio', { name: 'Per month' }).check();
	await expect(add.getByRole('textbox', { name: /^Amount per month/ })).toHaveValue('1,000');
	await expect(previewRow(add, 'Mid-month')).toContainText(/[₱$]500\.00/);
	await expect(previewRow(add, 'Per month')).toContainText(/[₱$]1,000\.00/);
	await add.getByRole('radio', { name: 'Per payday' }).check();

	await add.getByLabel('Add to open paydays if missing').uncheck();
	await save(page, add, 'Save item');
	await expect(page.getByText(/[₱$]1,000\.00 per payday/)).toBeVisible();
	await expect(page.getByText(/[₱$]2,000\.00 per month/)).toBeVisible();

	// Editing reopens per payday with the stored monthly halved.
	const edit = await openEdit(page, 'UX Internet');
	await expect(edit.getByRole('radio', { name: 'Per payday' })).toBeChecked();
	await expect(edit.getByRole('textbox', { name: /^Amount per payday/ })).toHaveValue('1,000.00');
	await expect(edit.getByRole('textbox', { name: /^Minimum per payday/ })).toHaveValue('250.00');
	await edit.getByRole('textbox', { name: /^Amount per payday/ }).fill('1,200');
	await expect(previewRow(edit, 'Per month')).toContainText(/[₱$]2,400\.00/);
	await save(page, edit, 'Save');
	await expect(page.getByText(/[₱$]1,200\.00 per payday/)).toBeVisible();
	await expect(page.getByText(/[₱$]2,400\.00 per month/)).toBeVisible();

	await remove(page, 'UX Internet');
});

test('enters Every payday amounts per month and handles an odd cent', async ({ page }) => {
	test.setTimeout(90_000);
	const add = await openAdd(page);
	await add.getByLabel('Name').fill('UX Odd');
	await add.getByRole('radio', { name: 'Per month' }).check();
	await add.getByRole('textbox', { name: /^Amount per month/ }).fill('2,000.01');
	await expect(previewRow(add, 'Mid-month')).toContainText(/[₱$]1,000\.00/);
	await expect(previewRow(add, 'Month-end')).toContainText(/[₱$]1,000\.01/);
	await expect(previewRow(add, 'Per month')).toContainText(/[₱$]2,000\.01/);
	await expect(add.getByText(/month-end takes the extra cent/)).toBeVisible();

	// Per payday entries are always even, so no odd-cent note appears.
	await add.getByRole('radio', { name: 'Per payday' }).check();
	await expect(previewRow(add, 'Month-end')).toContainText(/[₱$]2,000\.01/);
	await expect(add.getByText(/extra cent/)).toHaveCount(0);
	await add.getByRole('radio', { name: 'Per month' }).check();

	await add.getByRole('textbox', { name: /^Amount per month/ }).fill('abc');
	await expect(add.getByRole('alert').filter({ hasText: /amount/i })).toBeVisible();
	await add.getByRole('textbox', { name: /^Amount per month/ }).fill('2,000.01');

	await add.getByLabel('Add to open paydays if missing').uncheck();
	await save(page, add, 'Save item');
	await expect(page.getByText(/[₱$]1,000\.00 mid · [₱$]1,000\.01 end/)).toBeVisible();
	await expect(page.getByText(/[₱$]2,000\.01 per month/)).toBeVisible();

	// An odd monthly total reopens per month so no cent is rounded away.
	const edit = await openEdit(page, 'UX Odd');
	await expect(edit.getByRole('radio', { name: 'Per month' })).toBeChecked();
	await expect(edit.getByRole('textbox', { name: /^Amount per month/ })).toHaveValue('2,000.01');
	await save(page, edit, 'Save');
	await expect(page.getByText(/[₱$]2,000\.01 per month/)).toBeVisible();

	await remove(page, 'UX Odd');
});

test('single-slot and installment defaults keep their own amount fields', async ({ page }) => {
	test.setTimeout(90_000);
	const add = await openAdd(page);
	await expect(add.getByRole('radio', { name: 'Per payday' })).toBeVisible();

	await add.getByLabel('Installments (optional)').fill('6');
	await expect(add.getByRole('radio', { name: 'Per payday' })).toHaveCount(0);
	await expect(add.getByRole('textbox', { name: /^Default amount/ })).toBeVisible();
	await add.getByLabel('Installments (optional)').fill('');

	await add.getByRole('radio', { name: 'Mid-month' }).check();
	await expect(add.getByRole('radio', { name: 'Per payday' })).toHaveCount(0);
	await expect(add.getByRole('textbox', { name: /^Default amount/ })).toBeVisible();
	await expect(add.getByRole('textbox', { name: /^Minimum$/ })).toBeVisible();
	await add.getByLabel('Name').fill('UX Mid rent');
	await add.getByRole('textbox', { name: /^Default amount/ }).fill('12,000');
	await add.getByLabel('Add to open paydays if missing').uncheck();
	await save(page, add, 'Save item');
	await expect(page.getByText(/^[₱$]12,000\.00$/)).toBeVisible();
	await expect(page.getByText(/[₱$]12,000\.00 per payday/)).toHaveCount(0);

	await remove(page, 'UX Mid rent');
});

test('Every payday sheets pass axe checks', async ({ page }) => {
	const add = await openAdd(page);
	await add.getByRole('textbox', { name: /^Amount per payday/ }).fill('1,000');
	await add.getByRole('textbox', { name: /^Minimum per payday/ }).fill('250');
	await expect(previewRow(add, 'Per month')).toBeVisible();
	const results = await new AxeBuilder({ page }).analyze();
	const serious = results.violations.filter(
		(violation) => violation.impact === 'critical' || violation.impact === 'serious'
	);
	expect(serious).toEqual([]);
});
