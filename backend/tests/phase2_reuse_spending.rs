use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use kinsena_server::{
    build_app,
    config::Config,
    db::Db,
    domain::PaydayCadence,
    init_state,
    services::{
        self,
        models::{CreatePaydayInput, CreateRouteItemInput, SetDoneInput},
        transactions::{
            self, BillPaymentInput, LinkTransactionInput, TransactionInput, UndoBillPaymentInput,
        },
    },
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

fn temp_db() -> (TempDir, Db) {
    let dir = TempDir::new().unwrap();
    let db = Db::open(&dir.path().join("test.db")).unwrap();
    (dir, db)
}

fn enable_spending(db: &Db) {
    db.with_conn(|c| {
        c.execute("UPDATE settings SET spending_enabled = 1 WHERE id = 1", [])
            .map_err(|e| e.to_string())
    })
    .unwrap();
}

#[test]
fn phase2_link_existing_budgeted_expense_preserves_or_excludes_budget() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    let payday = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "July 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-07-15".into(),
            pay_date: Some("2026-07-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let item_keep = services::add_route_item(
        &db,
        payday.id,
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
    let item_excl = services::add_route_item(
        &db,
        payday.id,
        CreateRouteItemInput {
            name: "Water".into(),
            full_amount: Some("800".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    let budget_id: i64 = db
        .with_conn(|c| {
            c.execute(
                "INSERT INTO spending_budgets (name, amount, currency, start_date, end_date, created_at)
                 VALUES ('Everyday', 500000, 'PHP', '2026-07-01', '2026-07-31', 1)",
                [],
            )
            .map_err(|e| e.to_string())?;
            Ok(c.last_insert_rowid())
        })
        .unwrap();

    let tx_keep = transactions::create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 245_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(Some(budget_id)),
            route_item_id: None,
            auto_budget: None,
            category: "Bills".into(),
            merchant: "Meralco".into(),
            note: "".into(),
            payment_method: Some(Some("Bank transfer".into())),
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-07-16".into(),
        expected_revision: None,
    },
    )
    .unwrap();

    // Link with exclude_from_budget = false: preserves existing budget_id (Decision #2).
    let linked = transactions::link_transaction_to_item(
        &db,
        item_keep.id,
        &LinkTransactionInput {
            transaction_id: tx_keep.id,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap();
    assert_eq!(linked.route_item_id, Some(item_keep.id));
    assert_eq!(linked.budget_id, Some(budget_id));
    assert_eq!(linked.detached_from_route_item_id, None);

    // Linking a second time to a different item conflicts.
    let err = transactions::link_transaction_to_item(
        &db,
        item_excl.id,
        &LinkTransactionInput {
            transaction_id: tx_keep.id,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(err.status, StatusCode::CONFLICT);

    // Link a second standalone budgeted expense with exclude_from_budget = true.
    let tx_excl = transactions::create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 75_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(Some(budget_id)),
            route_item_id: None,
            auto_budget: None,
            category: "Bills".into(),
            merchant: "Water Co".into(),
            note: "".into(),
            payment_method: None,
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-07-16".into(),
        expected_revision: None,
    },
    )
    .unwrap();
    let linked_excl = transactions::link_transaction_to_item(
        &db,
        item_excl.id,
        &LinkTransactionInput {
            transaction_id: tx_excl.id,
            exclude_from_budget: true,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap();
    assert_eq!(linked_excl.route_item_id, Some(item_excl.id));
    assert_eq!(linked_excl.budget_id, None);

    // Linking must never duplicate transactions.
    let all = transactions::list_transactions(&db).unwrap();
    assert_eq!(all.len(), 2, "linking must never duplicate transactions");

    // Non-expense refund cannot be linked to a route item.
    let refund = transactions::create_transaction(
        &db,
        &TransactionInput {
            tx_type: "REFUND".into(),
            amount: 10_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(None),
            route_item_id: None,
            auto_budget: None,
            category: "Bills".into(),
            merchant: "Refund".into(),
            note: "".into(),
            payment_method: None,
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-07-17".into(),
        expected_revision: None,
    },
    )
    .unwrap();
    let bad = transactions::link_transaction_to_item(
        &db,
        item_keep.id,
        &LinkTransactionInput {
            transaction_id: refund.id,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[test]
fn phase2_post_check_capture_relink_kept_and_delete_preserves_provenance() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    let payday = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Aug 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-08-15".into(),
            pay_date: Some("2026-08-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let item = services::add_route_item(
        &db,
        payday.id,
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

    // 1. One-tap check off first (no transaction created).
    let checked = services::set_item_done(
        &db,
        item.id,
        SetDoneInput {
            is_done: true,
            expected_revision: item.revision,
        },
    )
    .unwrap();
    assert!(checked.is_done);
    assert!(transactions::list_transactions(&db).unwrap().is_empty());

    // 2. Post-check optional capture via record_bill_payment.
    let saved = transactions::record_bill_payment(
        &db,
        item.id,
        &BillPaymentInput {
            actual_amount: 245_000,
            expected_revision: checked.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Bills".into()),
            payment_method: Some("Bank transfer".into()),
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            allow_duplicate: false,
            tx_type: Some("EXPENSE".into()),
            occurred_on: "2026-08-15".into(),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(saved.amount, 245_000);
    assert_eq!(saved.budget_id, None, "new bill expense defaults to excluded");
    assert_eq!(saved.route_item_id, Some(item.id));

    // Planned amount is untouched.
    let detail = services::get_payday_detail(&db, payday.id).unwrap();
    let row = detail.items.iter().find(|i| i.id == item.id).unwrap();
    assert_eq!(row.chosen_amount, 250_000);
    assert_eq!(row.actual_paid_amount, Some(245_000));

    // 3. Uncheck and keep expense -> detached provenance set.
    transactions::undo_bill_payment(
        &db,
        item.id,
        &UndoBillPaymentInput {
            expected_revision: row.revision,
            remove_transaction: false,
        },
    )
    .unwrap();
    let kept = transactions::list_transactions(&db).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].route_item_id, None);
    assert_eq!(kept[0].detached_from_route_item_id, Some(item.id));

    // 4. Re-link kept expense -> clears detachment, zero duplicates.
    let relinked = transactions::link_transaction_to_item(
        &db,
        item.id,
        &LinkTransactionInput {
            transaction_id: kept[0].id,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap();
    assert_eq!(relinked.route_item_id, Some(item.id));
    assert_eq!(relinked.detached_from_route_item_id, None);
    assert_eq!(transactions::list_transactions(&db).unwrap().len(), 1);

    // 5. Delete route item -> transaction survives with source = 'PAYDAY' provenance.
    services::remove_route_item(&db, item.id).unwrap();
    let after_del = transactions::list_transactions(&db).unwrap();
    assert_eq!(after_del.len(), 1);
    assert_eq!(after_del[0].route_item_id, None);
    assert_eq!(after_del[0].source, "PAYDAY");
    assert_eq!(after_del[0].budget_id, None);
}

#[test]
fn phase2_split_payment_records_underlying_cost_once_and_edits_after_close() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    let p1 = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Sep 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-09-15".into(),
            pay_date: Some("2026-09-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let p2 = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Sep 30".into(),
            cadence: PaydayCadence::MonthEnd,
            scheduled_date: "2026-09-30".into(),
            pay_date: Some("2026-09-30".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();

    // Split bill plan: 1,000 on first payday, 1,500 on second payday.
    let i1 = services::add_route_item(
        &db,
        p1.id,
        CreateRouteItemInput {
            name: "Electricity (part 1)".into(),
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
            name: "Electricity (part 2)".into(),
            full_amount: Some("1500".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    // Check off part 1 without creating an expense; record the single 2,500 actual expense on part 2.
    services::set_item_done(
        &db,
        i1.id,
        SetDoneInput {
            is_done: true,
            expected_revision: i1.revision,
        },
    )
    .unwrap();
    let actual = transactions::record_bill_payment(
        &db,
        i2.id,
        &BillPaymentInput {
            actual_amount: 250_000,
            expected_revision: i2.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Bills".into()),
            payment_method: Some("Card".into()),
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            allow_duplicate: false,
            tx_type: Some("EXPENSE".into()),
            occurred_on: "2026-09-30".into(),
        },
    )
    .unwrap()
    .unwrap();

    // Close both paydays.
    services::finish_payday(&db, p1.id).unwrap();
    services::finish_payday(&db, p2.id).unwrap();

    // Only one expense of 250_000 exists across both split allocations.
    let txs = transactions::list_transactions(&db).unwrap();
    assert_eq!(txs.len(), 1);
    assert_eq!(txs.iter().map(|t| t.amount).sum::<i64>(), 250_000);

    // Edit the linked expense independently after Payday is finished.
    let edited = transactions::update_transaction(
        &db,
        actual.id,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 260_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(None),
            route_item_id: Some(i2.id),
            auto_budget: None,
            category: "Bills".into(),
            merchant: "Electricity".into(),
            note: "Corrected reading".into(),
            payment_method: Some(Some("Card".into())),
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-09-30".into(),
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(edited.amount, 260_000);
    assert_eq!(edited.route_item_id, Some(i2.id));

    // Planned allocation on the closed payday stays unchanged (150_000).
    let d2 = services::get_payday_detail(&db, p2.id).unwrap();
    let row2 = d2.items.iter().find(|i| i.id == i2.id).unwrap();
    assert_eq!(row2.chosen_amount, 150_000);
    assert_eq!(row2.actual_paid_amount, Some(260_000));
}

#[tokio::test]
async fn phase2_budget_endpoint_counts_explicitly_budgeted_linked_expense() {
    let dir = std::env::temp_dir().join(format!(
        "kinsena-phase2-api-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = Config {
        host: "127.0.0.1".into(),
        port: 0,
        db_path: dir.join("test.db"),
        password_file: None,
        static_dir: None,
    };
    let state = init_state(&cfg).unwrap();
    state
        .db
        .with_conn(|c| {
            c.execute("UPDATE settings SET spending_enabled = 1 WHERE id = 1", [])
                .map_err(|e| e.to_string())
        })
        .unwrap();
    let app = build_app(state, None);

    // Sign in with default admin account, create a regular user workspace, and sign in as that user.
    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "passphrase": "admin" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    let body = login_res.into_body().collect().await.unwrap().to_bytes();
    let admin_auth: Value = serde_json::from_slice(&body).unwrap();
    let admin_token = admin_auth["token"].as_str().unwrap().to_string();

    let create_user_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/users")
                .header("authorization", format!("Bearer {admin_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "username": "tester",
                        "password": "tester-very-long-passphrase",
                        "role": "user"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_user_res.status(), StatusCode::CREATED);

    let user_login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "username": "tester",
                        "passphrase": "tester-very-long-passphrase"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(user_login_res.status(), StatusCode::OK);
    let user_body = user_login_res.into_body().collect().await.unwrap().to_bytes();
    let user_auth: Value = serde_json::from_slice(&user_body).unwrap();
    let token = user_auth["token"].as_str().unwrap().to_string();

    // Enable spending on the authenticated user's workspace via API.
    let set_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/settings")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "spendingEnabled": true }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(set_res.status(), StatusCode::OK);

    // Seed a budget, payday, route item, and standalone budgeted expense.
    let b_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/spending/budgets")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "July",
                        "amount": 500000,
                        "startDate": "2026-07-01",
                        "endDate": "2026-07-31"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(b_res.status(), StatusCode::CREATED);
    let b_json: Value =
        serde_json::from_slice(&b_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let budget_id = b_json["id"].as_i64().unwrap();

    let p_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/paydays")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "title": "July 15",
                        "cadence": "MID_MONTH",
                        "scheduledDate": "2026-07-15",
                        "payDate": "2026-07-15"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p_res.status(), StatusCode::CREATED);
    let p_json: Value =
        serde_json::from_slice(&p_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let payday_id = p_json["id"].as_i64().unwrap();

    let i_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/paydays/{payday_id}/items"))
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "name": "Electricity", "fullAmount": "2450" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(i_res.status(), StatusCode::CREATED);
    let i_json: Value =
        serde_json::from_slice(&i_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let item_id = i_json["id"].as_i64().unwrap();

    let tx_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/transactions")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "type": "EXPENSE",
                        "amount": 245000,
                        "budgetId": budget_id,
                        "category": "Bills",
                        "merchant": "Electricity",
                        "occurredOn": "2026-07-16"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tx_res.status(), StatusCode::CREATED);
    let tx_json: Value =
        serde_json::from_slice(&tx_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let tx_id = tx_json["id"].as_i64().unwrap();

    // Link existing budgeted expense while preserving budget membership.
    let link_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/items/{item_id}/link-transaction"))
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "transactionId": tx_id, "excludeFromBudget": false }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(link_res.status(), StatusCode::OK);

    // Budget netSpent must still include 245000.
    let list_res = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/spending/budgets")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let budgets: Value =
        serde_json::from_slice(&list_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(budgets[0]["netSpent"], 245000);
}

#[test]
fn phase2_link_concurrency_stale_revisions_retry_and_edit_preserves_link() {
    let (_dir, db) = temp_db();
    enable_spending(&db);

    let p = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Oct 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-10-15".into(),
            pay_date: Some("2026-10-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let i1 = services::add_route_item(
        &db,
        p.id,
        CreateRouteItemInput {
            name: "Bill A".into(),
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
        p.id,
        CreateRouteItemInput {
            name: "Bill B".into(),
            full_amount: Some("1000".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();
    let budget_id: i64 = db
        .with_conn(|c| {
            c.execute(
                "INSERT INTO spending_budgets (name, amount, currency, start_date, end_date, created_at)
                 VALUES ('Oct', 500000, 'PHP', '2026-10-01', '2026-10-31', 1)",
                [],
            )
            .map_err(|e| e.to_string())?;
            Ok(c.last_insert_rowid())
        })
        .unwrap();
    let exp = transactions::create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 100_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(Some(budget_id)),
            route_item_id: None,
            auto_budget: None,
            category: "Bills".into(),
            merchant: "Utility".into(),
            note: "".into(),
            payment_method: Some(Some("Cash".into())),
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-10-15".into(),
        expected_revision: None,
    },
    )
    .unwrap();

    // 1. Stale item revision rejected with 409.
    let stale_item = transactions::link_transaction_to_item(
        &db,
        i1.id,
        &LinkTransactionInput {
            transaction_id: exp.id,
            exclude_from_budget: false,
            expected_revision: Some(i1.revision + 99),
            expected_tx_revision: Some(exp.revision),
        },
    )
    .unwrap_err();
    assert_eq!(stale_item.status, StatusCode::CONFLICT);

    // 2. Stale transaction revision rejected with 409.
    let stale_tx = transactions::link_transaction_to_item(
        &db,
        i1.id,
        &LinkTransactionInput {
            transaction_id: exp.id,
            exclude_from_budget: false,
            expected_revision: Some(i1.revision),
            expected_tx_revision: Some(exp.revision + 99),
        },
    )
    .unwrap_err();
    assert_eq!(stale_tx.status, StatusCode::CONFLICT);

    // 3. Concurrent link attempts of the same expense to two different items: exactly one wins.
    let db1 = db.clone();
    let db2 = db.clone();
    let h1 = std::thread::spawn(move || {
        transactions::link_transaction_to_item(
            &db1,
            i1.id,
            &LinkTransactionInput {
                transaction_id: exp.id,
                exclude_from_budget: false,
                expected_revision: None,
                expected_tx_revision: None,
            },
        )
    });
    let h2 = std::thread::spawn(move || {
        transactions::link_transaction_to_item(
            &db2,
            i2.id,
            &LinkTransactionInput {
                transaction_id: exp.id,
                exclude_from_budget: false,
                expected_revision: None,
                expected_tx_revision: None,
            },
        )
    });
    let r1 = h1.join().unwrap();
    let r2 = h2.join().unwrap();
    assert_eq!(
        [r1.is_ok(), r2.is_ok()].iter().filter(|ok| **ok).count(),
        1,
        "exactly one concurrent link must succeed"
    );
    let winning = r1.or(r2).unwrap();
    let winner_item = winning.route_item_id.unwrap();

    // 4. Retrying the exact same link is idempotent and does not bump revision again.
    let retry = transactions::link_transaction_to_item(
        &db,
        winner_item,
        &LinkTransactionInput {
            transaction_id: exp.id,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap();
    assert_eq!(retry.revision, winning.revision);
    assert_eq!(retry.route_item_id, Some(winner_item));

    // 5. Editing the linked expense with omitted route_item_id and omitted budget_id preserves both.
    let edited = transactions::update_transaction(
        &db,
        exp.id,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 105_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: None,
            route_item_id: None,
            auto_budget: None,
            category: "Bills".into(),
            merchant: "Utility Revised".into(),
            note: "Edited".into(),
            payment_method: None,
            quantity: None,
            unit: None,
            billing_period_start: None,
            billing_period_end: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-10-15".into(),
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(edited.route_item_id, Some(winner_item));
    assert_eq!(edited.budget_id, Some(budget_id));
    assert_eq!(edited.payment_method.as_deref(), Some("Cash"));
    assert_eq!(edited.amount, 105_000);
}

#[test]
fn phase2_migration_0020_upgrades_populated_v19_database_safely() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("v19.db");

    // First initialize a fresh DB and drop down to a strict v19 transactions DDL to simulate upgrade.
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
                 CHECK (
                     type != 'TRANSFER'
                     OR (
                         destination_id IS NOT NULL
                         AND to_destination_id IS NOT NULL
                         AND destination_id != to_destination_id
                     )
                 ),
                 CHECK (NOT (route_item_id IS NOT NULL AND budget_id IS NOT NULL)),
                 CHECK (type IN ('EXPENSE', 'REFUND') OR budget_id IS NULL)
             );
             INSERT INTO destinations (id, name, kind, created_at) VALUES (1, 'Bank', 'ACCOUNT', 1), (2, 'Wallet', 'ACCOUNT', 1);
             INSERT INTO spending_budgets (id, name, amount, currency, start_date, end_date, created_at) VALUES (1, 'Main', 500000, 'PHP', '2026-07-01', '2026-07-31', 1);
             INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, created_at) VALUES (1, 'Jul 15', 'MID_MONTH', '2026-07-15', '2026-07-15', 0, 1);
             INSERT INTO route_items (id, payday_id, name, full_amount, decision, chosen_amount, is_done, sort_order) VALUES (1, 1, 'Power', 250000, 'FULL', 250000, 1, 0);
             INSERT INTO transactions (id, type, amount, budget_id, route_item_id, category, merchant, payment_method, source, occurred_on, created_at, updated_at)
               VALUES (10, 'EXPENSE', 65000, 1, NULL, 'Groceries', 'Market', 'Cash', 'MANUAL', '2026-07-15', 1, 1);
             INSERT INTO transactions (id, type, amount, destination_id, to_destination_id, category, merchant, source, occurred_on, created_at, updated_at)
               VALUES (11, 'TRANSFER', 100000, 1, 2, 'Transfer', 'Top up', 'MANUAL', '2026-07-15', 1, 1);
             DELETE FROM schema_migrations WHERE id IN (20, 21);
             PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    drop(db);

    // Reopen to trigger 0020 migration on the populated v19 database.
    let upgraded = Db::open(&db_path).unwrap();
    let version = upgraded
        .with_conn(|c| kinsena_server::db::migrations::applied_version(c))
        .unwrap();
    assert_eq!(version, 24);

    // Existing rows survive intact.
    let all = transactions::list_transactions(&upgraded).unwrap();
    assert_eq!(all.len(), 2);

    // Transfer cannot be linked to a route item.
    let bad_transfer = transactions::link_transaction_to_item(
        &upgraded,
        1,
        &LinkTransactionInput {
            transaction_id: 11,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(bad_transfer.status, StatusCode::BAD_REQUEST);

    // Legacy upgraded payday has currency = NULL, so linking must be blocked until confirmed.
    let unconfirmed = transactions::link_transaction_to_item(
        &upgraded,
        1,
        &LinkTransactionInput {
            transaction_id: 10,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(unconfirmed.status, StatusCode::BAD_REQUEST);
    assert!(unconfirmed.message.contains("Confirm this payday's currency"));

    // Confirm the legacy payday's currency explicitly, then linking succeeds with budget_id = 1.
    services::confirm_payday_currency(&upgraded, 1, "PHP").unwrap();
    let linked = transactions::link_transaction_to_item(
        &upgraded,
        1,
        &LinkTransactionInput {
            transaction_id: 10,
            exclude_from_budget: false,
            expected_revision: None,
            expected_tx_revision: None,
        },
    )
    .unwrap();
    assert_eq!(linked.route_item_id, Some(1));
    assert_eq!(linked.budget_id, Some(1));
    assert!(linked.revision >= 1, "revision trigger must remain active after rebuild");
}

#[tokio::test]
async fn phase2_link_endpoint_enforces_cross_user_isolation() {
    let dir = TempDir::new().unwrap();
    let cfg = Config {
        host: "127.0.0.1".into(),
        port: 0,
        db_path: dir.path().join("iso.db"),
        password_file: None,
        static_dir: None,
    };
    let state = init_state(&cfg).unwrap();
    let app = build_app(state, None);

    let login = |body: Value| {
        let a = app.clone();
        async move {
            let res = a
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/auth/login")
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK);
            let bytes = res.into_body().collect().await.unwrap().to_bytes();
            let v: Value = serde_json::from_slice(&bytes).unwrap();
            v["token"].as_str().unwrap().to_string()
        }
    };
    let admin = login(json!({ "passphrase": "admin" })).await;
    for uname in ["alice", "bob"] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/users")
                    .header("authorization", format!("Bearer {admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "username": uname, "password": "strong-password-123", "role": "user" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
    }
    let alice = login(json!({ "username": "alice", "passphrase": "strong-password-123" })).await;
    let bob = login(json!({ "username": "bob", "passphrase": "strong-password-123" })).await;

    for tok in [&alice, &bob] {
        app.clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri("/api/v1/settings")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "spendingEnabled": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
    }

    // Create Alice's payday item and expense.
    let ap_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/paydays")
                .header("authorization", format!("Bearer {alice}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "title": "Alice P", "cadence": "MID_MONTH", "scheduledDate": "2026-07-15", "payDate": "2026-07-15" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let ap_id = serde_json::from_slice::<Value>(&ap_res.into_body().collect().await.unwrap().to_bytes()).unwrap()["id"].as_i64().unwrap();
    let ai_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/paydays/{ap_id}/items"))
                .header("authorization", format!("Bearer {alice}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "name": "Alice Bill", "fullAmount": "1000" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let ai_id = serde_json::from_slice::<Value>(&ai_res.into_body().collect().await.unwrap().to_bytes()).unwrap()["id"].as_i64().unwrap();
    let atx_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/transactions")
                .header("authorization", format!("Bearer {alice}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "type": "EXPENSE", "amount": 100000, "category": "Bills", "merchant": "Alice", "occurredOn": "2026-07-15" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let atx_id = serde_json::from_slice::<Value>(&atx_res.into_body().collect().await.unwrap().to_bytes()).unwrap()["id"].as_i64().unwrap();

    // Create Bob's payday item.
    let bp_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/paydays")
                .header("authorization", format!("Bearer {bob}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "title": "Bob P", "cadence": "MID_MONTH", "scheduledDate": "2026-07-15", "payDate": "2026-07-15" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bp_id = serde_json::from_slice::<Value>(&bp_res.into_body().collect().await.unwrap().to_bytes()).unwrap()["id"].as_i64().unwrap();
    let bi_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/paydays/{bp_id}/items"))
                .header("authorization", format!("Bearer {bob}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "name": "Bob Bill", "fullAmount": "1000" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let bi_id = serde_json::from_slice::<Value>(&bi_res.into_body().collect().await.unwrap().to_bytes()).unwrap()["id"].as_i64().unwrap();

    // Bob cannot link Alice's expense to Bob's item (404).
    let r1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/items/{bi_id}/link-transaction"))
                .header("authorization", format!("Bearer {bob}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "transactionId": atx_id, "excludeFromBudget": false }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r1.status(), StatusCode::NOT_FOUND);

    // Bob cannot link into Alice's route item (404).
    let r2 = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/items/{ai_id}/link-transaction"))
                .header("authorization", format!("Bearer {bob}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "transactionId": atx_id, "excludeFromBudget": false }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r2.status(), StatusCode::NOT_FOUND);
}
