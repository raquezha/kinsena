use axum::http::StatusCode;
use kinsena_server::{
    db::{Db, backup, migrations},
    domain::PaydayCadence,
    services::{
        self,
        models::{CreatePaydayInput, CreateRouteItemInput},
        transactions::{self, BillPaymentInput, TransactionInput},
    },
};
use tempfile::TempDir;

fn temp_db() -> (TempDir, Db) {
    let dir = TempDir::new().unwrap();
    let db = Db::open(&dir.path().join("p3.db")).unwrap();
    (dir, db)
}

fn enable_spending(db: &Db) {
    db.with_conn(|c| {
        c.execute("UPDATE settings SET spending_enabled = 1 WHERE id = 1", [])
            .map_err(|e| e.to_string())
    })
    .unwrap();
}

fn base_tx(tx_type: &str, amount: i64) -> TransactionInput {
    TransactionInput {
        tx_type: tx_type.into(),
        amount,
        currency: None,
        destination_id: None,
        to_destination_id: None,
        budget_id: None,
        route_item_id: None,
        auto_budget: None,
        category: "Electricity".into(),
        merchant: "Meralco".into(),
        note: "".into(),
        payment_method: None,
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        source: None,
        client_tx_id: None,
        occurred_on: "2026-12-31".into(),
        expected_revision: None,
    }
}

