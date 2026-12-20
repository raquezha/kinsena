import { parseOptionalAmount } from './amount-parser.ts';
import {
	addMonths,
	dueDateInMonth,
	formatMonthYear,
	fromIsoDate,
	fundPaydayDate,
	lastDayOfMonth,
	midMonthOnOrAfter,
	monthEndOnOrAfter,
	toIsoDate
} from './calendar.ts';
import type { FundFrom } from './fund-from.ts';
import type { Cents, TemplateItem } from './models.ts';

export interface InstallmentInput {
	/** Per-payment amount; null when it varies. */
	amount: Cents | null;
	count: number;
	completed: number;
	fundFrom: FundFrom;
	dueDay: number | null;
	/** When true on EVERY, each payday counts as 1 payment instead of splitting 1 monthly payment. */
	perPayday?: boolean;
}

export interface InstallmentProgress {
	count: number;
	completed: number;
	remaining: number;
	/** 0–100, whole percent. */
	percent: number;
	/** Null when the per-payment amount varies. */
	total: Cents | null;
	paid: Cents | null;
	left: Cents | null;
	/** ISO date of the last payment; null when nothing is left. */
	finishDate: string | null;
}

function nextPayday(today: string): string {
	const mid = midMonthOnOrAfter(today);
	const end = monthEndOnOrAfter(today);
	return mid < end ? mid : end;
}

/** First payday that funds a payment under this rule, on or after `today`. */
function firstSlot(fundFrom: FundFrom, dueDay: number | null, today: string): string {
	if (fundFrom === 'MID_MONTH') return midMonthOnOrAfter(today);
	if (fundFrom === 'MONTH_END' || fundFrom === 'EVERY') return monthEndOnOrAfter(today);
	if (fundFrom === 'BEFORE_DUE' && dueDay !== null) {
		const { year, month } = fromIsoDate(today);
		for (const delta of [0, 1]) {
			const target = addMonths(year, month, delta);
			const funding = fundPaydayDate(dueDateInMonth(target.year, target.month, dueDay));
			if (funding >= today) return funding;
		}
	}
	return nextPayday(today);
}

/** Date of the nth (1-based) payment: one per month; a month-end stays a month-end. */
function nthSlot(first: string, n: number): string {
	const { year, month, day } = fromIsoDate(first);
	const target = addMonths(year, month, n - 1);
	const last = lastDayOfMonth(target.year, target.month);
	return toIsoDate({
		...target,
		day: day >= lastDayOfMonth(year, month) ? last : Math.min(day, last)
	});
}

/** Date of the nth (1-based) payment stepping by payday slots (15th and month-end). */
function nthPaydaySlot(first: string, n: number): string {
	let current = first;
	for (let i = 1; i < n; i++) {
		const { year, month, day } = fromIsoDate(current);
		if (day <= 15) {
			current = toIsoDate({ year, month, day: lastDayOfMonth(year, month) });
		} else {
			const next = addMonths(year, month, 1);
			current = toIsoDate({ year: next.year, month: next.month, day: 15 });
		}
	}
	return current;
}

/**
 * Paid / left amounts, progress, and an estimated finish date. Every fund-from
 * mode pays one installment per month (EVERY splits it over mid-month and
 * month-end, and the month-end half completes it), unless `perPayday` is true
 * on EVERY (in which case every payday counts as one installment).
 */
export function installmentProgress(input: InstallmentInput, today: string): InstallmentProgress {
	const count = Math.max(1, Math.floor(input.count));
	const completed = Math.min(Math.max(Math.floor(input.completed), 0), count);
	const remaining = count - completed;
	const total = input.amount === null ? null : input.amount * count;
	const paid = input.amount === null ? null : input.amount * completed;
	const perPayday = input.fundFrom === 'EVERY' && Boolean(input.perPayday);
	const finishDate =
		remaining === 0
			? null
			: perPayday
				? nthPaydaySlot(nextPayday(today), remaining)
				: nthSlot(firstSlot(input.fundFrom, input.dueDay, today), remaining);
	return {
		count,
		completed,
		remaining,
		percent: Math.round((completed / count) * 100),
		total,
		paid,
		left: total === null || paid === null ? null : total - paid,
		finishDate
	};
}

