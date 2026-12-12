import type { ResolvedBrandIcon } from '#lib/domain/brand-icon.ts';
import type { Destination, RouteItem, TemplateItem } from '#lib/domain/models.ts';
import { brandKeyFromIcon } from '#lib/domain/template-icon.ts';
import { api } from './api.ts';

export async function resolveBrandsBatch(
	names: string[]
): Promise<Record<string, ResolvedBrandIcon>> {
	const unique = [...new Set(names.map((n) => n.trim()).filter(Boolean))];
	if (unique.length === 0) return {};
	const res = await api.post<{ icons: Record<string, ResolvedBrandIcon> }>(
		'/api/v1/icons/resolve',
		{ names: unique }
	);
	return res.icons;
}

export function pickItemBrandName(item: RouteItem, templates: TemplateItem[]): string | null {
	const brandKey = brandKeyFromIcon(item.icon ?? '');
	if (brandKey) return brandKey;
	if (item.icon) return null;
	const fromName = item.name.trim();
	if (fromName) return fromName;
	if (item.templateId === null) return null;
	const template = templates.find((t) => t.id === item.templateId);
	if (!template) return null;
	const tBrand = brandKeyFromIcon(template.icon ?? '');
	if (tBrand) return tBrand;
	return template.icon ? null : template.name;
}

export function pickTemplateBrandName(template: TemplateItem): string | null {
	const brandKey = brandKeyFromIcon(template.icon ?? '');
	if (brandKey) return brandKey;
	return template.icon ? null : template.name;
}

export function withDestinationBrands<T extends Destination>(
	destinations: T[],
	icons: Record<string, ResolvedBrandIcon>
): (T & { brandIcon: ResolvedBrandIcon | null })[] {
	return destinations.map((d) => ({
		...d,
		brandIcon: icons[d.name.trim()] ?? null
	}));
}
