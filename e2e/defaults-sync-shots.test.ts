// Sync current payday with Defaults: confirm dialog preview, then apply.
// Run: npm run build && npx playwright test --project=defaults-sync-shots
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { addDefault, clearToasts, row, sheet, signIn } from './support/app.ts';

const OUT = '.e2e-artifacts/defaults-sync-shots';

async function shot(page: Page, name: string): Promise<void> {
	await clearToasts(page);
	await page.waitForTimeout(250);
	await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: false, animations: 'disabled' });
}

async function editDefault(page: Page, name: string): Promise<ReturnType<typeof sheet>> {
	await page.goto('/defaults');
	await page.getByRole('link', { name: `Edit ${name}`, exact: true }).click();
	const edit = sheet(page, name);
	await expect(edit).toBeVisible();
	return edit;
}

test('sync previews drift, then updates and deletes after confirm', async ({ page }) => {
	test.setTimeout(120_000);
	mkdirSync(OUT, { recursive: true });
	await page.setViewportSize({ width: 390, height: 844 });
	await signIn(page);

	await addDefault(page, 'Gym', '2,000');
	await addDefault(page, 'Phone', '1,000');
	await page.goto('/defaults');
	await page.getByRole('button', { name: 'Sync' }).click();
	await expect(page.getByText(/Already in sync with/)).toBeVisible();
	await expect(page.getByRole('dialog', { name: 'Sync current payday?' })).toBeHidden();
	await clearToasts(page);

	// Gym -> Month end (no longer fits the mid-month payday); Phone -> bigger amount.
	const gym = await editDefault(page, 'Gym');
	await gym.getByRole('radio', { name: 'Month end' }).scrollIntoViewIfNeeded();
	await gym.getByRole('radio', { name: 'Month end' }).check();
	await gym.getByRole('button', { name: 'Save' }).click();
	await expect(gym).toBeHidden();
	const phone = await editDefault(page, 'Phone');
	await phone.getByRole('textbox', { name: /^Monthly amount/ }).fill('3,000');
	await phone.getByRole('button', { name: 'Save' }).click();
	await expect(phone).toBeHidden();
	await clearToasts(page);

	await page.goto('/defaults');
	await page.getByRole('button', { name: 'Sync' }).click();
	const dialog = page.getByRole('dialog', { name: 'Sync current payday?' });
	await expect(dialog).toBeVisible();
	await expect(dialog.getByText('This will be deleted')).toBeVisible();
	await expect(dialog.getByText('This will update')).toBeVisible();
	await expect(dialog.getByText(/No longer fits this payday/)).toBeVisible();
	await expect(dialog.getByText('Amount: ₱500.00 → ₱1,500.00')).toBeVisible();
	await expect(dialog.getByText(/edit the payday by hand/)).toBeVisible();
	const serious = (await new AxeBuilder({ page }).analyze()).violations.filter(
		(violation) => violation.impact === 'critical' || violation.impact === 'serious'
	);
	expect(serious).toEqual([]);
	await shot(page, '01-mobile-sync-dialog');

	await dialog.getByRole('button', { name: 'Cancel' }).click();
	await expect(dialog).toBeHidden();

	await page.getByRole('button', { name: 'Sync' }).click();
	await dialog.getByRole('button', { name: 'Sync 2 changes' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByText(/Synced .*: 1 updated, 1 deleted/)).toBeVisible();

	await page.goto('/');
	await expect(row(page, 'Gym')).toHaveCount(0);
	await expect(row(page, 'Phone').first()).toBeVisible();
	await page.goto('/defaults');
	await page.getByRole('button', { name: 'Sync' }).click();
	await expect(page.getByText(/Already in sync with/)).toBeVisible();
});
