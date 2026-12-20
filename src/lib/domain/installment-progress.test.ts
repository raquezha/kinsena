import { describe, expect, it } from 'vitest';
import { formatMonthYear } from './calendar.ts';
import {
	finishLabel,
	formatPaydayInstallment,
	installmentProgress,
	installmentProgressFromText,
	templateInstallmentProgress
} from './installment-progress.ts';

const base = {
	amount: 100_000,
	count: 21,
	completed: 15,
	fundFrom: 'EVERY',
	dueDay: null
} as const;

describe('installmentProgress', () => {
	it('computes total, paid, left and percent', () => {
		const p = installmentProgress(base, '2026-12-10');
		expect(p).toMatchObject({
			total: 2_100_000,
			paid: 1_500_000,
			left: 600_000,
			remaining: 6,
			percent: 71
		});
	});

	it('finishes N-1 months after the current month-end for EVERY', () => {
		// December's month-end completes the first payment; 6 left -> May 2027.
		const p = installmentProgress(base, '2026-12-10');
		expect(p.finishDate).toBe('2027-05-31');
		expect(finishLabel(p)).toBe('Done by May 2027');
	});

	it('uses the next month-end for MONTH_END and clamps short months', () => {
		const p = installmentProgress(
			{ ...base, fundFrom: 'MONTH_END', count: 3, completed: 0 },
			'2027-01-31'
		);
		expect(p.finishDate).toBe('2027-03-31');
		const feb = installmentProgress(
			{ ...base, fundFrom: 'MONTH_END', count: 2, completed: 0 },
			'2027-02-10'
		);
		expect(feb.finishDate).toBe('2027-03-31');
		const clamp = installmentProgress(
			{ ...base, fundFrom: 'MID_MONTH', count: 2, completed: 0 },
			'2027-01-16'
		);
		expect(clamp.finishDate).toBe('2027-03-15');
	});

	it('EVERY picks month-end when it comes first', () => {
		const p = installmentProgress({ ...base, count: 2, completed: 0 }, '2026-12-16');
		expect(p.finishDate).toBe('2027-01-31');
	});

	it('BEFORE_DUE follows the funding payday of the due day', () => {
		// Due Jan 20 -> funded Jan 15.
		const p = installmentProgress(
			{ ...base, fundFrom: 'BEFORE_DUE', dueDay: 20, count: 3, completed: 0 },
			'2026-12-20'
		);
		expect(p.finishDate).toBe('2027-03-15');
		// Due day already past this month's funding payday -> starts next month.
		const next = installmentProgress(
			{ ...base, fundFrom: 'BEFORE_DUE', dueDay: 20, count: 1, completed: 0 },
			'2026-12-16'
		);
		expect(next.finishDate).toBe('2027-01-15');
		// No due day falls back to the next payday.
		const none = installmentProgress(
			{ ...base, fundFrom: 'BEFORE_DUE', dueDay: null, count: 1, completed: 0 },
			'2026-12-10'
		);
		expect(none.finishDate).toBe('2026-12-15');
	});

	it('handles fully paid, varying amounts, and clamps bad input', () => {
		const done = installmentProgress({ ...base, completed: 21 }, '2026-12-10');
		expect(done.finishDate).toBeNull();
		expect(finishLabel(done)).toBe('Fully paid');
		const varies = installmentProgress({ ...base, amount: null, completed: 99 }, '2026-12-10');
		expect(varies).toMatchObject({ total: null, paid: null, left: null, completed: 21 });
		const neg = installmentProgress({ ...base, count: 0, completed: -2 }, '2026-12-10');
		expect(neg).toMatchObject({ count: 1, completed: 0, remaining: 1 });
	});
});

describe('installmentProgressFromText', () => {
	const fields = {
		amount: '1,000',
		count: '21',
		completed: '15',
		fundFrom: 'EVERY',
		dueDay: ''
	} as const;

	it('parses live form text', () => {
		const p = installmentProgressFromText(fields, '2026-12-10');
		expect(p).toMatchObject({ total: 2_100_000, completed: 15 });
	});

	it('returns null without a valid count', () => {
		expect(installmentProgressFromText({ ...fields, count: '' }, '2026-12-10')).toBeNull();
		expect(installmentProgressFromText({ ...fields, count: '0' }, '2026-12-10')).toBeNull();
		expect(installmentProgressFromText({ ...fields, count: 'x' }, '2026-12-10')).toBeNull();
	});

	it('treats blank or bad amounts as varying and bad paid as 0', () => {
		const blank = installmentProgressFromText(
			{ ...fields, amount: '', completed: 'x' },
			'2026-12-10'
		);
		expect(blank).toMatchObject({ total: null, completed: 0 });
		const bad = installmentProgressFromText({ ...fields, amount: 'abc' }, '2026-12-10');
		expect(bad?.total).toBeNull();
	});

	it('reads a valid due day only', () => {
		const ok = installmentProgressFromText(
			{ ...fields, fundFrom: 'BEFORE_DUE', dueDay: '20', count: '1', completed: '0' },
			'2026-12-20'
		);
		expect(ok?.finishDate).toBe('2027-01-15');
		const bad = installmentProgressFromText(
			{ ...fields, fundFrom: 'BEFORE_DUE', dueDay: '40', count: '1', completed: '0' },
			'2026-12-10'
		);
		expect(bad?.finishDate).toBe('2026-12-15');
	});
});

