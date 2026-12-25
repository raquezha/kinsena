use kinsena_server::db;
use rusqlite::{params, Connection};

fn setup_conn() -> Connection {
    let conn = Connection::open_in_memory().expect("in-memory sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    db::migrations::run_all(&conn).expect("migrations succeed");
    conn
}

#[test]
fn transactions_v2_migration_is_idempotent_and_backfills_legacy_entries() {
    let conn = setup_conn();
    conn.execute(
        "INSERT INTO spending_entries (kind, amount, category, merchant, note, occurred_on, created_at)
         VALUES ('EXPENSE', 18000, 'Food', 'Starbucks', 'Coffee', '2026-07-16', 1700000000)",
        [],
    )
    .unwrap();

    // Re-running migration directly mimics upgrading an existing DB with legacy rows.
    conn.execute("DELETE FROM schema_migrations WHERE id = 12", [])
        .unwrap();
    db::migrations::run_all(&conn).expect("re-run migration 12");
    db::migrations::run_all(&conn).expect("second run is no-op");

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM transactions WHERE source = 'MIGRATION'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count, 1);

    let amt: i64 = conn
        .query_row("SELECT amount FROM transactions WHERE merchant = 'Starbucks'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(amt, 18000);
}

#[test]
fn transactions_v2_enforces_double_count_transfer_and_budget_invariants() {
    let conn = setup_conn();
    conn.execute(
        "INSERT INTO destinations (id, name, kind, created_at) VALUES (1, 'BPI', 'ACCOUNT', 1), (2, 'GCash', 'ACCOUNT', 1)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, created_at)
         VALUES (1, 'July 15', 'MID_MONTH', '2026-07-15', '2026-07-15', 0, 1)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order)
         VALUES (54, 1, 'Meralco', 250000, 'FULL', 250000, 0, 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO spending_budgets (id, name, amount, start_date, end_date, created_at)
         VALUES (201, 'July 15-30', 1200000, '2026-07-15', '2026-07-30', 1)",
        [],
    )
    .unwrap();

    // 1. Reserved bill cannot also consume a discretionary spending budget.
    let err = conn.execute(
        "INSERT INTO transactions (type, amount, budget_id, route_item_id, occurred_on, created_at, updated_at)
         VALUES ('EXPENSE', 250000, 201, 54, '2026-07-19', 1, 1)",
        [],
    );
    assert!(err.is_err(), "double-counting bill and budget must fail");

    // 2. Transfer to same destination fails.
    let err = conn.execute(
        "INSERT INTO transactions (type, amount, destination_id, to_destination_id, occurred_on, created_at, updated_at)
         VALUES ('TRANSFER', 200000, 1, 1, '2026-07-19', 1, 1)",
        [],
    );
    assert!(err.is_err(), "self-transfer must fail");

    // 3. Transfer between distinct destinations succeeds.
    conn.execute(
        "INSERT INTO transactions (type, amount, destination_id, to_destination_id, occurred_on, created_at, updated_at)
         VALUES ('TRANSFER', 200000, 1, 2, '2026-07-19', 1, 1)",
        [],
    )
    .expect("distinct transfer succeeds");

    // 4. INCOME cannot attach to a spending budget.
    let err = conn.execute(
        "INSERT INTO transactions (type, amount, budget_id, occurred_on, created_at, updated_at)
         VALUES ('INCOME', 500000, 201, '2026-07-19', 1, 1)",
        [],
    );
    assert!(err.is_err(), "income cannot consume a spending budget");

    // 5. Idempotency key prevents duplicate retries.
    conn.execute(
        "INSERT INTO transactions (type, amount, budget_id, client_tx_id, occurred_on, created_at, updated_at)
         VALUES ('EXPENSE', 15000, 201, 'retry-key-1', '2026-07-19', 1, 1)",
        [],
    )
    .unwrap();
    let dup = conn.execute(
        "INSERT INTO transactions (type, amount, budget_id, client_tx_id, occurred_on, created_at, updated_at)
         VALUES ('EXPENSE', 15000, 201, 'retry-key-1', '2026-07-19', 1, 1)",
        [],
    );
    assert!(dup.is_err(), "duplicate client_tx_id must fail");

    // 6. Soft-delete undo lets a reserved bill be re-paid cleanly, and revision trigger bumps.
    conn.execute(
        "INSERT INTO transactions (type, amount, route_item_id, source, occurred_on, created_at, updated_at)
         VALUES ('EXPENSE', 245000, 54, 'PAYDAY', '2026-07-19', 1, 1)",
        [],
    )
    .unwrap();
    let dup_active = conn.execute(
        "INSERT INTO transactions (type, amount, route_item_id, source, occurred_on, created_at, updated_at)
         VALUES ('EXPENSE', 250000, 54, 'PAYDAY', '2026-07-19', 2, 2)",
        [],
    );
    assert!(dup_active.is_err(), "two active payments for same bill must fail");

    let tx_id: i64 = conn
        .query_row("SELECT id FROM transactions WHERE route_item_id = 54 AND deleted_at IS NULL", [], |r| r.get(0))
        .unwrap();
    conn.execute("UPDATE transactions SET deleted_at = 3 WHERE id = ?1", params![tx_id])
        .unwrap();
    let rev: i64 = conn
        .query_row("SELECT revision FROM transactions WHERE id = ?1", params![tx_id], |r| r.get(0))
        .unwrap();
    assert_eq!(rev, 1, "revision trigger must increment on soft delete");

    conn.execute(
        "INSERT INTO transactions (type, amount, route_item_id, source, occurred_on, created_at, updated_at)
         VALUES ('EXPENSE', 250000, 54, 'PAYDAY', '2026-07-19', 4, 4)",
        [],
    )
    .expect("re-paying after soft-delete undo succeeds");
}
