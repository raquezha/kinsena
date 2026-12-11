// Update current payday with Defaults: confirm dialog preview, then apply.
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
	await page.getByRole('button', { name: 'Update payday' }).click();
	await expect(page.getByText(/already matches your Defaults/)).toBeVisible();
	await expect(page.getByRole('dialog', { name: 'Update November 15 payday?' })).toBeHidden();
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
	await page.getByRole('button', { name: 'Update payday' }).click();
	const dialog = page.getByRole('dialog', { name: 'Update November 15 payday?' });
	await expect(dialog).toBeVisible();
	await expect(dialog.locator('li', { hasText: 'Gym' })).toContainText('removed');
	await expect(dialog.locator('li', { hasText: 'Phone' })).toContainText('₱500.00 → ₱1,500.00');
	await expect(dialog.getByText(/Double-check/)).toHaveCount(0);
	await dialog.getByRole('button', { name: 'Cancel' }).click();
	await expect(dialog).toBeHidden();
	await shot(page, '02-header');

	await page.getByRole('button', { name: 'Update payday' }).click();
	await expect(dialog).toBeVisible();

	const serious = (await new AxeBuilder({ page }).analyze()).violations.filter(
		(violation) => violation.impact === 'critical' || violation.impact === 'serious'
	);
	expect(serious).toEqual([]);
	await shot(page, '03-dialog');
	await shot(page, '11-sheet-short');

	await dialog.getByRole('button', { name: 'Cancel' }).click();
	await expect(dialog).toBeHidden();

	await page.getByRole('button', { name: 'Update payday' }).click();
	await dialog.getByRole('button', { name: 'Update', exact: true }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByText(/Updated .*: 1 updated, 1 deleted/)).toBeVisible();

	await page.goto('/');
	await expect(row(page, 'Gym')).toHaveCount(0);
	await expect(row(page, 'Phone').first()).toBeVisible();
	await page.goto('/defaults');
	await page.getByRole('button', { name: 'Update payday' }).click();
	await expect(page.getByText(/already matches your Defaults/)).toBeVisible();
});

test('long list keeps the Update button pinned', async ({ page }) => {
	test.setTimeout(180_000);
	mkdirSync(OUT, { recursive: true });
	await page.setViewportSize({ width: 390, height: 844 });
	await signIn(page);

	const names = Array.from(
		{ length: 15 },
		(_, index) => `Bill ${String(index + 1).padStart(2, '0')}`
	);
	for (const name of names) await addDefault(page, name, '1,000');
	for (const name of names) {
		const edit = await editDefault(page, name);
		await edit.getByRole('textbox', { name: /^Monthly amount/ }).fill('2,000');
		await edit.getByRole('button', { name: 'Save' }).click();
		await expect(edit).toBeHidden();
	}
	await clearToasts(page);

	await page.goto('/defaults');
	await page.evaluate(() => window.scrollTo(0, 0));
	await shot(page, '09-header');
	await page.getByRole('button', { name: 'Update payday' }).click();
	const dialog = page.getByRole('dialog', { name: /^Update .* payday\?$/ });
	await expect(dialog).toBeVisible();
	await expect(dialog.locator('li')).toHaveCount(15);

	const update = dialog.getByRole('button', { name: 'Update', exact: true });
	const cancel = dialog.getByRole('button', { name: 'Cancel' });
	await expect(update).toBeInViewport({ ratio: 1 });
	await expect(cancel).toBeInViewport({ ratio: 1 });
	const before = await update.boundingBox();
	await dialog.locator('li').last().scrollIntoViewIfNeeded();
	await expect(update).toBeInViewport({ ratio: 1 });
	const after = await update.boundingBox();
	expect(after?.y).toBeCloseTo(before?.y ?? -1, 0);
	await expect(dialog.locator('li').last()).toBeInViewport();
	await shot(page, '10-sheet-long');
	await cancel.click();
	await expect(dialog).toBeHidden();
});
