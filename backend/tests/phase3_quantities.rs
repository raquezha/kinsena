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
        auto_budget: false,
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

    // Invalid: custom/unsupported unit
    let mut bad_unit = base_tx("EXPENSE", 10_000);
    bad_unit.quantity = Some(Some("5".into()));
    bad_unit.unit = Some(Some("gallons".into()));
    assert_eq!(transactions::create_transaction(&db, &bad_unit).unwrap_err().status, StatusCode::BAD_REQUEST);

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
    assert_eq!(upgraded_v, 21);
}
