// Screenshots for Defaults monthly total + even split on Every payday.
// Run: npm run build && npx playwright test --project=defaults-split-shots
import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { addDefault, clearToasts, sheet, signIn } from './support/app.ts';

const OUT = '.e2e-artifacts/defaults-split-shots';
const LAYOUTS = [
	{ name: 'mobile', width: 390, height: 844 },
	{ name: 'desktop', width: 1440, height: 900 }
] as const;

async function shot(page: Page, name: string): Promise<void> {
	await clearToasts(page);
	await page.waitForTimeout(250);
	await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: false, animations: 'disabled' });
}

test('captures Defaults monthly-split list and sheets', async ({ page }) => {
	test.setTimeout(120_000);
	mkdirSync(OUT, { recursive: true });

	await page.setViewportSize(LAYOUTS[0]);
	await signIn(page);

	await page.goto('/defaults');
	await expect(page.getByRole('heading', { name: 'Defaults' })).toBeVisible();

	await page.getByRole('link', { name: 'Add item' }).click();
	const addSheet = sheet(page, 'New saved item');
	await expect(addSheet).toBeVisible();
	await expect(addSheet.getByText('Monthly amount', { exact: true })).toBeVisible();
	await expect(addSheet.getByText(/split evenly across mid-month and month-end/i)).toBeVisible();
	await shot(page, '01-mobile-add-sheet-every');

	await addSheet.getByLabel('Name').fill('Internet');
	await addSheet.getByRole('textbox', { name: /^Monthly amount/ }).fill('2,000');
	await addSheet.getByRole('radio', { name: 'Every payday (split monthly)' }).check();
	await shot(page, '02-mobile-add-sheet-filled');

	await addSheet.getByRole('button', { name: 'Save item' }).click();
	await expect(addSheet).toBeHidden();
	await expect(page.getByText('Internet', { exact: true }).first()).toBeVisible();
	await expect(page.getByText(/₱2,000\.00\/mo · ₱1,000\.00 each/)).toBeVisible();
	await clearToasts(page);
	await shot(page, '03-mobile-defaults-list-split');

	// Mid-month only keeps a full (non-split) default amount label.
	await addDefault(page, 'Mid rent', '12,000');
	await page.goto('/defaults');
	const midRow = page.getByRole('listitem').filter({ hasText: 'Mid rent' });
	await midRow.getByRole('link', { name: 'Edit Mid rent', exact: true }).click();
	const midEdit = sheet(page, 'Mid rent');
	await expect(midEdit).toBeVisible();
	await midEdit.getByRole('radio', { name: 'Mid-month' }).scrollIntoViewIfNeeded();
	await midEdit.getByRole('radio', { name: 'Mid-month' }).check();
	await expect(midEdit.getByText('Default amount', { exact: true })).toBeVisible();
	await midEdit.getByRole('button', { name: 'Save' }).click();
	await expect(midEdit).toBeHidden();
	await clearToasts(page);

	await page.getByRole('link', { name: 'Edit Internet', exact: true }).click();
	const edit = sheet(page, 'Internet');
	await expect(edit).toBeVisible();
	await expect(edit.getByText('Monthly amount', { exact: true })).toBeVisible();
	await expect(edit.getByText(/₱1,000\.00 each payday/)).toBeVisible();
	await edit.getByText('Monthly amount', { exact: true }).scrollIntoViewIfNeeded();
	await shot(page, '04-mobile-edit-sheet-split');

	await page.goto('/defaults');
	await expect(page.getByText(/₱2,000\.00\/mo · ₱1,000\.00 each/)).toBeVisible();
	await expect(page.getByText('Mid rent', { exact: true }).first()).toBeVisible();
	await shot(page, '05-mobile-defaults-mixed');

	await page.setViewportSize(LAYOUTS[1]);
	await page.goto('/defaults');
	await expect(page.getByText(/₱2,000\.00\/mo · ₱1,000\.00 each/)).toBeVisible();
	await shot(page, '06-desktop-defaults-list');

	await page.getByRole('link', { name: 'Add item' }).click();
	const desktopAdd = sheet(page, 'New saved item');
	await expect(desktopAdd).toBeVisible();
	await expect(desktopAdd.getByText('Monthly amount', { exact: true })).toBeVisible();
	await shot(page, '07-desktop-add-sheet-every');

	await page.goto('/defaults');
	await page.getByRole('link', { name: 'Edit Internet', exact: true }).click();
	const desktopEdit = sheet(page, 'Internet');
	await expect(desktopEdit).toBeVisible();
	await expect(desktopEdit.getByText(/₱1,000\.00 each payday/)).toBeVisible();
	await shot(page, '08-desktop-edit-sheet-split');
});
