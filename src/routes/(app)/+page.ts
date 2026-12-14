import { api } from '#lib/client/api.ts';
import {
	pickItemBrandName,
	resolveBrandsBatch,
	withDestinationBrands
} from '#lib/client/brands.ts';
import { computeFinishIssues, type FinishIssue } from '#lib/domain/finish.ts';
import type { PaydayIncome } from '#lib/domain/income.ts';
import {
	hasKnownAmount,
	isReceived,
	type Holiday,
	type Payday,
	type RouteItem
} from '#lib/domain/models.ts';
import { arrivalReason } from '#lib/domain/payday-calendar.ts';
import { proposePlan } from '#lib/domain/planner.ts';
import type { PaydaySummary } from '#lib/domain/summary.ts';
import type { ApiSettings } from './+layout.ts';
import type { PageLoad } from './$types';

export interface ActivePaydayDetail {
	payday: Payday;
	incomes: PaydayIncome[];
	items: RouteItem[];
	summary: PaydaySummary;
	arrivalNote: string | null;
}

export const load: PageLoad = async ({ parent, url, fetch }) => {
	const { openPaydays, destinations, templates } = await parent();
	const raw = url.searchParams.get('p');
	const preferredId = raw && Number.isInteger(Number(raw)) ? Number(raw) : null;

	const selected =
		(preferredId !== null ? openPaydays.find((p) => p.id === preferredId) : undefined) ??
		openPaydays[0] ??
		null;

	const [detail, settings, holidays] = await Promise.all([
		selected
			? api.get<ActivePaydayDetail>(`/api/v1/paydays/${selected.id}`, fetch)
			: Promise.resolve(null),
		api.get<ApiSettings>('/api/v1/settings', fetch),
		api.get<Holiday[]>('/api/v1/holidays', fetch)
	]);

	const next = detail
		? (openPaydays.find((p) => p.scheduledDate > detail.payday.scheduledDate) ?? null)
		: null;

	const namesToResolve = [
		...destinations.map((d) => d.name),
		...(detail ? detail.items.map((i) => pickItemBrandName(i, templates) ?? '') : [])
	].filter(Boolean);
	const icons = await resolveBrandsBatch(namesToResolve);

	const moneyIn = detail?.incomes.reduce((total, income) => total + income.amount, 0) ?? 0;
	const plan =
		detail && (detail.incomes.length > 0 || isReceived(detail.payday))
			? proposePlan({
					salary: detail.incomes.length > 0 ? moneyIn : (detail.payday.receivedAmount ?? null),
					items: detail.items.map((item) => {
						const dest = destinations.find((d) => d.id === item.destinationId);
						return {
							id: item.id,
							name: item.name,
							destinationName: dest?.name ?? null,
							dueDate: item.dueDate,
							fullAmount: item.fullAmount,
							hasKnownFull: hasKnownAmount(item),
							minimumAmount: item.minimumAmount,
							lastPaidAmount: null,
							lastPaidOn: null,
							sortOrder: item.sortOrder
						};
					}),
					nextPaydayDate: next?.payDate ?? null,
					currency: settings.currency
				})
			: null;

	return {
		active: detail
			? {
					...detail,
					arrivalNote:
						detail.arrivalNote ??
						arrivalReason(
							detail.payday.scheduledDate,
							detail.payday.payDate,
							settings.payRule,
							holidays
						),
					items: detail.items.map((item) => {
						const key = pickItemBrandName(item, templates);
						return {
							...item,
							resolvedBrandIcon: key ? (icons[key.trim()] ?? null) : null
						};
					})
				}
			: null,
		destinations: withDestinationBrands(destinations, icons),
		nextScheduledDate: next?.payDate ?? null,
		plan,
		finishIssues: detail ? computeFinishIssues(detail.items) : ([] as FinishIssue[])
	};
};
