import { describe, expect, it } from 'vitest';
import {
	computeMonthRollup,
	formatMonthLabel,
	formatMonthlyReportText,
	monthKeyFromIsoDate
} from './monthly-report.ts';
import type { PaydaySummary } from './summary.ts';

function makeSummary(overrides: Partial<PaydaySummary> = {}): PaydaySummary {
	return {
		salary: 5_000_000,
		plannedMin: 2_000_000,
		plannedFull: 3_500_000,
		routed: 3_200_000,
		leftToRoute: 1_800_000,
		missingCount: 0,
		doneCount: 5,
		pendingCount: 0,
		skippedCount: 1,
		itemCount: 6,
		...overrides
	};
}

describe('monthKeyFromIsoDate & formatMonthLabel', () => {
	it('extracts YYYY-MM and formats readable month label', () => {
		expect(monthKeyFromIsoDate('2026-11-15')).toBe('2026-11');
		expect(formatMonthLabel('2026-11')).toBe('November 2026');
	});

	it('falls back to raw key for invalid month strings', () => {
		expect(formatMonthLabel('invalid')).toBe('invalid');
		expect(formatMonthLabel('2026-13')).toBe('2026-13');
		expect(formatMonthLabel('2026-00')).toBe('2026-00');
	});
});

describe('computeMonthRollup', () => {
	it('aggregates 15th and 30th paydays and computes kept percentage', () => {
		const rollup = computeMonthRollup('2026-11', [
			{
				payday: { title: 'Nov 30, 2026', scheduledDate: '2026-11-30' },
				summary: makeSummary({ salary: 5_000_000, routed: 3_250_000, doneCount: 5, itemCount: 6 })
			},
			{
				payday: { title: 'Nov 15, 2026', scheduledDate: '2026-11-15' },
				summary: makeSummary({ salary: 5_000_000, routed: 3_200_000, doneCount: 5, itemCount: 6 })
			}
		]);

		expect(rollup.label).toBe('November 2026');
		expect(rollup.paydayCount).toBe(2);
		expect(rollup.salaryTotal).toBe(10_000_000);
		expect(rollup.plannedFullTotal).toBe(7_000_000);
		expect(rollup.routedTotal).toBe(6_450_000);
		expect(rollup.keptTotal).toBe(3_550_000);
		expect(rollup.keptPct).toBe(36);
		expect(rollup.doneCount).toBe(10);
		expect(rollup.itemCount).toBe(12);
	});

	it('handles missing salary cleanly without kept percentage', () => {
		const rollup = computeMonthRollup('2026-10', [
			{
				payday: { title: 'Oct 15, 2026', scheduledDate: '2026-10-15' },
				summary: makeSummary({ salary: null, routed: 1_000_000, doneCount: 2, itemCount: 3 })
			}
		]);

		expect(rollup.salaryTotal).toBeNull();
		expect(rollup.keptTotal).toBeNull();
		expect(rollup.keptPct).toBeNull();
	});

	it('handles zero salary and overspent months without dividing by zero', () => {
		const zeroSalary = computeMonthRollup('2026-09', [
			{
				payday: { title: 'Sep 15, 2026', scheduledDate: '2026-09-15' },
				summary: makeSummary({ salary: 0, routed: 500_000, doneCount: 1, itemCount: 2 })
			}
		]);
		expect(zeroSalary.salaryTotal).toBe(0);
		expect(zeroSalary.keptTotal).toBe(-500_000);
		expect(zeroSalary.keptPct).toBeNull();

		const overspent = computeMonthRollup('2026-08', [
			{
				payday: { title: 'Aug 15, 2026', scheduledDate: '2026-08-15' },
				summary: makeSummary({ salary: 1_000_000, routed: 1_200_000, doneCount: 2, itemCount: 2 })
			}
		]);
		expect(overspent.keptTotal).toBe(-200_000);
		expect(overspent.keptPct).toBe(-20);
	});
});

describe('formatMonthlyReportText', () => {
	it('formats chronological plain text summary with kept percentage', () => {
		const rollup = computeMonthRollup('2026-11', [
			{
				payday: { title: 'Nov 30, 2026', scheduledDate: '2026-11-30' },
				summary: makeSummary({ salary: 5_000_000, routed: 3_250_000, doneCount: 5, itemCount: 6 })
			},
			{
				payday: { title: 'Nov 15, 2026', scheduledDate: '2026-11-15' },
				summary: makeSummary({ salary: 5_000_000, routed: 3_200_000, doneCount: 5, itemCount: 6 })
			}
		]);

		expect(formatMonthlyReportText(rollup, 'PHP')).toBe(
			[
				'November 2026',
				'In: ₱100,000.00 | Routed: ₱64,500.00 | Kept: ₱35,500.00 (36%)',
				'Items routed: 10 of 12',
				'- Nov 15, 2026: In ₱50,000.00, Routed ₱32,000.00 (5/6)',
				'- Nov 30, 2026: In ₱50,000.00, Routed ₱32,500.00 (5/6)'
			].join('\n')
		);
	});

	it('omits kept segment when salary is not set', () => {
		const rollup = computeMonthRollup('2026-10', [
			{
				payday: { title: 'Oct 15, 2026', scheduledDate: '2026-10-15' },
				summary: makeSummary({ salary: null, routed: 1_000_000, doneCount: 2, itemCount: 3 })
			}
		]);

		expect(formatMonthlyReportText(rollup, 'USD')).toBe(
			[
				'October 2026',
				'In: Not set | Routed: $10,000.00',
				'Items routed: 2 of 3',
				'- Oct 15, 2026: In Not set, Routed $10,000.00 (2/3)'
			].join('\n')
		);
	});
});
