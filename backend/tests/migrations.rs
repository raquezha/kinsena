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
			assert_eq!(count, 16);
			let currency: String = conn
				.query_row("SELECT currency FROM settings WHERE id = 1", [], |r| {
					r.get(0)
				})
				.map_err(|e| e.to_string())?;
			assert_eq!(currency, "PHP");
			let admin_user: String = conn
				.query_row("SELECT username FROM owner_profile WHERE id = 1", [], |r| {
					r.get(0)
				})
				.map_err(|e| e.to_string())?;
			assert_eq!(admin_user, "admin");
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
		assert_eq!(count, 16);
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

#[test]
fn full_schema_integrity_and_foreign_keys_pass() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("schema.db");
	let db = Db::open(&path).unwrap();
	db.with_conn(|conn| {
		let integrity: String = conn
			.query_row("PRAGMA integrity_check;", [], |r| r.get(0))
			.map_err(|e| e.to_string())?;
		assert_eq!(integrity, "ok");

		let fk_errors: i64 = conn
			.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check;", [], |r| r.get(0))
			.map_err(|e| e.to_string())?;
		assert_eq!(fk_errors, 0);

		for table in [
			"schema_migrations",
			"destinations",
			"template_items",
			"paydays",
			"payday_incomes",
			"route_items",
			"settings",
			"holidays",
			"pay_date_overrides",
			"sessions",
			"activity_events",
			"users",
			"spending_budgets",
			"spending_entries",
			"transactions",
			"owner_profile",
			"server_settings",
		] {
			let exists: i64 = conn
				.query_row(
					"SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
					[table],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			assert_eq!(exists, 1, "expected table {table} to exist");
		}

		for trigger in ["route_item_revision", "transaction_revision"] {
			let exists: i64 = conn
				.query_row(
					"SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger' AND name = ?1",
					[trigger],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			assert_eq!(exists, 1, "expected trigger {trigger} to exist");
		}

		for index in [
			"payday_incomes_payday_id_idx",
			"route_items_payday_id_idx",
			"holidays_date_name_idx",
			"activity_events_created_at_idx",
			"users_single_owner_idx",
			"spending_entries_date_idx",
			"budget_per_payday",
			"transactions_route_item_active_idx",
			"transactions_client_tx_id_idx",
			"transactions_legacy_entry_idx",
			"transactions_occurred_on_idx",
			"transactions_budget_active_idx",
			"transactions_destination_active_idx",
		] {
			let exists: i64 = conn
				.query_row(
					"SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
					[index],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			assert_eq!(exists, 1, "expected index {index} to exist");
		}

		// Verify owner_profile defaults to 'admin' with NULL password_hash.
		let (username, pw_hash): (String, Option<String>) = conn
			.query_row(
				"SELECT username, password_hash FROM owner_profile WHERE id = 1",
				[],
				|r| Ok((r.get(0)?, r.get(1)?)),
			)
			.map_err(|e| e.to_string())?;
		assert_eq!(username, "admin");
		assert!(pw_hash.is_none());
		Ok(())
	})
	.unwrap();
}

#[test]
fn auto_backup_on_upgrade_and_revert_restores_exact_state() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("kinsena.db");
	let backup_dir = dir.path().join("backups");

	// Seed an older v12 database (before profile/admin_settings and admin_credentials).
	{
		let conn = Connection::open(&path).unwrap();
		conn.execute_batch(
			"
			CREATE TABLE schema_migrations (
				id INTEGER PRIMARY KEY NOT NULL,
				name TEXT NOT NULL,
				applied_at INTEGER NOT NULL
			);
			CREATE TABLE settings (
				id INTEGER PRIMARY KEY NOT NULL,
				currency TEXT NOT NULL DEFAULT 'PHP'
			);
			INSERT INTO settings (id, currency) VALUES (1, 'EUR');
			CREATE TABLE destinations (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				name TEXT NOT NULL,
				kind TEXT NOT NULL,
				is_archived INTEGER NOT NULL DEFAULT 0,
				created_at INTEGER NOT NULL
			);
			INSERT INTO destinations (name, kind, created_at) VALUES ('Main Bank', 'ACCOUNT', 1);
			CREATE TABLE template_items (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				name TEXT NOT NULL,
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
			CREATE TABLE payday_incomes (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				payday_id INTEGER NOT NULL,
				amount INTEGER NOT NULL,
				source TEXT NOT NULL,
				received_at TEXT NOT NULL,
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
			CREATE TABLE holidays (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				date TEXT NOT NULL,
				name TEXT NOT NULL,
				kind TEXT NOT NULL,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE pay_date_overrides (
				scheduled_date TEXT PRIMARY KEY NOT NULL,
				pay_date TEXT NOT NULL
			);
			CREATE TABLE sessions (
				token TEXT PRIMARY KEY NOT NULL,
				expires_at INTEGER NOT NULL
			);
			CREATE TABLE activity_events (
				id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
				created_at INTEGER NOT NULL,
				action TEXT NOT NULL,
				payday_id INTEGER,
				entity_type TEXT NOT NULL,
				entity_id INTEGER,
				summary TEXT NOT NULL
			);
			CREATE TABLE users (
				id INTEGER PRIMARY KEY NOT NULL,
				username TEXT NOT NULL COLLATE NOCASE UNIQUE,
				password_hash TEXT NOT NULL,
				role TEXT NOT NULL CHECK (role IN ('owner', 'user', 'demo')),
				enabled INTEGER NOT NULL DEFAULT 1,
				workspace_initialized INTEGER NOT NULL DEFAULT 0,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE spending_budgets (
				id INTEGER PRIMARY KEY AUTOINCREMENT,
				name TEXT NOT NULL,
				amount INTEGER NOT NULL CHECK (amount >= 0),
				start_date TEXT NOT NULL,
				end_date TEXT NOT NULL,
				created_at INTEGER NOT NULL
			);
			CREATE TABLE spending_entries (
				id INTEGER PRIMARY KEY AUTOINCREMENT,
				kind TEXT NOT NULL CHECK (kind IN ('EXPENSE','REFUND')),
				amount INTEGER NOT NULL CHECK (amount > 0),
				category TEXT NOT NULL,
				merchant TEXT NOT NULL DEFAULT '',
				payment_method TEXT NOT NULL DEFAULT '',
				note TEXT NOT NULL DEFAULT '',
				occurred_on TEXT NOT NULL,
				created_at INTEGER NOT NULL
			);
			INSERT INTO spending_entries (kind, amount, category, merchant, occurred_on, created_at)
			VALUES ('EXPENSE', 25000, 'Food', 'Lunch', '2026-07-01', 100);
			INSERT INTO schema_migrations (id, name, applied_at) VALUES
				(1, '0001_baseline_schema', 1),
				(2, '0002_additive_columns_and_incomes_backfill', 1),
				(3, '0003_seed_official_holidays', 1),
				(4, '0004_template_items_routing_columns', 1),
				(5, '0005_template_items_installment_per_payday', 1),
				(6, '0006_account_foundation', 1),
				(7, '0007_session_identity', 1),
				(8, '0008_spending', 1),
				(9, '0009_route_item_revision', 1),
				(10, '0010_budget_payday', 1),
				(11, '0011_spending_preference', 1);
			",
		)
		.unwrap();
	}

	// Opening upgrades from v11 -> v14 and writes a pre-migration backup.
	{
		let db = Db::open(&path).unwrap();
		db.with_conn(|conn| {
			let v: i64 = conn
				.query_row("SELECT MAX(id) FROM schema_migrations", [], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			assert_eq!(v, 16);
			let migrated_tx: i64 = conn
				.query_row("SELECT COUNT(*) FROM transactions WHERE merchant = 'Lunch'", [], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			assert_eq!(migrated_tx, 1);
			let cur: String = conn
				.query_row("SELECT currency FROM settings WHERE id = 1", [], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			assert_eq!(cur, "EUR");
			Ok(())
		})
		.unwrap();
	}

	// Verify exactly one pre-migration backup was created.
	let backups: Vec<_> = std::fs::read_dir(&backup_dir)
		.unwrap()
		.map(|e| e.unwrap().path())
		.collect();
	assert_eq!(backups.len(), 1, "expected 1 pre-migration backup");
	let backup_path = &backups[0];
	kinsena_server::db::backup::verify_integrity(backup_path).unwrap();

	// Reopening with no pending migrations does NOT create another backup.
	drop(Db::open(&path).unwrap());
	let backups_after: Vec<_> = std::fs::read_dir(&backup_dir)
		.unwrap()
		.map(|e| e.unwrap().path())
		.collect();
	assert_eq!(backups_after.len(), 1, "reopen must not create extra backup");

	// Revert / restore back to the pre-migration v11 snapshot.
	kinsena_server::db::backup::restore_backup(backup_path, &path).unwrap();
	{
		let conn = Connection::open(&path).unwrap();
		let v: i64 = conn
			.query_row("SELECT MAX(id) FROM schema_migrations", [], |r| r.get(0))
			.unwrap();
		assert_eq!(v, 11, "reverted DB must be back at v11");
		let dest_name: String = conn
			.query_row("SELECT name FROM destinations WHERE id = 1", [], |r| r.get(0))
			.unwrap();
		assert_eq!(dest_name, "Main Bank");
		let has_owner_profile: i64 = conn
			.query_row(
				"SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'owner_profile'",
				[],
				|r| r.get(0),
			)
			.unwrap();
		assert_eq!(has_owner_profile, 0, "owner_profile must not exist after revert");
	}

	// Re-opening upgrades cleanly again without duplicating spending_entries backfill.
	let db_reupgraded = Db::open(&path).unwrap();
	db_reupgraded
		.with_conn(|conn| {
			let v: i64 = conn
				.query_row("SELECT MAX(id) FROM schema_migrations", [], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			assert_eq!(v, 16);
			let tx_count: i64 = conn
				.query_row("SELECT COUNT(*) FROM transactions WHERE merchant = 'Lunch'", [], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			assert_eq!(tx_count, 1);
			Ok(())
		})
		.unwrap();
}

#[test]
fn migration_0014_preserves_custom_owner_username() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("renamed.db");

	// Create DB with migration 13 already applied and user renamed 'owner' -> 'alex'.
	{
		let db = Db::open(&path).unwrap();
		db.with_conn(|conn| {
			conn.execute(
				"UPDATE owner_profile SET username = 'alex', updated_at = 999 WHERE id = 1",
				[],
			)
			.map_err(|e| e.to_string())?;
			conn.execute("DELETE FROM schema_migrations WHERE id = 14", [])
				.map_err(|e| e.to_string())?;
			Ok(())
		})
		.unwrap();
	}

	let db2 = Db::open(&path).unwrap();
	db2.with_conn(|conn| {
		let username: String = conn
			.query_row("SELECT username FROM owner_profile WHERE id = 1", [], |r| r.get(0))
			.map_err(|e| e.to_string())?;
		assert_eq!(username, "alex");
		Ok(())
	})
	.unwrap();
}
