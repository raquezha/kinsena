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
        "INSERT INTO spending_budgets (id, name, amount, currency, start_date, end_date, created_at)
         VALUES (201, 'July 15-30', 1200000, 'PHP', '2026-07-15', '2026-07-30', 1)",
        [],
    )
    .unwrap();

    // 1. Linking an existing budgeted expense to a route item is permitted (Phase 2 Decision #2),
    // while new bill payments still default to budget_id = NULL in the service layer.
    conn.execute(
        "INSERT INTO transactions (type, amount, budget_id, route_item_id, occurred_on, created_at, updated_at)
         VALUES ('EXPENSE', 250000, 201, 54, '2026-07-19', 1, 1)",
        [],
    )
    .expect("existing budgeted expense may be linked to a route item");
    conn.execute("DELETE FROM transactions WHERE route_item_id = 54", [])
        .unwrap();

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
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, currency, created_at)
             VALUES (1, 'July 15', 'MID_MONTH', '2026-07-15', '2026-07-15', 0, 'PHP', 1)",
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
            "INSERT INTO spending_budgets (id, name, amount, currency, start_date, end_date, created_at)
             VALUES (201, 'July 15-30', 1200000, 'PHP', '2026-07-15', '2026-07-30', 1)",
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
            budget_id: Some(Some(201)),
            auto_budget: None, route_item_id: None,
            category: "Food".into(),
            merchant: "Starbucks".into(),
            note: "".into(),
            payment_method: None,
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-16".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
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
        payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-19".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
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
        &kinsena_server::services::transactions::UndoBillPaymentInput { remove_transaction: true, expected_revision: 1 },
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
            payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    },
    )
    .unwrap_err();
    assert_eq!(closed_pay.status, StatusCode::BAD_REQUEST);

    let closed_undo = undo_bill_payment(&db, 10, &UndoBillPaymentInput { remove_transaction: true, expected_revision: 0 }).unwrap_err();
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
            payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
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
            payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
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
            payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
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
            payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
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
            payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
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
        auto_budget: None, route_item_id: None,
        category: "Food".into(),
        merchant: "Cafe".into(),
        note: "".into(),
        payment_method: None,
        source: Some("MANUAL".into()),
        client_tx_id: None,
        occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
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
            auto_budget: None, route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe".into(),
            note: "".into(),
            payment_method: None,
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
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
            auto_budget: None, route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe".into(),
            note: "".into(),
            payment_method: None,
            source: Some("MANUAL".into()),
            client_tx_id: Some("idem-del-1".into()),
            occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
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

    // Opening balance currency is unknown in the schema, so current_balance stays None
    // and confirmed transactions are tracked separately per currency.
    assert_eq!(bpi.opening_balance, 1_000_000);
    assert!(!bpi.opening_balance_currency_known);
    assert_eq!(bpi.current_balance, None);
    assert!(bpi.balances_by_currency.is_empty());
    assert_eq!(gcash.opening_balance, 200_000);
    assert!(!gcash.opening_balance_currency_known);
    assert_eq!(gcash.current_balance, None);
    assert!(gcash.balances_by_currency.is_empty());

    let base = |tx_type: &str, amount: i64, dest: Option<i64>, to: Option<i64>| TransactionInput {
        tx_type: tx_type.into(),
        amount,
        currency: Some("PHP".into()),
        destination_id: dest,
        to_destination_id: to,
        budget_id: None,
        auto_budget: None, route_item_id: None,
        category: "".into(),
        merchant: "".into(),
        note: "".into(),
        payment_method: None,
        source: Some("MANUAL".into()),
        client_tx_id: None,
        occurred_on: "2026-07-20".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    };

    // Confirmed PHP net: +5,000 income - 1,000 expense + 300 refund - 2,000 transfer = +2,300
    create_transaction(&db, &base("INCOME", 500_000, Some(bpi.id), None)).unwrap();
    create_transaction(&db, &base("EXPENSE", 100_000, Some(bpi.id), None)).unwrap();
    create_transaction(&db, &base("REFUND", 30_000, Some(bpi.id), None)).unwrap();
    // Transfer 2,000 BPI -> GCash => BPI +2,300 PHP, GCash +2,000 PHP
    let tr = create_transaction(&db, &base("TRANSFER", 200_000, Some(bpi.id), Some(gcash.id))).unwrap();

    let list = list_destinations(&db).unwrap();
    let bpi_now = list.iter().find(|d| d.id == bpi.id).unwrap();
    let gcash_now = list.iter().find(|d| d.id == gcash.id).unwrap();
    assert_eq!(bpi_now.current_balance, None);
    assert_eq!(gcash_now.current_balance, None);
    assert_eq!(bpi_now.balances_by_currency[0].currency, "PHP");
    assert_eq!(bpi_now.balances_by_currency[0].balance, 230_000);
    assert_eq!(gcash_now.balances_by_currency[0].currency, "PHP");
    assert_eq!(gcash_now.balances_by_currency[0].balance, 200_000);

    // Soft-deleting the transfer immediately restores confirmed per-currency balances.
    delete_transaction(&db, tr.id).unwrap();
    let list = list_destinations(&db).unwrap();
    let bpi_after_del = list.iter().find(|d| d.id == bpi.id).unwrap();
    let gcash_after_del = list.iter().find(|d| d.id == gcash.id).unwrap();
    assert_eq!(bpi_after_del.balances_by_currency[0].balance, 430_000);
    assert!(gcash_after_del.balances_by_currency.is_empty());

    // Updating opening balance keeps it separate from confirmed PHP transactions.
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
    assert_eq!(updated.opening_balance, 1_500_000);
    assert_eq!(updated.current_balance, None);
    assert_eq!(updated.balances_by_currency[0].balance, 430_000);
}

