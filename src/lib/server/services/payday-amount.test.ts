import { describe, expect, it } from 'vitest';
import type { Payday } from '../../domain/models.ts';
import { applySalaryAdd, normalizeCameFrom } from './payday-amount.ts';

const base: Payday = {
	id: 1,
	title: 'Test',
	cadence: 'OTHER',
	scheduledDate: '2026-11-20',
	payDate: '2026-11-20',
	expectedAmount: null,
	receivedAmount: null,
	receivedAt: null,
	note: null,
	isClosed: false
};

describe('payday amount helpers', () => {
	it('normalizes blank came-from to salary and rejects long labels', () => {
		expect(normalizeCameFrom('')).toBe('salary');
		expect(normalizeCameFrom('  ')).toBe('salary');
		expect(normalizeCameFrom('13th month')).toBe('13th month');
		expect(() => normalizeCameFrom('x'.repeat(200))).toThrow('Came from is too long');
	});

	it('treats missing expected or received bases as zero when adding', () => {
		expect(applySalaryAdd(base, '100', 'bonus', 'PHP')).toEqual({
			expectedAmount: 10_000,
			note: '+₱100.00 — bonus'
		});
		expect(applySalaryAdd({ ...base, receivedAt: '2026-11-20' }, '50', 'salary', 'PHP')).toEqual({
			receivedAmount: 5_000,
			note: '+₱50.00 — salary'
		});
	});
});
