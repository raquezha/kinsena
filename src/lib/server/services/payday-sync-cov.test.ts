import { describe, expect, it } from 'vitest';
import { createServices } from '../container.ts';
import { createTestClock } from '../testing/clock.ts';
import { createMemoryRepositories } from '../testing/memory-repositories.ts';

describe('sync preview rows', () => {
	it('lists a paused default as a delete and a missing one as an add', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((payday) => payday.cadence === 'MID_MONTH')!;
		const rent = services.templates.add({
			name: 'Rent',
			amount: '2,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			applyToOpen: true
		});
		services.templates.toggleActive(rent);
		services.templates.add({
			name: 'Gym',
			amount: '500',
			minimum: '',
			dueDay: '',
			fundFrom: 'MID_MONTH',
			destinationId: null,
			applyToOpen: false
		});
		const preview = services.paydays.syncPreview(mid.id);
		expect(preview.rows.map((row) => `${row.kind}:${row.name}`)).toEqual([
			'delete:Rent',
			'add:Gym'
		]);
	});

	it('shows a destination change by name', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((payday) => payday.cadence === 'MID_MONTH')!;
		const bank = services.destinations.add('BPI', 'ACCOUNT');
		const rent = services.templates.add({
			name: 'Rent',
			amount: '2,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			applyToOpen: true
		});
		services.templates.update(rent, {
			name: 'Rent',
			amount: '2000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: bank
		});
		const preview = services.paydays.syncPreview(mid.id);
		expect(preview.rows[0]).toMatchObject({ kind: 'update', change: 'none → BPI' });
	});
});
