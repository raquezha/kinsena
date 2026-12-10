import {
	activityAddSummary,
	activityRemoveSummary,
	activityUpdateSummary
} from '../../domain/activity.ts';
import { ensure } from '../../domain/errors.ts';
import type { Payday } from '../../domain/models.ts';
import { describeSync, type SyncPreview } from '../../domain/payday-sync-describe.ts';
import { diffPaydayWithTemplates, syncSignature, type SyncPlan } from '../../domain/payday-sync.ts';
import type { Clock, Repositories } from '../ports.ts';
import { requireOpenPayday } from './guards.ts';

type Deps = Pick<
	Repositories,
	'paydays' | 'items' | 'templates' | 'destinations' | 'settings' | 'activity' | 'transaction'
>;

export interface SyncResult {
	added: number;
	updated: number;
	deleted: number;
}

function planFor(repos: Deps, payday: Payday): SyncPlan {
	const templates = repos.templates.listActive();
	const month = payday.scheduledDate.slice(0, 7);
	const spawnedElsewhereThisMonth = new Set<number>();
	const others = [...repos.paydays.listOpen(), ...repos.paydays.listClosed()].filter(
		(other) => other.id !== payday.id && other.scheduledDate.slice(0, 7) === month
	);
	for (const template of templates) {
		if (others.some((other) => repos.items.hasTemplate(other.id, template.id))) {
			spawnedElsewhereThisMonth.add(template.id);
		}
	}
	return diffPaydayWithTemplates({
		payday,
		items: repos.items.listByPayday(payday.id),
		templates,
		spawnedElsewhereThisMonth
	});
}

/** What a sync would do to this open payday, ready for the confirm dialog. */
export function previewSync(repos: Deps, payday: Payday): SyncPreview {
	const names = new Map(repos.destinations.listActive().map((entry) => [entry.id, entry.name]));
	return describeSync(planFor(repos, payday), payday, {
		currency: repos.settings.get().currency,
		destinationName: (id) => names.get(id) ?? 'Unknown destination'
	});
}

/**
 * Applies the previewed changes. The caller sends the signature it showed; if
 * the defaults or payday moved since, nothing is changed and the user reviews again.
 */
export function applySync(
	repos: Deps,
	clock: Clock,
	paydayId: number,
	signature: string
): SyncResult {
	return repos.transaction(() => {
		const payday = requireOpenPayday(repos.paydays, paydayId);
		const plan = planFor(repos, payday);
		ensure(syncSignature(plan) === signature, 'Defaults changed since the preview. Review again.');
		const currency = repos.settings.get().currency;
		const log = (action: 'add' | 'update' | 'remove', entityId: number | null, summary: string) =>
			repos.activity.add({
				createdAt: clock.now().getTime(),
				action,
				paydayId,
				entityType: 'item',
				entityId,
				summary
			});
		let order = repos.items.maxSortOrder(paydayId);
		for (const entry of plan.deletes) {
			repos.items.remove(entry.itemId);
			log('remove', entry.itemId, activityRemoveSummary(entry.name));
		}
		for (const entry of plan.updates) {
			const { target } = entry;
			repos.items.update(entry.itemId, {
				name: target.name,
				fullAmount: target.fullAmount,
				fullAmountExpr: target.fullAmountExpr,
				minimumAmount: target.minimumAmount,
				dueDate: target.dueDate,
				destinationId: target.destinationId
			});
			log('update', entry.itemId, activityUpdateSummary(target.name, target.fullAmount, currency));
		}
		for (const entry of plan.adds) {
			const template = repos.templates.findById(entry.templateId);
			ensure(template !== null, 'Unknown saved item');
			const id = repos.items.add({
				paydayId,
				destinationId: entry.target.destinationId,
				name: entry.target.name,
				fullAmount: entry.target.fullAmount,
				fullAmountExpr: entry.target.fullAmountExpr,
				minimumAmount: entry.target.minimumAmount,
				chosenAmount: 0,
				decision: 'PENDING',
				decisionReason: null,
				dueDate: entry.target.dueDate,
				isDone: false,
				sortOrder: ++order,
				templateId: entry.templateId,
				icon: template.icon
			});
			log('add', id, activityAddSummary(entry.name, entry.target.fullAmount, currency));
		}
		return {
			added: plan.adds.length,
			updated: plan.updates.length,
			deleted: plan.deletes.length
		};
	});
}
