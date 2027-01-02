use rusqlite::{params, Connection, OptionalExtension};
use std::time::{SystemTime, UNIX_EPOCH};

struct Migration {
	id: i64,
	name: &'static str,
	run: fn(&Connection) -> Result<(), String>,
}

const MIGRATIONS: &[Migration] = &[
	Migration {
		id: 1,
		name: "0001_baseline_schema",
		run: migrate_0001_baseline,
	},
	Migration {
		id: 2,
		name: "0002_additive_columns_and_incomes_backfill",
		run: migrate_0002_additive_columns,
	},
	Migration {
		id: 3,
		name: "0003_seed_official_holidays",
		run: migrate_0003_seed_holidays,
	},
	Migration {
		id: 4,
		name: "0004_template_items_routing_columns",
		run: migrate_0004_template_routing_columns,
	},
	Migration {
		id: 5,
		name: "0005_template_items_installment_per_payday",
		run: migrate_0005_installment_per_payday,
	},
	Migration {
		id: 6,
		name: "0006_account_foundation",
		run: migrate_0006_account_foundation,
	},
	Migration {
		id: 7,
		name: "0007_session_identity",
		run: migrate_0007_session_identity,
	},
	Migration {
		id: 8,
		name: "0008_spending",
		run: migrate_0008_spending,
	},
	Migration {
		id: 9,
		name: "0009_route_item_revision",
		run: migrate_0009_route_item_revision,
	},
	Migration {
		id: 10,
		name: "0010_budget_payday",
		run: migrate_0010_budget_payday,
	},
	Migration {
		id: 11,
		name: "0011_spending_preference",
		run: |conn| ensure_column(conn, "settings", "spending_enabled", "INTEGER NOT NULL DEFAULT 1"),
	},
	Migration {
		id: 12,
		name: "0012_transactions_v2",
		run: migrate_0012_transactions_v2,
	},
	Migration {
		id: 13,
		name: "0013_profile_and_admin_settings",
		run: migrate_0013_profile_and_admin_settings,
	},
	Migration {
		id: 14,
		name: "0014_admin_credentials",
		run: migrate_0014_admin_credentials,
	},
	Migration {
		id: 15,
		name: "0015_admin_server_controls",
		run: migrate_0015_admin_server_controls,
	},
	Migration {
		id: 16,
		name: "0016_user_ban",
		run: migrate_0016_user_ban,
	},
	Migration {
		id: 17,
		name: "0017_route_item_installment_step",
		run: migrate_0017_route_item_installment_step,
	},
	Migration {
		id: 18,
		name: "0018_transaction_payment_method",
		run: migrate_0018_transaction_payment_method,
	},
	Migration {
		id: 19,
		name: "0019_detached_expense_provenance",
		run: migrate_0019_detached_expense_provenance,
	},
	Migration {
		id: 20,
		name: "0020_allow_linked_budget_membership",
		run: migrate_0020_allow_linked_budget_membership,
	},
	Migration {
		id: 21,
		name: "0021_expense_quantity_details",
		run: migrate_0021_expense_quantity_details,
	},
	Migration {
		id: 22,
		name: "0022_budget_currency",
		run: migrate_0022_budget_currency,
	},
	Migration {
		id: 23,
		name: "0023_payday_currency",
		run: migrate_0023_payday_currency,
	},
	Migration {
		id: 24,
		name: "0024_purchase_groups_and_payment_methods",
		run: migrate_0024_purchase_groups_and_payment_methods,
	},
];

pub fn latest_version() -> i64 {
	MIGRATIONS.last().map(|m| m.id).unwrap_or(0)
}

pub fn applied_version(conn: &Connection) -> Result<i64, String> {
	if !has_table(conn, "schema_migrations")? {
		return Ok(0);
	}
	conn.query_row(
		"SELECT COALESCE(MAX(id), 0) FROM schema_migrations",
		[],
		|r| r.get(0),
	)
	.map_err(|e| format!("Failed reading schema_migrations version: {e}"))
}

pub fn pending_count(conn: &Connection) -> Result<usize, String> {
	if !has_table(conn, "schema_migrations")? {
		return Ok(MIGRATIONS.len());
	}
	let mut pending = 0;
	for m in MIGRATIONS {
		let applied: i64 = conn
			.query_row(
				"SELECT COUNT(*) FROM schema_migrations WHERE id = ?1",
				[m.id],
				|r| r.get(0),
			)
			.map_err(|e| format!("Failed checking migration {}: {e}", m.name))?;
		if applied == 0 {
			pending += 1;
		}
	}
	Ok(pending)
}

fn migrate_0010_budget_payday(conn: &Connection) -> Result<(), String> {
	ensure_column(conn, "spending_budgets", "payday_id", "INTEGER REFERENCES paydays(id) ON DELETE SET NULL")?;
	conn.execute_batch(
		"CREATE UNIQUE INDEX IF NOT EXISTS budget_per_payday ON spending_budgets(payday_id)
		 WHERE payday_id IS NOT NULL;",
	).map_err(|e| e.to_string())
}

fn migrate_0009_route_item_revision(conn: &Connection) -> Result<(), String> {
	ensure_column(conn, "route_items", "revision", "INTEGER NOT NULL DEFAULT 0")?;
	// Cover legacy toggles, edits and moves between paydays too. Reordering is independent.
	conn.execute_batch(
		"CREATE TRIGGER IF NOT EXISTS route_item_revision
		 AFTER UPDATE OF is_done, payday_id, decision, chosen_amount, full_amount,
		                 minimum_amount, destination_id, name, due_date ON route_items
		 BEGIN
		     UPDATE route_items SET revision = OLD.revision + 1 WHERE id = NEW.id;
		 END;",
	)
	.map_err(|e| e.to_string())
}

