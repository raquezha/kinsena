import { api } from '#lib/client/api.ts';
import { yearSchedule } from '#lib/domain/payday-calendar.ts';
import type { Holiday } from '#lib/domain/models.ts';
import type { CalendarRow } from '#lib/server/services/schedule-service.ts';
import type { ApiSettings } from '../+layout.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url, fetch }) => {
	const raw = url.searchParams.get('year');
	const parsed = raw ? Number(raw) : NaN;
	const year = Number.isInteger(parsed) ? parsed : new Date().getFullYear();

	const [settings, holidays, overridesList] = await Promise.all([
		api.get<ApiSettings>('/api/v1/settings', fetch),
		api.get<Holiday[]>('/api/v1/holidays', fetch),
		api.get<{ scheduledDate: string; payDate: string }[]>('/api/v1/pay-overrides', fetch)
	]);

	const overrides: Record<string, string> = {};
	for (const ov of overridesList) overrides[ov.scheduledDate] = ov.payDate;

	const schedule = yearSchedule({
		year,
		rule: settings.payRule,
		holidays,
		overrides
	});
	const entries: CalendarRow[] = schedule.map((slot) => ({
		...slot,
		paydayId: null
	}));

	return {
		calendar: {
			year,
			rule: settings.payRule,
			entries
		}
	};
};
