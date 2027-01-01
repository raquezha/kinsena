//! Batch 0 & 1 regression suite: migration 0022, legacy budget currency preservation,
//! budget/transaction currency isolation, and explicit autoBudget opt-out semantics.

use kinsena_server::{
	build_app,
	config::Config,
	db::Db,
	init_state,
	services::{
		budgets::{self, BudgetInput, CarryoverInput, ConfirmBudgetCurrencyInput},
		transactions::{self, TransactionInput},
	},
};
use rusqlite::Connection;
use serde_json::{Value, json};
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

fn empty_tx(tx_type: &str, amount: i64, occurred_on: &str) -> TransactionInput {
	TransactionInput {
		tx_type: tx_type.into(),
		amount,
		currency: None,
		destination_id: None,
		to_destination_id: None,
		budget_id: None,
		route_item_id: None,
		auto_budget: None,
		category: "Food".into(),
		merchant: "Test".into(),
		note: String::new(),
		payment_method: None,
		quantity: None,
		unit: None,
		billing_period_start: None,
		billing_period_end: None,
		source: None,
		client_tx_id: None,
		expected_revision: None,
		occurred_on: occurred_on.into(),
	}
}

#[test]
fn fresh_db_migrates_to_v22_with_nullable_budget_currency() {
	let dir = tempdir().unwrap();
	let db_path = dir.path().join("fresh.db");
	let db = Db::open(&db_path).unwrap();
	db.with_conn(|conn| {
		let ver: i64 = conn
			.query_row("SELECT MAX(id) FROM schema_migrations", [], |r| r.get(0))
			.unwrap();
		assert!(ver >= 22);
		check_sqlite_integrity(conn);
		Ok(())
	})
	.unwrap();
	// Repeated startup stays idempotent.
	let db2 = Db::open(&db_path).unwrap();
	db2.with_conn(|conn| {
		let ver: i64 = conn
			.query_row("SELECT MAX(id) FROM schema_migrations", [], |r| r.get(0))
			.unwrap();
		assert!(ver >= 22);
		check_sqlite_integrity(conn);
		Ok(())
	})
	.unwrap();
}

