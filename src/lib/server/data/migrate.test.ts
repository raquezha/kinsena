import { mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import Database from 'better-sqlite3';
import { describe, expect, it } from 'vitest';
import { createSqliteRepositories } from './repositories/index.ts';
import { openDatabase } from './database.ts';
import { KINSENA_0_1_SCHEMA, LEGACY_REAL_SCHEMA } from './fixtures/legacy-schemas.ts';
import { isFloatingColumn } from './legacy-money.ts';
import { migrateDatabase } from './migrate.ts';
import { summarize } from '../../domain/summary.ts';

const MIGRATIONS = resolve('drizzle');
const EVERY_MONTHLY_SQL = resolve('drizzle/0011_every_monthly_amounts.sql');
const PAYDAY_INCOMES_SQL = resolve('drizzle/0012_payday_incomes.sql');

function fixtureDb(schemaSql: string): string {
	const path = join(mkdtempSync(join(tmpdir(), 'kinsena-migrate-')), 'kinsena.db');
	const sqlite = new Database(path);
	sqlite.exec(schemaSql);
	sqlite.close();
	return path;
}

function openMigrated(path: string) {
	const handle = openDatabase(path);
	migrateDatabase(handle, MIGRATIONS);
	return { handle, repos: createSqliteRepositories(handle) };
}

function tableExists(handle: ReturnType<typeof openDatabase>, name: string): boolean {
	const row = handle.sqlite
		.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?")
		.get(name) as { name: string } | undefined;
	return row !== undefined;
}

describe('database migration', () => {
	it('creates a fresh schema with default settings', () => {
		const { handle, repos } = openMigrated(':memory:');
		expect(repos.settings.get().currency).toBe('PHP');
		expect(repos.settings.get().midMonthSalary).toBeNull();
		expect(repos.templates.listActive()).toEqual([]);
		expect(repos.paydays.listOpen()).toEqual([]);
		expect(tableExists(handle, 'paydays')).toBe(true);
		expect(tableExists(handle, 'sessions')).toBe(true);
		expect(tableExists(handle, 'activity_events')).toBe(true);
		expect(tableExists(handle, 'cycles')).toBe(false);
		handle.close();
	});

	it('creates the parent folder for a new database file', () => {
		const dir = mkdtempSync(join(tmpdir(), 'kinsena-dir-'));
		const { handle, repos } = openMigrated(join(dir, 'nested', 'kinsena.db'));
		expect(repos.paydays.listOpen()).toEqual([]);
		handle.close();
	});

	it('adopts a Kinsena 0.1 database without losing data', () => {
		const path = fixtureDb(KINSENA_0_1_SCHEMA);
		for (let run = 0; run < 2; run++) {
			const { handle, repos } = openMigrated(path);
			expect(repos.settings.get().currency).toBe('USD');
			expect(repos.templates.listActive()).toEqual([
				{
					id: 1,
					name: 'Rent',
					// 0011 doubles EVERY non-installment per-payday → monthly.
					defaultAmount: 3_700_100,
					minimumAmount: null,
					dueDay: null,
					fundFrom: 'EVERY',
					destinationId: null,
					installmentCount: null,
					installmentsCompleted: 0,
					isActive: true,
					icon: null
				}
			]);
			const [closed] = repos.paydays.listClosed();
			expect(closed).toMatchObject({
				title: 'September 30',
				note: 'Bonus payout',
				cadence: 'MONTH_END',
				scheduledDate: '2026-09-30',
				expectedAmount: 7_500_000,
				receivedAmount: 7_500_000,
				receivedAt: '2026-09-30'
			});
			expect(repos.items.listByPayday(1)[0]).toMatchObject({
				fullAmount: 1_850_050,
				isDone: true,
				decision: 'FULL',
				chosenAmount: 1_850_050
			});
			// 0012 turns each received payday into one Salary money-in entry.
			expect(repos.incomes.listByPayday(closed?.id ?? 0)).toEqual([
				expect.objectContaining({
					amount: 7_500_000,
					source: 'SALARY',
					note: null,
					receivedAt: '2026-09-30'
				})
			]);
			const open = repos.paydays.listOpen()[0];
			expect(open).toMatchObject({
				title: 'October 15',
				cadence: 'MID_MONTH',
				receivedAt: null,
				expectedAmount: null
			});
			expect(repos.items.listByPayday(open?.id ?? 0)[0]).toMatchObject({
				name: 'Electric',
				decision: 'PENDING',
				fullAmountExpr: ''
			});
			expect(tableExists(handle, 'cycles')).toBe(false);
			expect(tableExists(handle, 'route_items')).toBe(true);
			const index = handle.sqlite
				.prepare(
					"SELECT name FROM sqlite_master WHERE type = 'index' AND name = 'route_items_payday_id_idx'"
				)
				.get() as { name: string } | undefined;
			expect(index?.name).toBe('route_items_payday_id_idx');
			handle.close();
		}
	});

	it('upgrades REAL peso columns to integer centavos then moves them to paydays', () => {
		const path = fixtureDb(LEGACY_REAL_SCHEMA);
		for (let run = 0; run < 2; run++) {
			const { handle, repos } = openMigrated(path);
			const [rent, variable] = repos.templates.listActive();
			expect(rent?.defaultAmount).toBe(3_700_100);
			expect(variable?.defaultAmount).toBeNull();
			const payday = repos.paydays.listOpen()[0];
			expect(payday?.expectedAmount).toBe(7_500_000);
			expect(payday?.receivedAmount).toBe(7_500_000);
			expect(payday?.receivedAt).toBe('2026-10-15');
			const items = repos.items.listByPayday(payday?.id ?? 0);
			// Legacy cycle_items had no template_id, so open rows stay as stored.
			expect(items[0]?.fullAmount).toBe(1_850_050);
			expect(items[0]?.decision).toBe('PENDING');
			expect(summarize(payday!, items).salary).toBe(7_500_000);
			expect(isFloatingColumn(handle.sqlite, 'template_items', 'default_amount')).toBe(false);
			expect(isFloatingColumn(handle.sqlite, 'paydays', 'expected_amount')).toBe(false);
			expect(isFloatingColumn(handle.sqlite, 'route_items', 'full_amount')).toBe(false);
			handle.close();
		}
	});

	it('backfills one Salary entry per received payday, once', () => {
		const { handle, repos } = openMigrated(':memory:');
		handle.sqlite
			.prepare(
				`INSERT INTO paydays
					(id, title, cadence, scheduled_date, pay_date, received_amount, received_at,
					 is_closed, created_at)
				 VALUES
					(40, 'Paid', 'MID_MONTH', '2026-12-15', '2026-12-15', 5000000, '2026-12-14', 0, 1),
					(41, 'Zero', 'MONTH_END', '2026-12-31', '2026-12-31', NULL, '2026-12-31', 0, 1),
					(42, 'Waiting', 'MID_MONTH', '2027-01-15', '2027-01-15', NULL, NULL, 0, 1)`
			)
			.run();
		for (let run = 0; run < 2; run++) {
			for (const statement of readFileSync(PAYDAY_INCOMES_SQL, 'utf8').split(
				'--> statement-breakpoint'
			)) {
				const sql = statement.trim();
				if (sql) handle.sqlite.exec(sql);
			}
		}
		expect(repos.incomes.listByPayday(40)).toEqual([
			expect.objectContaining({ amount: 5_000_000, source: 'SALARY', receivedAt: '2026-12-14' })
		]);
		expect(repos.incomes.listByPayday(41)).toEqual([
			expect.objectContaining({ amount: 0, source: 'SALARY' })
		]);
		expect(repos.incomes.listByPayday(42)).toEqual([]);
		handle.close();
	});

	it('doubles EVERY non-installment amounts and reseeds open pending mid/end shares', () => {
		const { handle, repos } = openMigrated(':memory:');
		const now = 1;
		handle.sqlite
			.prepare(
				`INSERT INTO template_items
					(id, name, default_amount, minimum_amount, fund_from, installment_count,
					 installments_completed, is_active, is_archived, created_at, cadence)
				 VALUES
					(10, 'Rent', 200000, 40000, 'EVERY', NULL, 0, 1, 0, ?, 'ANY'),
					(11, 'Phone plan', 500000, NULL, 'EVERY', 10, 2, 1, 0, ?, 'ANY'),
					(12, 'Mid only', 300000, NULL, 'MID_MONTH', NULL, 0, 1, 0, ?, 'ANY')`
			)
			.run(now, now, now);
		handle.sqlite
			.prepare(
				`INSERT INTO paydays
					(id, title, cadence, scheduled_date, pay_date, is_closed, created_at)
				 VALUES
					(20, 'Mid', 'MID_MONTH', '2026-12-15', '2026-12-15', 0, ?),
					(21, 'End', 'MONTH_END', '2026-12-31', '2026-12-31', 0, ?),
					(22, 'Done', 'MID_MONTH', '2026-11-15', '2026-11-15', 1, ?)`
			)
			.run(now, now, now);
		handle.sqlite
			.prepare(
				`INSERT INTO route_items
					(id, payday_id, name, full_amount, minimum_amount, chosen_amount, decision,
					 is_done, sort_order, template_id)
				 VALUES
					(30, 20, 'Rent', 100000, 20000, 0, 'PENDING', 0, 0, 10),
					(31, 21, 'Rent', 100000, 20000, 0, 'PENDING', 0, 0, 10),
					(32, 22, 'Rent', 200000, 40000, 200000, 'FULL', 1, 0, 10),
					(33, 20, 'Phone plan', 500000, NULL, 0, 'PENDING', 0, 1, 11)`
			)
			.run();

		for (const statement of readFileSync(EVERY_MONTHLY_SQL, 'utf8').split(
			'--> statement-breakpoint'
		)) {
			const sql = statement.trim();
			if (sql) handle.sqlite.exec(sql);
		}

		const template = (id: number) => repos.templates.listActive().find((t) => t.id === id)!;
		const rent = template(10);
		const phone = template(11);
		const midOnly = template(12);
		expect(rent.defaultAmount).toBe(400_000);
		expect(rent.minimumAmount).toBe(80_000);
		expect(phone.defaultAmount).toBe(500_000);
		expect(midOnly.defaultAmount).toBe(300_000);

		expect(repos.items.listByPayday(20).find((i) => i.id === 30)).toMatchObject({
			fullAmount: 200_000,
			minimumAmount: 40_000
		});
		expect(repos.items.listByPayday(21).find((i) => i.id === 31)).toMatchObject({
			fullAmount: 200_000,
			minimumAmount: 40_000
		});
		expect(repos.items.listByPayday(22).find((i) => i.id === 32)).toMatchObject({
			fullAmount: 200_000,
			minimumAmount: 40_000,
			decision: 'FULL'
		});
		expect(repos.items.listByPayday(20).find((i) => i.id === 33)?.fullAmount).toBe(500_000);
		handle.close();
	});
});