fn migrate_0017_route_item_installment_step(conn: &Connection) -> Result<(), String> {
	// NULL means the contribution of a legacy completion is not known.
	ensure_column(conn, "route_items", "installment_step", "INTEGER CHECK (installment_step IN (0, 1))")?;
	// An older binary can still change is_done. Clear the marker on any transition
	// so subsequent upgrades do not mistake a prior completion for the active one.
	conn.execute_batch(
		"CREATE TRIGGER IF NOT EXISTS route_item_installment_step_reset
		 AFTER UPDATE OF is_done ON route_items
		 WHEN OLD.is_done != NEW.is_done
		 BEGIN
		     UPDATE route_items SET installment_step = NULL WHERE id = NEW.id;
		 END;",
	).map_err(|e| e.to_string())
}

pub fn run_all(conn: &Connection) -> Result<(), String> {
	conn.execute_batch(
		"
		CREATE TABLE IF NOT EXISTS schema_migrations (
			id INTEGER PRIMARY KEY NOT NULL,
			name TEXT NOT NULL,
			applied_at INTEGER NOT NULL
		);
		",
	)
	.map_err(|e| format!("Failed to create schema_migrations: {e}"))?;

	let now = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.unwrap_or_default()
		.as_millis() as i64;

	for m in MIGRATIONS {
		let applied: i64 = conn
			.query_row(
				"SELECT COUNT(*) FROM schema_migrations WHERE id = ?1",
				[m.id],
				|r| r.get(0),
			)
			.map_err(|e| format!("Failed checking migration {}: {e}", m.name))?;

		if applied > 0 {
			continue;
		}

		conn.execute_batch("BEGIN IMMEDIATE;")
			.map_err(|e| format!("Failed starting tx for {}: {e}", m.name))?;

		match (m.run)(conn).and_then(|()| {
			conn.execute(
				"INSERT INTO schema_migrations (id, name, applied_at) VALUES (?1, ?2, ?3)",
				params![m.id, m.name, now],
			)
			.map(|_| ())
			.map_err(|e| format!("Failed recording migration {}: {e}", m.name))
		}) {
			Ok(()) => conn
				.execute_batch("COMMIT;")
				.map_err(|e| format!("Failed committing {}: {e}", m.name))?,
			Err(err) => {
				let _ = conn.execute_batch("ROLLBACK;");
				return Err(err);
			}
		}
	}

	verify_and_repair_columns(conn)?;

	Ok(())
}

/// Self-healing safety net for databases whose `schema_migrations` table
/// already recorded older migration IDs before a column was added.
fn verify_and_repair_columns(conn: &Connection) -> Result<(), String> {
	ensure_column(conn, "destinations", "is_archived", "INTEGER NOT NULL DEFAULT 0")?;

	ensure_column(conn, "template_items", "minimum_amount", "INTEGER")?;
	ensure_column(conn, "template_items", "due_day", "INTEGER")?;
	ensure_column(
		conn,
		"template_items",
		"fund_from",
		"TEXT NOT NULL DEFAULT 'BEFORE_DUE'",
	)?;
	ensure_column(conn, "template_items", "destination_id", "INTEGER")?;
	ensure_column(conn, "template_items", "cadence", "TEXT NOT NULL DEFAULT 'ANY'")?;
	ensure_column(conn, "template_items", "installment_count", "INTEGER")?;
	ensure_column(
		conn,
		"template_items",
		"installments_completed",
		"INTEGER NOT NULL DEFAULT 0",
	)?;
	ensure_column(
		conn,
		"template_items",
		"installment_per_payday",
		"INTEGER NOT NULL DEFAULT 0",
	)?;
	ensure_column(conn, "template_items", "is_active", "INTEGER NOT NULL DEFAULT 1")?;
	ensure_column(conn, "template_items", "icon", "TEXT")?;
	ensure_column(conn, "template_items", "is_archived", "INTEGER NOT NULL DEFAULT 0")?;
	ensure_column(conn, "template_items", "balance_snapshot", "INTEGER")?;
	ensure_column(conn, "template_items", "balance_updated_at", "TEXT")?;

	ensure_column(conn, "paydays", "expected_amount", "INTEGER")?;
	ensure_column(conn, "paydays", "received_amount", "INTEGER")?;
	ensure_column(conn, "paydays", "received_at", "TEXT")?;
	ensure_column(conn, "paydays", "note", "TEXT")?;
	ensure_column(conn, "paydays", "is_closed", "INTEGER NOT NULL DEFAULT 0")?;

	ensure_column(conn, "route_items", "full_amount_expr", "TEXT")?;
	ensure_column(conn, "route_items", "minimum_amount", "INTEGER")?;
	ensure_column(conn, "route_items", "decision_reason", "TEXT")?;
	ensure_column(conn, "route_items", "due_date", "TEXT")?;
	ensure_column(conn, "route_items", "template_id", "INTEGER")?;
	ensure_column(conn, "route_items", "icon", "TEXT")?;
	ensure_column(conn, "route_items", "revision", "INTEGER NOT NULL DEFAULT 0")?;
	migrate_0017_route_item_installment_step(conn)?;

	ensure_column(conn, "settings", "mid_month_salary", "INTEGER")?;
	ensure_column(conn, "settings", "month_end_salary", "INTEGER")?;
	ensure_column(conn, "settings", "pay_rule", "TEXT")?;
	ensure_column(conn, "settings", "spending_enabled", "INTEGER NOT NULL DEFAULT 1")?;

	ensure_column(conn, "payday_incomes", "gross_amount", "INTEGER")?;
	ensure_column(conn, "payday_incomes", "breakdown_json", "TEXT")?;

	ensure_column(
		conn,
		"spending_budgets",
		"payday_id",
		"INTEGER REFERENCES paydays(id) ON DELETE SET NULL",
	)?;

	ensure_column(
		conn,
		"transactions",
		"purchase_group_id",
		"INTEGER REFERENCES purchase_groups(id) ON DELETE SET NULL",
	)?;

	Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
	let sql = format!("PRAGMA table_info({table})");
	let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
	let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
	while let Some(row) = rows.next().map_err(|e| e.to_string())? {
		let name: String = row.get(1).map_err(|e| e.to_string())?;
		if name == column {
			return Ok(true);
		}
	}
	Ok(false)
}