#[test]
fn phase3_quantity_precision_zero_units_and_billing_periods() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    // Valid: decimal precision (185.5 kWh) + billing period
    let mut input = base_tx("EXPENSE", 245_000);
    input.quantity = Some(Some("185.5".into()));
    input.unit = Some(Some("kwh".into()));
    input.billing_period_start = Some(Some("2026-12-01".into()));
    input.billing_period_end = Some(Some("2026-12-31".into()));
    let saved = transactions::create_transaction(&db, &input).unwrap();
    assert_eq!(saved.quantity.as_deref(), Some("185.5"));
    assert_eq!(saved.unit.as_deref(), Some("kWh"));
    assert_eq!(saved.billing_period_start.as_deref(), Some("2026-12-01"));
    assert_eq!(saved.billing_period_end.as_deref(), Some("2026-12-31"));

    // Valid: explicit zero is preserved separately from unknown NULL
    let mut zero = base_tx("EXPENSE", 50_000);
    zero.quantity = Some(Some("0.000".into()));
    zero.unit = Some(Some("m3".into()));
    let saved_zero = transactions::create_transaction(&db, &zero).unwrap();
    assert_eq!(saved_zero.quantity.as_deref(), Some("0"));
    assert_eq!(saved_zero.unit.as_deref(), Some("m³"));

    // Valid: 3 decimal places
    let mut dec3 = base_tx("EXPENSE", 85_000);
    dec3.category = "Pet".into();
    dec3.quantity = Some(Some("2.375".into()));
    dec3.unit = Some(Some("kg".into()));
    let saved_dec3 = transactions::create_transaction(&db, &dec3).unwrap();
    assert_eq!(saved_dec3.quantity.as_deref(), Some("2.375"));
    assert_eq!(saved_dec3.unit.as_deref(), Some("kg"));

    // Valid: missing remains null
    let missing = transactions::create_transaction(&db, &base_tx("EXPENSE", 10_000)).unwrap();
    assert_eq!(missing.quantity, None);
    assert_eq!(missing.unit, None);
    assert_eq!(missing.billing_period_start, None);
    assert_eq!(missing.billing_period_end, None);

    // Invalid: quantity without unit
    let mut no_unit = base_tx("EXPENSE", 10_000);
    no_unit.quantity = Some(Some("12.5".into()));
    assert_eq!(transactions::create_transaction(&db, &no_unit).unwrap_err().status, StatusCode::BAD_REQUEST);

    // Invalid: unit without quantity
    let mut no_qty = base_tx("EXPENSE", 10_000);
    no_qty.unit = Some(Some("L".into()));
    assert_eq!(transactions::create_transaction(&db, &no_qty).unwrap_err().status, StatusCode::BAD_REQUEST);

    // Valid custom unit (trimmed, whitespace-collapsed) is accepted
    let mut custom_unit = base_tx("EXPENSE", 10_000);
    custom_unit.quantity = Some(Some("5".into()));
    custom_unit.unit = Some(Some("  fl   oz  ".into()));
    let custom_created = transactions::create_transaction(&db, &custom_unit).unwrap();
    assert_eq!(custom_created.unit.as_deref(), Some("fl oz"));

    // Invalid custom units: overlong, control chars, disallowed punctuation
    let mut long_unit = base_tx("EXPENSE", 10_000);
    long_unit.quantity = Some(Some("5".into()));
    long_unit.unit = Some(Some("a".repeat(25)));
    assert_eq!(transactions::create_transaction(&db, &long_unit).unwrap_err().status, StatusCode::BAD_REQUEST);

    let mut ctrl_unit = base_tx("EXPENSE", 10_000);
    ctrl_unit.quantity = Some(Some("5".into()));
    ctrl_unit.unit = Some(Some("pack\nbox".into()));
    assert_eq!(transactions::create_transaction(&db, &ctrl_unit).unwrap_err().status, StatusCode::BAD_REQUEST);

    let mut sym_unit = base_tx("EXPENSE", 10_000);
    sym_unit.quantity = Some(Some("5".into()));
    sym_unit.unit = Some(Some("unit<script>".into()));
    assert_eq!(transactions::create_transaction(&db, &sym_unit).unwrap_err().status, StatusCode::BAD_REQUEST);

    // Invalid: >3 decimal places
    let mut too_precise = base_tx("EXPENSE", 10_000);
    too_precise.quantity = Some(Some("1.2345".into()));
    too_precise.unit = Some(Some("kg".into()));
    assert_eq!(transactions::create_transaction(&db, &too_precise).unwrap_err().status, StatusCode::BAD_REQUEST);

    // Invalid: negative quantity
    let mut neg = base_tx("EXPENSE", 10_000);
    neg.quantity = Some(Some("-2".into()));
    neg.unit = Some(Some("kg".into()));
    assert_eq!(transactions::create_transaction(&db, &neg).unwrap_err().status, StatusCode::BAD_REQUEST);

    // Invalid: partial billing period
    let mut partial_p = base_tx("EXPENSE", 10_000);
    partial_p.billing_period_start = Some(Some("2026-12-01".into()));
    assert_eq!(transactions::create_transaction(&db, &partial_p).unwrap_err().status, StatusCode::BAD_REQUEST);

    // Invalid: reversed billing period
    let mut rev_p = base_tx("EXPENSE", 10_000);
    rev_p.billing_period_start = Some(Some("2026-12-31".into()));
    rev_p.billing_period_end = Some(Some("2026-12-01".into()));
    assert_eq!(transactions::create_transaction(&db, &rev_p).unwrap_err().status, StatusCode::BAD_REQUEST);

    // Invalid: non-expense (INCOME) with quantity
    let mut inc = base_tx("INCOME", 10_000);
    inc.quantity = Some(Some("1".into()));
    inc.unit = Some(Some("kg".into()));
    assert_eq!(transactions::create_transaction(&db, &inc).unwrap_err().status, StatusCode::BAD_REQUEST);
}

