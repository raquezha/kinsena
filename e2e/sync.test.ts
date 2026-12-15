import { expect, test } from '@playwright/test';
import {
	addItem,
	ensureEmptyOpenList,
	markRouted,
	markSalaryIn,
	openItem,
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
		await expect(other.getByRole('status').filter({ hasText: 'Live sync connected' })).toBeVisible({
			timeout: 20_000
		});
		await expect(row(other, 'Sync test item')).toBeVisible();
		await page.waitForTimeout(1000);
		await markRouted(page, 'Sync test item');
		await expect(other.getByRole('region', { name: /^Routed/ })).toContainText('Sync test item', {
			timeout: 10_000
		});

		const editor = await openItem(other, 'Sync test item');
		await editor.getByLabel('Full amount').fill('123');
		await page.getByRole('button', { name: 'Mark Sync test item not routed' }).click();
		await expect(editor.getByLabel('Full amount')).toHaveValue('123');
		await editor.getByRole('link', { name: 'Close' }).click();
		await expect(other.getByRole('list', { name: 'To route' })).toContainText('Sync test item', {
			timeout: 10_000
		});
		await otherContext.setOffline(true);
		await expect(
			other.getByRole('status').filter({ hasText: 'Live sync disconnected' })
		).toBeVisible({
			timeout: 20_000
		});
		await otherContext.setOffline(false);
		await expect(other.getByRole('status').filter({ hasText: 'Live sync connected' })).toBeVisible({
			timeout: 20_000
		});
	} finally {
		await otherContext.close();
	}
});
