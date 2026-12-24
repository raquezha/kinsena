use kinsena_server::db::Db;
use rusqlite::Connection;
use tempfile::TempDir;

#[test]
fn fresh_and_reopened_db_migrations_are_idempotent() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("fresh.db");

	{
		let db = Db::open(&path).unwrap();
		db.with_conn(|conn| {
			let count: i64 = conn
				.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			assert_eq!(count, 10);
			let currency: String = conn
				.query_row("SELECT currency FROM settings WHERE id = 1", [], |r| {
					r.get(0)
				})
				.map_err(|e| e.to_string())?;
			assert_eq!(currency, "PHP");
			Ok(())
		})
		.unwrap();
	}

	// Reopening is a safe no-op
	let db2 = Db::open(&path).unwrap();
	db2.with_conn(|conn| {
		let count: i64 = conn
			.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
			.map_err(|e| e.to_string())?;
		assert_eq!(count, 10);
		Ok(())
	})
	.unwrap();
}

#[test]
fn upgrades_legacy_db_in_place_and_backfills_incomes() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("legacy.db");

	// Simulate an older pre-0008/0012 Kinsena SQLite file
	{
		let conn = Connection::open(&path).unwrap();
		conn.execute_batch(
			"
			CREATE TABLE destinations (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				name TEXT NOT NULL,
				kind TEXT NOT NULL,
				is_archived INTEGER NOT NULL DEFAULT 0,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE template_items (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				name TEXT NOT NULL,
				default_amount INTEGER,
				minimum_amount INTEGER,
				due_day INTEGER,
				fund_from TEXT NOT NULL DEFAULT 'BEFORE_DUE',
				destination_id INTEGER,
				cadence TEXT NOT NULL DEFAULT 'ANY',
				is_archived INTEGER NOT NULL DEFAULT 0,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE paydays (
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
			CREATE TABLE route_items (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				payday_id INTEGER,
				destination_id INTEGER,
				name TEXT NOT NULL,
				full_amount INTEGER NOT NULL DEFAULT 0,
				full_amount_expr TEXT,
				minimum_amount INTEGER,
				chosen_amount INTEGER NOT NULL DEFAULT 0,
				decision TEXT NOT NULL DEFAULT 'PENDING',
				due_date TEXT,
				is_done INTEGER NOT NULL DEFAULT 0,
				sort_order INTEGER NOT NULL DEFAULT 0,
				template_id INTEGER
			);
			CREATE TABLE settings (
				id INTEGER PRIMARY KEY NOT NULL,
				currency TEXT NOT NULL DEFAULT 'PHP',
				mid_month_salary INTEGER,
				month_end_salary INTEGER
			);
			INSERT INTO settings (id, currency) VALUES (1, 'USD');
			INSERT INTO paydays (title, cadence, scheduled_date, pay_date, received_amount, received_at, is_closed, created_at)
			VALUES ('Legacy Payday', 'MID_MONTH', '2026-01-15', '2026-01-15', 500000, '2026-01-15', 0, 1000);
			",
		)
		.unwrap();
	}

	let db = Db::open(&path).unwrap();
	db.with_conn(|conn| {
		// Preserved settings
		let currency: String = conn
			.query_row("SELECT currency FROM settings WHERE id = 1", [], |r| {
				r.get(0)
			})
			.map_err(|e| e.to_string())?;
		assert_eq!(currency, "USD");

		// Added missing columns cleanly
		let has_icon: i64 = conn
			.query_row(
				"SELECT COUNT(*) FROM pragma_table_info('template_items') WHERE name = 'icon'",
				[],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())?;
		assert_eq!(has_icon, 1);

		// Backfilled payday_incomes from legacy paydays.received_amount
		let income_amt: i64 = conn
			.query_row(
				"SELECT amount FROM payday_incomes WHERE payday_id = 1",
				[],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())?;
		assert_eq!(income_amt, 500_000);
		Ok(())
	})
	.unwrap();
}

#[test]
fn repairs_drifted_db_even_when_all_migration_ids_are_recorded() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("drifted.db");

	{
		let conn = Connection::open(&path).unwrap();
		conn.execute_batch(
			"
			CREATE TABLE schema_migrations (
				id INTEGER PRIMARY KEY NOT NULL,
				name TEXT NOT NULL,
				applied_at INTEGER NOT NULL
			);
			INSERT INTO schema_migrations (id, name, applied_at) VALUES
				(1, '0001_baseline_schema', 1),
				(2, '0002_additive_columns_and_incomes_backfill', 1),
				(3, '0003_seed_official_holidays', 1),
				(4, '0004_template_items_routing_columns', 1),
				(5, '0005_template_items_installment_per_payday', 1);
			CREATE TABLE destinations (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				name TEXT NOT NULL,
				kind TEXT NOT NULL,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE template_items (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				name TEXT NOT NULL,
				default_amount INTEGER,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE paydays (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				title TEXT NOT NULL,
				cadence TEXT NOT NULL,
				scheduled_date TEXT NOT NULL,
				pay_date TEXT NOT NULL,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE route_items (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				payday_id INTEGER,
				destination_id INTEGER,
				name TEXT NOT NULL,
				full_amount INTEGER NOT NULL DEFAULT 0,
				chosen_amount INTEGER NOT NULL DEFAULT 0,
				decision TEXT NOT NULL DEFAULT 'PENDING',
				is_done INTEGER NOT NULL DEFAULT 0,
				sort_order INTEGER NOT NULL DEFAULT 0
			);
			CREATE TABLE settings (
				id INTEGER PRIMARY KEY NOT NULL,
				currency TEXT NOT NULL DEFAULT 'PHP'
			);
			INSERT INTO settings (id, currency) VALUES (1, 'PHP');
			",
		)
		.unwrap();
	}

	let db = Db::open(&path).unwrap();
	db.with_conn(|conn| {
		for (table, col) in [
			("destinations", "is_archived"),
			("template_items", "installment_per_payday"),
			("template_items", "fund_from"),
			("template_items", "icon"),
			("paydays", "is_closed"),
			("route_items", "full_amount_expr"),
			("route_items", "decision_reason"),
			("route_items", "revision"),
			("settings", "pay_rule"),
		] {
			let sql = format!(
				"SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name = '{col}'"
			);
			let present: i64 = conn.query_row(&sql, [], |r| r.get(0)).map_err(|e| e.to_string())?;
			assert_eq!(present, 1, "expected {table}.{col} to be repaired");
		}
		Ok(())
	})
	.unwrap();
}

#[test]
fn account_foundation_preserves_existing_records_and_enforces_unique_owner() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("existing.db");
	let db = Db::open(&path).unwrap();
	db.with_conn(|conn| {
		conn.execute("INSERT INTO destinations (name, kind, created_at) VALUES ('Private account', 'ACCOUNT', 1)", [])
			.map_err(|e| e.to_string())?;
		conn.execute("INSERT INTO users (username, password_hash, role, created_at) VALUES ('owner', 'example-hash', 'owner', 1)", [])
			.map_err(|e| e.to_string())?;
		assert!(conn.execute("INSERT INTO users (username, password_hash, role, created_at) VALUES ('OWNER', 'example-hash', 'user', 1)", []).is_err());
		assert!(conn.execute("INSERT INTO users (username, password_hash, role, created_at) VALUES ('other', 'example-hash', 'owner', 1)", []).is_err());
		Ok(())
	}).unwrap();
	drop(db);
	let db = Db::open(&path).unwrap();
	db.with_conn(|conn| {
		let name: String = conn.query_row("SELECT name FROM destinations", [], |row| row.get(0)).map_err(|e| e.to_string())?;
		assert_eq!(name, "Private account");
		let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0)).map_err(|e| e.to_string())?;
		assert_eq!(count, 1);
		Ok(())
	}).unwrap();
}