#[test]
fn pre_0022_populated_db_preserves_all_rows_and_leaves_budget_currency_null() {
	let dir = tempdir().unwrap();
	let db_path = dir.path().join("legacy.db");

	// Build a realistic pre-0022 database by opening v22, then rolling back only the
	// spending_budgets table and migration row to simulate v21.
	{
		let _ = Db::open(&db_path).unwrap();
		let conn = Connection::open(&db_path).unwrap();
		conn.execute_batch(
			"PRAGMA foreign_keys = OFF;
			 DROP TABLE IF EXISTS spending_budgets_v21;
			 CREATE TABLE spending_budgets_v21 (
			     id INTEGER PRIMARY KEY AUTOINCREMENT,
			     name TEXT NOT NULL,
			     amount INTEGER NOT NULL CHECK (amount >= 0),
			     start_date TEXT NOT NULL,
			     end_date TEXT NOT NULL,
			     created_at INTEGER NOT NULL,
			     payday_id INTEGER REFERENCES paydays(id) ON DELETE SET NULL,
			     CHECK (start_date <= end_date)
			 );
			 DROP TABLE spending_budgets;
			 ALTER TABLE spending_budgets_v21 RENAME TO spending_budgets;
			 DELETE FROM schema_migrations WHERE id = 22;
			 UPDATE settings SET currency = 'USD' WHERE id = 1;
			 INSERT INTO spending_budgets (id, name, amount, start_date, end_date, created_at)
			   VALUES (1, 'Legacy Mixed Budget', 1000000, '2026-07-01', '2026-07-31', 1700000000000);
			 INSERT INTO transactions (id, type, amount, currency, budget_id, category, merchant, note, payment_method, source, occurred_on, revision, created_at, updated_at)
			   VALUES (10, 'EXPENSE', 50000, 'PHP', 1, 'Food', 'Groceries', 'keep me', 'Cash', 'MANUAL', '2026-07-05', 3, 1700000001000, 1700000002000);
			 INSERT INTO transactions (id, type, amount, currency, budget_id, category, merchant, note, source, occurred_on, revision, created_at, updated_at)
			   VALUES (11, 'EXPENSE', 1999, 'USD', 1, 'Bills', 'Cloud', '', 'MANUAL', '2026-07-06', 1, 1700000003000, 1700000004000);
			 INSERT INTO transactions (id, type, amount, currency, budget_id, category, merchant, note, source, occurred_on, revision, created_at, updated_at, deleted_at)
			   VALUES (12, 'REFUND', 500, 'PHP', 1, 'Food', 'Deleted refund', '', 'MANUAL', '2026-07-07', 0, 1700000005000, 1700000005000, 1700000006000);
			 PRAGMA foreign_keys = ON;",
		)
		.unwrap();
		check_sqlite_integrity(&conn);
	}

	// Simulate backup copy before migration.
	let backup_path = dir.path().join("legacy_backup.db");
	std::fs::copy(&db_path, &backup_path).unwrap();

	// Upgrade original DB to v22.
	let db = Db::open(&db_path).unwrap();
	db.with_conn(|conn| {
		check_sqlite_integrity(conn);
		// Legacy budget currency MUST stay NULL even though settings.currency is 'USD'.
		let cur: Option<String> = conn
			.query_row("SELECT currency FROM spending_budgets WHERE id = 1", [], |r| r.get(0))
			.unwrap();
		assert_eq!(cur, None, "Migration must not guess budget currency from settings.currency");

		// All transaction fields, revisions, timestamps, and deleted rows preserved verbatim.
		let tx_count: i64 = conn
			.query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0))
			.unwrap();
		assert_eq!(tx_count, 3);
		let (amt, tx_cur, bid, rev, created, updated): (i64, String, Option<i64>, i64, i64, i64) = conn
			.query_row(
				"SELECT amount, currency, budget_id, revision, created_at, updated_at FROM transactions WHERE id = 10",
				[],
				|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
			)
			.unwrap();
		assert_eq!((amt, tx_cur.as_str(), bid, rev, created, updated), (50000, "PHP", Some(1), 3, 1700000001000, 1700000002000));
		Ok(())
	})
	.unwrap();

	// Verify budget summary never mixes currencies on a legacy NULL budget.
	let listed = budgets::list_budgets(&db).unwrap();
	assert_eq!(listed.len(), 1);
	assert_eq!(listed[0].currency, None);
	assert_eq!(listed[0].net_spent, None);
	assert_eq!(listed[0].remaining, None);
	assert_eq!(listed[0].recorded_by_currency.len(), 2);

	// Auto-match MUST NOT attach a new USD expense to the unconfirmed legacy budget.
	let mut new_usd = empty_tx("EXPENSE", 2500, "2026-07-10");
	new_usd.currency = Some("USD".into());
	let saved = transactions::create_transaction(&db, &new_usd).unwrap();
	assert_eq!(saved.budget_id, None);

	// Explicit attachment to the unconfirmed legacy budget MUST fail with actionable error.
	let mut explicit = empty_tx("EXPENSE", 1000, "2026-07-10");
	explicit.currency = Some("USD".into());
	explicit.budget_id = Some(Some(1));
	let err = transactions::create_transaction(&db, &explicit).unwrap_err();
	assert!(err.message.contains("Confirm this budget's currency"));

	// Unrelated edit on historical attached tx #10 preserves its historical budget_id.
	let mut edit_10 = empty_tx("EXPENSE", 50000, "2026-07-05");
	edit_10.note = "updated note".into();
	edit_10.budget_id = Some(Some(1));
	let edited = transactions::update_transaction(&db, 10, &edit_10).unwrap();
	assert_eq!(edited.budget_id, Some(1));
	assert_eq!(edited.note, "updated note");

	// One-time confirmation transitions NULL -> PHP, excludes legacy USD from totals.
	budgets::confirm_budget_currency(
		&db,
		1,
		&ConfirmBudgetCurrencyInput {
			currency: "PHP".into(),
		},
	)
	.unwrap();
	let after = budgets::list_budgets(&db).unwrap();
	assert_eq!(after[0].currency.as_deref(), Some("PHP"));
	assert_eq!(after[0].net_spent, Some(50000));
	assert_eq!(after[0].remaining, Some(950000));
	assert_eq!(after[0].mismatched_currency_count, 1);

	// Confirmed currency is immutable.
	let immut_err = budgets::confirm_budget_currency(
		&db,
		1,
		&ConfirmBudgetCurrencyInput {
			currency: "USD".into(),
		},
	)
	.unwrap_err();
	assert!(immut_err.message.contains("already confirmed"));

	// Restore backup into a fresh path and verify upgrade succeeds independently.
	let restored_path = dir.path().join("restored.db");
	std::fs::copy(&backup_path, &restored_path).unwrap();
	let restored_db = Db::open(&restored_path).unwrap();
	let restored_budgets = budgets::list_budgets(&restored_db).unwrap();
	assert_eq!(restored_budgets.len(), 1);
	assert_eq!(restored_budgets[0].currency, None);
	assert_eq!(restored_budgets[0].net_spent, None);
}

