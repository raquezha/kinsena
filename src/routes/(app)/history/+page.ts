import { api } from '#lib/client/api.ts';
import { resolveBrandsBatch, withDestinationBrands } from '#lib/client/brands.ts';
import type { ActivityEvent } from '#lib/domain/activity.ts';
import type { Payday } from '#lib/domain/models.ts';
import { summarize } from '#lib/domain/summary.ts';
import type { ActivePaydayDetail } from '../+page.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ parent, fetch }) => {
	const { destinations } = await parent();
	const [closed, activity, icons] = await Promise.all([
		api.get<Payday[]>('/api/v1/paydays?closed=true', fetch),
		api.get<ActivityEvent[]>('/api/v1/activity?limit=100', fetch),
		resolveBrandsBatch(destinations.map((d) => d.name))
	]);

	const details = await Promise.all(
		closed.map((p) => api.get<ActivePaydayDetail>(`/api/v1/paydays/${p.id}`, fetch))
	);

	return {
		paydays: details.map((d) => {
			const summary = summarize(d.payday, d.items);
			if (d.incomes.length > 0) {
				summary.salary = d.incomes.reduce((sum, entry) => sum + entry.amount, 0);
			}
			return { ...d, summary, arrivalNote: d.arrivalNote ?? null };
		}),
		reopenableId: closed[0]?.id ?? null,
		activity,
		destinations: withDestinationBrands(destinations, icons)
	};
};
