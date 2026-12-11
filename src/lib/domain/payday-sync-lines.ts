import { formatPaydayShort } from './calendar.ts';
import { formatMoney } from './money.ts';
import { describeSync, type SyncLabels, type SyncPreview } from './payday-sync-describe.ts';
import type { DeleteReason, SyncFieldChange, SyncPlan } from './payday-sync.ts';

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

/** Display-ready compact rows for the confirm dialog. */
export function compactSync(
	plan: SyncPlan,
	payday: { id: number; scheduledDate: string },
	labels: SyncLabels
): SyncCompact {
	const base = describeSync(plan, payday, labels);
	const rows: SyncRow[] = [
		...plan.updates.map((entry): SyncRow => ({
			kind: 'update',
			name: entry.name,
			change: updateChange(entry.changes, labels),
			note: null
		})),
		...plan.deletes.map((entry): SyncRow => ({
			kind: 'delete',
			name: entry.name,
			change: 'removed',
			note: REASONS[entry.reason]
		})),
		...plan.adds.map((entry): SyncRow => ({
			kind: 'add',
			name: entry.name,
			change:
				entry.target.fullAmountExpr === ''
					? 'added · varies'
					: `added ${formatMoney(entry.target.fullAmount, labels.currency)}`,
			note: null
		}))
	];
	const kept = plan.kept.length;
	return {
		...base,
		rows,
		keptLine: kept === 0 ? null : `${kept} routed item${kept === 1 ? '' : 's'} kept`,
		title: `Update ${base.paydayTitle} payday?`
	};
}