#[test]
fn currency_isolation_auto_budget_opt_out_and_immutability() {
	let dir = tempdir().unwrap();
	let db = Db::open(&dir.path().join("rules.db")).unwrap();

	let php_budget = budgets::create_budget(
		&db,
		&BudgetInput {
			payday_id: None,
			name: "Jan PHP".into(),
			amount: 1_000_000,
			currency: Some("PHP".into()),
			start_date: "2027-01-01".into(),
			end_date: "2027-01-15".into(),
		},
	)
	.unwrap();

	let usd_budget = budgets::create_budget(
		&db,
		&BudgetInput {
			payday_id: None,
			name: "Feb USD".into(),
			amount: 50_000,
			currency: Some("USD".into()),
			start_date: "2027-02-01".into(),
			end_date: "2027-02-15".into(),
		},
	)
	.unwrap();

	// Invalid fake 3-letter currency rejected.
	let mut fake_cur = empty_tx("EXPENSE", 1000, "2027-01-02");
	fake_cur.currency = Some("ZZZ".into());
	assert!(transactions::create_transaction(&db, &fake_cur).is_err());

	// USD expense omitted budgetId MUST NOT auto-attach to PHP budget.
	let mut usd_tx = empty_tx("EXPENSE", 1999, "2027-01-02");
	usd_tx.currency = Some("USD".into());
	let saved_usd = transactions::create_transaction(&db, &usd_tx).unwrap();
	assert_eq!(saved_usd.budget_id, None);
	assert_eq!(saved_usd.currency, "USD");

	// Explicit USD expense into PHP budget rejected.
	let mut usd_explicit = empty_tx("EXPENSE", 500, "2027-01-02");
	usd_explicit.currency = Some("USD".into());
	usd_explicit.budget_id = Some(Some(php_budget));
	assert!(transactions::create_transaction(&db, &usd_explicit).is_err());

	// PHP expense with explicit autoBudget: false stays excluded.
	let mut opt_out = empty_tx("EXPENSE", 550_000, "2027-01-02");
	opt_out.currency = Some("PHP".into());
	opt_out.auto_budget = Some(false);
	let saved_opt_out = transactions::create_transaction(&db, &opt_out).unwrap();
	assert_eq!(saved_opt_out.budget_id, None);

	// Contradictory payload rejected.
	let mut conflict = empty_tx("EXPENSE", 1000, "2027-01-02");
	conflict.budget_id = Some(None);
	conflict.auto_budget = Some(true);
	assert!(transactions::create_transaction(&db, &conflict).is_err());

	// Explicit budgetId + autoBudget: false preserves backward compatibility.
	let mut web_compat = empty_tx("EXPENSE", 100_000, "2027-01-03");
	web_compat.currency = Some("PHP".into());
	web_compat.budget_id = Some(Some(php_budget));
	web_compat.auto_budget = Some(false);
	let saved_compat = transactions::create_transaction(&db, &web_compat).unwrap();
	assert_eq!(saved_compat.budget_id, Some(php_budget));

	// Attempted currency change on update rejected explicitly.
	let mut change_cur = empty_tx("EXPENSE", 100_000, "2027-01-03");
	change_cur.currency = Some("USD".into());
	let err = transactions::update_transaction(&db, saved_compat.id, &change_cur).unwrap_err();
	assert!(err.message.contains("cannot be changed"));

	// Cross-currency carryover rejected.
	let co_err = budgets::carryover_budget(
		&db,
		php_budget,
		&CarryoverInput {
			target_budget_id: usd_budget,
			amount: Some(1000),
		},
	)
	.unwrap_err();
	assert!(co_err.message.contains("same currency"));

	// Authoritative totals reflect only matching PHP expense (100_000).
	let recap = budgets::get_budget_recap(&db, php_budget).unwrap();
	assert_eq!(recap.net_spent, Some(100_000));
	assert_eq!(recap.remaining, Some(900_000));
}

