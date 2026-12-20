import type { CurrencyCode } from '../../domain/currency.ts';
import { everyPaydayShares } from '../../domain/every-split.ts';
import { FUND_FROM_LABELS } from '../../domain/fund-from.ts';
import type { TemplateItem } from '../../domain/models.ts';
import { formatMoney } from '../../domain/money.ts';

export interface TemplateAmountParts {
	primary: string;
	secondary?: string;
}

export function templateAmountParts(
	template: TemplateItem,
	currency: CurrencyCode
): TemplateAmountParts {
	if (template.defaultAmount === null) return { primary: 'Varies' };
	const monthly = formatMoney(template.defaultAmount, currency);
	if (template.fundFrom !== 'EVERY') return { primary: monthly };
	if (template.installmentPerPayday && template.installmentCount !== null) {
		return { primary: `${monthly}/payday`, secondary: 'Every payday' };
	}
	const { mid, end } = everyPaydayShares(template.defaultAmount);
	const secondary =
		mid === end
			? `${formatMoney(mid, currency)} each`
			: `${formatMoney(mid, currency)} mid · ${formatMoney(end, currency)} end`;
	return { primary: `${monthly}/mo`, secondary };
}

export function templateScheduleLabel(template: TemplateItem): string {
	const base =
		template.fundFrom === 'EVERY' && template.installmentPerPayday && template.installmentCount
			? 'Every payday'
			: FUND_FROM_LABELS[template.fundFrom];
	const parts = [base];
	if (template.dueDay) parts.push(`Due day ${template.dueDay}`);
	return parts.join(' · ');
}
