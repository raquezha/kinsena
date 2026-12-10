import { describe, expect, it } from 'vitest';
import {
	EVERY_AMOUNT_BASIS_LABELS,
	everyEditBasis,
	everyEntryFromMonthly,
	everyEntryPreview,
	everyMonthlyFromEntry,
	isEveryAmountBasis
} from './every-split.ts';
import { MAX_CENTS } from './money.ts';

describe('Every payday amount entry', () => {
	it('knows the two entry bases and their labels', () => {
		expect(isEveryAmountBasis('PER_PAYDAY')).toBe(true);
		expect(isEveryAmountBasis('PER_MONTH')).toBe(true);
		expect(isEveryAmountBasis('WEEKLY')).toBe(false);
		expect(EVERY_AMOUNT_BASIS_LABELS.PER_PAYDAY).toBe('Per payday');
		expect(EVERY_AMOUNT_BASIS_LABELS.PER_MONTH).toBe('Per month');
	});

	it('stores per payday X as a monthly 2X and per month as typed', () => {
		expect(everyMonthlyFromEntry(100_000, 'PER_PAYDAY')).toBe(200_000);
		expect(everyMonthlyFromEntry(100_001, 'PER_PAYDAY')).toBe(200_002);
		expect(everyMonthlyFromEntry(200_001, 'PER_MONTH')).toBe(200_001);
	});

	it('shows stored monthly amounts back in the entry basis', () => {
		expect(everyEntryFromMonthly(200_000, 'PER_PAYDAY')).toBe(100_000);
		expect(everyEntryFromMonthly(200_000, 'PER_MONTH')).toBe(200_000);
		expect(everyEntryFromMonthly(200_001, 'PER_MONTH')).toBe(200_001);
	});

	it('opens per payday only when no cent would be lost', () => {
		expect(everyEditBasis([200_000, 40_000])).toBe('PER_PAYDAY');
		expect(everyEditBasis([200_000, null])).toBe('PER_PAYDAY');
		expect(everyEditBasis([null, null])).toBe('PER_PAYDAY');
		expect(everyEditBasis([200_001, null])).toBe('PER_MONTH');
		expect(everyEditBasis([200_000, 40_001])).toBe('PER_MONTH');
	});

	it('previews a per payday entry as equal shares and a doubled monthly total', () => {
		expect(everyEntryPreview('1,000', 'PER_PAYDAY')).toEqual({
			status: 'ok',
			mid: 100_000,
			end: 100_000,
			monthly: 200_000
		});
		expect(everyEntryPreview('500 + 500.25', 'PER_PAYDAY')).toMatchObject({
			mid: 100_025,
			end: 100_025,
			monthly: 200_050
		});
	});

	it('previews a per month entry with the odd cent on month-end', () => {
		expect(everyEntryPreview('2,000', 'PER_MONTH')).toEqual({
			status: 'ok',
			mid: 100_000,
			end: 100_000,
			monthly: 200_000
		});
		expect(everyEntryPreview('2,000.01', 'PER_MONTH')).toEqual({
			status: 'ok',
			mid: 100_000,
			end: 100_001,
			monthly: 200_001
		});
		expect(everyEntryPreview('0.01', 'PER_MONTH')).toMatchObject({ mid: 0, end: 1, monthly: 1 });
	});

	it('reports blank, invalid and oversized entries without throwing', () => {
		expect(everyEntryPreview('  ', 'PER_PAYDAY')).toEqual({ status: 'blank' });
		expect(everyEntryPreview('abc', 'PER_PAYDAY')).toMatchObject({ status: 'invalid' });
		expect(everyEntryPreview('1'.repeat(300), 'PER_MONTH')).toMatchObject({ status: 'invalid' });
		const half = String(Math.floor(MAX_CENTS / 2) / 100 + 1);
		expect(everyEntryPreview(half, 'PER_PAYDAY')).toEqual({
			status: 'invalid',
			message: 'Amount is too large'
		});
		expect(everyEntryPreview(half, 'PER_MONTH')).toMatchObject({ status: 'ok' });
	});
});
