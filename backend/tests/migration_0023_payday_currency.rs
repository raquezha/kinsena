//! Regression suite for migration 0023_payday_currency and Payday currency ownership.

use kinsena_server::{
	db::Db,
	domain::{IncomeSource, PaydayCadence},
	services::{
		self,
		budgets::{self, BudgetInput},
		models::{
			AddIncomeInput, CreatePaydayInput, CreateRouteItemInput, SetDoneInput,
			UpdateSettingsInput,
		},
		transactions::{self, BillPaymentInput},
	},
};
use rusqlite::Connection;
use tempfile::tempdir;

fn check_sqlite_integrity(conn: &Connection) {
	let integrity: String = conn
		.query_row("PRAGMA integrity_check;", [], |r| r.get(0))
		.unwrap();
	assert_eq!(integrity, "ok", "SQLite integrity_check failed: {integrity}");
	let mut fk_stmt = conn.prepare("PRAGMA foreign_key_check;").unwrap();
	let fk_rows: Vec<String> = fk_stmt
		.query_map([], |r| {
			Ok(format!(
				"{}:{}->{}",
				r.get::<_, String>(0)?,
				r.get::<_, i64>(1)?,
				r.get::<_, String>(2)?
			))
		})
		.unwrap()
		.collect::<Result<Vec<_>, _>>()
		.unwrap();
	assert!(fk_rows.is_empty(), "Foreign key violations: {fk_rows:?}");
}

#[test]
fn php_payday_linked_to_usd_budget_and_usd_expense_never_subtracts_php_from_usd() {
	let dir = tempdir().unwrap();
	let db = Db::open(&dir.path().join("cross_currency.db")).unwrap();

	// 1. User starts in PHP and creates a Payday with a 300,000 centavo (PHP 3,000) bill.
	services::update_settings(
		&db,
		UpdateSettingsInput {
			spending_enabled: Some(true),
			currency: Some("PHP".into()),
			mid_month_salary: None,
			month_end_salary: None,
			pay_rule: None,
		},
	)
	.unwrap();

	let payday = services::create_payday(
		&db,
		CreatePaydayInput {
			title: "PHP Planned Payday".into(),
			cadence: PaydayCadence::MonthEnd,
			scheduled_date: "2026-08-30".into(),
			pay_date: Some("2026-08-30".into()),
			expected_amount: Some("5000".into()),
			note: None,
			currency: None,
		},
	)
	.unwrap();
	assert_eq!(payday.currency.as_deref(), Some("PHP"));

	services::add_income(
		&db,
		payday.id,
		AddIncomeInput {
			amount: "5000".into(),
			source: IncomeSource::Salary,
			note: None,
			received_at: Some("2026-08-30".into()),
			gross_amount: None,
			breakdown: None,
		},
	)
	.unwrap();

	let item = services::add_route_item(
		&db,
		payday.id,
		CreateRouteItemInput {
			name: "PHP Planned Bill".into(),
			full_amount: Some("3000".into()),
			minimum_amount: None,
			destination_id: None,
			due_date: None,
			icon: None,
		},
	)
	.unwrap();

	// 2. User switches preference to USD and creates a USD budget linked to that PHP payday.
	services::update_settings(
		&db,
		UpdateSettingsInput {
			spending_enabled: None,
			currency: Some("USD".into()),
			mid_month_salary: None,
			month_end_salary: None,
			pay_rule: None,
		},
	)
	.unwrap();

	// Existing PHP payday keeps its authoritative PHP currency despite settings change.
	let reloaded_payday = services::get_payday_detail(&db, payday.id).unwrap().payday;
	assert_eq!(reloaded_payday.currency.as_deref(), Some("PHP"));

	let usd_budget_id = budgets::create_budget(
		&db,
		&BudgetInput {
			payday_id: Some(payday.id),
			name: "USD Budget".into(),
			amount: 50_000,
			currency: Some("USD".into()),
			start_date: "2026-08-01".into(),
			end_date: "2026-08-31".into(),
		},
	)
	.unwrap();

	// 3. Record a USD actual expense ($50.00 = 5,000 cents) on the route item.
	transactions::record_bill_payment(
		&db,
		item.id,
		&BillPaymentInput {
			actual_amount: 5_000,
			expected_revision: item.revision,
			record_transaction: true,
			destination_id: None,
			category: None,
			payment_method: None,
			quantity: None,
			unit: None,
			billing_period_start: None,
			billing_period_end: None,
			allow_duplicate: false,
			tx_type: Some("EXPENSE".into()),
			occurred_on: "2026-08-15".into(),
		},
	)
	.unwrap();

	// 4. Recap MUST NOT subtract PHP (300,000) from USD (5,000).
	let recap = budgets::get_budget_recap(&db, usd_budget_id).unwrap();
	let pv = recap.payday_variance.expect("payday_variance present");
	assert_eq!(pv.payday_currency.as_deref(), Some("PHP"));
	assert_eq!(pv.planned_total, None);
	assert_eq!(pv.actual_total, None);
	assert_eq!(pv.variance, None);
	assert_eq!(pv.mismatched_currency_count, 1);
	assert!(pv.bills[0].is_currency_mismatch);
	assert_eq!(pv.bills[0].variance, None);
}

