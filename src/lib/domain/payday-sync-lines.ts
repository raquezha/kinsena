import { formatPaydayShort, formatPaydayTitle } from './calendar.ts';
import { formatMoney } from './money.ts';
import { describeSync, type SyncLabels, type SyncPreview } from './payday-sync-describe.ts';
import {
	syncAllSignature,
	syncCount,
	type DeleteReason,
	type SyncFieldChange,
	type SyncPlan
} from './payday-sync.ts';

export type SyncRowKind = 'update' | 'delete' | 'add';

/** One compact row in the confirm dialog: "Phone  ₱500 → ₱1,500". */
export interface SyncRow {
	kind: SyncRowKind;
	name: string;
	change: string;
	/** Tiny muted suffix for deletes. */
	note: string | null;
}

export interface SyncCompact extends SyncPreview {
	rows: SyncRow[];
	/** "1 routed item kept", or null. */
	keptLine: string | null;
	title: string;
}

const REASONS: Record<DeleteReason, string> = {
	removed: 'removed from Defaults',
	paused: 'paused',
	'no-fit': 'not on this payday',
	finished: 'installments done'
};

function value(
	raw: SyncFieldChange['from'],
	field: SyncFieldChange['field'],
	labels: SyncLabels
): string {
	if (raw === null) return 'none';
	if (field === 'amount' || field === 'minimum') return formatMoney(Number(raw), labels.currency);
	if (field === 'destination') return labels.destinationName(Number(raw));
	if (field === 'dueDate') return formatPaydayShort(String(raw));
	return String(raw);
}

function updateChange(changes: SyncFieldChange[], labels: SyncLabels): string {
	const main = changes.find((change) => change.field === 'amount') ?? changes[0]!;
	const text = `${value(main.from, main.field, labels)} → ${value(main.to, main.field, labels)}`;
	const extra = changes.length - 1;
	return extra > 0 ? `${text} · +${extra} more` : text;
}

function rowsForPlan(
	plan: SyncPlan,
	labels: SyncLabels,
	paydayNote: string | null
): SyncRow[] {
	return [
		...plan.updates.map(
			(entry): SyncRow => ({
				kind: 'update',
				name: entry.name,
				change: updateChange(entry.changes, labels),
				note: paydayNote
			})
		),
		...plan.deletes.map(
			(entry): SyncRow => ({
				kind: 'delete',
				name: entry.name,
				change: 'removed',
				note: paydayNote
					? `${REASONS[entry.reason]} · ${paydayNote}`
					: REASONS[entry.reason]
			})
		),
		...plan.adds.map(
			(entry): SyncRow => ({
				kind: 'add',
				name: entry.name,
				change:
					entry.target.fullAmountExpr === ''
						? 'added · varies'
						: `added ${formatMoney(entry.target.fullAmount, labels.currency)}`,
				note: paydayNote
			})
		)
	];
}

/** Display-ready compact rows for the confirm dialog. */
export function compactSync(
	plan: SyncPlan,
	payday: { id: number; scheduledDate: string },
	labels: SyncLabels
): SyncCompact {
	const base = describeSync(plan, payday, labels);
	const kept = plan.kept.length;
	return {
		...base,
		rows: rowsForPlan(plan, labels, null),
		keptLine: kept === 0 ? null : `${kept} routed item${kept === 1 ? '' : 's'} kept`,
		title: `Update ${base.paydayTitle} payday?`
	};
}

export type SyncPaydayEntry = {
	payday: { id: number; scheduledDate: string };
	plan: SyncPlan;
};

/**
 * One confirm dialog for every open payday. Hand-added items are never in the
 * plan (diffPaydayWithTemplates skips templateId null). Label rows with the
 * payday title when more than one payday has changes.
 */
export function compactSyncAll(
	entries: ReadonlyArray<SyncPaydayEntry>,
	labels: SyncLabels
): SyncCompact | null {
	if (entries.length === 0) return null;

	const withCounts = entries.map((entry) => ({
		...entry,
		count: syncCount(entry.plan),
		title: formatPaydayTitle(entry.payday.scheduledDate)
	}));
	const changing = withCounts.filter((entry) => entry.count > 0);
	const multi = changing.length > 1;
	const primary = changing[0] ?? withCounts[0]!;
	const labelByPayday = multi || (changing.length === 0 && entries.length > 1);
	const rows = withCounts.flatMap((entry) =>
		entry.count === 0
			? []
			: rowsForPlan(entry.plan, labels, multi ? entry.title : null)
	);
	const kept = withCounts.reduce((sum, entry) => sum + entry.plan.kept.length, 0);
	const count = withCounts.reduce((sum, entry) => sum + entry.count, 0);

	return {
		paydayId: primary.payday.id,
		paydayTitle: labelByPayday ? 'open paydays' : primary.title,
		count,
		signature: syncAllSignature(
			entries.map((entry) => ({ paydayId: entry.payday.id, plan: entry.plan }))
		),
		// Compact UI uses `rows`; keep these empty (SyncLine shape differs from SyncPlan).
		updates: [],
		deletes: [],
		adds: [],
		kept: [],
		rows,
		keptLine: kept === 0 ? null : `${kept} routed item${kept === 1 ? '' : 's'} kept`,
		title: labelByPayday && count > 0 ? 'Update open paydays?' : `Update ${primary.title} payday?`
	};
}
