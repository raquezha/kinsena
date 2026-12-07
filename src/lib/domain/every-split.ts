import type { PaydayCadence } from './cadence.ts';
import type { Cents, TemplateItem } from './models.ts';

/** Scheduled slots EVERY targets: mid-month + month-end. */
export const EVERY_PAYDAY_PARTS = 2;

/** Stable share index so mid + end always sum to the monthly total. */
export function everyPaydayPartIndex(cadence: PaydayCadence): number | null {
	if (cadence === 'MID_MONTH') return 0;
	if (cadence === 'MONTH_END') return 1;
	return null;
}

/** Even cents split; remainder cents land on later parts so shares sum exactly. */
export function splitAcrossParts(total: Cents, parts: number, index: number): Cents {
	if (parts <= 0 || index < 0 || index >= parts) return 0;
	const next = Math.floor((total * (index + 1)) / parts);
	const prev = Math.floor((total * index) / parts);
	return next - prev;
}

/** Mid + end shares for an EVERY monthly total (always sum to `total`). */
export function everyPaydayShares(total: Cents): { mid: Cents; end: Cents } {
	return {
		mid: splitAcrossParts(total, EVERY_PAYDAY_PARTS, 0),
		end: splitAcrossParts(total, EVERY_PAYDAY_PARTS, 1)
	};
}

/**
 * EVERY (non-installment) amounts are monthly totals split across mid + end.
 * Installments and single-slot fund-from keep the stored amount as-is.
 */
export function spawnAmountFromTemplate(
	template: Pick<TemplateItem, 'defaultAmount' | 'minimumAmount' | 'fundFrom' | 'installmentCount'>,
	cadence: PaydayCadence
): { fullAmount: Cents | null; minimumAmount: Cents | null } {
	const split =
		template.fundFrom === 'EVERY' &&
		template.installmentCount === null &&
		everyPaydayPartIndex(cadence) !== null;
	if (!split) {
		return { fullAmount: template.defaultAmount, minimumAmount: template.minimumAmount };
	}
	const index = everyPaydayPartIndex(cadence)!;
	return {
		fullAmount:
			template.defaultAmount === null
				? null
				: splitAcrossParts(template.defaultAmount, EVERY_PAYDAY_PARTS, index),
		minimumAmount:
			template.minimumAmount === null
				? null
				: splitAcrossParts(template.minimumAmount, EVERY_PAYDAY_PARTS, index)
	};
}
