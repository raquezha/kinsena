import {
	pickTemplateBrandName,
	resolveBrandsBatch,
	withDestinationBrands
} from '#lib/client/brands.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ parent }) => {
	const { templates, destinations } = await parent();
	const namesToResolve = [
		...destinations.map((d) => d.name),
		...templates.map((t) => pickTemplateBrandName(t) ?? '')
	].filter(Boolean);
	const icons = await resolveBrandsBatch(namesToResolve);

	return {
		sync: null,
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
