import { describe, expect, it } from 'vitest';
import {
	EVERY_PAYDAY_PARTS,
	everyPaydayPartIndex,
	everyPaydayShares,
	spawnAmountFromTemplate,
	splitAcrossParts
} from './every-split.ts';

describe('every-split', () => {
	it('indexes mid-month and month-end only', () => {
		expect(everyPaydayPartIndex('MID_MONTH')).toBe(0);
		expect(everyPaydayPartIndex('MONTH_END')).toBe(1);
		expect(everyPaydayPartIndex('OTHER')).toBeNull();
	});

	it('splits cents evenly and preserves the monthly total', () => {
		const monthly = 200_000;
		const mid = splitAcrossParts(monthly, EVERY_PAYDAY_PARTS, 0);
		const end = splitAcrossParts(monthly, EVERY_PAYDAY_PARTS, 1);
		expect(mid).toBe(100_000);
		expect(end).toBe(100_000);
		expect(mid + end).toBe(monthly);
	});

	it('puts remainder cents on the later share', () => {
		const monthly = 200_001;
		const { mid, end } = everyPaydayShares(monthly);
		expect(mid).toBe(100_000);
		expect(end).toBe(100_001);
		expect(mid + end).toBe(monthly);
	});

	it('splits EVERY amounts (installments too); keeps single slots full', () => {
		const every = {
			defaultAmount: 200_000,
			minimumAmount: 40_000,
			fundFrom: 'EVERY' as const
		};
		expect(spawnAmountFromTemplate(every, 'MID_MONTH')).toEqual({
			fullAmount: 100_000,
			minimumAmount: 20_000
		});
		expect(spawnAmountFromTemplate(every, 'MONTH_END')).toEqual({
			fullAmount: 100_000,
			minimumAmount: 20_000
		});

		expect(spawnAmountFromTemplate(every, 'MID_MONTH')).toEqual({
			fullAmount: 100_000,
			minimumAmount: 20_000
		});
		expect(spawnAmountFromTemplate({ ...every, defaultAmount: 800_001 }, 'MONTH_END')).toEqual({
			fullAmount: 400_001,
			minimumAmount: 20_000
		});

		expect(spawnAmountFromTemplate({ ...every, fundFrom: 'MID_MONTH' }, 'MID_MONTH')).toEqual({
			fullAmount: 200_000,
			minimumAmount: 40_000
		});

		expect(
			spawnAmountFromTemplate({ ...every, defaultAmount: null, minimumAmount: null }, 'MID_MONTH')
		).toEqual({ fullAmount: null, minimumAmount: null });
	});
});
