import { parseOptionalAmount } from '../../domain/amount-parser.ts';
import { everyMonthlyFromEntry, type EveryAmountBasis } from '../../domain/every-split.ts';
import { ensure } from '../../domain/errors.ts';
import type { FundFrom } from '../../domain/fund-from.ts';
import type { TemplateItem } from '../../domain/models.ts';
import { ensureMoney, normalizeDueDay, normalizeName } from '../../domain/rules.ts';
import { parseStoredIcon } from '../parse-icon.ts';
import type { Clock, Repositories } from '../ports.ts';
import { applyTemplateToUpcoming } from './template-apply.ts';

export interface TemplateInput {
	name: string;
	amount: string;
	minimum: string;
	/**
	 * How `amount` / `minimum` were typed for an Every-payday item (non-installment).
	 * Omitted means PER_MONTH, i.e. already the stored monthly total.
	 */
	amountBasis?: EveryAmountBasis;
	dueDay: string;
	fundFrom: FundFrom;
	destinationId: number | null;
	/** Blank = not an installment plan. */
	installmentCount?: string;
	/** Already paid toward installmentCount. Ignored when not an installment plan. */
	installmentsCompleted?: string;
	/** When adding: copy into matching open paydays if missing. Default true. */
	applyToOpen?: boolean;
	/** null/auto = keyword inference; category key or brand:<key>. */
	icon?: string | null;
}

export interface TemplateService {
	list(): TemplateItem[];
	add(input: TemplateInput): number;
	update(id: number, input: TemplateInput): void;
	toggleActive(id: number): boolean;
	archive(id: number): void;
}

function parseDueDay(raw: string | null | undefined): number | null {
	const text = (raw ?? '').trim();
	if (text === '') return null;
	const value = Number(text);
	ensure(Number.isInteger(value), 'Due day must be between 1 and 31');
	return normalizeDueDay(value);
}

function parseInstallmentCount(raw: string | null | undefined): number | null {
	const text = (raw ?? '').trim();
	if (text === '') return null;
	const value = Number(text);
	ensure(Number.isInteger(value) && value >= 1, 'Installment count must be at least 1');
	return value;
}

function parseInstallmentsCompleted(
	raw: string | null | undefined,
	installmentCount: number | null
): number {
	if (installmentCount === null) return 0;
	const text = (raw ?? '').trim();
	if (text === '') return 0;
	const value = Number(text);
	ensure(Number.isInteger(value) && value >= 0, 'Already paid must be 0 or more');
	ensure(value <= installmentCount, 'Already paid cannot exceed installments');
	return value;
}

function toStoredAmount(
	cents: number | null,
	input: TemplateInput,
	installmentCount: number | null
): number | null {
	const perPayday =
		input.fundFrom === 'EVERY' && installmentCount === null && input.amountBasis === 'PER_PAYDAY';
	return cents !== null && perPayday ? everyMonthlyFromEntry(cents, 'PER_PAYDAY') : cents;
}

function parsed(input: TemplateInput) {
	const installmentCount = parseInstallmentCount(input.installmentCount);
	const defaultAmount = toStoredAmount(parseOptionalAmount(input.amount), input, installmentCount);
	const minimumAmount = toStoredAmount(parseOptionalAmount(input.minimum), input, installmentCount);
	ensureMoney(defaultAmount, 'amount');
	ensureMoney(minimumAmount, 'minimum');
	ensure(
		installmentCount === null || defaultAmount !== null,
		'Installment plans need a default amount'
	);
	return {
		name: normalizeName(input.name),
		defaultAmount,
		minimumAmount,
		dueDay: parseDueDay(input.dueDay),
		fundFrom: input.fundFrom,
		destinationId: input.destinationId,
		installmentCount,
		installmentsCompleted: parseInstallmentsCompleted(
			input.installmentsCompleted,
			installmentCount
		),
		icon: parseStoredIcon(input.icon)
	};
}

export function createTemplateService(repos: Repositories, clock: Clock): TemplateService {
	const { templates } = repos;
	const service: TemplateService = {
		list: () => templates.listActive(),
		add(input) {
			const fields = parsed(input);
			const id = templates.add({
				...fields,
				isActive: true,
				createdAt: clock.now().getTime()
			});
			const saved = templates.findById(id);
			if (saved && input.applyToOpen !== false) applyTemplateToUpcoming(repos, saved);
			return id;
		},
		update(id, input) {
			ensure(templates.update(id, parsed(input)), 'Unknown saved item');
		},
		toggleActive(id) {
			const template = templates.findById(id);
			ensure(template !== null, 'Unknown saved item');
			const next = !template.isActive;
			ensure(templates.update(id, { isActive: next }), 'Unknown saved item');
			return next;
		},
		archive(id) {
			ensure(templates.archive(id), 'Unknown saved item');
		}
	};
	return service;
}
