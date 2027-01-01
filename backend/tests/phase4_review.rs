use axum::http::StatusCode;
use kinsena_server::{
    db::Db,
    domain::PaydayCadence,
    services::{
        self,
        models::{CreatePaydayInput, CreateRouteItemInput},
        spending::{self, SpendingReviewQuery},
        transactions::{self, BillPaymentInput, TransactionInput, UndoBillPaymentInput},
    },
};
use tempfile::TempDir;

fn temp_db() -> (TempDir, Db) {
    let dir = TempDir::new().unwrap();
    let db = Db::open(&dir.path().join("p4.db")).unwrap();
    (dir, db)
}

fn create_payday_with_item(db: &Db, name: &str, amount: &str) -> (i64, i64, i64) {
    let payday = services::create_payday(
        db,
        CreatePaydayInput {
            title: "Dec 15 Payday".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-12-15".into(),
            pay_date: Some("2026-12-15".into()),
            expected_amount: Some("50000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let item = services::add_route_item(
        db,
        payday.id,
        CreateRouteItemInput {
            name: name.into(),
            destination_id: None,
            full_amount: Some(amount.into()),
            minimum_amount: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();
    (payday.id, item.id, item.revision)
}

fn base_tx(tx_type: &str, amount: i64, category: &str, occurred_on: &str) -> TransactionInput {
    TransactionInput {
        tx_type: tx_type.into(),
        amount,
        currency: None,
        destination_id: None,
        to_destination_id: None,
        budget_id: None,
        route_item_id: None,
        auto_budget: None,
        category: category.into(),
        merchant: "Merchant".into(),
        note: "".into(),
        payment_method: None,
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        source: None,
        client_tx_id: None,
        occurred_on: occurred_on.into(),
        expected_revision: None,
    }
}

#[test]
fn linked_non_expense_writes_are_rejected_and_history_stays_accurate() {
    let (_dir, db) = temp_db();
    let (payday_id, item_id, rev) = create_payday_with_item(&db, "Electricity bill", "2500");

    // Reject creating a linked REFUND, INCOME, or TRANSFER via generic POST.
    for bad_type in ["REFUND", "INCOME", "TRANSFER"] {
        let mut tx = base_tx(bad_type, 100_000, "Electricity", "2026-12-15");
        tx.route_item_id = Some(item_id);
        let err = transactions::create_transaction(&db, &tx).unwrap_err();
        assert_eq!(err.status, StatusCode::BAD_REQUEST, "expected 400 for {bad_type}");
    }

    // Record a valid linked expense via /items/{id}/pay.
    let saved = transactions::record_bill_payment(
        &db,
        item_id,
        &BillPaymentInput {
            actual_amount: 245_000,
            expected_revision: rev,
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
            occurred_on: "2026-12-15".into(),
        },
    )
    .unwrap()
    .expect("linked expense created");
    assert_eq!(saved.route_item_id, Some(item_id));

    // Reject converting the linked EXPENSE to REFUND, INCOME, or TRANSFER.
    for bad_type in ["REFUND", "INCOME", "TRANSFER"] {
        let mut edit = base_tx(bad_type, 245_000, "Electricity", "2026-12-15");
        edit.expected_revision = Some(saved.revision);
        let err = transactions::update_transaction(&db, saved.id, &edit).unwrap_err();
        assert_eq!(err.status, StatusCode::BAD_REQUEST, "expected 400 on edit to {bad_type}");
    }

    // History actual_paid reflects the linked EXPENSE.
    let hs = services::history::get_history_summary(&db, Some(2026), None).unwrap();
    let row = hs.paydays.iter().find(|p| p.id == payday_id).unwrap();
    assert_eq!(row.actual_paid, 245_000);

    // Close and reopen payday: linked expense and actual_paid remain intact.
    services::finish_payday(&db, payday_id).unwrap();
    services::reopen_payday(&db, payday_id).unwrap();
    let hs_reopen = services::history::get_history_summary(&db, Some(2026), None).unwrap();
    let row_reopen = hs_reopen.paydays.iter().find(|p| p.id == payday_id).unwrap();
    assert_eq!(row_reopen.actual_paid, 245_000);

    // Undo and remove deletes the linked expense and zeroes actual_paid.
    let item_after = services::get_payday_detail(&db, payday_id)
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.id == item_id)
        .unwrap();
    transactions::undo_bill_payment(
        &db,
        item_id,
        &UndoBillPaymentInput {
            expected_revision: item_after.revision,
            remove_transaction: true,
        },
    )
    .unwrap();
    let hs_after = services::history::get_history_summary(&db, Some(2026), None).unwrap();
    assert_eq!(hs_after.paydays.iter().find(|p| p.id == payday_id).map(|p| p.actual_paid).unwrap_or(0), 0);
}

#[test]
fn review_includes_excluded_and_linked_expenses_without_changing_budget_totals() {
    let (_dir, db) = temp_db();

    // Create a discretionary budget covering December 2026.
    let budget_id: i64 = db
        .with_conn(|c| {
            c.execute(
                "INSERT INTO spending_budgets (name, amount, currency, start_date, end_date, created_at)
                 VALUES ('December', 1000000, 'PHP', '2026-12-01', '2026-12-31', 1)",
                [],
            )
            .map_err(|e| e.to_string())?;
            Ok(c.last_insert_rowid())
        })
        .unwrap();

    // 1. Budget-included groceries.
    let mut groceries = base_tx("EXPENSE", 300_000, "Groceries", "2026-12-05");
    groceries.budget_id = Some(Some(budget_id));
    transactions::create_transaction(&db, &groceries).unwrap();

    // 2. Excluded card-funded electricity with quantity.
    let mut card_elec = base_tx("EXPENSE", 245_000, "Electricity", "2026-12-06");
    card_elec.budget_id = Some(None);
    card_elec.payment_method = Some(Some("Credit card".into()));
    card_elec.quantity = Some(Some("185.5".into()));
    card_elec.unit = Some(Some("kWh".into()));
    card_elec.billing_period_start = Some(Some("2026-12-01".into()));
    card_elec.billing_period_end = Some(Some("2026-12-31".into()));
    transactions::create_transaction(&db, &card_elec).unwrap();

    // 3. Direct Payday-linked electricity (also budget_id = NULL).
    let (_pid, item_id, rev) = create_payday_with_item(&db, "Second Meter", "1200");
    transactions::record_bill_payment(
        &db,
        item_id,
        &BillPaymentInput {
            actual_amount: 120_000,
            expected_revision: rev,
            record_transaction: true,
            destination_id: None,
            category: Some("Electricity".into()),
            payment_method: Some("GCash".into()),
            quantity: Some("90".into()),
            unit: Some("kWh".into()),
            billing_period_start: Some("2026-12-01".into()),
            billing_period_end: Some("2026-12-31".into()),
            allow_duplicate: false,
            tx_type: Some("EXPENSE".into()),
            occurred_on: "2026-12-15".into(),
        },
    )
    .unwrap();

    // Budget net_spent must remain strictly budget-scoped (300_000).
    let budget_net: i64 = db
        .with_conn(|c| {
            c.query_row(
                "SELECT COALESCE(SUM(CASE type WHEN 'EXPENSE' THEN amount WHEN 'REFUND' THEN -amount ELSE 0 END), 0)
                 FROM transactions WHERE budget_id = ?1 AND deleted_at IS NULL",
                [budget_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(budget_net, 300_000);

    // Review shows BOTH scopes cleanly and combines direct + card-funded Electricity.
    let all_review = spending::get_spending_review(&db, &SpendingReviewQuery::default()).unwrap();
    assert_eq!(all_review.budget_included_net, 300_000);
    assert_eq!(all_review.excluded_net, 365_000);
    assert_eq!(all_review.net_recorded, 665_000);
    assert_eq!(all_review.record_count, 3);

    let elec_review = spending::get_spending_review(
        &db,
        &SpendingReviewQuery {
            category: Some("Electricity".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(elec_review.net_recorded, 365_000);
    assert_eq!(elec_review.record_count, 2);
    assert_eq!(elec_review.measured_count, 2);
    assert_eq!(elec_review.cost_only_count, 0);
    assert_eq!(elec_review.unit_totals[0].net_quantity, "275.5");
    assert_eq!(elec_review.measurement_kind, "USAGE");
}

#[test]
fn legacy_invalid_linked_non_expense_is_ignored_by_all_readers_without_deletion() {
    let (_dir, db) = temp_db();
    let (payday_id, item_id, _rev) = create_payday_with_item(&db, "Legacy Bill", "2000");

    // Simulate a legacy invalid REFUND row attached directly to route_item_id.
    db.with_conn(|c| {
        c.execute(
            "INSERT INTO transactions (
                 type, amount, currency, budget_id, route_item_id,
                 category, merchant, note, source, occurred_on, created_at, updated_at
             ) VALUES ('REFUND', 50000, 'PHP', NULL, ?1, 'Bills', 'Legacy', '', 'PAYDAY', '2026-12-15', 1, 1)",
            [item_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();

    // Payday detail must not surface the invalid REFUND as a successful linked payment.
    let detail = services::get_payday_detail(&db, payday_id).unwrap();
    let item = detail.items.iter().find(|i| i.id == item_id).unwrap();
    assert_eq!(item.linked_transaction_id, None);
    assert_eq!(item.actual_paid_amount, None);

    // History actual_paid must ignore the invalid REFUND.
    let hs = services::history::get_history_summary(&db, Some(2026), None).unwrap();
    assert_eq!(
        hs.paydays.iter().find(|p| p.id == payday_id).map(|p| p.actual_paid).unwrap_or(0),
        0
    );

    // Legacy row must still exist intact (never silently deleted).
    let raw_count: i64 = db
        .with_conn(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM transactions WHERE route_item_id = ?1 AND type = 'REFUND' AND deleted_at IS NULL",
                [item_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(raw_count, 1);
}

#[test]
fn review_keeps_mixed_currencies_separate_and_flags_series_truncation() {
    let (_dir, db) = temp_db();

    let mut php_tx = base_tx("EXPENSE", 100_000, "Pet food", "2026-12-01");
    php_tx.currency = Some("PHP".into());
    php_tx.quantity = Some(Some("5".into()));
    php_tx.unit = Some(Some("kg".into()));
    transactions::create_transaction(&db, &php_tx).unwrap();

    let mut usd_tx = base_tx("EXPENSE", 5_000, "Pet food", "2026-12-02");
    usd_tx.currency = Some("USD".into());
    usd_tx.quantity = Some(Some("2".into()));
    usd_tx.unit = Some(Some("kg".into()));
    transactions::create_transaction(&db, &usd_tx).unwrap();

    let php_review = spending::get_spending_review(
        &db,
        &SpendingReviewQuery {
            category: Some("Pet food".into()),
            currency: Some("PHP".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(php_review.has_mixed_currencies);
    assert_eq!(php_review.available_currencies, vec!["PHP", "USD"]);
    assert_eq!(php_review.currency, "PHP");
    assert_eq!(php_review.net_recorded, 100_000);
    assert_eq!(php_review.unit_totals[0].net_quantity, "5");
    assert_eq!(php_review.measurement_kind, "PURCHASED");

    let usd_review = spending::get_spending_review(
        &db,
        &SpendingReviewQuery {
            category: Some("Pet food".into()),
            currency: Some("USD".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(usd_review.currency, "USD");
    assert_eq!(usd_review.net_recorded, 5_000);
    assert_eq!(usd_review.unit_totals[0].net_quantity, "2");

    // >36 month span sets series_truncated = true.
    let mut old_tx = base_tx("EXPENSE", 10_000, "Pet food", "2022-01-01");
    old_tx.currency = Some("PHP".into());
    transactions::create_transaction(&db, &old_tx).unwrap();
    let long_review = spending::get_spending_review(
        &db,
        &SpendingReviewQuery {
            category: Some("Pet food".into()),
            currency: Some("PHP".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(long_review.series_truncated);
    assert_eq!(long_review.monthly_series.len(), 36);
}
