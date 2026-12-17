import { expect, test } from '@playwright/test';
import { signIn } from './support/app.ts';

test('uses the navigation and editor style that fits the viewport', async ({ page }, info) => {
	await signIn(page);
	const navBox = await page.getByRole('navigation', { name: 'Main' }).boundingBox();
	const viewport = page.viewportSize();
	if (!navBox || !viewport) throw new Error('missing layout boxes');

	await page.keyboard.press('n');
	const dialog = page.getByRole('dialog', { name: 'Add an item' });
	await expect(dialog).toBeVisible();
	// Desktop uses `.panel`; mobile uses pure-web-bottom-sheet.
	const surface = dialog.locator('.panel, bottom-sheet.kinsena-sheet').first();
	await expect(surface).toBeVisible();
	await page.waitForTimeout(600);
	const panelBox = await surface.boundingBox();
	if (!panelBox) throw new Error('missing panel box');

	if (info.project.name === 'mobile') {
		// Floating dock: inset from the bottom and side edges (not edge-flush).
		expect(viewport.height - (navBox.y + navBox.height)).toBeGreaterThanOrEqual(8);
		expect(navBox.x).toBeGreaterThanOrEqual(8);
		expect(viewport.width - (navBox.x + navBox.width)).toBeGreaterThanOrEqual(8);
		// Opens at ~70% snap — allow some room under full viewport.
		expect(panelBox.height).toBeGreaterThan(viewport.height * 0.4);
	} else if (info.project.name === 'tablet') {
		expect(navBox.width).toBeLessThan(120);
		const center = panelBox.x + panelBox.width / 2;
		expect(Math.abs(center - viewport.width / 2)).toBeLessThan(2);
	} else {
		expect(navBox.width).toBeGreaterThan(180);
		// Side panel: docked to the right edge (it floats with a small gutter).
		expect(viewport.width - (panelBox.x + panelBox.width)).toBeLessThan(32);
		expect(panelBox.height).toBeGreaterThan(viewport.height * 0.8);
	}
	await page.keyboard.press('Escape');
	await expect(dialog).toBeHidden();
});
