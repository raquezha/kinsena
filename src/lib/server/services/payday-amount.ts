import { parseOptionalAmount } from '../../domain/amount-parser.ts';
import { ensure } from '../../domain/errors.ts';
import { isReceived, type Payday } from '../../domain/models.ts';
import { formatMoney } from '../../domain/money.ts';
import {
	ensureMoney,
	MAX_NAME_LENGTH,
	MAX_NOTE_LENGTH,
	normalizeNote
} from '../../domain/rules.ts';
import type { CurrencyCode } from '../../domain/currency.ts';

export const DEFAULT_CAME_FROM = 'salary';

/** Blank falls back to “salary”; amount line uses this label, not free note text. */
export function normalizeCameFrom(raw: string): string {
	const label = raw.trim();
	if (label === '') return DEFAULT_CAME_FROM;
	ensure(label.length <= MAX_NAME_LENGTH, 'Came from is too long');
	return label;
}

type SalaryAddPatch =
	{ expectedAmount: number; note: string } | { receivedAmount: number; note: string };

/** Bump expected or received salary and append “+₱X — source” to the payday note. */
export function applySalaryAdd(
	payday: Payday,
	amount: string,
	cameFrom: string,
	currency: CurrencyCode
): SalaryAddPatch {
	const delta = parseOptionalAmount(amount);
	ensure(delta !== null && delta > 0, 'Enter an amount to add');
	ensureMoney(delta, 'amount');
	const source = normalizeCameFrom(cameFrom);
	const line = `+${formatMoney(delta, currency)} — ${source}`;
	const nextNote = payday.note ? `${payday.note}\n${line}` : line;
	ensure(nextNote.length <= MAX_NOTE_LENGTH, 'Note is full — shorten it before adding again');
	normalizeNote(nextNote);
	if (isReceived(payday)) {
		const next = (payday.receivedAmount ?? 0) + delta;
		ensureMoney(next, 'salary');
		return { receivedAmount: next, note: nextNote };
	}
	const next = (payday.expectedAmount ?? 0) + delta;
	ensureMoney(next, 'salary');
	return { expectedAmount: next, note: nextNote };
}
