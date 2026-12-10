import { describe, expect, it } from 'vitest';
import { createServices } from '../container.ts';
import { createTestClock } from '../testing/clock.ts';
import { createMemoryRepositories } from '../testing/memory-repositories.ts';
import type { TemplateInput } from './template-service.ts';

const base: TemplateInput = {
	name: 'Internet',
	amount: '',
	minimum: '',
	dueDay: '',
	fundFrom: 'EVERY',
	destinationId: null,
	applyToOpen: false
};

function setup() {
	return createServices(createMemoryRepositories(), 'test-passphrase-16c', createTestClock());
}

describe('Every payday amount basis', () => {
	it('stores per payday amounts and minimums as monthly totals', () => {
		const { templates } = setup();
		const id = templates.add({
			...base,
			amount: '1,000',
			minimum: '250',
			amountBasis: 'PER_PAYDAY'
		});
		const saved = templates.list().find((t) => t.id === id)!;
		expect(saved.defaultAmount).toBe(200_000);
		expect(saved.minimumAmount).toBe(50_000);
	});

	it('accepts sums per payday and keeps blank amounts blank', () => {
		const { templates } = setup();
		const sum = templates.add({ ...base, amount: '400 + 600.50', amountBasis: 'PER_PAYDAY' });
		const blank = templates.add({ ...base, name: 'Water', amountBasis: 'PER_PAYDAY' });
		expect(templates.list().find((t) => t.id === sum)!.defaultAmount).toBe(200_100);
		const water = templates.list().find((t) => t.id === blank)!;
		expect(water.defaultAmount).toBeNull();
		expect(water.minimumAmount).toBeNull();
	});

	it('stores per month amounts as typed, with odd cents intact', () => {
		const { templates } = setup();
		const id = templates.add({ ...base, amount: '2,000.01', amountBasis: 'PER_MONTH' });
		expect(templates.list().find((t) => t.id === id)!.defaultAmount).toBe(200_001);
	});

	it('treats an omitted basis as the stored monthly total', () => {
		const { templates } = setup();
		const id = templates.add({ ...base, amount: '2,000' });
		expect(templates.list().find((t) => t.id === id)!.defaultAmount).toBe(200_000);
	});

	it('ignores the basis for installments and single-slot items', () => {
		const { templates } = setup();
		const installment = templates.add({
			...base,
			name: 'Phone',
			amount: '1,500',
			installmentCount: '6',
			amountBasis: 'PER_PAYDAY'
		});
		const mid = templates.add({
			...base,
			name: 'Rent',
			amount: '12,000',
			fundFrom: 'MID_MONTH',
			amountBasis: 'PER_PAYDAY'
		});
		expect(templates.list().find((t) => t.id === installment)!.defaultAmount).toBe(150_000);
		expect(templates.list().find((t) => t.id === mid)!.defaultAmount).toBe(1_200_000);
	});

	it('updates through the same conversion', () => {
		const { templates } = setup();
		const id = templates.add({ ...base, amount: '300', amountBasis: 'PER_PAYDAY' });
		templates.update(id, { ...base, amount: '1,000', amountBasis: 'PER_PAYDAY' });
		expect(templates.list().find((t) => t.id === id)!.defaultAmount).toBe(200_000);
	});

	it('spawns the per payday amount on both mid-month and month-end', () => {
		const services = setup();
		services.paydays.ensureUpcoming();
		const id = services.templates.add({
			...base,
			amount: '1,000',
			minimum: '250',
			amountBasis: 'PER_PAYDAY',
			applyToOpen: true
		});
		const open = services.paydays.listOpen();
		for (const cadence of ['MID_MONTH', 'MONTH_END']) {
			const payday = open.find((p) => p.cadence === cadence)!;
			const item = services.paydays.view(payday.id).items.find((i) => i.templateId === id)!;
			expect(item.fullAmount).toBe(100_000);
			expect(item.minimumAmount).toBe(25_000);
		}
	});

	it('rejects a per payday amount whose monthly total overflows', () => {
		const { templates } = setup();
		expect(() =>
			templates.add({ ...base, amount: '600,000,000,000', amountBasis: 'PER_PAYDAY' })
		).toThrow(/Invalid amount/);
	});
});
