import { api } from '#lib/client/api.ts';
import {
	pickTemplateBrandName,
	resolveBrandsBatch,
	withDestinationBrands
} from '#lib/client/brands.ts';
import type { Payday, RouteItem } from '#lib/domain/models.ts';
import { compactSyncAll } from '#lib/domain/payday-sync-lines.ts';
import { diffPaydayWithTemplates } from '#lib/domain/payday-sync.ts';
import type { PageLoad } from './$types';

interface PaydayDetail {
	payday: Payday;
	items: RouteItem[];
}

export const load: PageLoad = async ({ parent, fetch }) => {
	const { templates, destinations, openPaydays, currency } = await parent();
	const namesToResolve = [
		...destinations.map((d) => d.name),
		...templates.map((t) => pickTemplateBrandName(t) ?? '')
	].filter(Boolean);
	const icons = await resolveBrandsBatch(namesToResolve);

	const destNames = new Map(destinations.map((d) => [d.id, d.name]));
	const details =
		openPaydays.length === 0
			? []
			: await Promise.all(
					openPaydays.map((payday) =>
						api.get<PaydayDetail>(`/api/v1/paydays/${payday.id}`, fetch)
					)
				);

	const sync = compactSyncAll(
		details.map((detail) => ({
			payday: detail.payday,
			plan: diffPaydayWithTemplates({
				payday: detail.payday,
				items: detail.items,
				templates
			})
		})),
		{
			currency,
			destinationName: (id) => destNames.get(id) ?? 'Unknown destination'
		}
	);

	return {
		sync,
		templates: templates.map((t) => {
			const key = pickTemplateBrandName(t);
			return {
				...t,
				resolvedBrandIcon: key ? (icons[key.trim()] ?? null) : null
			};
		}),
		destinations: withDestinationBrands(destinations, icons)
	};
};