describe('formatMonthYear', () => {
	it('formats month and year', () => {
		expect(formatMonthYear('2027-06-30')).toBe('Jun 2027');
	});
});

describe('templateInstallmentProgress', () => {
	it('is null for non-installments and computed otherwise', () => {
		const t = {
			defaultAmount: 100_000,
			installmentCount: null,
			installmentsCompleted: 0,
			fundFrom: 'EVERY',
			dueDay: null
		} as const;
		expect(templateInstallmentProgress(t, '2026-12-10')).toBeNull();
		expect(
			templateInstallmentProgress(
				{ ...t, installmentCount: 21, installmentsCompleted: 15 },
				'2026-12-10'
			)?.left
		).toBe(600_000);
	});

	it('keeps month-end clamps on later short months', () => {
		const p = installmentProgress(
			{ ...base, fundFrom: 'BEFORE_DUE', dueDay: 30, count: 4, completed: 0 },
			'2026-12-10'
		);
		expect(p.finishDate).toBe('2027-03-30');
	});
});

describe('formatPaydayInstallment', () => {
	it('shows completed + 1 for open items and keeps the same number once routed', () => {
		const tpl = { installmentCount: 21, installmentsCompleted: 15, fundFrom: 'MID_MONTH' as const };
		expect(formatPaydayInstallment(tpl, { isDone: false, decision: 'PENDING' }, 'MID_MONTH')).toBe(
			'16 of 21'
		);
		expect(
			formatPaydayInstallment(
				{ ...tpl, installmentsCompleted: 16 },
				{ isDone: true, decision: 'FULL' },
				'MID_MONTH'
			)
		).toBe('16 of 21');
		expect(formatPaydayInstallment(tpl, { isDone: false, decision: 'SKIPPED' }, 'MID_MONTH')).toBe(
			'15 of 21'
		);
		expect(
			formatPaydayInstallment(
				{ installmentCount: null, installmentsCompleted: 0, fundFrom: 'MID_MONTH' },
				{ isDone: false, decision: 'PENDING' },
				'MID_MONTH'
			)
		).toBeNull();
	});

	it('treats Split monthly (EVERY) as 16 (1/2) on mid-month and 16 (2/2) on month-end', () => {
		const every = { installmentCount: 21, installmentsCompleted: 15, fundFrom: 'EVERY' as const };
		expect(
			formatPaydayInstallment(every, { isDone: false, decision: 'PENDING' }, 'MID_MONTH')
		).toBe('16 of 21 (1/2)');
		// Mid-month routed does not increment installmentsCompleted yet, so it stays 16 of 21 (1/2).
		expect(formatPaydayInstallment(every, { isDone: true, decision: 'FULL' }, 'MID_MONTH')).toBe(
			'16 of 21 (1/2)'
		);
		// Month-end open is 16 of 21 (2/2), and once routed (completed=16) stays 16 of 21 (2/2).
		expect(
			formatPaydayInstallment(every, { isDone: false, decision: 'PENDING' }, 'MONTH_END')
		).toBe('16 of 21 (2/2)');
		expect(
			formatPaydayInstallment(
				{ ...every, installmentsCompleted: 16 },
				{ isDone: true, decision: 'FULL' },
				'MONTH_END'
			)
		).toBe('16 of 21 (2/2)');
	});

	it('tracks per-payday EVERY installments on every payday without splitting', () => {
		const progress = installmentProgress(
			{
				amount: 100000,
				count: 21,
				completed: 16,
				fundFrom: 'EVERY',
				dueDay: null,
				perPayday: true
			},
			'2026-12-20'
		);
		// 5 paydays left: Dec 31, Jan 15, Jan 31, Feb 15, Feb 28.
		expect(progress.remaining).toBe(5);
		expect(progress.left).toBe(500000);
		expect(progress.finishDate).toBe('2027-02-28');

		const perPayday = {
			installmentCount: 21,
			installmentsCompleted: 15,
			fundFrom: 'EVERY' as const,
			installmentPerPayday: true
		};
		expect(
			formatPaydayInstallment(perPayday, { isDone: false, decision: 'PENDING' }, 'MID_MONTH')
		).toBe('16 of 21');
		expect(
			formatPaydayInstallment(
				{ ...perPayday, installmentsCompleted: 16 },
				{ isDone: true, decision: 'FULL' },
				'MID_MONTH'
			)
		).toBe('16 of 21');
	});
});