#[test]
fn legacy_v22_db_upgrades_to_v23_preserves_records_and_supports_confirm_and_lifecycle() {
	let dir = tempdir().unwrap();
	let db_path = dir.path().join("legacy_v22.db");

	// Build a populated pre-0023 (v22) database without paydays.currency.
	{
		let _ = Db::open(&db_path).unwrap();
		let conn = Connection::open(&db_path).unwrap();
		conn.execute_batch(
			"PRAGMA foreign_keys = OFF;
			 DROP TABLE IF EXISTS paydays_v22;
			 CREATE TABLE paydays_v22 (
			     id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
			     title TEXT NOT NULL,
			     cadence TEXT NOT NULL,
			     scheduled_date TEXT NOT NULL,
			     pay_date TEXT NOT NULL,
			     expected_amount INTEGER,
			     received_amount INTEGER,
			     received_at TEXT,
			     note TEXT,
			     is_closed INTEGER NOT NULL DEFAULT 0,
			     created_at INTEGER NOT NULL
			 );
			 DROP TABLE paydays;
			 ALTER TABLE paydays_v22 RENAME TO paydays;
			 DELETE FROM schema_migrations WHERE id = 23;
			 UPDATE settings SET currency = 'USD' WHERE id = 1;
			 INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, is_closed, created_at)
			   VALUES (1, 'Legacy Payday', 'MID_MONTH', '2026-07-15', '2026-07-15', 500000, 500000, 0, 1700000000000);
			 INSERT INTO route_items (id, payday_id, name, full_amount, chosen_amount, decision, is_done, sort_order, revision)
			   VALUES (1, 1, 'Legacy Bill', 300000, 300000, 'FULL', 1, 0, 0);
			 INSERT INTO spending_budgets (id, name, amount, currency, start_date, end_date, created_at, payday_id)
			   VALUES (1, 'Legacy Linked Budget', 1000000, 'PHP', '2026-07-01', '2026-07-31', 1700000000000, 1);
			 INSERT INTO transactions (id, type, amount, currency, route_item_id, category, merchant, source, occurred_on, revision, created_at, updated_at)
			   VALUES (10, 'EXPENSE', 320000, 'PHP', 1, 'Bills', 'Legacy Bill', 'PAYDAY', '2026-07-15', 0, 1700000001000, 1700000001000);
			 PRAGMA foreign_keys = ON;",
		)
		.unwrap();
		check_sqlite_integrity(&conn);
	}

	let backup_path = dir.path().join("v22_backup.db");
	std::fs::copy(&db_path, &backup_path).unwrap();

	let db = Db::open(&db_path).unwrap();
	db.with_conn(|conn| {
		check_sqlite_integrity(conn);
		let ver: i64 = conn
			.query_row("SELECT MAX(id) FROM schema_migrations", [], |r| r.get(0))
			.unwrap();
		assert_eq!(ver, 23);
		// Legacy payday currency MUST remain NULL (never guessed from settings.currency = 'USD').
		let cur: Option<String> = conn
			.query_row("SELECT currency FROM paydays WHERE id = 1", [], |r| r.get(0))
			.unwrap();
		assert_eq!(cur, None);
		Ok(())
	})
	.unwrap();

	// Before confirmation: variance is unavailable (None), and normal Payday finish/reopen works!
	let recap_before = budgets::get_budget_recap(&db, 1).unwrap();
	let pv_before = recap_before.payday_variance.unwrap();
	assert_eq!(pv_before.payday_currency, None);
	assert_eq!(pv_before.variance, None);
	assert_eq!(pv_before.bills[0].variance, None);

	// Normal Payday lifecycle (finish & reopen) works without confirming currency and preserves NULL.
	let finished = services::finish_payday(&db, 1).unwrap();
	assert!(finished.is_closed);
	assert_eq!(finished.currency, None);
	let reopened = services::reopen_payday(&db, 1).unwrap();
	assert!(!reopened.is_closed);
	assert_eq!(reopened.currency, None);

	// Confirm legacy payday currency once -> PHP; variance becomes available; currency is immutable.
	let confirmed = services::confirm_payday_currency(&db, 1, "PHP").unwrap();
	assert_eq!(confirmed.currency.as_deref(), Some("PHP"));
	// Idempotent on same currency; rejected on different currency.
	assert_eq!(
		services::confirm_payday_currency(&db, 1, "php").unwrap().currency.as_deref(),
		Some("PHP")
	);
	assert!(services::confirm_payday_currency(&db, 1, "USD").is_err());

	// Finish & reopen preserves confirmed currency.
	let finished2 = services::finish_payday(&db, 1).unwrap();
	assert_eq!(finished2.currency.as_deref(), Some("PHP"));
	let reopened2 = services::reopen_payday(&db, 1).unwrap();
	assert_eq!(reopened2.currency.as_deref(), Some("PHP"));

	// Now variance computes cleanly: 320,000 - 300,000 = +20,000.
	let recap_after = budgets::get_budget_recap(&db, 1).unwrap();
	let pv_after = recap_after.payday_variance.unwrap();
	assert_eq!(pv_after.payday_currency.as_deref(), Some("PHP"));
	assert_eq!(pv_after.variance, Some(20_000));
	assert_eq!(pv_after.bills[0].variance, Some(20_000));

	// Normal Payday item toggle still works.
	let toggled = services::set_item_done(
		&db,
		1,
		SetDoneInput {
			is_done: false,
			expected_revision: 0,
		},
	)
	.unwrap();
	assert!(!toggled.is_done);

	// Backup file remains intact at v22.
	let backup_conn = Connection::open(&backup_path).unwrap();
	let backup_ver: i64 = backup_conn
		.query_row("SELECT MAX(id) FROM schema_migrations", [], |r| r.get(0))
		.unwrap();
	assert_eq!(backup_ver, 22);
}
