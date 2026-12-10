import { asc, eq } from 'drizzle-orm';
import type { PaydayIncome } from '../../../domain/income.ts';
import type { PaydayIncomeRepository } from '../../ports.ts';
import type { Db } from '../database.ts';
import { paydayIncomes } from '../schema.ts';

const columns = {
	id: paydayIncomes.id,
	paydayId: paydayIncomes.paydayId,
	amount: paydayIncomes.amount,
	source: paydayIncomes.source,
	note: paydayIncomes.note,
	receivedAt: paydayIncomes.receivedAt
};

export function createPaydayIncomeRepository(db: Db): PaydayIncomeRepository {
	return {
		findById: (id): PaydayIncome | null =>
			db.select(columns).from(paydayIncomes).where(eq(paydayIncomes.id, id)).get() ?? null,
		listByPayday: (paydayId) =>
			db
				.select(columns)
				.from(paydayIncomes)
				.where(eq(paydayIncomes.paydayId, paydayId))
				.orderBy(asc(paydayIncomes.receivedAt), asc(paydayIncomes.id))
				.all(),
		salaryPaydayIds() {
			const rows = db
				.selectDistinct({ paydayId: paydayIncomes.paydayId })
				.from(paydayIncomes)
				.where(eq(paydayIncomes.source, 'SALARY'))
				.all();
			return new Set(rows.map((row) => row.paydayId));
		},
		add(income) {
			return db.insert(paydayIncomes).values(income).returning({ id: paydayIncomes.id }).get().id;
		},
		remove: (id) => db.delete(paydayIncomes).where(eq(paydayIncomes.id, id)).run().changes === 1
	};
}
