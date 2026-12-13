import { describe, expect, it } from 'vitest';
import { formatRouteVariance, resolveCardAmount } from './variance.ts';

describe('formatRouteVariance', () => {
	it('returns null for pending, skipped, or unknown amounts', () => {
		expect(
			formatRouteVariance(
				{ decision: 'PENDING', fullAmountExpr: '1000', fullAmount: 100_000, chosenAmount: 50_000 },
				'PHP'
			)
		).toBeNull();
		expect(
			formatRouteVariance(
				{ decision: 'SKIPPED', fullAmountExpr: '1000', fullAmount: 100_000, chosenAmount: 0 },
				'PHP'
			)
		).toBeNull();
		expect(
			formatRouteVariance(
				{ decision: 'CUSTOM', fullAmountExpr: null, fullAmount: 0, chosenAmount: 50_000 },
				'PHP'
			)
		).toBeNull();
	});

	it('returns null when routed at exact full amount', () => {
		expect(
			formatRouteVariance(
				{ decision: 'FULL', fullAmountExpr: '1000', fullAmount: 100_000, chosenAmount: 100_000 },
				'PHP'
			)
		).toBeNull();
	});

	it('formats under-full variance for minimum or custom routes', () => {
		expect(
			formatRouteVariance(
				{
					decision: 'MINIMUM',
					fullAmountExpr: '10000',
					fullAmount: 1_000_000,
					chosenAmount: 100_000
				},
				'PHP'
			)
		).toBe('₱9,000.00 under full');
	});

	it('formats over-full variance for custom routes', () => {
		expect(
			formatRouteVariance(
				{
					decision: 'CUSTOM',
					fullAmountExpr: '1000',
					fullAmount: 100_000,
					chosenAmount: 130_000
				},
				'USD'
			)
		).toBe('+$300.00 over full');
	});

	it('formats full amount under full when custom chosenAmount is zero', () => {
		expect(
			formatRouteVariance(
				{
					decision: 'CUSTOM',
					fullAmountExpr: '1000',
					fullAmount: 100_000,
					chosenAmount: 0
				},
				'PHP'
			)
		).toBe('₱1,000.00 under full');
	});
});

describe('resolveCardAmount', () => {
	it('uses fullAmount for pending/skipped when known, chosenAmount otherwise', () => {
		expect(
			resolveCardAmount({
				decision: 'PENDING',
				fullAmountExpr: '1000',
				fullAmount: 100_000,
				chosenAmount: 0
			})
		).toBe(100_000);
		expect(
			resolveCardAmount({
				decision: 'SKIPPED',
				fullAmountExpr: null,
				fullAmount: 0,
				chosenAmount: 0
			})
		).toBeNull();
		expect(
			resolveCardAmount({
				decision: 'CUSTOM',
				fullAmountExpr: '1000',
				fullAmount: 100_000,
				chosenAmount: 50_000
			})
		).toBe(50_000);
	});
});
