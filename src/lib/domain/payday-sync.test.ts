import { describe, expect, it } from 'vitest';
import { describeSync as describeFromBarrel, type SyncPreview } from './payday-sync-describe.ts';
import { diffPaydayWithTemplates, isRouted, syncCount, type SyncInput } from './payday-sync.ts';
import type { RouteItem, TemplateItem } from './models.ts';

const tpl = (over: Partial<TemplateItem> = {}): TemplateItem => ({
	id: 1,
	name: 'Rent',
	defaultAmount: 200_000,
	minimumAmount: null,
	dueDay: null,
	fundFrom: 'EVERY',
	destinationId: null,
	installmentCount: null,
	installmentsCompleted: 0,
	isActive: true,
	icon: null,
	...over
});

const item = (over: Partial<RouteItem> = {}): RouteItem => ({
	id: 10,
	paydayId: 5,
	destinationId: null,
	name: 'Rent',
	fullAmount: 100_000,
	fullAmountExpr: '1,000.00',
	minimumAmount: null,
	chosenAmount: 0,
	decision: 'PENDING',
	decisionReason: null,
	dueDate: null,
	isDone: false,
	sortOrder: 1,
	templateId: 1,
	icon: null,
	...over
});

const mid = { id: 5, cadence: 'MID_MONTH', scheduledDate: '2026-12-15', isClosed: false } as const;

function diff(over: Partial<SyncInput>) {
	return diffPaydayWithTemplates({
		payday: mid,
		items: [],
		templates: [],
		...over
	});
}

describe('diffPaydayWithTemplates', () => {
	it('is empty when in sync', () => {
		const plan = diff({ items: [item()], templates: [tpl()] });
		expect(syncCount(plan)).toBe(0);
		expect(plan.kept).toEqual([]);
	});

	it('ignores hand-added items', () => {
		const plan = diff({ items: [item({ templateId: null, name: 'Gift' })], templates: [tpl()] });
		expect(plan.deletes).toEqual([]);
		expect(plan.updates).toEqual([]);
		expect(plan.adds).toHaveLength(1);
	});

	it('updates changed amount, minimum, due date, destination and name', () => {
		const plan = diff({
			items: [item({ name: 'Old', dueDate: '2026-12-01', destinationId: 1, minimumAmount: 5 })],
			templates: [tpl({ dueDay: 20, destinationId: 2, minimumAmount: 10_000 })]
		});
		expect(plan.updates).toHaveLength(1);
		const fields = plan.updates[0]!.changes.map((change) => change.field);
		expect(fields).toEqual(['name', 'minimum', 'dueDate', 'destination']);
	});

	it('updates amount using the EVERY split for this payday', () => {
		const plan = diff({ items: [item({ fullAmount: 1 })], templates: [tpl()] });
		expect(plan.updates[0]!.changes).toEqual([{ field: 'amount', from: 1, to: 100_000 }]);
		expect(plan.updates[0]!.target.fullAmountExpr).toBe('1,000.00');
	});

	it('keeps a hand-typed amount when the default varies', () => {
		const plan = diff({
			items: [item({ fullAmount: 77 })],
			templates: [tpl({ defaultAmount: null })]
		});
		expect(syncCount(plan)).toBe(0);
	});

	it('deletes items whose default is gone, paused, finished or no longer fits', () => {
		const plan = diff({
			items: [
				item({ id: 1, templateId: 99 }),
				item({ id: 2, templateId: 2 }),
				item({ id: 3, templateId: 3 }),
				item({ id: 4, templateId: 4 })
			],
			templates: [
				tpl({ id: 2, isActive: false }),
				tpl({ id: 3, installmentCount: 3, installmentsCompleted: 3 }),
				tpl({ id: 4, fundFrom: 'MONTH_END' })
			]
		});
		expect(plan.deletes.map((entry) => entry.reason)).toEqual([
			'removed',
			'paused',
			'finished',
			'no-fit'
		]);
	});

	it('never touches routed or done items, listing them as kept', () => {
		const plan = diff({
			items: [
				item({ id: 1, decision: 'FULL', fullAmount: 1 }),
				item({ id: 2, isDone: true, templateId: 2 }),
				item({ id: 3, decision: 'SKIPPED', templateId: 3 })
			],
			templates: [tpl(), tpl({ id: 2, fundFrom: 'MONTH_END' }), tpl({ id: 3 })]
		});
		expect(plan.updates).toEqual([]);
		expect(plan.deletes).toEqual([]);
		expect(plan.kept.map((entry) => entry.wouldBe)).toEqual(['update', 'delete']);
		expect(isRouted(item({ decision: 'SKIPPED' }))).toBe(true);
		expect(isRouted(item())).toBe(false);
	});

	it('adds fitting active defaults that are missing', () => {
		const plan = diff({
			templates: [
				tpl(),
				tpl({ id: 2, isActive: false }),
				tpl({ id: 3, fundFrom: 'MONTH_END' }),
				tpl({ id: 4, defaultAmount: null })
			]
		});
		expect(plan.adds.map((entry) => entry.templateId)).toEqual([1, 4]);
		expect(plan.adds[0]!.target.fullAmount).toBe(100_000);
		expect(plan.adds[1]!.target.fullAmountExpr).toBe('');
	});

	it('adds EVERY installments to both paydays with the split amount', () => {
		const every = tpl({ defaultAmount: 800_000, installmentCount: 6 });
		const plan = diff({ templates: [every] });
		expect(plan.adds[0]!.target.fullAmount).toBe(400_000);
		const end = diff({
			payday: { ...mid, id: 6, cadence: 'MONTH_END', scheduledDate: '2026-12-30' },
			templates: [every]
		});
		expect(end.adds[0]!.target.fullAmount).toBe(400_000);
	});

	it('updates a full-amount EVERY installment to its split share', () => {
		const every = tpl({ defaultAmount: 800_000, installmentCount: 6 });
		const plan = diff({ items: [item({ fullAmount: 800_000 })], templates: [every] });
		expect(plan.updates[0]!.changes).toEqual([{ field: 'amount', from: 800_000, to: 400_000 }]);
	});

	it('adds nothing on a finished payday', () => {
		const plan = diff({ payday: { ...mid, isClosed: true }, templates: [tpl()] });
		expect(plan.adds).toEqual([]);
	});

	it('does not re-add a default already on the payday', () => {
		const plan = diff({ items: [item()], templates: [tpl()] });
		expect(plan.adds).toEqual([]);
	});
});

