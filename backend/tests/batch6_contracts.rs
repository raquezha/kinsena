use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use kinsena_server::build_app;
use kinsena_server::config::Config;
use kinsena_server::db::Db;
use kinsena_server::domain::{DestinationKind, IncomeSource, PaydayCadence};
use kinsena_server::init_state;
use kinsena_server::services::models::{
    AddIncomeInput, CreateDestinationInput, CreatePaydayInput, CreateRouteItemInput,
    UpdateSettingsInput,
};
use kinsena_server::services::transactions::{
    BillPaymentInput, LinkTransactionInput, TransactionInput,
};
use kinsena_server::services::{self, destinations, history, transactions};
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

fn setup_db() -> (TempDir, Db) {
    let dir = TempDir::new().unwrap();
    let db = Db::open(&dir.path().join("batch6.db")).unwrap();
    (dir, db)
}

#[test]
fn payday_payment_inherits_parent_currency_after_settings_change() {
    let (_dir, db) = setup_db();
    services::update_settings(
        &db,
        UpdateSettingsInput {
            spending_enabled: Some(true),
            currency: Some("PHP".into()),
            mid_month_salary: None,
            month_end_salary: None,
            pay_rule: None,
        },
    )
    .unwrap();

    let payday = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Jan 15 Payday".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2027-01-15".into(),
            pay_date: Some("2027-01-15".into()),
            expected_amount: Some("50000".into()),
            note: None,
            currency: Some("PHP".into()),
        },
    )
    .unwrap();
    assert_eq!(payday.currency.as_deref(), Some("PHP"));

    let item = services::add_route_item(
        &db,
        payday.id,
        CreateRouteItemInput {
            name: "Internet".into(),
            full_amount: Some("1699".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    // Change global settings currency to USD AFTER the PHP payday exists.
    services::update_settings(
        &db,
        UpdateSettingsInput {
            spending_enabled: None,
            currency: Some("USD".into()),
            mid_month_salary: None,
            month_end_salary: None,
            pay_rule: None,
        },
    )
    .unwrap();

    let saved = transactions::record_bill_payment(
        &db,
        item.id,
        &BillPaymentInput {
            actual_amount: 169_900,
            expected_revision: item.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Bills".into()),
            payment_method: Some("GCash".into()),
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            allow_duplicate: false,
            tx_type: Some("EXPENSE".into()),
            occurred_on: "2027-01-15".into(),
        },
    )
    .unwrap()
    .expect("linked payment transaction created");

    // Must inherit parent payday currency (PHP), never current settings (USD).
    assert_eq!(saved.currency, "PHP");
    let detail = services::get_payday_detail(&db, payday.id).unwrap();
    assert_eq!(detail.summary.actual_paid_total, Some(169_900));
    assert_eq!(detail.summary.mismatched_payment_count, 0);
}

#[test]
fn legacy_unknown_currency_payday_blocks_payment_and_link_until_confirmed() {
    let (_dir, db) = setup_db();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, currency, created_at)
             VALUES (100, 'Legacy Payday', 'MID_MONTH', '2026-06-15', '2026-06-15', 0, NULL, 1)",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();

    let item = services::add_route_item(
        &db,
        100,
        CreateRouteItemInput {
            name: "Water".into(),
            full_amount: Some("500".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    let pay_err = transactions::record_bill_payment(
        &db,
        item.id,
        &BillPaymentInput {
            actual_amount: 50_000,
            expected_revision: item.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Bills".into()),
            payment_method: None,
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            allow_duplicate: false,
            tx_type: Some("EXPENSE".into()),
            occurred_on: "2026-06-15".into(),
        },
    )
    .unwrap_err();
    assert_eq!(pay_err.status, StatusCode::BAD_REQUEST);
    assert!(pay_err.message.contains("Confirm this payday's currency"));

    let usd_tx = transactions::create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 5_000,
            currency: Some("USD".into()),
            destination_id: None,
            to_destination_id: None,
            budget_id: None,
            auto_budget: Some(false),
            route_item_id: None,
            category: "Bills".into(),
            merchant: "Water".into(),
            note: "".into(),
            payment_method: None,
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-06-15".into(),
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            expected_revision: None,
        },
    )
    .unwrap();

    let link_err = transactions::link_transaction_to_item(
        &db,
        item.id,
        &LinkTransactionInput {
            transaction_id: usd_tx.id,
            exclude_from_budget: true,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(link_err.status, StatusCode::BAD_REQUEST);
    assert!(link_err.message.contains("Confirm this payday's currency"));

    // Confirm legacy payday as PHP, then linking USD expense is rejected as mismatch.
    services::confirm_payday_currency(&db, 100, "PHP").unwrap();
    let mismatch_err = transactions::link_transaction_to_item(
        &db,
        item.id,
        &LinkTransactionInput {
            transaction_id: usd_tx.id,
            exclude_from_budget: true,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(mismatch_err.status, StatusCode::BAD_REQUEST);
    assert!(mismatch_err.message.contains("does not match"));
}

#[test]
fn destination_opening_balance_stays_separate_from_confirmed_currency_balances() {
    let (_dir, db) = setup_db();
    let dest = destinations::create_destination(
        &db,
        CreateDestinationInput {
            name: "Main Wallet".into(),
            kind: DestinationKind::Account,
            opening_balance: Some(1_000_000), // legacy unknown currency
        },
    )
    .unwrap();

    let make_tx = |cur: &str, amount: i64| TransactionInput {
        tx_type: "INCOME".into(),
        amount,
        currency: Some(cur.into()),
        destination_id: Some(dest.id),
        to_destination_id: None,
        budget_id: None,
        auto_budget: Some(false),
        route_item_id: None,
        category: "".into(),
        merchant: "".into(),
        note: "".into(),
        payment_method: None,
        source: Some("MANUAL".into()),
        client_tx_id: None,
        occurred_on: "2027-01-01".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    };
    transactions::create_transaction(&db, &make_tx("PHP", 500_000)).unwrap();
    transactions::create_transaction(&db, &make_tx("USD", 10_000)).unwrap();

    // Zero opening balance + single confirmed currency gives an exact current_balance.
    let zero_dest = destinations::create_destination(
        &db,
        CreateDestinationInput {
            name: "Zero Opening PHP".into(),
            kind: DestinationKind::Account,
            opening_balance: Some(0),
        },
    )
    .unwrap();
    let mut ztx = make_tx("PHP", 500_000);
    ztx.destination_id = Some(zero_dest.id);
    transactions::create_transaction(&db, &ztx).unwrap();
    let zero_got = destinations::list_destinations(&db)
        .unwrap()
        .into_iter()
        .find(|d| d.id == zero_dest.id)
        .unwrap();
    assert_eq!(zero_got.current_balance, Some(500_000));
    assert_eq!(zero_got.current_balance_currency.as_deref(), Some("PHP"));

    let got = destinations::list_destinations(&db)
        .unwrap()
        .into_iter()
        .find(|d| d.id == dest.id)
        .unwrap();
    assert_eq!(got.opening_balance, 1_000_000);
    assert!(!got.opening_balance_currency_known);
    assert_eq!(got.current_balance, None);
    assert_eq!(got.balances_by_currency.len(), 2);
    assert_eq!(got.balances_by_currency[0].currency, "PHP");
    assert_eq!(got.balances_by_currency[0].balance, 500_000);
    assert_eq!(got.balances_by_currency[1].currency, "USD");
    assert_eq!(got.balances_by_currency[1].balance, 10_000);
}

#[test]
fn history_summary_never_blends_mixed_or_unknown_currencies_and_preserves_counts() {
    let (_dir, db) = setup_db();
    let php = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "PHP Payday".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2027-01-15".into(),
            pay_date: Some("2027-01-15".into()),
            expected_amount: Some("50000".into()),
            note: None,
            currency: Some("PHP".into()),
        },
    )
    .unwrap();
    services::add_income(
        &db,
        php.id,
        AddIncomeInput {
            amount: "50000".into(),
            source: IncomeSource::Salary,
            note: None,
            received_at: Some("2027-01-15".into()),
            gross_amount: None,
            breakdown: None,
        },
    )
    .unwrap();
    services::finish_payday(&db, php.id).unwrap();

    let usd = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "USD Payday".into(),
            cadence: PaydayCadence::MonthEnd,
            scheduled_date: "2027-01-30".into(),
            pay_date: Some("2027-01-30".into()),
            expected_amount: Some("1000".into()),
            note: None,
            currency: Some("USD".into()),
        },
    )
    .unwrap();
    services::add_income(
        &db,
        usd.id,
        AddIncomeInput {
            amount: "1000".into(),
            source: IncomeSource::Salary,
            note: None,
            received_at: Some("2027-01-30".into()),
            gross_amount: None,
            breakdown: None,
        },
    )
    .unwrap();
    services::finish_payday(&db, usd.id).unwrap();

    // Insert a legacy unknown-currency finished payday.
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, received_amount, is_closed, currency, created_at)
             VALUES (999, 'Legacy 2027', 'OTHER', '2027-01-05', '2027-01-05', 200000, 1, NULL, 1)",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();

    let mixed = history::get_history_summary(&db, Some(2027), None).unwrap();
    assert!(mixed.has_mixed_currencies);
    assert_eq!(mixed.unknown_currency_count, 1);
    assert_eq!(mixed.available_currencies, vec!["PHP", "USD"]);
    assert_eq!(mixed.received_total, None);
    assert_eq!(mixed.checked_allocation_total, None);
    assert_eq!(mixed.actual_paid_total, None);
    assert_eq!(mixed.free_total, None);
    assert_eq!(mixed.free_rate_pct, None);
    assert!(mixed.destination_ranking.is_empty());
    assert!(mixed.cutoff_comparison.is_empty());
    assert!(mixed.monthly_totals.is_empty());
    assert!(mixed.yearly_totals.is_empty());
    // Nonmonetary counts stay intact.
    assert_eq!(mixed.finished_count, 3);
    assert_eq!(mixed.coverage.included_payday_count, 3);
    assert_eq!(mixed.currency_totals.len(), 2);
    assert_eq!(mixed.currency_totals[0].currency, "PHP");
    assert_eq!(mixed.currency_totals[0].received_total, 5_000_000);
    assert_eq!(mixed.currency_totals[1].currency, "USD");
    assert_eq!(mixed.currency_totals[1].received_total, 100_000);

    // Filtering to PHP returns exact single-currency totals.
    let php_only = history::get_history_summary(&db, Some(2027), Some("PHP")).unwrap();
    assert!(!php_only.has_mixed_currencies);
    assert_eq!(php_only.unknown_currency_count, 0);
    assert_eq!(php_only.received_total, Some(5_000_000));
    assert_eq!(php_only.finished_count, 1);
}

#[tokio::test]
async fn openapi_schema_matches_live_serialized_contracts_and_errors() {
    let dir = TempDir::new().unwrap();
    let cfg = Config {
        host: "127.0.0.1".into(),
        port: 0,
        db_path: dir.path().join("openapi.db"),
        password_file: None,
        static_dir: None,
    };
    let state = init_state(&cfg).unwrap();
    let app = build_app(state, None);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = to_bytes(res.into_body(), 2 * 1024 * 1024).await.unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();

    let schemas = doc
        .pointer("/components/schemas")
        .and_then(Value::as_object)
        .expect("components.schemas present");

    // Verify core Batch 6 contract schemas exist with expected camelCase properties.
    let payday_props = schemas["Payday"]["properties"].as_object().unwrap();
    assert!(payday_props.contains_key("currency"));
    assert!(payday_props.contains_key("isClosed"));

    let summary_props = schemas["PaydaySummary"]["properties"].as_object().unwrap();
    assert!(summary_props.contains_key("actualPaidTotal"));
    assert!(summary_props.contains_key("mismatchedPaymentCount"));
    assert!(summary_props.contains_key("linkedPaymentCount"));

    let dest_props = schemas["Destination"]["properties"].as_object().unwrap();
    assert!(dest_props.contains_key("openingBalance"));
    assert!(dest_props.contains_key("openingBalanceCurrencyKnown"));
    assert!(dest_props.contains_key("currentBalance"));
    assert!(dest_props.contains_key("balancesByCurrency"));

    let hist_props = schemas["HistorySummary"]["properties"].as_object().unwrap();
    assert!(hist_props.contains_key("availableCurrencies"));
    assert!(hist_props.contains_key("hasMixedCurrencies"));
    assert!(hist_props.contains_key("unknownCurrencyCount"));
    assert!(hist_props.contains_key("currencyTotals"));
    assert!(hist_props.contains_key("receivedTotal"));

    // Verify unauthenticated request returns { "error": "..." }.
    let err_res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/history/summary")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(err_res.status(), StatusCode::UNAUTHORIZED);
    let err_bytes = to_bytes(err_res.into_body(), 64 * 1024).await.unwrap();
    let err_json: Value = serde_json::from_slice(&err_bytes).unwrap();
    assert!(err_json.get("error").and_then(Value::as_str).is_some());
}
