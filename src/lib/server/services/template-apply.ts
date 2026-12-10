import { spawnAmountFromTemplate } from '../../domain/every-split.ts';
import { dueDateForPayday, templateFitsPayday } from '../../domain/fund-from.ts';
import type { Payday, TemplateItem } from '../../domain/models.ts';
import { formatEdit } from '../../domain/money.ts';
import type { NewRouteItem, Repositories } from '../ports.ts';

export function itemFromTemplate(
	template: TemplateItem,
	payday: Pick<Payday, 'id' | 'cadence'>,
	dueDate: string | null,
	sortOrder: number
): NewRouteItem {
	const { fullAmount, minimumAmount } = spawnAmountFromTemplate(template, payday.cadence);
	return {
		paydayId: payday.id,
		destinationId: template.destinationId,
		name: template.name,
		fullAmount: fullAmount ?? 0,
		fullAmountExpr: fullAmount === null ? '' : formatEdit(fullAmount),
		minimumAmount,
		chosenAmount: 0,
		decision: 'PENDING',
		decisionReason: null,
		dueDate,
		isDone: false,
		sortOrder,
		templateId: template.id,
		icon: template.icon
	};
}

export interface ApplyMissingResult {
	added: number;
	alreadyPresent: number;
	skippedByRule: number;
}

function calendarMonth(isoDate: string): string {
	return isoDate.slice(0, 7);
}

function hasSpawnInCalendarMonth(
	repos: Pick<Repositories, 'paydays' | 'items'>,
	templateId: number,
	scheduledDate: string
): boolean {
	const month = calendarMonth(scheduledDate);
	for (const payday of [...repos.paydays.listOpen(), ...repos.paydays.listClosed()]) {
		if (calendarMonth(payday.scheduledDate) !== month) continue;
		if (repos.items.hasTemplate(payday.id, templateId)) return true;
	}
	return false;
}

/** Shared spawn gates for create/apply/pull. Caller still checks received/closed. */
export function shouldSpawnTemplate(
	repos: Pick<Repositories, 'paydays' | 'items'>,
	template: TemplateItem,
	payday: Payday
): boolean {
	if (template.isActive === false) return false;
	if (repos.items.hasTemplate(payday.id, template.id)) return false;
	if (!templateFitsPayday(template, payday)) return false;
	if (template.installmentCount !== null) {
		if (template.installmentsCompleted >= template.installmentCount) return false;
		if (
			template.fundFrom === 'EVERY' &&
			hasSpawnInCalendarMonth(repos, template.id, payday.scheduledDate)
		) {
			return false;
		}
	}
	return true;
}

/**
 * Copy active defaults onto one payday when missing (skips finished / non-fitting).
 * This is an explicit action, so it also works after money is in.
 */
export function applyMissingDefaultsToPayday(
	repos: Pick<Repositories, 'paydays' | 'items' | 'templates'>,
	payday: Payday
): ApplyMissingResult {
	let added = 0;
	let alreadyPresent = 0;
	let skippedByRule = 0;
	const locked = payday.isClosed;
	let order = repos.items.maxSortOrder(payday.id);
	for (const template of repos.templates.listActive()) {
		if (repos.items.hasTemplate(payday.id, template.id)) {
			alreadyPresent += 1;
			continue;
		}
		if (locked || !shouldSpawnTemplate(repos, template, payday)) {
			skippedByRule += 1;
			continue;
		}
		const dueDate = dueDateForPayday(template, payday);
		repos.items.add(itemFromTemplate(template, payday, dueDate, ++order));
		added += 1;
	}
	return { added, alreadyPresent, skippedByRule };
}

/** New or edited default: copy into open paydays whose salary is not in yet. */
export function applyTemplateToUpcoming(
	repos: Pick<Repositories, 'paydays' | 'items' | 'incomes'>,
	template: TemplateItem
): void {
	const salaryIds = repos.incomes.salaryPaydayIds();
	for (const payday of repos.paydays.listOpen()) {
		if (payday.isClosed || salaryIds.has(payday.id)) continue;
		if (!shouldSpawnTemplate(repos, template, payday)) continue;
		const dueDate = dueDateForPayday(template, payday);
		const sortOrder = repos.items.maxSortOrder(payday.id) + 1;
		repos.items.add(itemFromTemplate(template, payday, dueDate, sortOrder));
	}
}
