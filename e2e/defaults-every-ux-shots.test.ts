// Screenshots for the Every payday per payday / per month amount entry.
// Run: npm run build && npx playwright test --project=defaults-every-ux-shots
import { expect, test, type Locator, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { addDefault, clearToasts, sheet, signIn } from './support/app.ts';

const OUT = '.e2e-artifacts/defaults-every-ux-shots';
const LAYOUTS = [
	{ name: 'mobile', width: 390, height: 844 },
	{ name: 'desktop', width: 1440, height: 900 }
] as const;

/** Centers the preview table in the scrolling sheet. */
async function showPreview(sheetDialog: Locator): Promise<void> {
	await sheetDialog.locator('table').evaluate((el) => el.scrollIntoView({ block: 'center' }));
}

async function shot(page: Page, name: string): Promise<void> {
	await clearToasts(page);
	await page.waitForTimeout(250);
	await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: false, animations: 'disabled' });
}

test('captures Every payday add sheet, edit sheet and defaults list', async ({ page }) => {
	test.setTimeout(180_000);
	mkdirSync(OUT, { recursive: true });

	for (const layout of LAYOUTS) {
		const prefix = layout.name;
		await page.setViewportSize(layout);
		await signIn(page);

		await page.goto('/defaults');
		await expect(page.getByRole('heading', { name: 'Defaults' })).toBeVisible();

		// Add sheet: empty, then filled with a minimum.
		await page.getByRole('link', { name: 'Add item' }).click();
		const add = sheet(page, 'New saved item');
		await expect(add).toBeVisible();
		await shot(page, `${prefix}-01-add-sheet-empty`);

		const name = layout.name === 'mobile' ? 'Internet' : 'Electricity';
		await add.getByLabel('Name').fill(name);
		await add.getByRole('textbox', { name: /^Amount per payday/ }).fill('1,000');
		await add.getByRole('textbox', { name: /^Minimum per payday/ }).fill('250');
		await expect(add.getByRole('row', { name: /^Per month/ })).toContainText('₱2,000.00');
		await shot(page, `${prefix}-02-add-sheet-per-payday`);
		await showPreview(add);
		await shot(page, `${prefix}-03-add-sheet-preview`);

		// Per month with an odd cent.
		await add.getByRole('radio', { name: 'Per month' }).check();
		await add.getByRole('textbox', { name: /^Amount per month/ }).fill('2,000.01');
		await add.getByRole('textbox', { name: /^Minimum per month/ }).fill('');
		await expect(add.getByText(/extra cent/)).toBeVisible();
		await showPreview(add);
		await shot(page, `${prefix}-04-add-sheet-per-month-odd-cent`);

		await add.getByRole('radio', { name: 'Per payday' }).check();
		await add.getByRole('textbox', { name: /^Amount per payday/ }).fill('1,000');
		await add.getByRole('textbox', { name: /^Minimum per payday/ }).fill('250');
		await add.getByRole('button', { name: 'Save item' }).click();
		await expect(add).toBeHidden();
		await clearToasts(page);

		// A second item typed per month with an odd cent, plus a mid-month item.
		await addDefault(page, `${name} odd`, '2,000.01');
		await addDefault(page, `${name} rent`, '12,000');
		const rent = sheet(page, `${name} rent`);
		await page.getByRole('link', { name: `Edit ${name} rent`, exact: true }).click();
		await rent.getByRole('radio', { name: 'Mid-month' }).check();
		await rent.getByRole('textbox', { name: /^Default amount/ }).fill('12,000');
		await rent.getByRole('button', { name: 'Save' }).click();
		await expect(rent).toBeHidden();
		await clearToasts(page);

		await page.goto('/defaults');
		await expect(page.getByText('₱1,000.00 per payday').first()).toBeVisible();
		await expect(page.getByText('₱1,000.00 mid · ₱1,000.01 end').first()).toBeVisible();
		await shot(page, `${prefix}-05-defaults-list`);

		// Edit sheet reopens per payday, with the preview.
		await page.getByRole('link', { name: `Edit ${name}`, exact: true }).click();
		const edit = sheet(page, name);
		await expect(edit.getByRole('radio', { name: 'Per payday' })).toBeChecked();
		await expect(edit.getByRole('textbox', { name: /^Amount per payday/ })).toHaveValue('1,000.00');
		await shot(page, `${prefix}-06-edit-sheet-top`);
		await showPreview(edit);
		await shot(page, `${prefix}-07-edit-sheet-preview`);
		await page.context().clearCookies();
	}
});
