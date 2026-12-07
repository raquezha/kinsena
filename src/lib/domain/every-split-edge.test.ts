import { describe, expect, it } from 'vitest';
import { EVERY_PAYDAY_PARTS, spawnAmountFromTemplate, splitAcrossParts } from './every-split.ts';
import { createTestClock } from '../server/testing/clock.ts';
import { createMemoryRepositories } from '../server/testing/memory-repositories.ts';
import { createServices } from '../server/container.ts';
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

	it('only end open when applying still gets its half only', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((p) => p.cadence === 'MID_MONTH')!;
		const end = services.paydays.listOpen().find((p) => p.cadence === 'MONTH_END')!;
		services.paydays.receive(mid.id, '75000');
		services.paydays.close(mid.id);
		const id = services.templates.add({
			name: 'Rent',
			amount: '2,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			applyToOpen: true
		});
		expect(services.paydays.view(end.id).items.find((i) => i.templateId === id)!.fullAmount).toBe(
			100_000
		);
	});

	it('editing template amount does not rewrite already spawned items', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((p) => p.cadence === 'MID_MONTH')!;
		const id = services.templates.add({
			name: 'Rent',
			amount: '2,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			applyToOpen: true
		});
		expect(services.paydays.view(mid.id).items.find((i) => i.templateId === id)!.fullAmount).toBe(
			100_000
		);
		services.templates.update(id, {
			name: 'Rent',
			amount: '3,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null
		});
		expect(services.paydays.view(mid.id).items.find((i) => i.templateId === id)!.fullAmount).toBe(
			100_000
		);
	});

	it('blank monthly amount seeds 0 on both slots', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((p) => p.cadence === 'MID_MONTH')!;
		const end = services.paydays.listOpen().find((p) => p.cadence === 'MONTH_END')!;
		const id = services.templates.add({
			name: 'Varies',
			amount: '',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			applyToOpen: true
		});
		expect(services.paydays.view(mid.id).items.find((i) => i.templateId === id)!.fullAmount).toBe(
			0
		);
		expect(services.paydays.view(end.id).items.find((i) => i.templateId === id)!.fullAmount).toBe(
			0
		);
	});

	it('paused EVERY does not spawn', () => {
		const services = createServices(
			createMemoryRepositories(),
			'test-passphrase-16c',
			createTestClock()
		);
		services.paydays.ensureUpcoming();
		const mid = services.paydays.listOpen().find((p) => p.cadence === 'MID_MONTH')!;
		const id = services.templates.add({
			name: 'Paused rent',
			amount: '2,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null,
			applyToOpen: false
		});
		services.templates.toggleActive(id);
		const pulled = services.paydays.applyMissingDefaults(mid.id);
		expect(pulled.added).toBe(0);
		expect(services.paydays.view(mid.id).items.some((i) => i.templateId === id)).toBe(false);
	});
});
