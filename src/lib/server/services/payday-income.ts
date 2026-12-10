import { parseOptionalAmount } from '../../domain/amount-parser.ts';
import { localIsoDate } from '../../domain/dates.ts';
import { ensure } from '../../domain/errors.ts';
import { isIncomeSource, summarizeIncomes, type PaydayIncome } from '../../domain/income.ts';
import { ensureMoney, MAX_NAME_LENGTH } from '../../domain/rules.ts';
import type { Clock, Repositories } from '../ports.ts';
import { requireOpenPayday } from './guards.ts';
import type { NewIncome } from './payday-types.ts';

type Deps = Pick<Repositories, 'paydays' | 'incomes' | 'transaction'>;

function normalizeIncomeNote(raw: string | null | undefined): string | null {
	const note = (raw ?? '').trim();
	ensure(note.length <= MAX_NAME_LENGTH, 'Keep the note under 128 characters');
	return note === '' ? null : note;
}

/** Money-in entries. paydays.receivedAmount / receivedAt mirror the sum / earliest entry. */
export function createIncomeOps(repos: Deps, clock: Clock) {
	const { paydays, incomes, transaction } = repos;

	const syncReceived = (paydayId: number) => {
		const money = summarizeIncomes(incomes.listByPayday(paydayId));
		paydays.update(paydayId, { receivedAmount: money.total, receivedAt: money.receivedAt });
	};

	return {
		add(paydayId: number, input: NewIncome): number {
			requireOpenPayday(paydays, paydayId);
			const amount = parseOptionalAmount(input.amount);
			ensure(amount !== null && amount > 0, 'Enter the amount that came in');
			ensureMoney(amount, 'amount');
			const source = input.source;
			ensure(isIncomeSource(source), 'Choose where the money came from');
			const note = normalizeIncomeNote(input.note);
			ensure(source !== 'OTHER' || note !== null, 'Say what it was, e.g. 13th month');
			return transaction(() => {
				const id = incomes.add({
					paydayId,
					amount,
					source,
					note,
					receivedAt: localIsoDate(clock.now()),
					createdAt: clock.now().getTime()
				});
				syncReceived(paydayId);
				return id;
			});
		},
		remove(incomeId: number): PaydayIncome {
			const income = incomes.findById(incomeId);
			ensure(income !== null, 'That money-in entry is already gone');
			requireOpenPayday(paydays, income.paydayId);
			transaction(() => {
				incomes.remove(incomeId);
				syncReceived(income.paydayId);
			});
			return income;
		}
	};
}