/**
 * Formats `"N of Total"` (or `"N of Total (1/2)"` / `"(2/2)"` for Split monthly `EVERY`)
 * for an active payday checklist item.
 *
 * One installment = one monthly billing cycle. For `EVERY`, the `MID_MONTH` half is
 * part `1/2` (does not increment `installmentsCompleted` yet) and `MONTH_END` is
 * part `2/2` (completes the installment on the backend).
 */
export function formatPaydayInstallment(
	template:
		| Pick<
				TemplateItem,
				'installmentCount' | 'installmentsCompleted' | 'fundFrom' | 'installmentPerPayday'
		  >
		| undefined,
	item: { isDone: boolean; decision: string },
	paydayCadence?: import('./cadence.ts').PaydayCadence
): string | null {
	if (!template || template.installmentCount === null) return null;
	const count = Math.max(1, template.installmentCount);
	const completed = Math.max(0, template.installmentsCompleted);
	const isSplitEvery = template.fundFrom === 'EVERY' && !template.installmentPerPayday;

	if (item.decision === 'SKIPPED' && !item.isDone) {
		return `${Math.min(completed, count)} of ${count}`;
	}

	const serverAlreadyStepped = item.isDone && !(isSplitEvery && paydayCadence === 'MID_MONTH');
	const current = serverAlreadyStepped
		? Math.min(Math.max(completed, 1), count)
		: Math.min(completed + 1, count);

	if (isSplitEvery && paydayCadence) {
		const part = paydayCadence === 'MID_MONTH' ? '1/2' : '2/2';
		return `${current} of ${count} (${part})`;
	}
	return `${current} of ${count}`;
}

/** "Done by Jun 2027", or "Fully paid" when nothing is left. */
export function finishLabel(progress: InstallmentProgress): string {
	return progress.finishDate === null
		? 'Fully paid'
		: `Done by ${formatMonthYear(progress.finishDate)}`;
}

function safeAmount(text: string): Cents | null {
	try {
		return parseOptionalAmount(text);
	} catch {
		return null;
	}
}

function wholeNumber(text: string): number | null {
	const trimmed = text.trim();
	if (!/^\d{1,3}$/.test(trimmed)) return null;
	return Number(trimmed);
}

/**
 * Builds progress from raw form text (live while typing). Null when the count
 * isn't a positive whole number. A blank or unreadable amount means "varies".
 */
export function installmentProgressFromText(
	fields: {
		amount: string;
		count: string;
		completed: string;
		fundFrom: FundFrom;
		dueDay: string;
		perPayday?: boolean;
	},
	today: string
): InstallmentProgress | null {
	const count = wholeNumber(fields.count);
	if (count === null || count < 1) return null;
	const amount = safeAmount(fields.amount);
	const dueDay = wholeNumber(fields.dueDay);
	return installmentProgress(
		{
			amount,
			count,
			completed: wholeNumber(fields.completed) ?? 0,
			fundFrom: fields.fundFrom,
			dueDay: dueDay !== null && dueDay >= 1 && dueDay <= 31 ? dueDay : null,
			perPayday: fields.perPayday
		},
		today
	);
}

/** Progress for a saved item, or null when it isn't an installment plan. */
export function templateInstallmentProgress(
	template: Pick<
		TemplateItem,
		| 'defaultAmount'
		| 'installmentCount'
		| 'installmentsCompleted'
		| 'fundFrom'
		| 'dueDay'
		| 'installmentPerPayday'
	>,
	today: string
): InstallmentProgress | null {
	if (template.installmentCount === null) return null;
	return installmentProgress(
		{
			amount: template.defaultAmount,
			count: template.installmentCount,
			completed: template.installmentsCompleted,
			fundFrom: template.fundFrom,
			dueDay: template.dueDay,
			perPayday: template.installmentPerPayday
		},
		today
	);
}