describe('describeSync', () => {
	const labels = { currency: 'PHP', destinationName: (id: number) => `Bank ${id}` } as const;

	function preview(): SyncPreview {
		const plan = diff({
			items: [
				item({ id: 1, fullAmount: 1, destinationId: 1, dueDate: '2026-12-01', minimumAmount: 100 }),
				item({ id: 2, templateId: 2 }),
				item({ id: 3, templateId: 3, decision: 'FULL', fullAmount: 5 }),
				item({ id: 4, templateId: 4, isDone: true })
			],
			templates: [
				tpl({ destinationId: 2, dueDay: 20, minimumAmount: null }),
				tpl({ id: 2, fundFrom: 'MONTH_END' }),
				tpl({ id: 3 }),
				tpl({ id: 4, isActive: false }),
				tpl({ id: 5, name: 'Phone' }),
				tpl({ id: 6, name: 'Misc', defaultAmount: null })
			]
		});
		return describeFromBarrel(plan, mid, labels);
	}

	it('formats updates, deletes, adds and kept lines', () => {
		const p = preview();
		expect(p.paydayTitle).toBe('December 15');
		expect(p.updates[0]!.details).toEqual([
			'Amount: ₱0.01 → ₱1,000.00',
			'Minimum: ₱1.00 → none',
			'Due: Dec 1 → Dec 20',
			'Destination: Bank 1 → Bank 2'
		]);
		expect(p.deletes).toEqual([
			{ name: 'Rent', details: ["No longer fits this payday's schedule"] }
		]);
		expect(p.adds).toEqual([
			{ name: 'Phone', details: ['₱1,000.00'] },
			{ name: 'Misc', details: ['Amount varies'] }
		]);
		expect(p.kept).toEqual([
			{
				name: 'Rent',
				details: ['Amount: ₱0.05 → ₱1,000.00']
			},
			{ name: 'Rent', details: ['Would be deleted: Paused in Defaults'] }
		]);
		expect(p.count).toBe(4);
		expect(p.signature).toContain('d2');
	});

	it('names a renamed item and covers removed/finished reasons', () => {
		const plan = diff({
			items: [item({ name: 'Old', templateId: 1 }), item({ id: 11, templateId: 8 })],
			templates: [tpl({ name: 'New' })]
		});
		const p = describeFromBarrel(plan, mid, labels);
		expect(p.updates[0]).toEqual({ name: 'Old', details: ['Name: Old → New'] });
		expect(p.deletes[0]!.details).toEqual(['Removed from Defaults']);
		const done = describeFromBarrel(
			diff({
				items: [item({ id: 12, templateId: 9, name: 'Phone' })],
				templates: [tpl({ id: 9, installmentCount: 2, installmentsCompleted: 2 })]
			}),
			mid,
			labels
		);
		expect(done.deletes[0]!.details).toEqual(['All installments are paid']);
	});
});
