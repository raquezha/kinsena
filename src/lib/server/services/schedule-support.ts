import {
	arrivalReason,
	nextScheduledAfter,
	nextScheduledOnOrAfter,
	payDate
} from '../../domain/payday-calendar.ts';
import { formatPaydayTitle } from '../../domain/calendar.ts';
import type { ScheduledCadence } from '../../domain/cadence.ts';
import type { PayRule } from '../../domain/pay-rule.ts';
import { isReceived, type Payday } from '../../domain/models.ts';
import type { Repositories } from '../ports.ts';

export type ScheduleRepos = Pick<
	Repositories,
	'paydays' | 'items' | 'incomes' | 'settings' | 'holidays' | 'payOverrides'
>;

export const LOCKED_PAY_DATE_MESSAGE = 'Paydays with salary in or finished cannot move';

/**
 * A payday's dates are fixed once its salary is in or it is finished. Extra money
 * (13th month, gig, sales) arriving early does not pin the salary pay date.
 */
export function isLockedPayday(
	repos: Pick<Repositories, 'incomes'>,
	payday: Pick<Payday, 'id' | 'isClosed'>,
	salaryIds: ReadonlySet<number> = repos.incomes.salaryPaydayIds()
): boolean {
	return payday.isClosed || salaryIds.has(payday.id);
}

export function resolvePayDate(repos: ScheduleRepos, scheduledDate: string): string {
	const override = repos.payOverrides.get(scheduledDate);
	if (override) return override;
	return payDate(scheduledDate, repos.settings.get().payRule, repos.holidays.list());
}

export function arrivalNoteFor(repos: ScheduleRepos, payday: Payday): string | null {
	return arrivalReason(
		payday.scheduledDate,
		payday.payDate,
		repos.settings.get().payRule,
		repos.holidays.list()
	);
}

/** Recompute pay dates for open, scheduled (non-OTHER) paydays whose salary is not in. */
export function recomputeOpenPayDates(repos: ScheduleRepos): void {
	const rule = repos.settings.get().payRule;
	const holidays = repos.holidays.list();
	const overrides = repos.payOverrides.all();
	const salaryIds = repos.incomes.salaryPaydayIds();
	for (const payday of repos.paydays.listOpen()) {
		if (isLockedPayday(repos, payday, salaryIds) || payday.cadence === 'OTHER') continue;
		const next = overrides[payday.scheduledDate] ?? payDate(payday.scheduledDate, rule, holidays);
		if (next !== payday.payDate) repos.paydays.update(payday.id, { payDate: next });
	}
}

export function lockedPayDates(repos: ScheduleRepos): Record<string, string> {
	const locked: Record<string, string> = {};
	const salaryIds = repos.incomes.salaryPaydayIds();
	for (const payday of [...repos.paydays.listOpen(), ...repos.paydays.listClosed()]) {
		if (isLockedPayday(repos, payday, salaryIds)) locked[payday.scheduledDate] = payday.payDate;
	}
	return locked;
}

/** Find the next scheduled date for a cadence that is not already closed in history. */
export function nextOpenSlot(
	repos: ScheduleRepos,
	startDate: string,
	cadence: ScheduledCadence,
	rule: PayRule
): string {
	let current = nextScheduledOnOrAfter(startDate, cadence, rule);
	for (let guard = 0; guard < 48; guard += 1) {
		const existing = repos.paydays.findByScheduledDate(current);
		if (existing?.isClosed) {
			current = nextScheduledAfter(current, cadence, rule);
			continue;
		}
		return current;
	}
	return current;
}

/** Reschedule or prune open paydays with no money in and no routed items when dates change. */
export function syncUpcomingScheduledPaydays(
	repos: ScheduleRepos,
	today: string,
	rule: PayRule
): void {
	const targetMid = nextOpenSlot(repos, today, 'MID_MONTH', rule);
	const targetEnd = nextOpenSlot(repos, today, 'MONTH_END', rule);
	const validDates = new Set([targetMid, targetEnd]);

	for (const payday of repos.paydays.listOpen()) {
		// Any money in (even without salary) counts as user progress: never move or prune it.
		if (payday.cadence === 'OTHER' || payday.isClosed || isReceived(payday)) continue;
		if (!validDates.has(payday.scheduledDate)) {
			const items = repos.items.listByPayday(payday.id);
			const hasUserProgress = items.some((item) => item.isDone);
			if (!hasUserProgress) {
				const targetForCadence = payday.cadence === 'MID_MONTH' ? targetMid : targetEnd;
				const targetAlreadyOpen = repos.paydays
					.listOpen()
					.some((p) => p.scheduledDate === targetForCadence);
				if (!targetAlreadyOpen) {
					const nextPayDate = resolvePayDate(repos, targetForCadence);
					repos.paydays.update(payday.id, {
						title: formatPaydayTitle(targetForCadence),
						scheduledDate: targetForCadence,
						payDate: nextPayDate
					});
					validDates.delete(targetForCadence);
				} else {
					repos.paydays.remove(payday.id);
				}
			}
		}
	}
}
