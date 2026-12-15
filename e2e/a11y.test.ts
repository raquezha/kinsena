import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { signIn } from './support/app.ts';

async function expectNoSeriousViolations(page: Page, where: string): Promise<void> {
	const results = await new AxeBuilder({ page }).analyze();
	const serious = results.violations.filter(
		(violation) => violation.impact === 'critical' || violation.impact === 'serious'
	);
	expect(serious, where).toEqual([]);
}

test('background dots respect reduced motion and do not block controls', async ({ page }) => {
	await page.emulateMedia({ reducedMotion: 'reduce' });
	await page.goto('/login');
	const dots = await page.evaluate(() => {
		const style = getComputedStyle(document.body, '::before');
		return {
			animation: style.animationName,
			pointerEvents: style.pointerEvents,
			background: style.backgroundImage
		};
	});
	expect(dots.animation).toBe('none');
	expect(dots.pointerEvents).toBe('none');
	expect(dots.background).toContain('radial-gradient');
	await expect(page.getByRole('button', { name: 'Sign in' })).toBeEnabled();
});

test('login and signed-in pages meet axe serious contrast and a11y checks', async ({ page }) => {
	for (const scheme of ['light', 'dark'] as const) {
		await page.emulateMedia({ colorScheme: scheme });
		await page.goto('/login');
		await expect(page.getByRole('button', { name: 'Sign in' })).toBeVisible();
		await expectNoSeriousViolations(page, `/login (${scheme})`);

		await signIn(page);
		await expect(page.getByRole('heading', { level: 1 })).toBeVisible();

		for (const path of ['/', '/history', '/defaults', '/settings', '/calendar']) {
			await page.goto(path);
			await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible();
			await expectNoSeriousViolations(page, `${path} (${scheme})`);
			// The Refresh button lives only on the Active (home) screen.
			// Count DOM presence: the button is hidden by CSS from tablet width up.
			await expect(page.locator('button[aria-label="Refresh"]')).toHaveCount(path === '/' ? 1 : 0);
		}
		await page.context().clearCookies();
	}
});
