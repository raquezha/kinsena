import { redirect } from '@sveltejs/kit';
import { api, ApiError } from '#lib/client/api.ts';
import { isSidebarCollapsedCookie, SIDEBAR_COLLAPSED_COOKIE } from '#lib/client/sidebar.ts';
import type { CurrencyCode } from '#lib/domain/currency.ts';
import type { Destination, Payday, TemplateItem } from '#lib/domain/models.ts';
import type { PayRule } from '#lib/domain/pay-rule.ts';
import type { LayoutLoad } from './$types';

export interface ApiSettings {
	currency: CurrencyCode;
	midMonthSalary: number | null;
	monthEndSalary: number | null;
	payRule: PayRule;
}

function readSidebarCookie(): boolean {
	if (typeof document === 'undefined') return false;
	for (const part of document.cookie.split(';')) {
		const [k, v] = part.trim().split('=');
		if (k === SIDEBAR_COLLAPSED_COOKIE) return isSidebarCollapsedCookie(v);
	}
	return false;
}

export const load: LayoutLoad = async ({ fetch }) => {
	try {
		await api.get('/api/v1/auth/session', fetch);
	} catch (err) {
		if (err instanceof ApiError && err.status === 401) {
			redirect(303, '/login');
		}
		throw err;
	}

	const [openPaydays, settings, destinations, templates] = await Promise.all([
		api.post<Payday[]>('/api/v1/paydays/ensure-upcoming'),
		api.get<ApiSettings>('/api/v1/settings', fetch),
		api.get<Destination[]>('/api/v1/destinations', fetch),
		api.get<TemplateItem[]>('/api/v1/defaults', fetch)
	]);

	return {
		currency: settings.currency,
		version: __APP_VERSION__,
		openPaydays,
		destinations,
		templates,
		sidebarCollapsed: readSidebarCookie()
	};
};