#[test]
fn payday_effective_amounts_keep_plan_checklist_and_actual_payment_separate() {
    use kinsena_server::services::{get_payday_detail, transactions::{record_bill_payment, BillPaymentInput}};

    let db = db::Db::in_memory().unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, currency, created_at)
             VALUES (1, 'July 15', 'MID_MONTH', '2026-07-15', '2026-07-15', 'PHP', 1),
                    (2, 'July 31', 'MONTH_END', '2026-07-31', '2026-07-31', 'PHP', 1);
             INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order)
             VALUES (10, 1, 'Pending', 250000, 'PENDING', 0, 0, 0),
                    (11, 1, 'Minimum', 250000, 'MINIMUM', 100000, 0, 1),
                    (12, 1, 'Custom', 300000, 'CUSTOM', 120000, 1, 2),
                    (13, 1, 'Skipped', 50000, 'SKIPPED', 0, 0, 3),
                    (14, 2, 'Legacy pending payment', 250000, 'PENDING', 0, 1, 0);",
        ).map_err(|e| e.to_string())
    }).unwrap();

    let before = get_payday_detail(&db, 1).unwrap().summary;
    assert_eq!(before.planned, 800000, "legacy total remains the full amounts");
    assert_eq!(before.effective_planned, 470000);
    assert_eq!(before.checked_amount, 120000);
    assert_eq!(before.open_amount, 350000);

    let actual = record_bill_payment(&db, 10, &BillPaymentInput {
        actual_amount: 245000,
        expected_revision: 0,
        record_transaction: true,
        destination_id: None,
        category: None,
        payment_method: None,
        tx_type: None, allow_duplicate: false, occurred_on: "2026-07-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    }).unwrap().unwrap();
    assert_eq!(actual.amount, 245000);

    let after = get_payday_detail(&db, 1).unwrap();
    let item = after.items.iter().find(|item| item.id == 10).unwrap();
    assert_eq!(item.decision.as_str(), "FULL");
    assert_eq!(item.chosen_amount, 250000);
    assert!(item.is_done);
    assert_eq!(after.summary.effective_planned, 470000);
    assert_eq!(after.summary.checked_amount, 370000);
    assert_eq!(after.summary.open_amount, 100000);
    assert_eq!(after.summary.routed, 370000);

    let legacy = get_payday_detail(&db, 2).unwrap();
    assert_eq!(legacy.summary.effective_planned, 250000);
    assert_eq!(legacy.summary.checked_amount, 250000);
    assert_eq!(legacy.summary.open_amount, 0);
    // No historical data is rewritten, and the old API field is unchanged.
    assert_eq!(legacy.summary.routed, 0);
    assert_eq!(legacy.items[0].decision.as_str(), "PENDING");
    assert_eq!(legacy.items[0].chosen_amount, 0);
}

#[test]
fn installment_progress_is_shared_across_check_pay_undo_and_retry() {
    use axum::http::StatusCode;
    use kinsena_server::services::{
        get_payday_detail, set_item_done, models::SetDoneInput,
        transactions::{record_bill_payment, undo_bill_payment, BillPaymentInput, UndoBillPaymentInput},
    };
    let db = db::Db::in_memory().unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, currency, created_at)
             VALUES (1, 'July 15', 'MID_MONTH', '2026-07-15', '2026-07-15', 'PHP', 1),
                    (2, 'July 31', 'MONTH_END', '2026-07-31', '2026-07-31', 'PHP', 1);
             INSERT INTO template_items (id, name, default_amount, fund_from, installment_count, installment_per_payday, created_at)
             VALUES (1, 'Split monthly', 500000, 'EVERY', 6, 0, 1),
                    (2, 'Per payday', 250000, 'EVERY', 6, 1, 1);
             INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order, template_id)
             VALUES (10, 1, 'Monthly half', 250000, 'PENDING', 0, 0, 1, 1),
                    (11, 2, 'Monthly remainder', 250000, 'PENDING', 0, 0, 1, 1),
                    (12, 1, 'Per payday installment', 250000, 'PENDING', 0, 0, 2, 2);",
        ).map_err(|e| e.to_string())
    }).unwrap();
    let revision = |id, pid| get_payday_detail(&db, pid).unwrap().items.iter().find(|i| i.id == id).unwrap().revision;
    let completed = |template_id: i64| db.with_conn(|conn| {
        conn.query_row("SELECT installments_completed FROM template_items WHERE id = ?1", [template_id], |r| r.get::<_, i64>(0))
            .map_err(|e| e.to_string())
    }).unwrap();

    for (id, pid, tid, steps) in [(10, 1, 1, 0), (11, 2, 1, 1), (12, 1, 2, 1)] {
        // Same fixture exercised with no transaction and with actual payment,
        // followed by the Spending-disabled checklist endpoint.
        for record in [false, true] {
            let rev = revision(id, pid);
            let pay = BillPaymentInput {
                actual_amount: 245000, expected_revision: rev, record_transaction: record,
                destination_id: None, category: None, payment_method: None, tx_type: None, allow_duplicate: false, occurred_on: "2026-07-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    };
            if record {
                let invalid = BillPaymentInput {
                    destination_id: Some(9999),
                    ..BillPaymentInput {
                        actual_amount: 245000, expected_revision: rev, record_transaction: true,
                        destination_id: None, category: None, payment_method: None, quantity: None, unit: None, billing_period_start: None, billing_period_end: None, tx_type: None, allow_duplicate: false, occurred_on: "2026-07-15".into(),
                    }
                };
                assert_eq!(record_bill_payment(&db, id, &invalid).unwrap_err().status, StatusCode::BAD_REQUEST);
                assert_eq!(revision(id, pid), rev, "failed insert rolls back checklist revision");
                assert_eq!(completed(tid), 0, "failed insert rolls back installment");
            }
            let tx = record_bill_payment(&db, id, &pay).unwrap();
            assert_eq!(tx.is_some(), record);
            let active_txs: i64 = db.with_conn(|conn| conn.query_row(
                "SELECT COUNT(*) FROM transactions WHERE route_item_id = ?1 AND deleted_at IS NULL",
                [id], |r| r.get(0),
            ).map_err(|e| e.to_string())).unwrap();
            assert_eq!(active_txs, i64::from(record));
            assert_eq!(completed(tid), steps);
            let stale = record_bill_payment(&db, id, &pay).unwrap_err();
            assert_eq!(stale.status, StatusCode::CONFLICT);
            assert_eq!(completed(tid), steps);
            let updated = revision(id, pid);
            let undo = UndoBillPaymentInput { remove_transaction: true, expected_revision: updated };
            undo_bill_payment(&db, id, &undo).unwrap();
            assert_eq!(completed(tid), 0);
            let stale = undo_bill_payment(&db, id, &undo).unwrap_err();
            assert_eq!(stale.status, StatusCode::CONFLICT);
            assert_eq!(completed(tid), 0);
        }

        let rev = revision(id, pid);
        for _ in 0..2 {
            set_item_done(&db, id, SetDoneInput { is_done: true, expected_revision: rev }).unwrap();
            assert_eq!(completed(tid), steps);
        }
        let rev = revision(id, pid);
        for _ in 0..2 {
            set_item_done(&db, id, SetDoneInput { is_done: false, expected_revision: rev }).unwrap();
            assert_eq!(completed(tid), 0);
        }
    }
}

