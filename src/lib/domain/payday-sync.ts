import { spawnAmountFromTemplate } from './every-split.ts';
import { dueDateForPayday, templateFitsPayday } from './fund-from.ts';
import type { PaydayCadence } from './cadence.ts';
import type { Cents, RouteItem, TemplateItem } from './models.ts';
import { formatEdit } from './money.ts';

export interface SyncPayday {
	id: number;
	cadence: PaydayCadence;
	scheduledDate: string;
	isClosed: boolean;
}

export interface SyncInput {
	payday: SyncPayday;
	/** Items on this payday. */
	items: RouteItem[];
	/** Every saved (non-archived) default, paused ones included. */
	templates: TemplateItem[];
	/**
	 * Templates already spawned on another payday in the same calendar month
	 * (once-per-month rule for Every payday installments).
	 */
	spawnedElsewhereThisMonth: ReadonlySet<number>;
}

export type SyncField = 'name' | 'amount' | 'minimum' | 'dueDate' | 'destination';

export interface SyncFieldChange {
	field: SyncField;
	from: string | number | null;
	to: string | number | null;
}

export interface SyncTarget {
	name: string;
	fullAmount: Cents;
	fullAmountExpr: string;
	minimumAmount: Cents | null;
	dueDate: string | null;
	destinationId: number | null;
}

export interface SyncAdd {
	templateId: number;
	name: string;
	target: SyncTarget;
}

export interface SyncUpdate {
	itemId: number;
	templateId: number;
	name: string;
	changes: SyncFieldChange[];
	target: SyncTarget;
}

export type DeleteReason = 'removed' | 'paused' | 'no-fit' | 'finished';

export interface SyncDelete {
	itemId: number;
	templateId: number;
	name: string;
	reason: DeleteReason;
}

/** An already-routed item a sync would otherwise have changed. */
export type SyncKept = { itemId: number; name: string } & (
	{ wouldBe: 'delete'; reason: DeleteReason } | { wouldBe: 'update'; changes: SyncFieldChange[] }
);

export interface SyncPlan {
	adds: SyncAdd[];
	updates: SyncUpdate[];
	deletes: SyncDelete[];
	kept: SyncKept[];
}

/** Items the user already acted on are never touched by a sync. */
export function isRouted(item: Pick<RouteItem, 'isDone' | 'decision'>): boolean {
	return item.isDone || item.decision !== 'PENDING';
}

function installmentsDone(template: TemplateItem): boolean {
	return (
		template.installmentCount !== null &&
		template.installmentsCompleted >= template.installmentCount
	);
}

function targetFor(template: TemplateItem, payday: SyncPayday): SyncTarget {
	const { fullAmount, minimumAmount } = spawnAmountFromTemplate(template, payday.cadence);
	return {
		name: template.name,
		fullAmount: fullAmount ?? 0,
		fullAmountExpr: fullAmount === null ? '' : formatEdit(fullAmount),
		minimumAmount,
		dueDate: dueDateForPayday(template, payday),
		destinationId: template.destinationId
	};
}

type Verdict = { reason: DeleteReason } | { template: TemplateItem };

/** Whether a default still belongs on this payday. */
function verdictFor(template: TemplateItem | undefined, payday: SyncPayday): Verdict {
	if (template === undefined) return { reason: 'removed' };
	if (!template.isActive) return { reason: 'paused' };
	if (installmentsDone(template)) return { reason: 'finished' };
	if (!templateFitsPayday(template, payday)) return { reason: 'no-fit' };
	return { template };
}

function fieldChanges(
	item: RouteItem,
	template: TemplateItem,
	target: SyncTarget
): SyncFieldChange[] {
	const changes: SyncFieldChange[] = [];
	if (item.name !== target.name) {
		changes.push({ field: 'name', from: item.name, to: target.name });
	}
	// A varying default (no amount) leaves whatever was typed for this payday.
	if (template.defaultAmount !== null && item.fullAmount !== target.fullAmount) {
		changes.push({ field: 'amount', from: item.fullAmount, to: target.fullAmount });
	}
	if (item.minimumAmount !== target.minimumAmount) {
		changes.push({ field: 'minimum', from: item.minimumAmount, to: target.minimumAmount });
	}
	if (item.dueDate !== target.dueDate) {
		changes.push({ field: 'dueDate', from: item.dueDate, to: target.dueDate });
	}
	if (item.destinationId !== target.destinationId) {
		changes.push({
			field: 'destination',
			from: item.destinationId,
			to: target.destinationId
		});
	}
	return changes;
}

/**
 * What a sync would change on this payday. Only items that came from a default
 * (templateId set) are ever updated or deleted; hand-added items and items
 * already routed or done are left alone (routed ones are listed as kept).
 */
export function diffPaydayWithTemplates(input: SyncInput): SyncPlan {
	const plan: SyncPlan = { adds: [], updates: [], deletes: [], kept: [] };
	const byId = new Map(input.templates.map((template) => [template.id, template]));
	const present = new Set<number>();

	for (const item of input.items) {
		if (item.templateId === null) continue;
		present.add(item.templateId);
		const verdict = verdictFor(byId.get(item.templateId), input.payday);
		if ('reason' in verdict) {
			if (isRouted(item)) {
				plan.kept.push({
					itemId: item.id,
					name: item.name,
					wouldBe: 'delete',
					reason: verdict.reason
				});
			} else {
				plan.deletes.push({
					itemId: item.id,
					templateId: item.templateId,
					name: item.name,
					reason: verdict.reason
				});
			}
			continue;
		}
		const { template } = verdict;
		const target = targetFor(template, input.payday);
		const changes = fieldChanges(item, template, target);
		if (changes.length === 0) continue;
		if (isRouted(item)) {
			plan.kept.push({ itemId: item.id, name: item.name, wouldBe: 'update', changes });
		} else {
			plan.updates.push({
				itemId: item.id,
				templateId: template.id,
				name: item.name,
				changes,
				target
			});
		}
	}

	if (input.payday.isClosed) return plan;
	for (const template of input.templates) {
		if (present.has(template.id)) continue;
		if ('reason' in verdictFor(template, input.payday)) continue;
		if (template.installmentCount !== null && template.fundFrom === 'EVERY') {
			if (input.spawnedElsewhereThisMonth.has(template.id)) continue;
		}
		plan.adds.push({
			templateId: template.id,
			name: template.name,
			target: targetFor(template, input.payday)
		});
	}
	return plan;
}

export function syncCount(plan: SyncPlan): number {
	return plan.adds.length + plan.updates.length + plan.deletes.length;
}

/** Stable fingerprint of the previewed changes, so the server can refuse a stale confirm. */
export function syncSignature(plan: SyncPlan): string {
	return [
		...plan.adds.map((entry) => `a${entry.templateId}:${entry.target.fullAmount}`),
		...plan.updates.map(
			(entry) =>
				`u${entry.itemId}:${entry.changes.map((change) => `${change.field}=${change.to}`).join(',')}`
		),
		...plan.deletes.map((entry) => `d${entry.itemId}`)
	].join('|');
}
