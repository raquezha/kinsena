import { describe, expect, it } from 'vitest';
import { createServices } from '../container.ts';
import { createTestClock } from '../testing/clock.ts';
import { createMemoryRepositories } from '../testing/memory-repositories.ts';

type FundFrom = 'EVERY' | 'MID_MONTH' | 'MONTH_END';

function setup() {
	const repos = createMemoryRepositories();
	const services = createServices(repos, 'test-passphrase-16c', createTestClock());
	services.paydays.ensureUpcoming();
	const mid = services.paydays.listOpen().find((payday) => payday.cadence === 'MID_MONTH')!;
	const template = (name: string, amount: string, fundFrom: FundFrom) =>
		services.templates.add({
			name,
			amount,
			minimum: '',
			dueDay: '',
			fundFrom,
			destinationId: null,
			applyToOpen: true
		});
	const edit = (id: number, patch: { amount?: string; fundFrom?: FundFrom }) => {
		const current = services.templates.list().find((entry) => entry.id === id)!;
		services.templates.update(id, {
			name: current.name,
			amount: patch.amount ?? String(current.defaultAmount! / 100),
			minimum: '',
			dueDay: '',
			fundFrom: patch.fundFrom ?? current.fundFrom,
			destinationId: null
		});
	};
	return { repos, services, mid, template, edit };
}

describe('sync with defaults', () => {
	it('previews nothing when already in sync', () => {
		const { services, mid, template } = setup();
		template('Rent', '2,000', 'EVERY');
		expect(services.paydays.syncPreview(mid.id).count).toBe(0);
	});

	it('deletes, updates and adds exactly the previewed changes and logs them', () => {
		const { services, repos, mid, template, edit } = setup();
		const rent = template('Rent', '2,000', 'EVERY');
		const gym = template('Gym', '500', 'MID_MONTH');
		const old = template('Old', '100', 'MID_MONTH');
		edit(rent, { fundFrom: 'MONTH_END' });
		edit(gym, { amount: '800' });
		services.templates.archive(old);
		repos.templates.add({
			name: 'Fresh',
			defaultAmount: 30_000,
			minimumAmount: null,
			dueDay: null,
			fundFrom: 'MID_MONTH',
			destinationId: null,
			installmentCount: null,
			installmentsCompleted: 0,
			isActive: true,
			icon: null,
			createdAt: 1
		});

		const preview = services.paydays.syncPreview(mid.id);
		expect(preview.deletes.map((line) => line.name).sort()).toEqual(['Old', 'Rent']);
		expect(preview.updates.map((line) => line.name)).toEqual(['Gym']);
		expect(preview.adds.map((line) => line.name)).toEqual(['Fresh']);

		const result = services.paydays.syncWithDefaults(mid.id, preview.signature);
		expect(result).toEqual({ added: 1, updated: 1, deleted: 2 });
		const items = services.paydays.view(mid.id).items;
		expect(items.map((entry) => entry.name).sort()).toEqual(['Fresh', 'Gym']);
		expect(items.find((entry) => entry.name === 'Gym')!.fullAmount).toBe(80_000);
		expect(services.paydays.syncPreview(mid.id).count).toBe(0);
		const log = repos.activity.listRecent(10).map((event) => event.action);
		expect(log).toEqual(expect.arrayContaining(['add', 'update', 'remove']));
	});

	it('refuses a stale preview', () => {
		const { services, mid, template, edit } = setup();
		const rent = template('Rent', '2,000', 'EVERY');
		edit(rent, { fundFrom: 'MONTH_END' });
		const preview = services.paydays.syncPreview(mid.id);
		edit(rent, { fundFrom: 'MID_MONTH' });
		expect(() => services.paydays.syncWithDefaults(mid.id, preview.signature)).toThrow(
			/review the update again/
		);
	});

	it('keeps routed items and refuses a finished payday', () => {
		const { services, mid, template, edit } = setup();
		const rent = template('Rent', '2,000', 'EVERY');
		services.paydays.addIncome(mid.id, { amount: '50,000', source: 'SALARY' });
		const item = services.paydays.view(mid.id).items.find((entry) => entry.templateId === rent)!;
		services.items.decide(item.id, 'FULL');
		edit(rent, { fundFrom: 'MONTH_END' });
		const preview = services.paydays.syncPreview(mid.id);
		expect(preview.count).toBe(0);
		expect(preview.kept).toHaveLength(1);
		services.paydays.close(mid.id);
		expect(() => services.paydays.syncPreview(mid.id)).toThrow(/finished/);
	});
});