#[test]
fn legacy_payment_undo_does_not_decrement_unrelated_installments() {
    use kinsena_server::services::{
        get_payday_detail, set_item_done, models::SetDoneInput,
        transactions::{record_bill_payment, undo_bill_payment, BillPaymentInput, UndoBillPaymentInput},
    };
    let db = db::Db::in_memory().unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, currency, created_at)
             VALUES (1, 'July 31', 'MONTH_END', '2026-07-31', '2026-07-31', 'PHP', 1);
             INSERT INTO template_items (id, name, default_amount, fund_from, installment_count, installments_completed, created_at)
             VALUES (1, 'Installment', 250000, 'EVERY', 10, 3, 1);
             INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order, template_id)
             VALUES (10, 1, 'Legacy full', 250000, 'FULL', 250000, 1, 1, 1),
                    (11, 1, 'Legacy pending', 250000, 'PENDING', 0, 1, 2, 1),
                    (12, 1, 'Previously counted', 250000, 'FULL', 250000, 1, 3, 1);
             INSERT INTO activity_events (created_at, action, payday_id, entity_type, entity_id, summary)
             VALUES (1, 'TOGGLE_DONE', 1, 'route_item', 10, 'Marked Legacy full paid'),
                    (2, 'toggle done', 1, 'route_item', 12, 'Marked Previously counted routed'),
                    (3, 'TOGGLE_DONE', 1, 'route_item', 12, 'Marked Previously counted paid');",
        ).map_err(|e| e.to_string())
    }).unwrap();

    let completed = || db.with_conn(|conn| conn.query_row(
        "SELECT installments_completed FROM template_items WHERE id = 1", [], |r| r.get::<_, i64>(0)
    ).map_err(|e| e.to_string())).unwrap();

    undo_bill_payment(&db, 10, &UndoBillPaymentInput { remove_transaction: true, expected_revision: 0 }).unwrap();
    set_item_done(&db, 11, SetDoneInput { is_done: false, expected_revision: 0 }).unwrap();
    assert_eq!(completed(), 3, "old payments did not increment progress");
    undo_bill_payment(&db, 12, &UndoBillPaymentInput { remove_transaction: true, expected_revision: 0 }).unwrap();
    assert_eq!(completed(), 2, "later legacy payment evidence did not erase the original checklist completion");

    // A new completion is counted normally, even when a record was originally legacy.
    let rev = get_payday_detail(&db, 1).unwrap().items.iter().find(|i| i.id == 10).unwrap().revision;
    set_item_done(&db, 10, SetDoneInput { is_done: true, expected_revision: rev }).unwrap();
    assert_eq!(completed(), 3);
    let rev = get_payday_detail(&db, 1).unwrap().items.iter().find(|i| i.id == 10).unwrap().revision;
    record_bill_payment(&db, 10, &BillPaymentInput {
        actual_amount: 245000, expected_revision: rev, record_transaction: true,
        destination_id: None, category: None, payment_method: None, tx_type: None, allow_duplicate: false, occurred_on: "2026-07-31".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    }).unwrap();
    assert_eq!(completed(), 3, "adding transaction evidence to a checked item does not count twice");
    let rev = get_payday_detail(&db, 1).unwrap().items.iter().find(|i| i.id == 10).unwrap().revision;
    undo_bill_payment(&db, 10, &UndoBillPaymentInput { remove_transaction: true, expected_revision: rev }).unwrap();
    assert_eq!(completed(), 2);
}

