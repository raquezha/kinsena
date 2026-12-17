import { describe, expect, it } from 'vitest';
import { compactSync, compactSyncAll } from './payday-sync-lines.ts';
import { diffPaydayWithTemplates } from './payday-sync.ts';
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
const labels = { currency: 'PHP', destinationName: (id: number) => `Bank ${id}` } as const;

function compact(items: RouteItem[], templates: TemplateItem[]) {
	return compactSync(
		diffPaydayWithTemplates({
			payday: mid,
			items,
			templates
		}),
		mid,
		labels
	);
}

describe('compactSync', () => {
	it('titles the dialog with the payday', () => {
		expect(compact([], []).title).toBe('Update December 15 payday?');
	});

	it('builds one row per update, delete and add', () => {
		const result = compact(
			[
				item({ id: 1, name: 'Phone', fullAmount: 50_000 }),
				item({ id: 2, templateId: 2, name: 'Gym' })
			],
			[
				tpl({ name: 'Phone', defaultAmount: 300_000 }),
				tpl({ id: 2, name: 'Gym', fundFrom: 'MONTH_END' }),
				tpl({ id: 3, name: 'Netflix', defaultAmount: 54_900 })
			]
		);
		expect(result.rows).toEqual([
			{ kind: 'update', name: 'Phone', change: '₱500.00 → ₱1,500.00', note: null },
			{ kind: 'delete', name: 'Gym', change: 'removed', note: 'not on this payday' },
			{ kind: 'add', name: 'Netflix', change: 'added ₱274.50', note: null }
		]);
		expect(result.keptLine).toBeNull();
	});

	it('shows the first non-amount change and counts the rest, and varies for blank amounts', () => {
		const result = compact(
			[item({ destinationId: 1, dueDate: '2026-12-01' })],
			[tpl({ destinationId: 2, dueDay: 20 }), tpl({ id: 4, name: 'Misc', defaultAmount: null })]
		);
		expect(result.rows[0]!.change).toBe('Dec 1 → Dec 20 · +1 more');
		expect(result.rows[1]!.change).toBe('added · varies');
	});

	it('formats a name-only update without treating it as money', () => {
		// EVERY splits ₱2,000 across mid/end → mid target is ₱1,000 (matches item).
		const result = compact(
			[item({ name: 'Old Rent', fullAmount: 100_000, fullAmountExpr: '1,000.00' })],
			[tpl({ name: 'Rent & Parking', defaultAmount: 200_000 })]
		);
		expect(result.rows[0]).toEqual({
			kind: 'update',
			name: 'Old Rent',
			change: 'Old Rent → Rent & Parking',
			note: null
		});
	});

	it('collapses routed items into one muted line', () => {
		const one = compact(
			[item({ decision: 'FULL', fullAmount: 1 })],
			[tpl({ defaultAmount: 300_000 })]
		);
		expect(one.keptLine).toBe('1 routed item kept');
		const two = compact(
			[
				item({ id: 1, decision: 'FULL', fullAmount: 1 }),
				item({ id: 2, isDone: true, templateId: 2 })
			],
			[tpl({ defaultAmount: 300_000 }), tpl({ id: 2, isActive: false })]
		);
		expect(two.keptLine).toBe('2 routed items kept');
	});

	it('gives short delete reasons', () => {
		const result = compact(
			[
				item({ id: 1, templateId: 9 }),
				item({ id: 2, templateId: 3 }),
				item({ id: 3, templateId: 5 })
			],
			[
				tpl({ id: 3, isActive: false }),
				tpl({ id: 5, installmentCount: 2, installmentsCompleted: 2 })
			]
		);
		expect(result.rows.map((row) => row.note)).toEqual([
			'removed from Defaults',
			'paused',
			'installments done'
		]);
	});
});

describe('compactSyncAll', () => {
	const end = {
		id: 6,
		cadence: 'MONTH_END',
		scheduledDate: '2026-12-30',
		isClosed: false
	} as const;

	it('returns null with no open paydays', () => {
		expect(compactSyncAll([], labels)).toBeNull();
	});

	it('labels rows with payday titles when several paydays change', () => {
		const result = compactSyncAll(
			[
				{
					payday: mid,
					plan: diffPaydayWithTemplates({
						payday: mid,
						items: [item({ id: 1, paydayId: 5, fullAmount: 1 })],
						templates: [tpl()]
					})
				},
				{
					payday: end,
					plan: diffPaydayWithTemplates({
						payday: end,
						items: [item({ id: 2, paydayId: 6, fullAmount: 1 })],
						templates: [tpl()]
					})
				}
			],
			labels
		);
		expect(result?.title).toBe('Update open paydays?');
		expect(result?.count).toBe(2);
		expect(result?.rows).toEqual([
			{
				kind: 'update',
				name: 'Rent',
				change: '₱0.01 → ₱1,000.00',
				note: 'December 15'
			},
			{
				kind: 'update',
				name: 'Rent',
				change: '₱0.01 → ₱1,000.00',
				note: 'December 30'
			}
		]);
	});

	it('uses open-paydays title when every open payday already matches', () => {
		const result = compactSyncAll(
			[
				{
					payday: mid,
					plan: diffPaydayWithTemplates({
						payday: mid,
						items: [item({ id: 1, paydayId: 5 })],
						templates: [tpl()]
					})
				},
				{
					payday: end,
					plan: diffPaydayWithTemplates({
						payday: end,
						items: [item({ id: 2, paydayId: 6 })],
						templates: [tpl()]
					})
				}
			],
			labels
		);
		expect(result?.count).toBe(0);
		expect(result?.paydayTitle).toBe('open paydays');
	});
});