#[test]
fn phase3_tristate_updates_preserve_for_older_clients_and_bump_revision() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    let mut create = base_tx("EXPENSE", 245_000);
    create.quantity = Some(Some("180.25".into()));
    create.unit = Some(Some("kWh".into()));
    create.billing_period_start = Some(Some("2026-11-01".into()));
    create.billing_period_end = Some(Some("2026-11-30".into()));
    let saved = transactions::create_transaction(&db, &create).unwrap();
    let rev0 = saved.revision;

    // Older client omits all measurement fields: all values preserved.
    let mut older = base_tx("EXPENSE", 250_000);
    older.category = "Electricity".into();
    older.merchant = "Meralco Revised".into();
    let edited = transactions::update_transaction(&db, saved.id, &older).unwrap();
    assert_eq!(edited.quantity.as_deref(), Some("180.25"));
    assert_eq!(edited.unit.as_deref(), Some("kWh"));
    assert_eq!(edited.billing_period_start.as_deref(), Some("2026-11-01"));
    assert_eq!(edited.billing_period_end.as_deref(), Some("2026-11-30"));
    assert!(edited.revision > rev0);

    // Updating only quantity bumps revision again and keeps unit + period.
    let rev1 = edited.revision;
    let mut qty_only = base_tx("EXPENSE", 250_000);
    qty_only.quantity = Some(Some("190".into()));
    let qty_updated = transactions::update_transaction(&db, saved.id, &qty_only).unwrap();
    assert_eq!(qty_updated.quantity.as_deref(), Some("190"));
    assert_eq!(qty_updated.unit.as_deref(), Some("kWh"));
    assert!(qty_updated.revision > rev1);

    // Explicit null clears quantity + unit + billing period.
    let mut clear = base_tx("EXPENSE", 250_000);
    clear.quantity = Some(None);
    clear.unit = Some(None);
    clear.billing_period_start = Some(None);
    clear.billing_period_end = Some(None);
    let cleared = transactions::update_transaction(&db, saved.id, &clear).unwrap();
    assert_eq!(cleared.quantity, None);
    assert_eq!(cleared.unit, None);
    assert_eq!(cleared.billing_period_start, None);
    assert_eq!(cleared.billing_period_end, None);
}