#[test]
fn installment_undo_reverses_original_step_when_template_rules_change() {
    use kinsena_server::services::{
        get_payday_detail, set_item_done, models::SetDoneInput,
        transactions::{record_bill_payment, undo_bill_payment, BillPaymentInput, UndoBillPaymentInput},
    };
    let db = db::Db::in_memory().unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, currency, created_at)
             VALUES (1, 'July 15', 'MID_MONTH', '2026-07-15', '2026-07-15', 'PHP', 1);
             INSERT INTO template_items (id, name, default_amount, fund_from, installment_count, installments_completed, created_at)
             VALUES (1, 'Installment', 250000, 'EVERY', 10, 3, 1),
                    (2, 'Recurring bill', 250000, 'BEFORE_DUE', NULL, 0, 1);
             INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order, template_id)
             VALUES (10, 1, 'Monthly first half', 125000, 'PENDING', 0, 0, 1, 1),
                    (11, 1, 'Recurring bill', 250000, 'PENDING', 0, 0, 2, 2);",
        ).map_err(|e| e.to_string())
    }).unwrap();
    let revision = |id| get_payday_detail(&db, 1).unwrap().items.iter().find(|i| i.id == id).unwrap().revision;
    let completed = |tid: i64| db.with_conn(|conn| conn.query_row(
        "SELECT installments_completed FROM template_items WHERE id = ?1", [tid], |r| r.get::<_, i64>(0)
    ).map_err(|e| e.to_string())).unwrap();
    let set_per_payday = |per_payday: i64| db.with_conn(|conn| {
        conn.execute("UPDATE template_items SET installment_per_payday = ?1 WHERE id = 1", [per_payday])
            .map(|_| ()).map_err(|e| e.to_string())
    }).unwrap();

    // Mid-month first half did not advance the old monthly plan.
    set_item_done(&db, 10, SetDoneInput { is_done: true, expected_revision: 0 }).unwrap();
    assert_eq!(completed(1), 3);
    // Template changes must not make undo subtract another installment.
    set_per_payday(1);
    set_item_done(&db, 10, SetDoneInput { is_done: false, expected_revision: revision(10) }).unwrap();
    assert_eq!(completed(1), 3);

    // A payment after the setting change advances the plan once, so undo must
    // reverse that step even if the setting is restored in between.
    record_bill_payment(&db, 10, &BillPaymentInput {
        actual_amount: 125000, expected_revision: revision(10), record_transaction: true,
        destination_id: None, category: None, payment_method: None, tx_type: None, allow_duplicate: false, occurred_on: "2026-07-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    }).unwrap();
    assert_eq!(completed(1), 4);
    set_per_payday(0);
    undo_bill_payment(&db, 10, &UndoBillPaymentInput { remove_transaction: true, expected_revision: revision(10) }).unwrap();
    assert_eq!(completed(1), 3);

    // Normal recurring bills have no installment counter.
    set_item_done(&db, 11, SetDoneInput { is_done: true, expected_revision: 0 }).unwrap();
    assert_eq!(completed(2), 0);
    set_item_done(&db, 11, SetDoneInput { is_done: false, expected_revision: revision(11) }).unwrap();
    assert_eq!(completed(2), 0);
}

#[test]
fn custom_payday_delete_reverses_only_counted_installments_and_keeps_payment_evidence() {
    use kinsena_server::services::{
        delete_payday, transactions::{record_bill_payment, BillPaymentInput},
    };
    let db = db::Db::in_memory().unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, currency, created_at)
             VALUES (1, 'Extra 1', 'OTHER', '2026-07-10', '2026-07-10', 'PHP', 1),
                    (2, 'Extra 2', 'OTHER', '2026-07-12', '2026-07-12', 'PHP', 1);
             INSERT INTO template_items (id, name, default_amount, fund_from, installment_count, installments_completed, created_at)
             VALUES (1, 'Installment', 250000, 'BEFORE_DUE', 10, 3, 1);
             INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order, template_id)
             VALUES (10, 1, 'Legacy paid', 250000, 'FULL', 250000, 1, 1, 1),
                    (11, 2, 'New payment', 250000, 'PENDING', 0, 0, 1, 1);
             INSERT INTO activity_events (created_at, action, payday_id, entity_type, entity_id, summary)
             VALUES (1, 'TOGGLE_DONE', 1, 'route_item', 10, 'Marked Legacy paid paid');",
        ).map_err(|e| e.to_string())
    }).unwrap();
    let progress = || db.with_conn(|conn| conn.query_row(
        "SELECT installments_completed FROM template_items WHERE id = 1", [], |r| r.get::<_, i64>(0)
    ).map_err(|e| e.to_string())).unwrap();

    let payment = record_bill_payment(&db, 11, &BillPaymentInput {
        actual_amount: 245000, expected_revision: 0, record_transaction: true,
        destination_id: None, category: None, payment_method: None, tx_type: None, allow_duplicate: false, occurred_on: "2026-07-12".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    }).unwrap().unwrap();
    assert_eq!(progress(), 4);
    delete_payday(&db, 1).unwrap();
    assert_eq!(progress(), 4, "old payment did not advance the counter");
    delete_payday(&db, 2).unwrap();
    assert_eq!(progress(), 3, "reverse the existing payday contribution");

    // Deletion preserves recorded financial evidence (FK SET NULL), as before.
    let evidence: (Option<i64>, Option<i64>, i64) = db.with_conn(|conn| conn.query_row(
        "SELECT route_item_id, deleted_at, amount FROM transactions WHERE id = ?1", [payment.id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).map_err(|e| e.to_string())).unwrap();
    assert_eq!(evidence, (None, None, 245000));
}

