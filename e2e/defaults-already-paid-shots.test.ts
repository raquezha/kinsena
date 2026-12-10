// Screenshots for Defaults already-paid installments vs monthly-split.
// Run: npm run build && npx playwright test --project=defaults-already-paid-shots
import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { clearToasts, sheet, signIn } from './support/app.ts';

const OUT = '.e2e-artifacts/defaults-already-paid-shots';
const LAYOUTS = [
	{ name: 'mobile', width: 390, height: 844 },
	{ name: 'desktop', width: 1440, height: 900 }
] as const;

async function shot(page: Page, name: string): Promise<void> {
	await clearToasts(page);
	await page.waitForTimeout(250);
	await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: false, animations: 'disabled' });
}

test('captures Defaults already-paid and split contrast', async ({ page }) => {
	test.setTimeout(120_000);
	mkdirSync(OUT, { recursive: true });

	await page.setViewportSize(LAYOUTS[0]);
	await signIn(page);

	await page.goto('/defaults');
	await expect(page.getByRole('heading', { name: 'Defaults' })).toBeVisible();

	await page.getByRole('link', { name: 'Add item' }).click();
	const addSheet = sheet(page, 'New saved item');
	await expect(addSheet).toBeVisible();
	await expect(addSheet.getByText('Already paid')).toHaveCount(0);
	await expect(addSheet.getByText('Monthly amount', { exact: true })).toBeVisible();
	await shot(page, '01-mobile-add-sheet-split-default');

	await addSheet.getByLabel('Name').fill('Phone plan');
	await addSheet.getByRole('textbox', { name: /^Monthly amount/ }).fill('3,000');
	await addSheet.getByLabel('Installments (optional)').fill('21');
	await expect(addSheet.getByText('Already paid')).toBeVisible();
	await expect(addSheet.getByText('Default amount', { exact: true })).toBeVisible();
	await expect(
		addSheet.getByText(/Installment \+ Every payday uses the full amount once per month/)
	).toBeVisible();
	await addSheet.getByLabel('Already paid').scrollIntoViewIfNeeded();
	await shot(page, '02-mobile-add-sheet-already-paid-empty');

	await addSheet.getByLabel('Already paid').fill('15');
	await expect(
		addSheet.getByText(/₱45,000\.00 paid of ₱63,000\.00 · ₱18,000\.00 left · Done by \w{3} \d{4}/)
	).toBeVisible();
	await expect(addSheet.getByRole('progressbar', { name: /installments/ })).toHaveAttribute(
		'aria-valuenow',
		'15'
	);
	await shot(page, '03-mobile-add-sheet-already-paid-15');

	await addSheet.getByRole('button', { name: 'Save item' }).click();
	await expect(addSheet).toBeHidden();
	await expect(page.getByText('Phone plan', { exact: true }).first()).toBeVisible();
	await expect(page.getByText(/15 of 21/)).toBeVisible();
	await expect(page.getByRole('progressbar', { name: 'Phone plan installments' })).toHaveAttribute(
		'aria-valuetext',
		'15 of 21 paid'
	);
	await expect(page.getByText(/₱18,000\.00 left · Done by \w{3} \d{4}/)).toBeVisible();
	await clearToasts(page);
	await shot(page, '04-mobile-defaults-list-15-of-21');

	await page.getByRole('link', { name: 'Edit Phone plan', exact: true }).click();
	const edit = sheet(page, 'Phone plan');
	await expect(edit).toBeVisible();
	await expect(edit.getByLabel('Already paid')).toHaveValue('15');
	await expect(edit.getByText(/15 of 21 paid/)).toBeVisible();
	await edit.getByLabel('Already paid').scrollIntoViewIfNeeded();
	await shot(page, '05-mobile-edit-sheet-15-of-21');

	await edit.getByLabel('Already paid').fill('16');
	await edit.getByRole('button', { name: 'Save' }).click();
	await expect(edit).toBeHidden();
	await expect(page.getByText(/16 of 21/)).toBeVisible();
	await clearToasts(page);

	// Contrast: blank installments stay true monthly-split (no Already paid).
	await page.getByRole('link', { name: 'Add item' }).click();
	const splitAdd = sheet(page, 'New saved item');
	await expect(splitAdd).toBeVisible();
	await splitAdd.getByLabel('Name').fill('Internet split');
	await splitAdd.getByRole('textbox', { name: /^Monthly amount/ }).fill('1,700');
	await expect(splitAdd.getByText('Already paid')).toHaveCount(0);
	await expect(splitAdd.getByText(/split evenly across mid-month and month-end/i)).toBeVisible();
	await shot(page, '06-mobile-add-sheet-split-contrast');

	await splitAdd.getByRole('button', { name: 'Save item' }).click();
	await expect(splitAdd).toBeHidden();
	await expect(page.getByText(/₱1,700\.00\/mo · ₱850\.00 each/)).toBeVisible();
	await expect(page.getByText(/16 of 21/)).toBeVisible();
	await clearToasts(page);
	await shot(page, '07-mobile-defaults-list-mixed');

	await page.setViewportSize(LAYOUTS[1]);
	await page.goto('/defaults');
	await expect(page.getByText(/16 of 21/)).toBeVisible();
	await expect(page.getByText(/₱1,700\.00\/mo · ₱850\.00 each/)).toBeVisible();
	await shot(page, '08-desktop-defaults-list-mixed');

	await page.getByRole('link', { name: 'Edit Phone plan', exact: true }).click();
	const desktopEdit = sheet(page, 'Phone plan');
	await expect(desktopEdit).toBeVisible();
	await expect(desktopEdit.getByLabel('Already paid')).toHaveValue('16');
	await desktopEdit.getByLabel('Already paid').scrollIntoViewIfNeeded();
	await shot(page, '09-desktop-edit-sheet-already-paid');

	await page.goto('/defaults');
	await page.getByRole('link', { name: 'Add item' }).click();
	const desktopAdd = sheet(page, 'New saved item');
	await expect(desktopAdd).toBeVisible();
	await desktopAdd.getByLabel('Installments (optional)').fill('6');
	await expect(desktopAdd.getByText('Already paid')).toBeVisible();
	await desktopAdd.getByLabel('Already paid').scrollIntoViewIfNeeded();
	await shot(page, '10-desktop-add-sheet-already-paid');
});
