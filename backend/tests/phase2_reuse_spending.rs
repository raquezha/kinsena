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
                "INSERT INTO spending_budgets (name, amount, start_date, end_date, created_at)
                 VALUES ('Everyday', 500000, '2026-07-01', '2026-07-31', 1)",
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
            auto_budget: false,
            category: "Bills".into(),
            merchant: "Meralco".into(),
            note: "".into(),
            payment_method: Some(Some("Bank transfer".into())),
            source: None,
            client_tx_id: None,
            occurred_on: "2026-07-16".into(),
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
            auto_budget: false,
            category: "Bills".into(),
            merchant: "Water Co".into(),
            note: "".into(),
            payment_method: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-07-16".into(),
        },
    )
    .unwrap();
    let linked_excl = transactions::link_transaction_to_item(
        &db,
        item_excl.id,
        &LinkTransactionInput {
            transaction_id: tx_excl.id,
            exclude_from_budget: true,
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
            auto_budget: false,
            category: "Bills".into(),
            merchant: "Refund".into(),
            note: "".into(),
            payment_method: None,
            source: None,
            client_tx_id: None,
            occurred_on: "2026-07-17".into(),
        },
    )
    .unwrap();
    let bad = transactions::link_transaction_to_item(
        &db,
        item_keep.id,
        &LinkTransactionInput {
            transaction_id: refund.id,
            exclude_from_budget: false,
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
            auto_budget: false,
            category: "Bills".into(),
            merchant: "Electricity".into(),
            note: "Corrected reading".into(),
            payment_method: Some(Some("Card".into())),
            source: None,
            client_tx_id: None,
            occurred_on: "2026-09-30".into(),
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
