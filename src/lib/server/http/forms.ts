import { z } from 'zod';
import { PAYDAY_CADENCES } from '../../domain/cadence.ts';
import { CURRENCY_CODES } from '../../domain/currency.ts';
import { DECISIONS } from '../../domain/decision.ts';
import { DESTINATION_KINDS } from '../../domain/destination.ts';
import { DomainError } from '../../domain/errors.ts';
import { EVERY_AMOUNT_BASES } from '../../domain/every-split.ts';
import { FUND_FROMS } from '../../domain/fund-from.ts';
import { HOLIDAY_KINDS, SHIFT_DIRECTIONS } from '../../domain/pay-rule.ts';
import { MAX_EXPRESSION_LENGTH } from '../../domain/amount-parser.ts';

const text = (max: number) =>
	z
		.string()
		.max(max * 4)
		.default('');

export const fields = {
	id: z.coerce.number().int().positive(),
	optionalId: z
		.string()
		.default('')
		.transform((value) => {
			const trimmed = value.trim();
			if (trimmed === '') return null;
			const id = Number(trimmed);
			if (!Number.isInteger(id) || id <= 0) throw new DomainError('Check the form and try again');
			return id;
		}),
	name: text(128),
	title: text(128),
	note: text(280),
	position: z.coerce.number().int().min(0).max(2_147_483_647),
	amount: z
		.string()
		.max(MAX_EXPRESSION_LENGTH * 2)
		.default(''),
	/** Omitted = PER_MONTH (stored monthly total), so old forms never double amounts. */
	everyAmountBasis: z.enum(EVERY_AMOUNT_BASES).default('PER_MONTH'),
	date: text(32),
	dueDay: text(2),
	/** Installment count / already-paid count (up to 3 digits). */
	count: text(3),
	cadence: z.enum(PAYDAY_CADENCES).default('OTHER'),
	fundFrom: z.enum(FUND_FROMS).default('BEFORE_DUE'),
	decision: z.enum(DECISIONS),
	kind: z.enum(DESTINATION_KINDS),
	currency: z.enum(CURRENCY_CODES as [string, ...string[]]),
	shift: z.enum(SHIFT_DIRECTIONS),
	holidayKind: z.enum(HOLIDAY_KINDS),
	year: z.coerce.number().int().min(2000).max(2100),
	flag: z.enum(['true', 'false']).transform((value) => value === 'true'),
	/** null/auto = Auto; category key or brand:<key> (validated in template service). */
	icon: text(64).transform((value) => {
		const trimmed = value.trim();
		if (trimmed === '' || trimmed.toLowerCase() === 'auto') return null;
		return trimmed;
	}),
	cents: z
		.string()
		.default('')
		.transform((value) => {
			const text = value.trim();
			if (text === '' || text === 'null') return null;
			const cents = Number(text);
			if (!Number.isSafeInteger(cents) || cents < 0) {
				throw new DomainError('Check the form and try again');
			}
			return cents;
		}),
	json: z
		.string()
		.max(20_000)
		.transform((value) => {
			try {
				return JSON.parse(value) as unknown;
			} catch {
				throw new DomainError('Check the form and try again');
			}
		})
};

/** Reads string fields from a form and validates their shape. Throws DomainError. */
export async function readForm<Shape extends z.ZodRawShape>(
	request: Request,
	shape: Shape
): Promise<z.infer<z.ZodObject<Shape>>> {
	const formData = await request.formData();
	const values: Record<string, string> = {};
	for (const [key, value] of formData) {
		if (typeof value === 'string') values[key] = value;
	}
	const parsed = z.object(shape).safeParse(values);
	if (!parsed.success) throw new DomainError('Check the form and try again');
	return parsed.data;
}
