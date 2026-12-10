import type { Cents } from './models.ts';

/** Where money that arrived on a payday came from. */
/** Two chips only: Salary, or Other (13th month, gig, sales…), which needs a label. */
export const INCOME_SOURCES = ['SALARY', 'OTHER'] as const;

export type IncomeSource = (typeof INCOME_SOURCES)[number];

export const INCOME_SOURCE_LABELS: Record<IncomeSource, string> = {
	SALARY: 'Salary',
	OTHER: 'Other'
};

export function isIncomeSource(value: string): value is IncomeSource {
	return (INCOME_SOURCES as readonly string[]).includes(value);
}

/** One amount that arrived on a payday (salary, 13th month, gig pay, sales…). */
export interface PaydayIncome {
	id: number;
	paydayId: number;
	amount: Cents;
	source: IncomeSource;
	/** For Other, the required "what was it" label such as "13th month". */
	note: string | null;
	/** YYYY-MM-DD the user recorded it. */
	receivedAt: string;
}

export interface IncomeLine {
	/** Unique per line: SALARY, or OTHER:<label>. */
	key: string;
	source: IncomeSource;
	label: string;
	amount: Cents;
	count: number;
}

export interface MoneyIn {
	/** Sum of all entries; null when nothing arrived yet. */
	total: Cents | null;
	/** Earliest entry date; null when nothing arrived yet. */
	receivedAt: string | null;
	/** Salary entries only. */
	salary: Cents;
	hasSalary: boolean;
	/** Salary first, then Other lines grouped by label in entry order. */
	lines: IncomeLine[];
}

export function summarizeIncomes(entries: readonly PaydayIncome[]): MoneyIn {
	const lines: IncomeLine[] = [];
	const salary = entries.filter((entry) => entry.source === 'SALARY');
	if (salary.length > 0) {
		lines.push({
			key: 'SALARY',
			source: 'SALARY',
			label: 'Salary',
			amount: salary.reduce((sum, entry) => sum + entry.amount, 0),
			count: salary.length
		});
	}
	for (const entry of entries) {
		if (entry.source !== 'OTHER') continue;
		const label = incomeLabel(entry);
		const key = `OTHER:${label.toLowerCase()}`;
		const existing = lines.find((line) => line.key === key);
		if (existing) {
			existing.amount += entry.amount;
			existing.count += 1;
			continue;
		}
		lines.push({ key, source: 'OTHER', label, amount: entry.amount, count: 1 });
	}
	const salaryLine = lines.find((line) => line.source === 'SALARY');
	const dates = entries.map((entry) => entry.receivedAt).sort();
	return {
		total: entries.length === 0 ? null : entries.reduce((sum, entry) => sum + entry.amount, 0),
		receivedAt: dates[0] ?? null,
		salary: salaryLine?.amount ?? 0,
		hasSalary: salaryLine !== undefined,
		lines
	};
}

/** What to show for an entry: "Salary", or the typed label for Other. */
export function incomeLabel(entry: Pick<PaydayIncome, 'source' | 'note'>): string {
	if (entry.source === 'SALARY') return 'Salary';
	const label = (entry.note ?? '').trim();
	return label === '' ? 'Other' : label;
}

/** Salary first until a salary entry exists; afterwards extras are the likely next entry. */
export function defaultIncomeSource(entries: readonly PaydayIncome[]): IncomeSource {
	return entries.some((entry) => entry.source === 'SALARY') ? 'OTHER' : 'SALARY';
}

/**
 * Amount to prefill for a source. Only Salary is prefilled, and only with the
 * expected salary while no salary entry exists — extras never reuse it, so a
 * 13th month entry cannot double count the salary.
 */
export function incomePrefill(
	source: IncomeSource,
	expectedSalary: Cents | null,
	entries: readonly PaydayIncome[]
): Cents | null {
	if (source !== 'SALARY') return null;
	if (entries.some((entry) => entry.source === 'SALARY')) return null;
	return expectedSalary;
}

/** Expected salary still to come; null when no expectation or salary is already in. */
export function salaryPending(expectedSalary: Cents | null, money: MoneyIn): Cents | null {
	if (money.hasSalary || expectedSalary === null) return null;
	return expectedSalary;
}
