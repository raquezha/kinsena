import { describe, expect, it } from 'vitest';
import { createTestClock } from '../testing/clock.ts';
import { createMemoryRepositories } from '../testing/memory-repositories.ts';
import { createServices } from '../container.ts';

function setup() {
	const repos = createMemoryRepositories();
	const services = createServices(repos, 'test-passphrase-16c', createTestClock());
	services.settings.setSalaries('75,000', '80,000');
	services.paydays.ensureUpcoming();
	const mid = services.paydays.listOpen().find((payday) => payday.cadence === 'MID_MONTH')!;
	return { repos, services, mid };
}

const holiday = {
	date: '2026-10-15',
	name: 'Test Holiday',
	kind: 'NATIONAL' as const,
	createdAt: 1
};

describe('money in before salary', () => {
	it('unlocks routing and the auto-plan with only a 13th month entry', () => {
		const { services, mid } = setup();
		services.items.add({
			paydayId: mid.id,
			name: 'Rent',
			amount: '10,000',
			minimum: '',
			dueDate: '',
			destinationId: null,
			icon: null
		});
		expect(() => services.plans.approve(mid.id, [])).toThrow('Add money in first');
		services.paydays.addIncome(mid.id, { amount: '30,000', source: 'OTHER', note: '13th month' });
		const plan = services.plans.build(mid.id, 'PHP');
		expect(plan.lines).toHaveLength(1);
		expect(plan.total + (plan.leftover ?? 0)).toBe(3_000_000);
		expect(() => services.plans.approve(mid.id, [])).not.toThrow();
	});

	it('still lets the salary pay date move until salary itself is in', () => {
		const { repos, services, mid } = setup();
		services.paydays.addIncome(mid.id, { amount: '30,000', source: 'OTHER', note: '13th month' });
		repos.holidays.add(holiday);
		services.paydays.ensureUpcoming();
		expect(services.paydays.view(mid.id).payday.payDate).toBe('2026-10-14');
		services.paydays.setPayDate(mid.id, '2026-10-13');
		services.schedule.setOverride('2026-10-15', '2026-10-12');
		expect(services.paydays.view(mid.id).payday.payDate).toBe('2026-10-12');
		services.paydays.resetPayDate(mid.id);
		expect(services.paydays.view(mid.id).payday.payDate).toBe('2026-10-14');
		const calendar = services.schedule.calendar(2026);
		expect(calendar.entries.find((entry) => entry.scheduledDate === '2026-10-15')?.payDate).toBe(
			'2026-10-14'
		);

		services.paydays.receive(mid.id, '');
		expect(() => services.paydays.setPayDate(mid.id, '2026-10-12')).toThrow(
			'Paydays with salary in or finished cannot move'
		);
		expect(() => services.schedule.resetOverride('2026-10-15')).toThrow(
			'Paydays with salary in or finished cannot move'
		);
	});

	it('never reschedules or prunes a payday that has money in', () => {
		const { services, mid } = setup();
		services.paydays.addIncome(mid.id, { amount: '2,000', source: 'OTHER', note: 'Sales' });
		services.schedule.setPayRule({
			daysOfMonth: '10, 25',
			shift: 'NEXT',
			weekendDays: '0,6',
			includeNationalHolidays: true,
			includeLocalHolidays: true
		});
		services.paydays.ensureUpcoming();
		expect(services.paydays.view(mid.id).payday.scheduledDate).toBe('2026-10-15');
		expect(services.paydays.incomes(mid.id)).toHaveLength(1);
	});

	it('copies new defaults into extras-only paydays but not ones with salary in', () => {
		const { services, mid } = setup();
		const end = services.paydays.listOpen().find((payday) => payday.cadence === 'MONTH_END')!;
		services.paydays.addIncome(mid.id, { amount: '30,000', source: 'OTHER', note: '13th month' });
		services.paydays.receive(end.id, '');
		services.templates.add({
			name: 'Savings',
			amount: '2,000',
			minimum: '',
			dueDay: '',
			fundFrom: 'EVERY',
			destinationId: null
		});
		const names = (id: number) => services.paydays.view(id).items.map((item) => item.name);
		expect(names(mid.id)).toContain('Savings');
		expect(names(end.id)).not.toContain('Savings');
	});

	it('keeps prior history when a 13th month payday is finished', () => {
		const { services, mid } = setup();
		services.paydays.addIncome(mid.id, { amount: '30,000', source: 'OTHER', note: '13th month' });
		services.paydays.close(mid.id);
		const [closed] = services.paydays.history().paydays;
		expect(closed?.incomes.map((entry) => entry.source)).toEqual(['OTHER']);
		expect(closed?.payday.receivedAmount).toBe(3_000_000);
	});
});
