import type { CurrencyCode } from './currency.ts';
import type { Cents, Payday } from './models.ts';
import { formatMoney } from './money.ts';
import type { PaydaySummary } from './summary.ts';

export interface MonthPaydayEntry {
	payday: Pick<Payday, 'title' | 'scheduledDate'>;
	summary: PaydaySummary;
}

export interface MonthRollup {
	monthKey: string;
	label: string;
	paydayCount: number;
	salaryTotal: Cents | null;
	plannedFullTotal: Cents;
	routedTotal: Cents;
	keptTotal: Cents | null;
	keptPct: number | null;
	doneCount: number;
	itemCount: number;
	paydays: ReadonlyArray<{
		title: string;
		scheduledDate: string;
		salary: Cents | null;
		routed: Cents;
		doneCount: number;
		itemCount: number;
	}>;
}

const monthLabelFmt = new Intl.DateTimeFormat('en-US', {
	month: 'long',
	year: 'numeric',
	timeZone: 'UTC'
});

/** Extracts `YYYY-MM` from an ISO `YYYY-MM-DD` date string. */
export function monthKeyFromIsoDate(isoDate: string): string {
	return isoDate.slice(0, 7);
}

/** Formats `YYYY-MM` as `"November 2026"`, falling back to the raw key if invalid. */
export function formatMonthLabel(monthKey: string): string {
	const match = /^(\d{4})-(\d{2})$/.exec(monthKey);
	if (!match) return monthKey;
	const year = Number(match[1]);
	const month = Number(match[2]);
	if (month < 1 || month > 12) return monthKey;
	return monthLabelFmt.format(new Date(Date.UTC(year, month - 1, 1)));
}

/** Aggregates 15th and 30th payday summaries for a single `YYYY-MM` month. */
export function computeMonthRollup(
	monthKey: string,
	entries: readonly MonthPaydayEntry[]
): MonthRollup {
	let salarySum = 0;
	let hasSalary = false;
	let plannedFullTotal = 0;
	let routedTotal = 0;
	let doneCount = 0;
	let itemCount = 0;

	const paydays = entries.map(({ payday, summary }) => {
		if (summary.salary !== null) {
			salarySum += summary.salary;
			hasSalary = true;
		}
		plannedFullTotal += summary.plannedFull;
		routedTotal += summary.routed;
		doneCount += summary.doneCount;
		itemCount += summary.itemCount;
		return {
			title: payday.title,
			scheduledDate: payday.scheduledDate,
			salary: summary.salary,
			routed: summary.routed,
			doneCount: summary.doneCount,
			itemCount: summary.itemCount
		};
	});

	const salaryTotal = hasSalary ? salarySum : null;
	const keptTotal = salaryTotal !== null ? salaryTotal - routedTotal : null;
	const keptPct =
		salaryTotal !== null && salaryTotal > 0 && keptTotal !== null
			? Math.round((keptTotal / salaryTotal) * 100)
			: null;

	return {
		monthKey,
		label: formatMonthLabel(monthKey),
		paydayCount: entries.length,
		salaryTotal,
		plannedFullTotal,
		routedTotal,
		keptTotal,
		keptPct,
		doneCount,
		itemCount,
		paydays
	};
}

/** Formats a plain-text monthly report suitable for clipboard sharing. */
export function formatMonthlyReportText(rollup: MonthRollup, currency: CurrencyCode): string {
	const inPart =
		rollup.salaryTotal !== null ? formatMoney(rollup.salaryTotal, currency) : 'Not set';
	const routedPart = formatMoney(rollup.routedTotal, currency);
	const parts = [`In: ${inPart}`, `Routed: ${routedPart}`];
	if (rollup.keptTotal !== null) {
		const pct = rollup.keptPct !== null ? ` (${rollup.keptPct}%)` : '';
		parts.push(`Kept: ${formatMoney(rollup.keptTotal, currency)}${pct}`);
	}

	const lines = [
		rollup.label,
		parts.join(' | '),
		`Items routed: ${rollup.doneCount} of ${rollup.itemCount}`
	];

	const chronological = [...rollup.paydays].sort((a, b) =>
		a.scheduledDate.localeCompare(b.scheduledDate)
	);
	for (const payday of chronological) {
		const pIn = payday.salary !== null ? formatMoney(payday.salary, currency) : 'Not set';
		const pRouted = formatMoney(payday.routed, currency);
		lines.push(
			`- ${payday.title}: In ${pIn}, Routed ${pRouted} (${payday.doneCount}/${payday.itemCount})`
		);
	}

	return lines.join('\n');
}