fn has_table(conn: &Connection, table: &str) -> Result<bool, String> {
	let exists: Option<i64> = conn
		.query_row(
			"SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
			[table],
			|r| r.get(0),
		)
		.optional()
		.map_err(|e| e.to_string())?;
	Ok(exists.is_some())
}

fn ensure_column(conn: &Connection, table: &str, column: &str, col_def: &str) -> Result<(), String> {
	if !has_table(conn, table)? {
		return Ok(());
	}
	if !has_column(conn, table, column)? {
		let sql = format!("ALTER TABLE {table} ADD COLUMN {column} {col_def}");
		conn.execute_batch(&sql)
			.map_err(|e| format!("Failed adding {table}.{column}: {e}"))?;
	}
	Ok(())
}

fn migrate_0001_baseline(conn: &Connection) -> Result<(), String> {
	conn.execute_batch(
		"
		CREATE TABLE IF NOT EXISTS destinations (
			id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
			name TEXT NOT NULL,
			kind TEXT NOT NULL,
			is_archived INTEGER NOT NULL DEFAULT 0,
			created_at INTEGER NOT NULL
		);

		CREATE TABLE IF NOT EXISTS template_items (
			id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
			name TEXT NOT NULL,
			default_amount INTEGER,
			minimum_amount INTEGER,
			due_day INTEGER,
			fund_from TEXT NOT NULL DEFAULT 'BEFORE_DUE',
			destination_id INTEGER REFERENCES destinations(id),
			cadence TEXT NOT NULL DEFAULT 'ANY',
			installment_count INTEGER,
			installments_completed INTEGER NOT NULL DEFAULT 0,
			installment_per_payday INTEGER NOT NULL DEFAULT 0,
			is_active INTEGER NOT NULL DEFAULT 1,
			icon TEXT,
			is_archived INTEGER NOT NULL DEFAULT 0,
			created_at INTEGER NOT NULL
		);

		CREATE TABLE IF NOT EXISTS paydays (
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

		CREATE TABLE IF NOT EXISTS payday_incomes (
			id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
			payday_id INTEGER NOT NULL REFERENCES paydays(id),
			amount INTEGER NOT NULL,
			source TEXT NOT NULL,
			note TEXT,
			received_at TEXT NOT NULL,
			gross_amount INTEGER,
			breakdown_json TEXT,
			created_at INTEGER NOT NULL
		);
		CREATE INDEX IF NOT EXISTS payday_incomes_payday_id_idx ON payday_incomes(payday_id);

		CREATE TABLE IF NOT EXISTS route_items (
			id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
			payday_id INTEGER REFERENCES paydays(id),
			destination_id INTEGER REFERENCES destinations(id),
			name TEXT NOT NULL,
			full_amount INTEGER NOT NULL DEFAULT 0,
			full_amount_expr TEXT,
			minimum_amount INTEGER,
			chosen_amount INTEGER NOT NULL DEFAULT 0,
			decision TEXT NOT NULL DEFAULT 'PENDING',
			decision_reason TEXT,
			due_date TEXT,
			is_done INTEGER NOT NULL DEFAULT 0,
			sort_order INTEGER NOT NULL DEFAULT 0,
			template_id INTEGER,
			icon TEXT
		);
		CREATE INDEX IF NOT EXISTS route_items_payday_id_idx ON route_items(payday_id);

		CREATE TABLE IF NOT EXISTS settings (
			id INTEGER PRIMARY KEY NOT NULL,
			currency TEXT NOT NULL DEFAULT 'PHP',
			mid_month_salary INTEGER,
			month_end_salary INTEGER,
			pay_rule TEXT
		);
		INSERT OR IGNORE INTO settings (id, currency) VALUES (1, 'PHP');

		CREATE TABLE IF NOT EXISTS holidays (
			id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
			date TEXT NOT NULL,
			name TEXT NOT NULL,
			kind TEXT NOT NULL,
			created_at INTEGER NOT NULL
		);
		CREATE UNIQUE INDEX IF NOT EXISTS holidays_date_name_idx ON holidays(date, name);

		CREATE TABLE IF NOT EXISTS pay_date_overrides (
			scheduled_date TEXT PRIMARY KEY NOT NULL,
			pay_date TEXT NOT NULL
		);

		CREATE TABLE IF NOT EXISTS sessions (
			token TEXT PRIMARY KEY NOT NULL,
			expires_at INTEGER NOT NULL
		);

		CREATE TABLE IF NOT EXISTS activity_events (
			id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
			created_at INTEGER NOT NULL,
			action TEXT NOT NULL,
			payday_id INTEGER,
			entity_type TEXT NOT NULL,
			entity_id INTEGER,
			summary TEXT NOT NULL
		);
		CREATE INDEX IF NOT EXISTS activity_events_created_at_idx ON activity_events(created_at);
		",
	)
	.map_err(|e| format!("Failed baseline migration: {e}"))
}

fn migrate_0002_additive_columns(conn: &Connection) -> Result<(), String> {
	ensure_column(conn, "route_items", "decision_reason", "TEXT")?;
	ensure_column(conn, "route_items", "icon", "TEXT")?;
	ensure_column(conn, "settings", "pay_rule", "TEXT")?;
	ensure_column(conn, "template_items", "installment_count", "INTEGER")?;
	ensure_column(
		conn,
		"template_items",
		"installments_completed",
		"INTEGER NOT NULL DEFAULT 0",
	)?;
	ensure_column(
		conn,
		"template_items",
		"is_active",
		"INTEGER NOT NULL DEFAULT 1",
	)?;
	ensure_column(conn, "template_items", "icon", "TEXT")?;

	conn.execute_batch(
		"
		INSERT INTO payday_incomes (payday_id, amount, source, received_at, created_at)
		SELECT p.id, p.received_amount, 'SALARY', COALESCE(p.received_at, p.pay_date), p.created_at
		FROM paydays p
		WHERE p.received_amount IS NOT NULL
			AND p.received_amount > 0
			AND NOT EXISTS (
				SELECT 1 FROM payday_incomes pi WHERE pi.payday_id = p.id
			);
		",
	)
	.map_err(|e| format!("Failed backfilling payday_incomes: {e}"))?;

	Ok(())
}

fn migrate_0004_template_routing_columns(conn: &Connection) -> Result<(), String> {
	// Older local DBs predate several baseline columns. 0001 uses
	// CREATE IF NOT EXISTS, so those columns never landed — add them now.
	ensure_column(conn, "template_items", "minimum_amount", "INTEGER")?;
	ensure_column(conn, "template_items", "due_day", "INTEGER")?;
	ensure_column(
		conn,
		"template_items",
		"fund_from",
		"TEXT NOT NULL DEFAULT 'BEFORE_DUE'",
	)?;
	ensure_column(conn, "template_items", "destination_id", "INTEGER")?;
	ensure_column(conn, "settings", "mid_month_salary", "INTEGER")?;
	ensure_column(conn, "settings", "month_end_salary", "INTEGER")?;
	Ok(())
}

fn migrate_0003_seed_holidays(conn: &Connection) -> Result<(), String> {
	let now = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.unwrap_or_default()
		.as_millis() as i64;
	let holidays: &[(&str, &str)] = &[
		("2026-01-01", "New Year's Day"),
		("2026-02-17", "Chinese New Year"),
		("2026-04-02", "Maundy Thursday"),
		("2026-04-03", "Good Friday"),
		("2026-04-04", "Black Saturday"),
		("2026-04-09", "Araw ng Kagitingan"),
		("2026-05-01", "Labor Day"),
		("2026-06-12", "Independence Day"),
		("2026-08-21", "Ninoy Aquino Day"),
		("2026-08-31", "National Heroes Day"),
		("2026-11-01", "All Saints' Day"),
		("2026-11-02", "All Souls' Day"),
		("2026-11-30", "Bonifacio Day"),
		("2026-12-08", "Feast of the Immaculate Conception of Mary"),
		("2026-12-24", "Christmas Eve"),
		("2026-12-25", "Christmas Day"),
		("2026-12-30", "Rizal Day"),
		("2026-12-31", "Last Day of the Year"),
		("2027-01-01", "New Year's Day"),
		("2027-02-06", "Chinese New Year"),
		("2027-03-25", "Maundy Thursday"),
		("2027-03-26", "Good Friday"),
		("2027-03-27", "Black Saturday"),
		("2027-04-09", "Araw ng Kagitingan"),
		("2027-05-01", "Labor Day"),
		("2027-06-12", "Independence Day"),
		("2027-08-21", "Ninoy Aquino Day"),
		("2027-08-30", "National Heroes Day"),
		("2027-11-01", "All Saints' Day"),
		("2027-11-02", "All Souls' Day"),
		("2027-11-30", "Bonifacio Day"),
		("2027-12-08", "Feast of the Immaculate Conception of Mary"),
		("2027-12-24", "Christmas Eve"),
		("2027-12-25", "Christmas Day"),
		("2027-12-30", "Rizal Day"),
		("2027-12-31", "Last Day of the Year"),
	];
	for (date, name) in holidays {
		conn.execute(
			"INSERT OR IGNORE INTO holidays (date, name, kind, created_at) VALUES (?1, ?2, 'NATIONAL', ?3)",
			params![date, name, now],
		)
		.map_err(|e| format!("Failed seeding holiday {name}: {e}"))?;
	}
	Ok(())
}

fn migrate_0005_installment_per_payday(conn: &Connection) -> Result<(), String> {
	ensure_column(
		conn,
		"template_items",
		"installment_per_payday",
		"INTEGER NOT NULL DEFAULT 0",
	)?;
	Ok(())
}

// Account records remain inactive until authenticated requests are scoped to
// their own workspace. Existing financial tables and sessions are untouched.
fn migrate_0006_account_foundation(conn: &Connection) -> Result<(), String> {
	conn.execute_batch(
		"
		CREATE TABLE IF NOT EXISTS users (
			id INTEGER PRIMARY KEY NOT NULL,
			username TEXT NOT NULL COLLATE NOCASE UNIQUE,
			password_hash TEXT NOT NULL,
			role TEXT NOT NULL CHECK (role IN ('owner', 'user', 'demo')),
			enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
			workspace_initialized INTEGER NOT NULL DEFAULT 0 CHECK (workspace_initialized IN (0, 1)),
			created_at INTEGER NOT NULL
		);
		CREATE UNIQUE INDEX IF NOT EXISTS users_single_owner_idx
			ON users(role) WHERE role = 'owner';
		",
	)
	.map_err(|e| format!("Failed account foundation migration: {e}"))
}


// Legacy sessions belong to the original owner, represented by NULL. Account
// sessions always reference an explicitly provisioned user.
fn migrate_0007_session_identity(conn: &Connection) -> Result<(), String> {
    ensure_column(conn, "sessions", "user_id", "INTEGER REFERENCES users(id)")?;
    Ok(())
}

fn migrate_0008_spending(conn: &Connection) -> Result<(), String> {
    conn.execute_batch("
        CREATE TABLE IF NOT EXISTS spending_budgets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            amount INTEGER NOT NULL CHECK (amount >= 0),
            start_date TEXT NOT NULL,
            end_date TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            CHECK (start_date <= end_date)
        );
        CREATE TABLE IF NOT EXISTS spending_entries (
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
        CREATE INDEX IF NOT EXISTS spending_entries_date_idx ON spending_entries(occurred_on);
    ").map_err(|e| format!("Failed spending migration: {e}"))
}

fn migrate_0012_transactions_v2(conn: &Connection) -> Result<(), String> {
    // Prepare existing destinations for V3 account balances without a duplicate accounts table.
    ensure_column(conn, "destinations", "opening_balance", "INTEGER NOT NULL DEFAULT 0")?;

    conn.execute_batch("
        CREATE TABLE IF NOT EXISTS transactions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            type TEXT NOT NULL CHECK (type IN ('EXPENSE', 'INCOME', 'TRANSFER', 'REFUND')),
            amount INTEGER NOT NULL CHECK (amount > 0),
            currency TEXT NOT NULL DEFAULT 'PHP',
            destination_id INTEGER REFERENCES destinations(id) ON DELETE SET NULL,
            to_destination_id INTEGER REFERENCES destinations(id) ON DELETE SET NULL,
            budget_id INTEGER REFERENCES spending_budgets(id) ON DELETE SET NULL,
            route_item_id INTEGER REFERENCES route_items(id) ON DELETE SET NULL,
            category TEXT NOT NULL DEFAULT '',
            merchant TEXT NOT NULL DEFAULT '',
            note TEXT NOT NULL DEFAULT '',
            source TEXT NOT NULL DEFAULT 'MANUAL' CHECK (source IN ('MANUAL', 'PAYDAY', 'IMPORT', 'AI', 'MIGRATION')),
            client_tx_id TEXT,
            legacy_spending_entry_id INTEGER,
            occurred_on TEXT NOT NULL,
            revision INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER,
            -- Transfer must have two distinct destinations.
            CHECK (
                type != 'TRANSFER'
                OR (
                    destination_id IS NOT NULL
                    AND to_destination_id IS NOT NULL
                    AND destination_id != to_destination_id
                )
            ),
            -- A reserved bill payment must never also consume a discretionary spending budget.
            CHECK (NOT (route_item_id IS NOT NULL AND budget_id IS NOT NULL)),
            -- Only discretionary expenses and refunds may attach to a spending budget.
            CHECK (type IN ('EXPENSE', 'REFUND') OR budget_id IS NULL)
        );

        -- At most one active (non-deleted) transaction per reserved route item.
        -- Soft-deleting on undo lets the user re-pay the item later with a clean audit trail.
        CREATE UNIQUE INDEX IF NOT EXISTS transactions_route_item_active_idx
            ON transactions(route_item_id)
            WHERE route_item_id IS NOT NULL AND deleted_at IS NULL;

        -- Retry-safe idempotency key for offline sync, double taps, and AI capture.
        CREATE UNIQUE INDEX IF NOT EXISTS transactions_client_tx_id_idx
            ON transactions(client_tx_id)
            WHERE client_tx_id IS NOT NULL;

        -- Ensures re-running backfill never duplicates migrated spending_entries.
        CREATE UNIQUE INDEX IF NOT EXISTS transactions_legacy_entry_idx
            ON transactions(legacy_spending_entry_id)
            WHERE legacy_spending_entry_id IS NOT NULL;

        CREATE INDEX IF NOT EXISTS transactions_occurred_on_idx
            ON transactions(occurred_on)
            WHERE deleted_at IS NULL;

        CREATE INDEX IF NOT EXISTS transactions_budget_active_idx
            ON transactions(budget_id, occurred_on)
            WHERE budget_id IS NOT NULL AND deleted_at IS NULL;

        CREATE INDEX IF NOT EXISTS transactions_destination_active_idx
            ON transactions(destination_id, occurred_on)
            WHERE destination_id IS NOT NULL AND deleted_at IS NULL;

        CREATE TRIGGER IF NOT EXISTS transaction_revision
            AFTER UPDATE OF type, amount, currency, destination_id, to_destination_id,
                            budget_id, route_item_id, category, merchant, note,
                            occurred_on, deleted_at ON transactions
            BEGIN
                UPDATE transactions
                SET revision = OLD.revision + 1
                WHERE id = NEW.id;
            END;
    ").map_err(|e| format!("Failed transactions v2 migration: {e}"))?;

    // One-time idempotent backfill from legacy spending_entries.
    let currency: String = conn
        .query_row("SELECT currency FROM settings LIMIT 1", [], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| "PHP".to_string());

    conn.execute(
        "INSERT OR IGNORE INTO transactions (
             type, amount, currency, category, merchant, note,
             source, legacy_spending_entry_id, occurred_on, created_at, updated_at
         )
         SELECT
             kind, amount, ?1, category, merchant, note,
             'MIGRATION', id, occurred_on, created_at, created_at
         FROM spending_entries",
        params![currency],
    )
    .map_err(|e| format!("Failed spending_entries backfill: {e}"))?;

    Ok(())
}

fn migrate_0013_profile_and_admin_settings(conn: &Connection) -> Result<(), String> {
    conn.execute_batch("
        CREATE TABLE IF NOT EXISTS owner_profile (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            username TEXT NOT NULL COLLATE NOCASE UNIQUE,
            display_name TEXT NOT NULL DEFAULT '',
            updated_at INTEGER NOT NULL DEFAULT 0
        );
        INSERT OR IGNORE INTO owner_profile (id, username, display_name, updated_at)
            VALUES (1, 'owner', '', 0);

        CREATE TABLE IF NOT EXISTS server_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            server_name TEXT NOT NULL DEFAULT 'Kinsena',
            demo_enabled INTEGER NOT NULL DEFAULT 1 CHECK (demo_enabled IN (0, 1)),
            registration_open INTEGER NOT NULL DEFAULT 0 CHECK (registration_open IN (0, 1)),
            default_currency TEXT NOT NULL DEFAULT 'PHP',
            updated_at INTEGER NOT NULL DEFAULT 0
        );
        INSERT OR IGNORE INTO server_settings (id, server_name, demo_enabled, registration_open, default_currency, updated_at)
            VALUES (1, 'Kinsena', 1, 0, 'PHP', 0);
    ").map_err(|e| format!("Failed profile/admin settings migration: {e}"))?;
    ensure_column(conn, "users", "display_name", "TEXT NOT NULL DEFAULT ''")?;
    Ok(())
}

fn migrate_0014_admin_credentials(conn: &Connection) -> Result<(), String> {
    ensure_column(conn, "owner_profile", "password_hash", "TEXT")?;
    ensure_column(
        conn,
        "owner_profile",
        "must_change_password",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    // Switch untouched default owner username to 'admin'. Any user-renamed
    // username or updated row is preserved.
    conn.execute(
        "UPDATE owner_profile
         SET username = 'admin'
         WHERE id = 1 AND username = 'owner' COLLATE NOCASE AND updated_at = 0",
        [],
    )
    .map_err(|e| format!("Failed setting default admin username: {e}"))?;
    Ok(())
}

fn migrate_0015_admin_server_controls(conn: &Connection) -> Result<(), String> {
    ensure_column(
        conn,
        "server_settings",
        "session_ttl_days",
        "INTEGER NOT NULL DEFAULT 7",
    )?;
    ensure_column(
        conn,
        "server_settings",
        "max_failed_logins",
        "INTEGER NOT NULL DEFAULT 10",
    )?;
    ensure_column(
        conn,
        "server_settings",
        "max_demo_sessions",
        "INTEGER NOT NULL DEFAULT 32",
    )?;
    ensure_column(
        conn,
        "server_settings",
        "maintenance_mode",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    Ok(())
}

fn migrate_0016_user_ban(conn: &Connection) -> Result<(), String> {
    ensure_column(conn, "users", "banned", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "users", "ban_reason", "TEXT NOT NULL DEFAULT ''")?;
    Ok(())
}

fn migrate_0018_transaction_payment_method(conn: &Connection) -> Result<(), String> {
    // Nullable so unknown historical payment methods stay NULL rather than inferred.
    ensure_column(conn, "transactions", "payment_method", "TEXT")?;

    // Recover payment_method for transactions backfilled from legacy spending_entries.
    // Never overwrite an already populated payment_method value.
    conn.execute(
        "UPDATE transactions
         SET payment_method = (
             SELECT NULLIF(TRIM(se.payment_method), '')
             FROM spending_entries se
             WHERE se.id = transactions.legacy_spending_entry_id
         )
         WHERE legacy_spending_entry_id IS NOT NULL
           AND payment_method IS NULL
           AND EXISTS (
               SELECT 1 FROM spending_entries se
               WHERE se.id = transactions.legacy_spending_entry_id
                 AND TRIM(se.payment_method) != ''
           )",
        [],
    )
    .map_err(|e| format!("Failed payment_method backfill: {e}"))?;

    // Ensure updates to payment_method bump the transaction revision.
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS transaction_revision;
         CREATE TRIGGER transaction_revision
             AFTER UPDATE OF type, amount, currency, destination_id, to_destination_id,
                             budget_id, route_item_id, category, merchant, note,
                             payment_method, occurred_on, deleted_at ON transactions
             BEGIN
                 UPDATE transactions
                 SET revision = OLD.revision + 1
                 WHERE id = NEW.id;
             END;",
    )
    .map_err(|e| format!("Failed updating transaction_revision trigger: {e}"))?;

    Ok(())
}

fn migrate_0019_detached_expense_provenance(conn: &Connection) -> Result<(), String> {
    // Track expenses kept after unchecking a Payday item so rechecking never silently
    // duplicates the same recorded expense.
    ensure_column(
        conn,
        "transactions",
        "detached_from_route_item_id",
        "INTEGER REFERENCES route_items(id) ON DELETE SET NULL",
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS transactions_detached_route_item_idx
         ON transactions(detached_from_route_item_id)
         WHERE detached_from_route_item_id IS NOT NULL AND deleted_at IS NULL",
        [],
    )
    .map_err(|e| format!("Failed creating detached_from_route_item_id index: {e}"))?;
    Ok(())
}

fn migrate_0020_allow_linked_budget_membership(conn: &Connection) -> Result<(), String> {
    // Allow linking an existing budgeted standalone expense to a Payday route item
    // without silently clearing its budget membership (Phase 2 Decision #2).
    // Newly created bill payments still default to budget_id = NULL in application code.
    let table_sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'transactions'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed reading transactions DDL: {e}"))?;
    let Some(sql) = table_sql else {
        return Ok(());
    };
    if !sql.contains("route_item_id IS NOT NULL AND budget_id IS NOT NULL") {
        return Ok(());
    }

    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(|e| format!("Failed disabling foreign_keys for transactions rebuild: {e}"))?;
    let rebuild = conn.execute_batch(
        "DROP TABLE IF EXISTS transactions_new;
         CREATE TABLE transactions_new (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             type TEXT NOT NULL CHECK (type IN ('EXPENSE', 'INCOME', 'TRANSFER', 'REFUND')),
             amount INTEGER NOT NULL CHECK (amount > 0),
             currency TEXT NOT NULL DEFAULT 'PHP',
             destination_id INTEGER REFERENCES destinations(id) ON DELETE SET NULL,
             to_destination_id INTEGER REFERENCES destinations(id) ON DELETE SET NULL,
             budget_id INTEGER REFERENCES spending_budgets(id) ON DELETE SET NULL,
             route_item_id INTEGER REFERENCES route_items(id) ON DELETE SET NULL,
             category TEXT NOT NULL DEFAULT '',
             merchant TEXT NOT NULL DEFAULT '',
             note TEXT NOT NULL DEFAULT '',
             payment_method TEXT,
             source TEXT NOT NULL DEFAULT 'MANUAL' CHECK (source IN ('MANUAL', 'PAYDAY', 'IMPORT', 'AI', 'MIGRATION')),
             client_tx_id TEXT,
             legacy_spending_entry_id INTEGER,
             occurred_on TEXT NOT NULL,
             revision INTEGER NOT NULL DEFAULT 0,
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL,
             deleted_at INTEGER,
             detached_from_route_item_id INTEGER REFERENCES route_items(id) ON DELETE SET NULL,
             CHECK (
                 type != 'TRANSFER'
                 OR (
                     destination_id IS NOT NULL
                     AND to_destination_id IS NOT NULL
                     AND destination_id != to_destination_id
                 )
             ),
             CHECK (type IN ('EXPENSE', 'REFUND') OR budget_id IS NULL)
         );
         INSERT INTO transactions_new (
             id, type, amount, currency, destination_id, to_destination_id,
             budget_id, route_item_id, category, merchant, note, payment_method,
             source, client_tx_id, legacy_spending_entry_id, occurred_on,
             revision, created_at, updated_at, deleted_at, detached_from_route_item_id
         )
         SELECT
             id, type, amount, currency, destination_id, to_destination_id,
             budget_id, route_item_id, category, merchant, note, payment_method,
             source, client_tx_id, legacy_spending_entry_id, occurred_on,
             revision, created_at, updated_at, deleted_at, detached_from_route_item_id
         FROM transactions;
         DROP TABLE transactions;
         ALTER TABLE transactions_new RENAME TO transactions;

         CREATE UNIQUE INDEX IF NOT EXISTS transactions_route_item_active_idx
             ON transactions(route_item_id)
             WHERE route_item_id IS NOT NULL AND deleted_at IS NULL;
         CREATE UNIQUE INDEX IF NOT EXISTS transactions_client_tx_id_idx
             ON transactions(client_tx_id)
             WHERE client_tx_id IS NOT NULL;
         CREATE UNIQUE INDEX IF NOT EXISTS transactions_legacy_entry_idx
             ON transactions(legacy_spending_entry_id)
             WHERE legacy_spending_entry_id IS NOT NULL;
         CREATE INDEX IF NOT EXISTS transactions_occurred_on_idx
             ON transactions(occurred_on)
             WHERE deleted_at IS NULL;
         CREATE INDEX IF NOT EXISTS transactions_budget_active_idx
             ON transactions(budget_id, occurred_on)
             WHERE budget_id IS NOT NULL AND deleted_at IS NULL;
         CREATE INDEX IF NOT EXISTS transactions_destination_active_idx
             ON transactions(destination_id, occurred_on)
             WHERE destination_id IS NOT NULL AND deleted_at IS NULL;
         CREATE INDEX IF NOT EXISTS transactions_detached_route_item_idx
             ON transactions(detached_from_route_item_id)
             WHERE detached_from_route_item_id IS NOT NULL AND deleted_at IS NULL;

         DROP TRIGGER IF EXISTS transaction_revision;
         CREATE TRIGGER transaction_revision
             AFTER UPDATE OF type, amount, currency, destination_id, to_destination_id,
                             budget_id, route_item_id, category, merchant, note,
                             payment_method, occurred_on, deleted_at,
                             detached_from_route_item_id ON transactions
             BEGIN
                 UPDATE transactions
                 SET revision = OLD.revision + 1
                 WHERE id = NEW.id;
             END;",
    );
    let fk_restore = conn.execute_batch("PRAGMA foreign_keys = ON;");
    rebuild.map_err(|e| format!("Failed rebuilding transactions table for 0020: {e}"))?;
    fk_restore.map_err(|e| format!("Failed re-enabling foreign_keys after 0020: {e}"))?;
    Ok(())
}

fn migrate_0021_expense_quantity_details(conn: &Connection) -> Result<(), String> {
    // Phase 3: optional, nullable expense quantity details stored as exact integer thousandths.
    // Historical rows remain NULL (unknown) and are never estimated.
    ensure_column(conn, "transactions", "quantity_scaled", "INTEGER")?;
    ensure_column(conn, "transactions", "unit", "TEXT")?;
    ensure_column(conn, "transactions", "billing_period_start", "TEXT")?;
    ensure_column(conn, "transactions", "billing_period_end", "TEXT")?;

    conn.execute_batch(
        "DROP TRIGGER IF EXISTS transaction_revision;
         CREATE TRIGGER transaction_revision
             AFTER UPDATE OF type, amount, currency, destination_id, to_destination_id,
                             budget_id, route_item_id, category, merchant, note,
                             payment_method, occurred_on, deleted_at,
                             detached_from_route_item_id,
                             quantity_scaled, unit, billing_period_start, billing_period_end
             ON transactions
             BEGIN
                 UPDATE transactions
                 SET revision = OLD.revision + 1
                 WHERE id = NEW.id;
             END;",
    )
    .map_err(|e| format!("Failed updating transaction_revision trigger for 0021: {e}"))?;

    Ok(())
}

fn migrate_0022_budget_currency(conn: &Connection) -> Result<(), String> {
    // Batch 0/1: nullable budget currency. Existing historical budgets remain NULL
    // (unknown) and are never guessed from current settings or attached transactions.
    ensure_column(conn, "spending_budgets", "currency", "TEXT")
}

fn migrate_0023_payday_currency(conn: &Connection) -> Result<(), String> {
    // Additive nullable payday currency. Existing historical paydays remain NULL
    // (unknown) and are never guessed from current settings or attached transactions.
    ensure_column(conn, "paydays", "currency", "TEXT")
}

fn migrate_0024_purchase_groups_and_payment_methods(conn: &Connection) -> Result<(), String> {
    // Additive grouped purchases, private receipts, and retired payment method suggestions.
    // All existing transactions remain standalone (purchase_group_id = NULL).
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS purchase_groups (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL DEFAULT '',
            occurred_on TEXT NOT NULL,
            payment_method TEXT,
            note TEXT NOT NULL DEFAULT '',
            checkout_total INTEGER CHECK (checkout_total IS NULL OR checkout_total >= 0),
            currency TEXT NOT NULL DEFAULT 'PHP',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        );
        CREATE INDEX IF NOT EXISTS purchase_groups_occurred_on_idx
            ON purchase_groups(occurred_on)
            WHERE deleted_at IS NULL;

        CREATE TABLE IF NOT EXISTS purchase_group_receipts (
            group_id INTEGER PRIMARY KEY NOT NULL REFERENCES purchase_groups(id) ON DELETE CASCADE,
            filename TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
            data BLOB NOT NULL,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS retired_payment_methods (
            name_key TEXT PRIMARY KEY NOT NULL,
            display_name TEXT NOT NULL,
            retired_at INTEGER NOT NULL
        );
        ",
    )
    .map_err(|e| format!("Failed creating purchase_groups tables for 0024: {e}"))?;

    ensure_column(
        conn,
        "transactions",
        "purchase_group_id",
        "INTEGER REFERENCES purchase_groups(id) ON DELETE SET NULL",
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS transactions_purchase_group_idx
         ON transactions(purchase_group_id)
         WHERE purchase_group_id IS NOT NULL AND deleted_at IS NULL",
        [],
    )
    .map_err(|e| format!("Failed creating transactions_purchase_group_idx: {e}"))?;

    conn.execute_batch(
        "DROP TRIGGER IF EXISTS transaction_revision;
         CREATE TRIGGER transaction_revision
             AFTER UPDATE OF type, amount, currency, destination_id, to_destination_id,
                             budget_id, route_item_id, category, merchant, note,
                             payment_method, occurred_on, deleted_at,
                             detached_from_route_item_id,
                             quantity_scaled, unit, billing_period_start, billing_period_end,
                             purchase_group_id
             ON transactions
             BEGIN
                 UPDATE transactions
                 SET revision = OLD.revision + 1
                 WHERE id = NEW.id;
             END;",
    )
    .map_err(|e| format!("Failed updating transaction_revision trigger for 0024: {e}"))?;

    Ok(())
}
