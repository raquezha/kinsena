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

#[test]
fn atomic_bill_payment_and_undo_keep_budget_and_revision_consistent() {
    let dir = tempfile::TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("test.db")).unwrap();
    db.with_conn(|conn| {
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
        Ok(())
    })
    .unwrap();

    // Discretionary expense consumes budget.
    kinsena_server::services::transactions::create_transaction(
        &db,
        &kinsena_server::services::transactions::TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 18000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(201),
            route_item_id: None,
            category: "Food".into(),
            merchant: "Starbucks".into(),
            note: "".into(),
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-16".into(),
        },
    )
    .unwrap();

    // Pay Meralco atomically with actual amount ₱2,450.00 (revision 0).
    let pay_input = kinsena_server::services::transactions::BillPaymentInput {
        actual_amount: 245000,
        expected_revision: 0,
        record_transaction: true,
        destination_id: None,
        category: Some("Utilities".into()),
        occurred_on: "2026-07-19".into(),
    };
    let saved_tx = kinsena_server::services::transactions::record_bill_payment(&db, 54, &pay_input)
        .expect("bill payment succeeds")
        .expect("linked tx created");
    assert_eq!(saved_tx.budget_id, None, "reserved bill must not consume budget");
    assert_eq!(saved_tx.route_item_id, Some(54));
    assert_eq!(saved_tx.amount, 245000);

    // Budget spent must still be only the ₱180 coffee.
    let net_spent: i64 = db
        .with_conn(|conn| {
            conn.query_row(
                "SELECT COALESCE(SUM(CASE type WHEN 'EXPENSE' THEN amount WHEN 'REFUND' THEN -amount ELSE 0 END), 0)
                 FROM transactions WHERE budget_id = 201 AND route_item_id IS NULL AND deleted_at IS NULL",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(net_spent, 18000);

    // Stale revision (0) must fail with CONFLICT.
    let stale = kinsena_server::services::transactions::record_bill_payment(&db, 54, &pay_input);
    assert!(stale.is_err(), "stale revision must be rejected");

    // Current revision (1) undoes both item and transaction atomically.
    kinsena_server::services::transactions::undo_bill_payment(
        &db,
        54,
        &kinsena_server::services::transactions::UndoBillPaymentInput { expected_revision: 1 },
    )
    .expect("undo succeeds");

    let (is_done, active_txs, activity_count): (i64, i64, i64) = db
        .with_conn(|conn| {
            let done: i64 = conn.query_row("SELECT is_done FROM route_items WHERE id = 54", [], |r| r.get(0)).map_err(|e| e.to_string())?;
            let txs: i64 = conn.query_row("SELECT COUNT(*) FROM transactions WHERE route_item_id = 54 AND deleted_at IS NULL", [], |r| r.get(0)).map_err(|e| e.to_string())?;
            let acts: i64 = conn.query_row("SELECT COUNT(*) FROM activity_events WHERE entity_id = 54", [], |r| r.get(0)).map_err(|e| e.to_string())?;
            Ok((done, txs, acts))
        })
        .unwrap();
    assert_eq!(is_done, 0);
    assert_eq!(active_txs, 0);
    assert_eq!(activity_count, 2);

    // Re-paying at revision 2 succeeds cleanly with a new active transaction.
    let repay = kinsena_server::services::transactions::BillPaymentInput {
        expected_revision: 2,
        actual_amount: 250000,
        ..pay_input
    };
    let second_tx = kinsena_server::services::transactions::record_bill_payment(&db, 54, &repay)
        .expect("re-pay after undo succeeds")
        .expect("new linked tx created");
    assert_eq!(second_tx.amount, 250000);
}

#[test]
fn qa_guards_reject_closed_paydays_skipped_bills_bad_refs_and_deleted_idempotency_keys() {
    use axum::http::StatusCode;
    use kinsena_server::services::transactions::{
        create_transaction, delete_transaction, record_bill_payment, undo_bill_payment,
        update_transaction, BillPaymentInput, TransactionInput, UndoBillPaymentInput,
    };

    let dir = tempfile::TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("qa.db")).unwrap();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, created_at)
             VALUES (1, 'Closed', 'MID_MONTH', '2026-07-15', '2026-07-15', 1, 1),
                    (2, 'Open', 'MONTH_END', '2026-07-31', '2026-07-31', 0, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order)
             VALUES (10, 1, 'Closed Bill', 10000, 'FULL', 10000, 0, 0),
                    (11, 2, 'Skipped Bill', 20000, 'SKIPPED', 0, 0, 1),
                    (12, 2, 'Open Bill', 30000, 'FULL', 30000, 0, 2)",
            [],
        )
        .unwrap();
        Ok(())
    })
    .unwrap();

    // 1. Closed payday rejected on both pay and undo.
    let closed_pay = record_bill_payment(
        &db,
        10,
        &BillPaymentInput {
            actual_amount: 10000,
            expected_revision: 0,
            record_transaction: true,
            destination_id: None,
            category: None,
            occurred_on: "2026-07-15".into(),
        },
    )
    .unwrap_err();
    assert_eq!(closed_pay.status, StatusCode::BAD_REQUEST);

    let closed_undo = undo_bill_payment(&db, 10, &UndoBillPaymentInput { expected_revision: 0 }).unwrap_err();
    assert_eq!(closed_undo.status, StatusCode::BAD_REQUEST);

    // 2. Skipped item rejected on pay.
    let skipped = record_bill_payment(
        &db,
        11,
        &BillPaymentInput {
            actual_amount: 20000,
            expected_revision: 0,
            record_transaction: false,
            destination_id: None,
            category: None,
            occurred_on: "2026-07-31".into(),
        },
    )
    .unwrap_err();
    assert_eq!(skipped.status, StatusCode::BAD_REQUEST);

    // 3. Category > 50 chars rejected.
    let long_cat = record_bill_payment(
        &db,
        12,
        &BillPaymentInput {
            actual_amount: 30000,
            expected_revision: 0,
            record_transaction: true,
            destination_id: None,
            category: Some("x".repeat(51)),
            occurred_on: "2026-07-31".into(),
        },
    )
    .unwrap_err();
    assert_eq!(long_cat.status, StatusCode::BAD_REQUEST);

    // 4. Bad destination_id on bill payment returns 400 (not misleading 409).
    let bad_dest = record_bill_payment(
        &db,
        12,
        &BillPaymentInput {
            actual_amount: 30000,
            expected_revision: 0,
            record_transaction: true,
            destination_id: Some(9999),
            category: None,
            occurred_on: "2026-07-31".into(),
        },
    )
    .unwrap_err();
    assert_eq!(bad_dest.status, StatusCode::BAD_REQUEST);

    // 5. Idempotent pay with record_transaction=false on already-done item emits no duplicate activity.
    record_bill_payment(
        &db,
        12,
        &BillPaymentInput {
            actual_amount: 30000,
            expected_revision: 0,
            record_transaction: false,
            destination_id: None,
            category: None,
            occurred_on: "2026-07-31".into(),
        },
    )
    .unwrap();
    record_bill_payment(
        &db,
        12,
        &BillPaymentInput {
            actual_amount: 30000,
            expected_revision: 1,
            record_transaction: false,
            destination_id: None,
            category: None,
            occurred_on: "2026-07-31".into(),
        },
    )
    .unwrap();
    let act_count: i64 = db
        .with_conn(|c| {
            c.query_row("SELECT COUNT(*) FROM activity_events WHERE entity_id = 12", [], |r| r.get(0))
                .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(act_count, 1, "re-marking already paid item must not duplicate activity");

    // 6. Invalid currency returns 400.
    let base_tx = TransactionInput {
        tx_type: "EXPENSE".into(),
        amount: 5000,
        currency: Some("PH1".into()),
        destination_id: None,
        to_destination_id: None,
        budget_id: None,
        route_item_id: None,
        category: "Food".into(),
        merchant: "Cafe".into(),
        note: "".into(),
        source: Some("MANUAL".into()),
        client_tx_id: None,
        occurred_on: "2026-07-31".into(),
    };
    assert_eq!(create_transaction(&db, &base_tx).unwrap_err().status, StatusCode::BAD_REQUEST);

    // 7. Bad FK on create and update returns 400 (not 500).
    let bad_fk = TransactionInput {
        currency: Some("PHP".into()),
        destination_id: Some(9999),
        ..base_tx
    };
    assert_eq!(create_transaction(&db, &bad_fk).unwrap_err().status, StatusCode::BAD_REQUEST);

    let ok_tx = create_transaction(
        &db,
        &TransactionInput {
            destination_id: None,
            client_tx_id: Some("idem-del-1".into()),
            ..bad_fk
        },
    )
    .unwrap();
    let upd_err = update_transaction(
        &db,
        ok_tx.id,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 5000,
            currency: Some("PHP".into()),
            destination_id: Some(9999),
            to_destination_id: None,
            budget_id: None,
            route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe".into(),
            note: "".into(),
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-31".into(),
        },
    )
    .unwrap_err();
    assert_eq!(upd_err.status, StatusCode::BAD_REQUEST);

    // 8. Soft-deleting a keyed transaction causes retries of that client_tx_id to return 409.
    delete_transaction(&db, ok_tx.id).unwrap();
    let retry_deleted = create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 5000,
            currency: Some("PHP".into()),
            destination_id: None,
            to_destination_id: None,
            budget_id: None,
            route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe".into(),
            note: "".into(),
            source: Some("MANUAL".into()),
            client_tx_id: Some("idem-del-1".into()),
            occurred_on: "2026-07-31".into(),
        },
    )
    .unwrap_err();
    assert_eq!(retry_deleted.status, StatusCode::CONFLICT);
}