#[test]
fn phase3_payday_capture_refund_isolation_and_v20_backup_migration() {
    let (dir, db) = temp_db();
    enable_spending(&db);

    let p = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Dec 31".into(),
            cadence: PaydayCadence::MonthEnd,
            scheduled_date: "2026-12-31".into(),
            pay_date: Some("2026-12-31".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let item = services::add_route_item(
        &db,
        p.id,
        CreateRouteItemInput {
            name: "Electricity".into(),
            full_amount: Some("2500".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    // Track from Payday with optional quantity + billing period.
    let paid = transactions::record_bill_payment(
        &db,
        item.id,
        &BillPaymentInput {
            actual_amount: 245_000,
            expected_revision: item.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Electricity".into()),
            payment_method: Some("GCash".into()),
            quantity: Some("185.5".into()),
            unit: Some("kWh".into()),
            billing_period_start: Some("2026-12-01".into()),
            billing_period_end: Some("2026-12-31".into()),
            allow_duplicate: false,
            tx_type: Some("EXPENSE".into()),
            occurred_on: "2026-12-31".into(),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(paid.quantity.as_deref(), Some("185.5"));
    assert_eq!(paid.unit.as_deref(), Some("kWh"));
    assert_eq!(paid.budget_id, None);

    // Financial refund without quantity stays NULL and does not modify original expense quantity.
    let mut refund = base_tx("REFUND", 20_000);
    refund.category = "Electricity".into();
    let saved_refund = transactions::create_transaction(&db, &refund).unwrap();
    assert_eq!(saved_refund.quantity, None);
    let all = transactions::list_transactions(&db).unwrap();
    let orig = all.iter().find(|t| t.id == paid.id).unwrap();
    assert_eq!(orig.quantity.as_deref(), Some("185.5"));

    // Verify backup list/restore works cleanly with schema v21.
    let db_path = dir.path().join("p3.db");
    let bak = db
        .with_conn(|c| backup::backup_before_migration(c, &db_path, 20, 21))
        .unwrap()
        .unwrap();
    assert!(bak.exists());
    let upgraded_v = db.with_conn(|c| migrations::applied_version(c)).unwrap();
    assert_eq!(upgraded_v, 24);
}

#[test]
fn phase3_migration_0021_upgrades_populated_v20_database_with_null_fields() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("v20.db");
    let db = Db::open(&db_path).unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             DROP TABLE IF EXISTS transactions;
             CREATE TABLE transactions (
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
                 CHECK (type IN ('EXPENSE', 'REFUND') OR budget_id IS NULL)
             );
             INSERT INTO transactions (id, type, amount, category, merchant, payment_method, source, occurred_on, created_at, updated_at)
               VALUES (42, 'EXPENSE', 245000, 'Electricity', 'Meralco', 'GCash', 'MANUAL', '2026-11-30', 1, 1);
             DELETE FROM schema_migrations WHERE id = 21;
             PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    drop(db);

    let upgraded = Db::open(&db_path).unwrap();
    assert_eq!(upgraded.with_conn(|c| migrations::applied_version(c)).unwrap(), 24);
    let rows = transactions::list_transactions(&upgraded).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, 42);
    assert_eq!(rows[0].amount, 245_000);
    assert_eq!(rows[0].quantity, None);
    assert_eq!(rows[0].unit, None);
    assert_eq!(rows[0].billing_period_start, None);
    assert_eq!(rows[0].billing_period_end, None);

    // Updating measurement bumps revision trigger after v20 -> v21 upgrade.
    let mut patch = base_tx("EXPENSE", 245_000);
    patch.quantity = Some(Some("172.5".into()));
    patch.unit = Some(Some("kWh".into()));
    let updated = transactions::update_transaction(&upgraded, 42, &patch).unwrap();
    assert_eq!(updated.quantity.as_deref(), Some("172.5"));
    assert!(updated.revision > rows[0].revision);
}

#[test]
fn phase3_backup_and_restore_preserves_saved_measurements() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("live.db");
    let db = Db::open(&db_path).unwrap();
    enable_spending(&db);

    let mut input = base_tx("EXPENSE", 245_000);
    input.quantity = Some(Some("185.5".into()));
    input.unit = Some(Some("kWh".into()));
    input.billing_period_start = Some(Some("2026-12-01".into()));
    input.billing_period_end = Some(Some("2026-12-31".into()));
    let saved = transactions::create_transaction(&db, &input).unwrap();

    let bak = db
        .with_conn(|c| backup::backup_before_migration(c, &db_path, 21, 21))
        .unwrap()
        .unwrap();
    assert!(bak.exists());

    // Clear measurement on live DB.
    let mut clear = base_tx("EXPENSE", 245_000);
    clear.quantity = Some(None);
    clear.unit = Some(None);
    clear.billing_period_start = Some(None);
    clear.billing_period_end = Some(None);
    let cleared = transactions::update_transaction(&db, saved.id, &clear).unwrap();
    assert_eq!(cleared.quantity, None);
    drop(db);

    // Restore backup file and confirm exact measurement details return.
    std::fs::copy(&bak, &db_path).unwrap();
    let restored = Db::open(&db_path).unwrap();
    let rows = transactions::list_transactions(&restored).unwrap();
    let r = rows.iter().find(|t| t.id == saved.id).unwrap();
    assert_eq!(r.quantity.as_deref(), Some("185.5"));
    assert_eq!(r.unit.as_deref(), Some("kWh"));
    assert_eq!(r.billing_period_start.as_deref(), Some("2026-12-01"));
    assert_eq!(r.billing_period_end.as_deref(), Some("2026-12-31"));
}

#[test]
fn phase3_stale_expense_edit_returns_conflict_and_preserves_newer_measurement() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    let mut create = base_tx("EXPENSE", 245_000);
    create.quantity = Some(Some("180".into()));
    create.unit = Some(Some("kWh".into()));
    let saved = transactions::create_transaction(&db, &create).unwrap();

    let mut newer = base_tx("EXPENSE", 245_000);
    newer.quantity = Some(Some("200".into()));
    newer.expected_revision = Some(saved.revision);
    let updated = transactions::update_transaction(&db, saved.id, &newer).unwrap();
    assert_eq!(updated.quantity.as_deref(), Some("200"));

    // Stale editor with saved.revision gets 409 Conflict; 200 kWh is preserved.
    let mut stale = base_tx("EXPENSE", 245_000);
    stale.quantity = Some(Some("150".into()));
    stale.expected_revision = Some(saved.revision);
    let err = transactions::update_transaction(&db, saved.id, &stale).unwrap_err();
    assert_eq!(err.status, StatusCode::CONFLICT);
    let after = transactions::list_transactions(&db).unwrap();
    assert_eq!(after[0].quantity.as_deref(), Some("200"));
}

#[test]
fn phase3_quantity_preserved_across_link_unlink_split_and_explicit_refund_return() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    let p1 = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Dec 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-12-15".into(),
            pay_date: Some("2026-12-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let p2 = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Dec 30".into(),
            cadence: PaydayCadence::MonthEnd,
            scheduled_date: "2026-12-30".into(),
            pay_date: Some("2026-12-30".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let i1 = services::add_route_item(
        &db,
        p1.id,
        CreateRouteItemInput {
            name: "Electricity part 1".into(),
            full_amount: Some("1000".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();
    let i2 = services::add_route_item(
        &db,
        p2.id,
        CreateRouteItemInput {
            name: "Electricity part 2".into(),
            full_amount: Some("1500".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    // Check off split part 1 with no transaction; record single expense + 250.5 kWh on part 2.
    services::set_item_done(
        &db,
        i1.id,
        kinsena_server::services::models::SetDoneInput {
            is_done: true,
            expected_revision: i1.revision,
        },
    )
    .unwrap();
    let paid = transactions::record_bill_payment(
        &db,
        i2.id,
        &BillPaymentInput {
            actual_amount: 250_000,
            expected_revision: i2.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Electricity".into()),
            payment_method: Some("Bank transfer".into()),
            quantity: Some("250.5".into()),
            unit: Some("kWh".into()),
            billing_period_start: Some("2026-12-01".into()),
            billing_period_end: Some("2026-12-31".into()),
            allow_duplicate: false,
            tx_type: Some("EXPENSE".into()),
            occurred_on: "2026-12-30".into(),
        },
    )
    .unwrap()
    .unwrap();

    // Uncheck and keep expense -> quantity preserved while detached.
    let d2 = services::get_payday_detail(&db, p2.id).unwrap();
    let rev = d2.items.iter().find(|r| r.id == i2.id).unwrap().revision;
    transactions::undo_bill_payment(
        &db,
        i2.id,
        &transactions::UndoBillPaymentInput {
            expected_revision: rev,
            remove_transaction: false,
        },
    )
    .unwrap();
    let kept = transactions::list_transactions(&db).unwrap();
    assert_eq!(kept[0].quantity.as_deref(), Some("250.5"));
    assert_eq!(kept[0].unit.as_deref(), Some("kWh"));

    // Re-link kept expense -> quantity still preserved, no duplication.
    let relinked = transactions::link_transaction_to_item(
        &db,
        i2.id,
        &transactions::LinkTransactionInput {
            transaction_id: paid.id,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap();
    assert_eq!(relinked.quantity.as_deref(), Some("250.5"));
    assert_eq!(transactions::list_transactions(&db).unwrap().len(), 1);

    // Explicit quantity return on REFUND is stored independently.
    let mut ret = base_tx("REFUND", 40_000);
    ret.category = "Pet".into();
    ret.quantity = Some(Some("2".into()));
    ret.unit = Some(Some("kg".into()));
    let saved_ret = transactions::create_transaction(&db, &ret).unwrap();
    assert_eq!(saved_ret.quantity.as_deref(), Some("2"));
    assert_eq!(saved_ret.unit.as_deref(), Some("kg"));
}
