import { expect, test } from '@playwright/test';
import { nav, signIn } from './support/app.ts';

test('shows the pay rule, holidays, and a full-year calendar', async ({ page }) => {
	await signIn(page);
	await expect(page.getByRole('heading', { level: 1, name: 'November 15' })).toBeVisible();
	await expect(page.getByText(/Arrives Fri Nov 13/)).toBeVisible();
	await expect(page.getByText(/moved from Sun Nov 15/)).toBeVisible();

	await nav(page, 'Settings').click();
	await expect(page.getByRole('heading', { name: 'Pay rule' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'View the full-year pay calendar' })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Holidays' })).toBeVisible();
	await page.locator('summary.year-summary', { hasText: '2026' }).click();
	await expect(page.getByText('Bonifacio Day').first()).toBeVisible();

	await page.getByRole('link', { name: 'View the full-year pay calendar' }).click();
	await expect(page.getByRole('heading', { name: 'Pay calendar' })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'November 2026' })).toBeVisible();
	await expect(page.getByText('Scheduled November 15')).toBeVisible();
	await expect(page.getByText('Arrives November 13')).toBeVisible();
	await expect(page.getByText('Scheduled November 30')).toBeVisible();
	await expect(page.getByText('Arrives November 27')).toBeVisible();
});

test('disabling when the day is non-working keeps paydays on scheduled dates', async ({ page }) => {
	await signIn(page);
	await nav(page, 'Settings').click();
	await expect(page.getByRole('heading', { name: 'Pay rule' })).toBeVisible();

	const toggle = page.getByRole('switch', { name: 'When the day is non-working' });
	await expect(toggle).toBeVisible();
	await expect(toggle).toHaveAttribute('aria-checked', 'true');

	await toggle.click();
	await expect(toggle).toHaveAttribute('aria-checked', 'false');
	await expect(page.getByText(/Non-working day shifting is disabled/)).toBeVisible();

	await page.getByRole('button', { name: 'Save pay rule' }).click();
	await expect(page.getByText('Pay rule saved')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Holidays' })).toHaveCount(0);

	await page.getByRole('link', { name: 'View the full-year pay calendar' }).click();
	await expect(page.getByRole('heading', { name: 'Pay calendar' })).toBeVisible();
	await expect(page.getByText('Scheduled November 15')).toBeVisible();
	await expect(page.getByText('Arrives on the scheduled day').first()).toBeVisible();
	await expect(page.getByText('Arrives November 13')).toHaveCount(0);
});

test('changing pay rule dates reschedules open paydays and keeps exactly 2 active paydays without orphans', async ({
	page
}) => {
	await signIn(page);
	await nav(page, 'Settings').click();
	await expect(page.getByRole('heading', { name: 'Pay rule' })).toBeVisible();

	// Set pay days of the month to 2, 17
	const input = page.locator('input[name="daysOfMonth"]');
	await input.fill('2, 17');

	// Ensure "When the day is non-working" is unchecked
	const toggle = page.getByRole('switch', { name: 'When the day is non-working' });
	if ((await toggle.getAttribute('aria-checked')) === 'true') {
		await toggle.click();
	}
	await expect(toggle).toHaveAttribute('aria-checked', 'false');

	// Save
	await page.getByRole('button', { name: 'Save pay rule' }).click();
	await expect(page.getByText('Pay rule saved')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Holidays' })).toHaveCount(0);

	// Navigate to Active page
	await nav(page, 'Active').click();
	await expect(page.getByRole('heading', { level: 1 })).toBeVisible();

	// Verify that the switcher has exactly 2 paydays (not 4)
	const switcher = page.locator('nav.switcher a.chip');
	await expect(switcher).toHaveCount(2);

	// Capture screenshot showing exactly 2 active paydays
	await page.screenshot({ path: '/tmp/active-paydays-fixed.png', fullPage: false });

	// Restore default pay rule so subsequent tests in the suite have clean 15, 30 state
	await nav(page, 'Settings').click();
	const restoreInput = page.locator('input[name="daysOfMonth"]');
	await restoreInput.fill('15, 30');
	const restoreToggle = page.getByRole('switch', { name: 'When the day is non-working' });
	if ((await restoreToggle.getAttribute('aria-checked')) === 'false') {
		await restoreToggle.click();
	}
	await page.getByRole('button', { name: 'Save pay rule' }).click();
	await expect(page.getByText('Pay rule saved')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Holidays' })).toHaveCount(0);
});