#[test]
fn v3_account_balances_track_opening_income_expense_refund_and_transfers() {
    use kinsena_server::domain::DestinationKind;
    use kinsena_server::services::{
        create_destination, list_destinations,
        transactions::{create_transaction, delete_transaction, TransactionInput},
        update_destination,
    };
    use kinsena_server::services::models::{CreateDestinationInput, UpdateDestinationInput};

    let dir = tempfile::TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("v3.db")).unwrap();

    let bpi = create_destination(
        &db,
        CreateDestinationInput {
            name: "BPI".into(),
            kind: DestinationKind::Account,
            opening_balance: Some(1_000_000), // 10,000.00
        },
    )
    .unwrap();
    let gcash = create_destination(
        &db,
        CreateDestinationInput {
            name: "GCash".into(),
            kind: DestinationKind::Account,
            opening_balance: Some(200_000), // 2,000.00
        },
    )
    .unwrap();

    assert_eq!(bpi.current_balance, 1_000_000);
    assert_eq!(gcash.current_balance, 200_000);

    let base = |tx_type: &str, amount: i64, dest: Option<i64>, to: Option<i64>| TransactionInput {
        tx_type: tx_type.into(),
        amount,
        currency: Some("PHP".into()),
        destination_id: dest,
        to_destination_id: to,
        budget_id: None,
        route_item_id: None,
        category: "".into(),
        merchant: "".into(),
        note: "".into(),
        source: Some("MANUAL".into()),
        client_tx_id: None,
        occurred_on: "2026-07-20".into(),
    };

    // +5,000 income to BPI, -1,000 expense from BPI, +300 refund to BPI -> 14,300
    create_transaction(&db, &base("INCOME", 500_000, Some(bpi.id), None)).unwrap();
    create_transaction(&db, &base("EXPENSE", 100_000, Some(bpi.id), None)).unwrap();
    create_transaction(&db, &base("REFUND", 30_000, Some(bpi.id), None)).unwrap();
    // Transfer 2,000 BPI -> GCash => BPI 12,300, GCash 4,000
    let tr = create_transaction(&db, &base("TRANSFER", 200_000, Some(bpi.id), Some(gcash.id))).unwrap();

    let list = list_destinations(&db).unwrap();
    let bpi_now = list.iter().find(|d| d.id == bpi.id).unwrap();
    let gcash_now = list.iter().find(|d| d.id == gcash.id).unwrap();
    assert_eq!(bpi_now.current_balance, 1_230_000);
    assert_eq!(gcash_now.current_balance, 400_000);

    // Soft-deleting the transfer immediately restores both balances.
    delete_transaction(&db, tr.id).unwrap();
    let list = list_destinations(&db).unwrap();
    assert_eq!(list.iter().find(|d| d.id == bpi.id).unwrap().current_balance, 1_430_000);
    assert_eq!(list.iter().find(|d| d.id == gcash.id).unwrap().current_balance, 200_000);

    // Updating opening balance recomputes current balance cleanly.
    let updated = update_destination(
        &db,
        bpi.id,
        UpdateDestinationInput {
            name: None,
            kind: None,
            opening_balance: Some(1_500_000),
        },
    )
    .unwrap();
    assert_eq!(updated.current_balance, 1_930_000);
}
