import { describe, expect, it } from 'vitest';
import { createTestClock } from '../testing/clock.ts';
import { createMemoryRepositories } from '../testing/memory-repositories.ts';
import { createServices } from '../container.ts';

describe('EVERY monthly split on spawn', () => {
	it('seeds half the monthly amount on mid-month and month-end', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((payday) => payday.cadence === 'MID_MONTH')!;
		const end = services.paydays.listOpen().find((payday) => payday.cadence === 'MONTH_END')!;

		const id = services.templates.add({
			name: 'Rent',
			amount: '2,000',
			minimum: '400',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			applyToOpen: true
		});

		const midItem = services.paydays.view(mid.id).items.find((item) => item.templateId === id)!;
		const endItem = services.paydays.view(end.id).items.find((item) => item.templateId === id)!;
		expect(midItem.fullAmount).toBe(100_000);
		expect(midItem.minimumAmount).toBe(20_000);
		expect(endItem.fullAmount).toBe(100_000);
		expect(endItem.minimumAmount).toBe(20_000);
		expect(midItem.fullAmount + endItem.fullAmount).toBe(200_000);
	});

	it('splits installment EVERY amounts across both paydays', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((payday) => payday.cadence === 'MID_MONTH')!;
		const end = services.paydays.listOpen().find((payday) => payday.cadence === 'MONTH_END')!;

		const id = services.templates.add({
			name: 'Phone',
			amount: '1,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			installmentCount: '6',
			applyToOpen: true
		});

		const midItem = services.paydays.view(mid.id).items.find((item) => item.templateId === id)!;
		const endItem = services.paydays.view(end.id).items.find((item) => item.templateId === id)!;
		expect(midItem.fullAmount).toBe(50_000);
		expect(endItem.fullAmount).toBe(50_000);
	});
});