#[test]
fn checked_item_must_be_unmarked_before_it_can_be_skipped_or_moved() {
    use axum::http::StatusCode;
    use kinsena_server::{
        domain::Decision,
        services::{decide_route_item, get_payday_detail, set_item_done, models::{DecideItemInput, SetDoneInput}},
    };
    let db = db::Db::in_memory().unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, currency, created_at)
             VALUES (1, 'July 15', 'MID_MONTH', '2026-07-15', '2026-07-15', 'PHP', 1),
                    (2, 'July 31', 'MONTH_END', '2026-07-31', '2026-07-31', 'PHP', 1);
             INSERT INTO template_items (id, name, default_amount, fund_from, installment_count, created_at)
             VALUES (1, 'Installment', 250000, 'BEFORE_DUE', 10, 1);
             INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order, template_id)
             VALUES (10, 1, 'Checked bill', 250000, 'PENDING', 0, 0, 1, 1);",
        ).map_err(|e| e.to_string())
    }).unwrap();
    set_item_done(&db, 10, SetDoneInput { is_done: true, expected_revision: 0 }).unwrap();
    let skip = |move_to_next| DecideItemInput {
        decision: Decision::Skipped, custom_amount: None, reason: None, move_to_next: Some(move_to_next),
    };
    for move_to_next in [false, true] {
        assert_eq!(decide_route_item(&db, 10, skip(move_to_next)).unwrap_err().status, StatusCode::BAD_REQUEST);
    }
    let current = get_payday_detail(&db, 1).unwrap().items.pop().unwrap();
    assert!(current.is_done);
    assert_eq!(current.revision, 1);
    set_item_done(&db, 10, SetDoneInput { is_done: false, expected_revision: 1 }).unwrap();
    let moved = decide_route_item(&db, 10, skip(true)).unwrap();
    assert_eq!(moved.payday_id, Some(2));
    assert!(!moved.is_done);
    assert_eq!(moved.decision, Decision::Pending);
}