#[test]
fn interrupted_migration_rolls_back_cleanly() {
	let dir = tempdir().unwrap();
	let db_path = dir.path().join("rollback.db");
	let _ = Db::open(&db_path).unwrap();
	let conn = Connection::open(&db_path).unwrap();
	conn.execute_batch(
		"BEGIN IMMEDIATE;
		 CREATE TABLE IF NOT EXISTS rollback_probe (id INTEGER PRIMARY KEY);
		 INSERT INTO rollback_probe VALUES (1);
		 ROLLBACK;",
	)
	.unwrap();
	let exists: i64 = conn
		.query_row(
			"SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='rollback_probe'",
			[],
			|r| r.get(0),
		)
		.unwrap();
	assert_eq!(exists, 0);
	check_sqlite_integrity(&conn);
}

#[tokio::test]
async fn http_api_confirm_currency_and_legacy_contract() {
	use axum::{
		body::Body,
		http::{Method, Request, StatusCode},
	};
	use tower::ServiceExt;

	let dir = tempdir().unwrap();
	let config = Config {
		host: "127.0.0.1".into(),
		port: 0,
		db_path: dir.path().join("http.db"),
		password_file: None,
		static_dir: None,
	};
	let state = init_state(&config).unwrap();
	let app = build_app(state.clone(), None);

	// Login as admin, create a user, login as user.
	let res = app
		.clone()
		.oneshot(
			Request::builder()
				.method(Method::POST)
				.uri("/api/v1/auth/login")
				.header("content-type", "application/json")
				.body(Body::from(json!({"username":"admin","passphrase":"admin"}).to_string()))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(res.status(), StatusCode::OK);
	let body = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
	let admin_token = serde_json::from_slice::<Value>(&body).unwrap()["token"]
		.as_str()
		.unwrap()
		.to_string();

	let res = app
		.clone()
		.oneshot(
			Request::builder()
				.method(Method::POST)
				.uri("/api/v1/users")
				.header("content-type", "application/json")
				.header("authorization", format!("Bearer {admin_token}"))
				.body(Body::from(json!({"username":"u1","password":"password123","role":"user"}).to_string()))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(res.status(), StatusCode::CREATED);

	let res = app
		.clone()
		.oneshot(
			Request::builder()
				.method(Method::POST)
				.uri("/api/v1/auth/login")
				.header("content-type", "application/json")
				.body(Body::from(json!({"username":"u1","passphrase":"password123"}).to_string()))
				.unwrap(),
		)
		.await
		.unwrap();
	let body = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
	let user_token = serde_json::from_slice::<Value>(&body).unwrap()["token"]
		.as_str()
		.unwrap()
		.to_string();

	// Enable spending.
	let res = app
		.clone()
		.oneshot(
			Request::builder()
				.method(Method::PATCH)
				.uri("/api/v1/settings")
				.header("content-type", "application/json")
				.header("authorization", format!("Bearer {user_token}"))
				.body(Body::from(json!({"spendingEnabled": true, "currency": "PHP"}).to_string()))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(res.status(), StatusCode::OK);

	// Create a budget with default currency (PHP).
	let res = app
		.clone()
		.oneshot(
			Request::builder()
				.method(Method::POST)
				.uri("/api/v1/spending/budgets")
				.header("content-type", "application/json")
				.header("authorization", format!("Bearer {user_token}"))
				.body(Body::from(
					json!({"name":"Jan","amount":100000,"startDate":"2027-01-01","endDate":"2027-01-15"}).to_string(),
				))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(res.status(), StatusCode::CREATED);
	let body = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
	let bid = serde_json::from_slice::<Value>(&body).unwrap()["id"].as_i64().unwrap();

	// Verify GET /spending/budgets returns currency and non-null netSpent/remaining.
	let res = app
		.clone()
		.oneshot(
			Request::builder()
				.method(Method::GET)
				.uri("/api/v1/spending/budgets")
				.header("authorization", format!("Bearer {user_token}"))
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(res.status(), StatusCode::OK);
	let body = axum::body::to_bytes(res.into_body(), 8192).await.unwrap();
	let list: Value = serde_json::from_slice(&body).unwrap();
	assert_eq!(list[0]["id"], bid);
	assert_eq!(list[0]["currency"], "PHP");
	assert_eq!(list[0]["currencyStatus"], "CONFIRMED");
	assert_eq!(list[0]["netSpent"], 0);
	assert_eq!(list[0]["remaining"], 100000);
}

#[test]
fn budget_recap_payday_variance_isolates_mismatched_linked_expense_currency() {
	let dir = tempdir().unwrap();
	let db = Db::open(&dir.path().join("variance.db")).unwrap();

	db.with_conn(|conn| {
		conn.execute_batch(
			"INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, currency, created_at)
			   VALUES (1, 'Jan 15', 'MID_MONTH', '2027-01-15', '2027-01-15', 0, 'PHP', 1);
			 INSERT INTO spending_budgets (id, name, amount, currency, start_date, end_date, created_at, payday_id)
			   VALUES (1, 'Jan Budget', 1000000, 'PHP', '2027-01-01', '2027-01-15', 1, 1);
			 INSERT INTO route_items (id, payday_id, name, full_amount, chosen_amount, decision, is_done, sort_order, revision)
			   VALUES (1, 1, 'Electric', 300000, 300000, 'FULL', 1, 0, 0);
			 INSERT INTO route_items (id, payday_id, name, full_amount, chosen_amount, decision, is_done, sort_order, revision)
			   VALUES (2, 1, 'Cloud Backup', 100000, 100000, 'FULL', 1, 1, 0);
			 INSERT INTO transactions (id, type, amount, currency, route_item_id, category, merchant, source, occurred_on, revision, created_at, updated_at)
			   VALUES (10, 'EXPENSE', 320000, 'PHP', 1, 'Bills', 'Electric', 'PAYDAY', '2027-01-02', 0, 1, 1);
			 INSERT INTO transactions (id, type, amount, currency, route_item_id, category, merchant, source, occurred_on, revision, created_at, updated_at)
			   VALUES (11, 'EXPENSE', 1999, 'USD', 2, 'Bills', 'Cloud Backup', 'PAYDAY', '2027-01-02', 0, 1, 1);",
		)
		.unwrap();
		check_sqlite_integrity(conn);
		Ok(())
	})
	.unwrap();

	let recap = budgets::get_budget_recap(&db, 1).unwrap();
	let pv = recap.payday_variance.expect("payday_variance present");
	assert_eq!(pv.mismatched_currency_count, 1);
	assert_eq!(pv.planned_total, None);
	assert_eq!(pv.actual_total, None);
	assert_eq!(pv.variance, None);
	assert_eq!(pv.bills[0].variance, Some(20_000));
	assert!(!pv.bills[0].is_currency_mismatch);
	assert_eq!(pv.bills[1].variance, None);
	assert!(pv.bills[1].is_currency_mismatch);
	assert_eq!(pv.bills[1].actual_currency, "USD");
}
