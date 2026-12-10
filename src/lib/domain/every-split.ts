import { parseAmount } from './amount-parser.ts';
import type { PaydayCadence } from './cadence.ts';
import { DomainError } from './errors.ts';
import type { Cents, TemplateItem } from './models.ts';
import { MAX_CENTS } from './money.ts';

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

/** How a user types an Every-payday amount; storage is always the monthly total. */
export const EVERY_AMOUNT_BASES = ['PER_PAYDAY', 'PER_MONTH'] as const;

export type EveryAmountBasis = (typeof EVERY_AMOUNT_BASES)[number];

export const EVERY_AMOUNT_BASIS_LABELS: Record<EveryAmountBasis, string> = {
	PER_PAYDAY: 'Per payday',
	PER_MONTH: 'Per month'
};

export function isEveryAmountBasis(value: string): value is EveryAmountBasis {
	return (EVERY_AMOUNT_BASES as readonly string[]).includes(value);
}

/** Entered cents -> stored monthly total. Per payday X means 2X per month. */
export function everyMonthlyFromEntry(cents: Cents, basis: EveryAmountBasis): Cents {
	return basis === 'PER_PAYDAY' ? cents * EVERY_PAYDAY_PARTS : cents;
}

/**
 * Which basis an existing monthly amount opens in: per payday when every set
 * amount splits exactly in half, otherwise per month so no cent is rounded away.
 */
export function everyEditBasis(monthly: Array<Cents | null>): EveryAmountBasis {
	return monthly.every((cents) => cents === null || cents % EVERY_PAYDAY_PARTS === 0)
		? 'PER_PAYDAY'
		: 'PER_MONTH';
}

/** Stored monthly total -> the number shown in the entry field for `basis`. */
export function everyEntryFromMonthly(monthly: Cents, basis: EveryAmountBasis): Cents {
	return basis === 'PER_PAYDAY' ? Math.floor(monthly / EVERY_PAYDAY_PARTS) : monthly;
}

export interface EveryPreviewAmount {
	mid: Cents;
	end: Cents;
	monthly: Cents;
}

export type EveryPreview =
	| { status: 'blank' }
	| { status: 'invalid'; message: string }
	| ({ status: 'ok' } & EveryPreviewAmount);

/** Live preview of what a typed Every-payday amount becomes (same split as spawning). */
export function everyEntryPreview(text: string, basis: EveryAmountBasis): EveryPreview {
	try {
		const parsed = parseAmount(text);
		if (parsed.expression === '') return { status: 'blank' };
		const monthly = everyMonthlyFromEntry(parsed.cents, basis);
		if (monthly > MAX_CENTS) return { status: 'invalid', message: 'Amount is too large' };
		return { status: 'ok', monthly, ...everyPaydayShares(monthly) };
	} catch (error) {
		if (error instanceof DomainError) return { status: 'invalid', message: error.message };
		throw error;
	}
}
