import { describe, expect, it } from 'vitest';
import { EVERY_PAYDAY_PARTS, spawnAmountFromTemplate, splitAcrossParts } from './every-split.ts';
import { templateFitsPayday } from './fund-from.ts';

describe('EVERY monthly-split edge matrix', () => {
	it('1 cent monthly: mid 0, end 1', () => {
		expect(splitAcrossParts(1, EVERY_PAYDAY_PARTS, 0)).toBe(0);
		expect(splitAcrossParts(1, EVERY_PAYDAY_PARTS, 1)).toBe(1);
	});

	it('3 cents monthly: mid 1, end 2', () => {
		expect(splitAcrossParts(3, EVERY_PAYDAY_PARTS, 0)).toBe(1);
		expect(splitAcrossParts(3, EVERY_PAYDAY_PARTS, 1)).toBe(2);
	});

	it('odd minimum splits independently of full', () => {
		const t = {
			defaultAmount: 200_001,
			minimumAmount: 3,
			fundFrom: 'EVERY' as const,
			installmentCount: null
		};
		expect(spawnAmountFromTemplate(t, 'MID_MONTH')).toEqual({
			fullAmount: 100_000,
			minimumAmount: 1
		});
		expect(spawnAmountFromTemplate(t, 'MONTH_END')).toEqual({
			fullAmount: 100_001,
			minimumAmount: 2
		});
	});

	it('OTHER cadence does not split (and templates do not fit OTHER)', () => {
		const t = {
			defaultAmount: 200_000,
			minimumAmount: 40_000,
			fundFrom: 'EVERY' as const,
			installmentCount: null
		};
		expect(spawnAmountFromTemplate(t, 'OTHER')).toEqual({
			fullAmount: 200_000,
			minimumAmount: 40_000
		});
		expect(
			templateFitsPayday(
				{ fundFrom: 'EVERY', dueDay: null },
				{ cadence: 'OTHER', scheduledDate: '2026-11-20' }
			)
		).toBe(false);
	});
});
