import { describe, expect, it } from 'vitest';
import {
	defaultIncomeSource,
	incomeLabel,
	INCOME_SOURCE_LABELS,
	incomePrefill,
	isIncomeSource,
	salaryPending,
	summarizeIncomes,
	type PaydayIncome
} from './income.ts';

const entry = (
	id: number,
	source: PaydayIncome['source'],
	amount: number,
	receivedAt = '2026-12-10',
	note: string | null = null
): PaydayIncome => ({ id, paydayId: 1, amount, source, note, receivedAt });

describe('money in', () => {
	it('has only Salary and Other sources', () => {
		expect(isIncomeSource('OTHER')).toBe(true);
		expect(isIncomeSource('THIRTEENTH_MONTH')).toBe(false);
		expect(isIncomeSource('GIG')).toBe(false);
		expect(INCOME_SOURCE_LABELS.OTHER).toBe('Other');
	});

	it('labels Other entries with what the user typed', () => {
		expect(incomeLabel({ source: 'SALARY', note: 'ignored' })).toBe('Salary');
		expect(incomeLabel({ source: 'OTHER', note: ' 13th month ' })).toBe('13th month');
		expect(incomeLabel({ source: 'OTHER', note: null })).toBe('Other');
	});

	it('summarizes nothing as not received', () => {
		expect(summarizeIncomes([])).toEqual({
			total: null,
			receivedAt: null,
			salary: 0,
			hasSalary: false,
			lines: []
		});
	});

	it('totals salary, then Other grouped by label, and keeps the earliest date', () => {
		const money = summarizeIncomes([
			entry(1, 'OTHER', 1_000, '2026-12-12', 'Gig'),
			entry(2, 'OTHER', 5_000, '2026-12-08', '13th month'),
			entry(3, 'OTHER', 500, '2026-12-10', 'gig '),
			entry(4, 'SALARY', 70_000, '2026-12-15')
		]);
		expect(money.total).toBe(76_500);
		expect(money.receivedAt).toBe('2026-12-08');
		expect(money.salary).toBe(70_000);
		expect(money.hasSalary).toBe(true);
		expect(money.lines).toEqual([
			{ key: 'SALARY', source: 'SALARY', label: 'Salary', amount: 70_000, count: 1 },
			{ key: 'OTHER:gig', source: 'OTHER', label: 'Gig', amount: 1_500, count: 2 },
			{ key: 'OTHER:13th month', source: 'OTHER', label: '13th month', amount: 5_000, count: 1 }
		]);
	});

	it('defaults to Salary until salary is in, then Other', () => {
		expect(defaultIncomeSource([])).toBe('SALARY');
		expect(defaultIncomeSource([entry(1, 'OTHER', 1, '2026-12-10', '13th month')])).toBe('SALARY');
		expect(defaultIncomeSource([entry(1, 'SALARY', 1)])).toBe('OTHER');
	});

	it('prefills only Salary, only with the expected salary, only once', () => {
		expect(incomePrefill('SALARY', 75_000, [])).toBe(75_000);
		expect(incomePrefill('SALARY', null, [])).toBeNull();
		expect(incomePrefill('OTHER', 75_000, [])).toBeNull();
		expect(incomePrefill('SALARY', 75_000, [entry(1, 'OTHER', 1)])).toBe(75_000);
		expect(incomePrefill('SALARY', 75_000, [entry(1, 'SALARY', 1)])).toBeNull();
	});

	it('reports salary pending only when expected and not yet in', () => {
		const extrasOnly = summarizeIncomes([entry(1, 'OTHER', 5_000, '2026-12-10', '13th month')]);
		expect(salaryPending(75_000, extrasOnly)).toBe(75_000);
		expect(salaryPending(null, extrasOnly)).toBeNull();
		expect(salaryPending(75_000, summarizeIncomes([entry(1, 'SALARY', 1)]))).toBeNull();
	});
});
