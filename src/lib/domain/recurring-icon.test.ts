import { describe, expect, it } from 'vitest';
import { getRecurringIcon } from './recurring-icon.ts';

describe('getRecurringIcon', () => {
	it('matches generic category keywords without brand hardcoding', () => {
		expect(getRecurringIcon('Home internet fiber')).toBe('wifi');
		expect(getRecurringIcon('Electric bill')).toBe('zap');
		expect(getRecurringIcon('HOA dues')).toBe('home');
		expect(getRecurringIcon('Emergency stash')).toBe('piggyBank');
		expect(getRecurringIcon('Litter Sand')).toBe('dog');
		expect(getRecurringIcon('S25 Tempered Glass')).toBe('smartphone');
		expect(getRecurringIcon('Cash On Hand')).toBe('wallet');
		expect(getRecurringIcon('Date')).toBe('utensils');
		expect(getRecurringIcon('Mandate')).toBe('repeat');
	});

	it('falls back to destination kind, then repeat', () => {
		expect(getRecurringIcon('Misc', 'ACCOUNT')).toBe('landmark');
		expect(getRecurringIcon('Misc', 'BILLER')).toBe('receipt');
		expect(getRecurringIcon('Misc')).toBe('repeat');
	});

	it('honors category overrides and ignores brand overrides for category pick', () => {
		expect(getRecurringIcon('Misc', null, 'zap')).toBe('zap');
		expect(getRecurringIcon('Misc', 'ACCOUNT', 'brand:bdo')).toBe('landmark');
	});
});
