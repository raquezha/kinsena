import { expect, test } from '@playwright/test';
import {
	addItem,
	ensureEmptyOpenList,
	markRouted,
	markSalaryIn,
	row,
	signIn
} from './support/app.ts';

test('routing on one device updates another without reloading', async ({
	page,
	browser,
	baseURL
}) => {
	await signIn(page);
	await ensureEmptyOpenList(page);
	await addItem(page, 'Sync test item', '100');
	await markSalaryIn(page, '1000');

	const otherContext = await browser.newContext({ baseURL });
	try {
		const other = await otherContext.newPage();
		await signIn(other);
		await expect(row(other, 'Sync test item')).toBeVisible();
		await page.waitForTimeout(1000);
		await markRouted(page, 'Sync test item');
		await expect(other.getByRole('region', { name: /^Routed/ })).toContainText('Sync test item', {
			timeout: 10_000
		});
	} finally {
		await otherContext.close();
	}
});
