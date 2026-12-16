import { expect, test } from '@playwright/test';
import { nav, signIn } from './support/app.ts';
import { E2E_PASSPHRASE } from './support/constants.ts';

test('redirects signed-out visitors to the login page', async ({ page }) => {
	await page.goto('/history');
	await expect(page).toHaveURL(/\/login$/);
	await expect(page.getByRole('heading', { name: 'Kinsena' })).toBeVisible();
});

test('rejects a wrong passphrase with a message', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Passphrase').fill('definitely the wrong passphrase');
	await page.getByRole('button', { name: 'Sign in' }).click();
	await expect(page.getByRole('alert')).toHaveText('That passphrase did not match.');
	await expect(page).toHaveURL(/\/login$/);
});

test('signs in with a strict, HTTP-only session cookie and logs out', async ({ page, context }) => {
	await signIn(page);
	const [cookie] = await context.cookies();
	expect(cookie).toMatchObject({ name: 'kinsena_session', httpOnly: true, sameSite: 'Strict' });

	await nav(page, 'Settings').click();
	await page.getByRole('button', { name: 'Log out' }).click();
	await expect(page).toHaveURL(/\/login$/);
	await page.goto('/');
	await expect(page).toHaveURL(/\/login$/);
});

test('signs in when randomUUID is unavailable on HTTP', async ({ page }) => {
	await page.addInitScript(() => {
		Object.defineProperty(crypto, 'randomUUID', { value: undefined, configurable: true });
	});
	await signIn(page);
	await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible();
});

test('accepts a pasted passphrase for password-manager users', async ({ page, context }) => {
	await context.grantPermissions(['clipboard-read', 'clipboard-write']);
	await page.goto('/login');
	const password = page.getByLabel('Passphrase');
	await expect(password).toHaveAttribute('autocomplete', 'current-password');
	await page.evaluate((value) => navigator.clipboard.writeText(value), E2E_PASSPHRASE);
	await password.focus();
	await page.keyboard.press(process.platform === 'darwin' ? 'Meta+V' : 'Control+V');
	await expect(password).toHaveValue(E2E_PASSPHRASE);
	await page.getByRole('button', { name: 'Sign in' }).click();
	await expect(page).toHaveURL(/\/$/);
});

test('blocks cross-site form posts and unauthenticated actions', async ({ page, request }) => {
	const anonymous = await request.post('/api/v1/paydays', {
		data: { title: 'x', cadence: 'OTHER', scheduledDate: '2026-11-20' }
	});
	expect(anonymous.status()).toBe(401);

	await signIn(page);
	const crossSite = await page.request.post('/api/v1/paydays', {
		data: { title: 'x', cadence: 'OTHER', scheduledDate: '2026-11-20' },
		headers: { origin: 'https://evil.example' }
	});
	expect(crossSite.status()).toBe(403);
});

test('sends security headers', async ({ request }) => {
	const response = await request.get('/login');
	expect(response.headers()).toMatchObject({
		'x-frame-options': 'DENY',
		'x-content-type-options': 'nosniff'
	});
});
