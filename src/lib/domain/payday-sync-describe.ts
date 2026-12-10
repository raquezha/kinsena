import { formatPaydayShort, formatPaydayTitle } from './calendar.ts';
import type { CurrencyCode } from './currency.ts';
import { formatMoney } from './money.ts';
import {
	syncCount,
	syncSignature,
	type DeleteReason,
	type SyncField,
	type SyncFieldChange,
	type SyncPlan
} from './payday-sync.ts';

export interface SyncLine {
	name: string;
	details: string[];
}

export interface SyncPreview {
	paydayId: number;
	paydayTitle: string;
	count: number;
	signature: string;
	updates: SyncLine[];
	deletes: SyncLine[];
	adds: SyncLine[];
	kept: SyncLine[];
}

const REASONS: Record<DeleteReason, string> = {
	removed: 'Removed from Defaults',
	paused: 'Paused in Defaults',
	'no-fit': "No longer fits this payday's schedule",
	finished: 'All installments are paid'
};

const FIELD_LABELS: Record<SyncField, string> = {
	name: 'Name',
	amount: 'Amount',
	minimum: 'Minimum',
	dueDate: 'Due',
	destination: 'Destination'
};

export interface SyncLabels {
	currency: CurrencyCode;
	destinationName: (id: number) => string;
}

function show(change: SyncFieldChange['from'], field: SyncField, labels: SyncLabels): string {
	if (change === null) return 'none';
	if (field === 'amount' || field === 'minimum')
		return formatMoney(Number(change), labels.currency);
	if (field === 'destination') return labels.destinationName(Number(change));
	if (field === 'dueDate') return formatPaydayShort(String(change));
	return String(change);
}

function changeLine(change: SyncFieldChange, labels: SyncLabels): string {
	const from = show(change.from, change.field, labels);
	const to = show(change.to, change.field, labels);
	return `${FIELD_LABELS[change.field]}: ${from} → ${to}`;
}

/** Display-ready text for the confirm dialog. */
export function describeSync(
	plan: SyncPlan,
	payday: { id: number; scheduledDate: string },
	labels: SyncLabels
): SyncPreview {
	return {
		paydayId: payday.id,
		paydayTitle: formatPaydayTitle(payday.scheduledDate),
		count: syncCount(plan),
		signature: syncSignature(plan),
		updates: plan.updates.map((entry) => ({
			name: entry.name,
			details: entry.changes.map((change) => changeLine(change, labels))
		})),
		deletes: plan.deletes.map((entry) => ({ name: entry.name, details: [REASONS[entry.reason]] })),
		adds: plan.adds.map((entry) => ({
			name: entry.name,
			details: [
				entry.target.fullAmountExpr === ''
					? 'Amount varies'
					: formatMoney(entry.target.fullAmount, labels.currency)
			]
		})),
		kept: plan.kept.map((entry) => ({
			name: entry.name,
			details:
				entry.wouldBe === 'delete'
					? [`Would be deleted: ${REASONS[entry.reason]}`]
					: entry.changes.map((change) => changeLine(change, labels))
		}))
	};
}
