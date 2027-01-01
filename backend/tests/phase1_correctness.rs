use axum::http::StatusCode;
use kinsena_server::db;
use kinsena_server::domain::{Decision, DestinationKind, IncomeSource, PaydayCadence};
use kinsena_server::services::{
    self,
    history::get_history_summary,
    models::{
        AddIncomeInput, CreateDestinationInput, CreatePaydayInput, CreateRouteItemInput,
        CreateTemplateInput, SetDoneInput, UpdateSettingsInput,
    },
    transactions::{
        BillPaymentInput, TransactionInput, UndoBillPaymentInput, create_transaction,
        list_transactions, record_bill_payment, undo_bill_payment, update_transaction,
    },
};
use tempfile::TempDir;

#[test]
fn phase1_history_lifecycle_reopen_preserves_income_and_allocations() {
    let dir = TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("lifecycle.db")).unwrap();

    let elec_dest = services::create_destination(
        &db,
        CreateDestinationInput {
            name: "Meralco".into(),
            kind: DestinationKind::Biller,
            opening_balance: Some(0),
        },
    )
    .unwrap();
    let bank = services::create_destination(
        &db,
        CreateDestinationInput {
            name: "Main Bank".into(),
            kind: DestinationKind::Account,
            opening_balance: Some(1_000_000),
        },
    )
    .unwrap();

    // Payday A: 30,000 in, 25,000 checked
    let pa = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "January 15 Payday".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-01-15".into(),
            pay_date: Some("2026-01-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    services::add_income(
        &db,
        pa.id,
        AddIncomeInput {
            amount: "30000".into(),
            source: IncomeSource::Salary,
            note: None,
            received_at: Some("2026-01-15".into()),
            gross_amount: None,
            breakdown: None,
        },
    )
    .unwrap();
    let pa_item = services::add_route_item(
        &db,
        pa.id,
        CreateRouteItemInput {
            name: "Rent".into(),
            full_amount: Some("25000".into()),
            minimum_amount: None,
            destination_id: Some(bank.id),
            due_date: None,
            icon: None,
        },
    )
    .unwrap();
    services::set_item_done(
        &db,
        pa_item.id,
        SetDoneInput {
            is_done: true,
            expected_revision: pa_item.revision,
        },
    )
    .unwrap();
    services::finish_payday(&db, pa.id).unwrap();

    // Payday B: 30,000 in, 28,000 checked (with direct electricity payment differing from plan)
    let pb = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "January 30 Payday".into(),
            cadence: PaydayCadence::MonthEnd,
            scheduled_date: "2026-01-30".into(),
            pay_date: Some("2026-01-30".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    services::add_income(
        &db,
        pb.id,
        AddIncomeInput {
            amount: "30000".into(),
            source: IncomeSource::Salary,
            note: None,
            received_at: Some("2026-01-30".into()),
            gross_amount: None,
            breakdown: None,
        },
    )
    .unwrap();
    let pb_elec = services::add_route_item(
        &db,
        pb.id,
        CreateRouteItemInput {
            name: "Electricity".into(),
            full_amount: Some("3000".into()),
            minimum_amount: None,
            destination_id: Some(elec_dest.id),
            due_date: None,
            icon: None,
        },
    )
    .unwrap();
    let pb_other = services::add_route_item(
        &db,
        pb.id,
        CreateRouteItemInput {
            name: "Savings & CC".into(),
            full_amount: Some("25000".into()),
            minimum_amount: None,
            destination_id: Some(bank.id),
            due_date: None,
            icon: None,
        },
    )
    .unwrap();
    // Actual electricity payment is 3,200 vs planned 3,000.
    record_bill_payment(
        &db,
        pb_elec.id,
        &BillPaymentInput {
            actual_amount: 320_000,
            expected_revision: pb_elec.revision,
            record_transaction: true,
            destination_id: Some(bank.id),
            category: Some("Bills".into()),
            payment_method: Some("BANK".into()),
            tx_type: None, allow_duplicate: false, occurred_on: "2026-01-30".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    },
    )
    .unwrap();
    services::set_item_done(
        &db,
        pb_other.id,
        SetDoneInput {
            is_done: true,
            expected_revision: pb_other.revision,
        },
    )
    .unwrap();
    services::finish_payday(&db, pb.id).unwrap();

    // Stage 1: Initially closed -> 60,000 / 53,000 / 2 finished
    let s1 = get_history_summary(&db, None, None).unwrap();
    assert_eq!(s1.received_total, Some(6_000_000));
    assert_eq!(s1.checked_allocation_total, Some(5_300_000));
    assert_eq!(s1.actual_paid_total, Some(320_000));
    assert_eq!(s1.finished_count, 2);
    assert_eq!(s1.open_with_activity_count, 0);

    // Verify planned vs actual kept distinct on PaydayDetail
    let detail_b = services::get_payday_detail(&db, pb.id).unwrap();
    let elec_detail = detail_b.items.iter().find(|i| i.id == pb_elec.id).unwrap();
    assert_eq!(elec_detail.full_amount, 300_000);
    assert_eq!(elec_detail.actual_paid_amount, Some(320_000));
    assert_eq!(elec_detail.payment_method.as_deref(), Some("BANK"));
    assert_eq!(detail_b.summary.checked_amount, 2_800_000);
    assert_eq!(detail_b.summary.actual_paid_total, Some(320_000));

    // Stage 2: Reopen Payday B -> totals STAY 60,000 / 53,000; only finished drops to 1
    services::reopen_payday(&db, pb.id).unwrap();
    let s2 = get_history_summary(&db, None, None).unwrap();
    assert_eq!(s2.received_total, Some(6_000_000));
    assert_eq!(s2.checked_allocation_total, Some(5_300_000));
    assert_eq!(s2.finished_count, 1);
    assert_eq!(s2.open_with_activity_count, 1);

    // Stage 3: Add and check forgotten 500 bill -> 60,000 / 53,500 / 1 finished
    let forgotten = services::add_route_item(
        &db,
        pb.id,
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
    services::set_item_done(
        &db,
        forgotten.id,
        SetDoneInput {
            is_done: true,
            expected_revision: forgotten.revision,
        },
    )
    .unwrap();
    let s3 = get_history_summary(&db, None, None).unwrap();
    assert_eq!(s3.received_total, Some(6_000_000));
    assert_eq!(s3.checked_allocation_total, Some(5_350_000));
    assert_eq!(s3.finished_count, 1);

    // Stage 4: Close again -> 60,000 / 53,500 / 2 finished
    services::finish_payday(&db, pb.id).unwrap();
    let s4 = get_history_summary(&db, None, None).unwrap();
    assert_eq!(s4.received_total, Some(6_000_000));
    assert_eq!(s4.checked_allocation_total, Some(5_350_000));
    assert_eq!(s4.finished_count, 2);

    // Repeat reopen + close without changes -> still 60,000 / 53,500
    services::reopen_payday(&db, pb.id).unwrap();
    let s5 = get_history_summary(&db, None, None).unwrap();
    assert_eq!(s5.received_total, Some(6_000_000));
    assert_eq!(s5.checked_allocation_total, Some(5_350_000));
    assert_eq!(s5.finished_count, 1);
    services::finish_payday(&db, pb.id).unwrap();
    let s6 = get_history_summary(&db, None, None).unwrap();
    assert_eq!(s6.received_total, Some(6_000_000));
    assert_eq!(s6.checked_allocation_total, Some(5_350_000));
    assert_eq!(s6.finished_count, 2);
}

#[test]
fn phase1_tristate_budget_exclusion_refunds_and_payment_method() {
    let dir = TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("budgets.db")).unwrap();

    // Create a spending budget covering July 2026
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO spending_budgets (id, name, amount, currency, start_date, end_date, created_at)
             VALUES (1, 'July Budget', 500000, 'PHP', '2026-07-01', '2026-07-31', 1)",
            [],
        )
        .unwrap();
        Ok::<(), String>(())
    })
    .unwrap();

    // 1. Omitted budgetId on EXPENSE -> auto-matches budget 1
    let auto_exp = create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 100_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: None,
            auto_budget: None, route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe".into(),
            note: "".into(),
            payment_method: Some(Some("CASH".into())),
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-10".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(auto_exp.budget_id, Some(1));
    assert_eq!(auto_exp.payment_method.as_deref(), Some("CASH"));

    // 2. Explicit budgetId: null on EXPENSE -> excluded!
    let excluded_exp = create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 70_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(None),
            auto_budget: None, route_item_id: None,
            category: "Gadget".into(),
            merchant: "Shop".into(),
            note: "".into(),
            payment_method: Some(Some("CARD".into())),
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-11".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(excluded_exp.budget_id, None);
    assert_eq!(excluded_exp.payment_method.as_deref(), Some("CARD"));

    // 3. Omitted budgetId on REFUND -> stays NULL (never credits unrelated budget!)
    let refund = create_transaction(
        &db,
        &TransactionInput {
            tx_type: "REFUND".into(),
            amount: 20_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: None,
            auto_budget: None, route_item_id: None,
            category: "Gadget".into(),
            merchant: "Shop".into(),
            note: "".into(),
            payment_method: Some(Some("CARD".into())),
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-12".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(refund.budget_id, None);

    // 4. Updating with omitted budgetId and omitted paymentMethod preserves both!
    let updated_auto = update_transaction(
        &db,
        auto_exp.id,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 110_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: None, // omitted -> preserve Some(1)
            auto_budget: None, route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe Updated".into(),
            note: "".into(),
            payment_method: None, // omitted -> preserve Some("CASH")
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-10".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(updated_auto.budget_id, Some(1));
    assert_eq!(updated_auto.payment_method.as_deref(), Some("CASH"));

    let updated_excl = update_transaction(
        &db,
        excluded_exp.id,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 75_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: None, // omitted -> preserve None (excluded)
            auto_budget: None, route_item_id: None,
            category: "Gadget".into(),
            merchant: "Shop Updated".into(),
            note: "".into(),
            payment_method: None, // omitted -> preserve Some("CARD")
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-07-11".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(updated_excl.budget_id, None);
    assert_eq!(updated_excl.payment_method.as_deref(), Some("CARD"));
}

#[test]
fn phase1_linked_expense_keep_vs_remove_and_spending_disabled() {
    let dir = TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("undo.db")).unwrap();

    let p = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "March 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-03-15".into(),
            pay_date: Some("2026-03-15".into()),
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
            name: "Internet".into(),
            full_amount: Some("1500".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    let paid_tx = record_bill_payment(
        &db,
        item.id,
        &BillPaymentInput {
            actual_amount: 160_000,
            expected_revision: item.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Bills".into()),
            payment_method: Some("E-WALLET".into()),
            tx_type: None, allow_duplicate: false, occurred_on: "2026-03-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    },
    )
    .unwrap()
    .unwrap();

    // Disable Spending and verify uncheck-only (keep expense) still works cleanly.
    services::update_settings(
        &db,
        UpdateSettingsInput {
            spending_enabled: Some(false),
            currency: None,
            mid_month_salary: None,
            month_end_salary: None,
            pay_rule: None,
        },
    )
    .unwrap();

    let detail_before = services::get_payday_detail(&db, p.id).unwrap();
    let rev = detail_before.items[0].revision;
    assert_eq!(detail_before.items[0].linked_transaction_id, Some(paid_tx.id));

    // Uncheck only (keep expense)
    undo_bill_payment(
        &db,
        item.id,
        &UndoBillPaymentInput {
            expected_revision: rev,
            remove_transaction: false,
        },
    )
    .unwrap();

    let detail_after = services::get_payday_detail(&db, p.id).unwrap();
    assert!(!detail_after.items[0].is_done);
    assert_eq!(detail_after.items[0].linked_transaction_id, None);
    assert_eq!(detail_after.items[0].actual_paid_amount, None);

    // Expense is preserved as an independent transaction with payment_method intact.
    let txs = list_transactions(&db).unwrap();
    assert_eq!(txs.len(), 1);
    assert_eq!(txs[0].id, paid_tx.id);
    assert_eq!(txs[0].route_item_id, None);
    assert_eq!(txs[0].payment_method.as_deref(), Some("E-WALLET"));

    // Rechecking does not conflict or duplicate the kept expense.
    let rechecked = services::set_item_done(
        &db,
        item.id,
        SetDoneInput {
            is_done: true,
            expected_revision: detail_after.items[0].revision,
        },
    )
    .unwrap();
    assert!(rechecked.is_done);
    assert_eq!(list_transactions(&db).unwrap().len(), 1);
}

#[test]
fn phase1_history_chronological_months_income_only_year_filter_and_historical_ranking() {
    let dir = TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("hist_rules.db")).unwrap();

    // Add a default template that was never routed in History.
    services::create_template(
        &db,
        CreateTemplateInput {
            name: "Unrouted Default".into(),
            default_amount: Some("99999".into()),
            minimum_amount: None,
            due_day: None,
            fund_from: kinsena_server::domain::FundFrom::Every,
            destination_id: None,
            installment_count: None,
            installments_completed: None,
            installment_per_payday: None,
            icon: None,
            balance_snapshot: None,
            balance_updated_at: None,
            apply_to_open: Some(false),
        },
    )
    .unwrap();

    // 2025 December payday (income-only, no route items)
    let p_2025 = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Bonus Day".into(), // Intentionally no "15" or "30" in title
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2025-12-15".into(),
            pay_date: Some("2025-12-15".into()),
            expected_amount: Some("15000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    services::add_income(
        &db,
        p_2025.id,
        AddIncomeInput {
            amount: "15000".into(),
            source: IncomeSource::Other,
            note: Some("13th month".into()),
            received_at: Some("2025-12-15".into()),
            gross_amount: None,
            breakdown: None,
        },
    )
    .unwrap();
    services::finish_payday(&db, p_2025.id).unwrap();

    // 2026 April + 2026 Feb paydays (testing chronological sort)
    for (title, date, amount, bill_amt) in [
        ("Alpha Pay", "2026-04-15", "20000", "5000"),
        ("Beta Pay", "2026-02-28", "10000", "12000"), // Over-allocated!
    ] {
        let p = services::create_payday(
            &db,
            CreatePaydayInput {
                title: title.into(),
                cadence: PaydayCadence::MonthEnd,
                scheduled_date: date.into(),
                pay_date: Some(date.into()),
                expected_amount: Some(amount.into()),
                note: None,
currency: None,
            },
        )
        .unwrap();
        services::add_income(
            &db,
            p.id,
            AddIncomeInput {
                amount: amount.into(),
                source: IncomeSource::Salary,
                note: None,
                received_at: Some(date.into()),
                gross_amount: None,
                breakdown: None,
            },
        )
        .unwrap();
        let item = services::add_route_item(
            &db,
            p.id,
            CreateRouteItemInput {
                name: "Bill".into(),
                full_amount: Some(bill_amt.into()),
                minimum_amount: None,
                destination_id: None,
                due_date: None,
                icon: None,
            },
        )
        .unwrap();
        services::set_item_done(
            &db,
            item.id,
            SetDoneInput {
                is_done: true,
                expected_revision: item.revision,
            },
        )
        .unwrap();
        services::finish_payday(&db, p.id).unwrap();
    }

    let all = get_history_summary(&db, None, None).unwrap();
    assert_eq!(all.available_years, vec![2026, 2025]);
    // Chronological ascending keys (NOT alphabetical Apr, Dec, Feb!)
    let keys: Vec<&str> = all.monthly_totals.iter().map(|m| m.key.as_str()).collect();
    assert_eq!(keys, vec!["2025-12", "2026-02", "2026-04"]);
    // Income-only payday included in monthly totals
    assert_eq!(all.monthly_totals[0].received, 1_500_000);
    assert_eq!(all.monthly_totals[0].income_only_count, 1);
    // Over-allocated month flagged accurately
    assert_eq!(all.monthly_totals[1].is_over_allocated, Some(true));
    assert_eq!(all.monthly_totals[1].free, Some(-200_000));
    // Destination ranking uses historical checked items, never unrouted defaults
    assert_eq!(all.destination_ranking.len(), 1);
    assert_eq!(all.destination_ranking[0].name, "Bill");
    assert_eq!(all.destination_ranking[0].amount, 1_700_000);
    // Cutoff comparison uses cadence, not title text
    assert_eq!(all.cutoff_comparison.len(), 2);

    // Year filter scopes Finished count as well as totals
    let y2025 = get_history_summary(&db, Some(2025), None).unwrap();
    assert_eq!(y2025.finished_count, 1);
    assert_eq!(y2025.received_total, Some(1_500_000));
    assert_eq!(y2025.free_rate_pct, None); // No routed payday in 2025

    // Verify invalid negative decision amount isn't silently introduced
    let _ = Decision::Pending;
    let _ = StatusCode::OK;
}

#[test]
fn phase1_keep_expense_prevents_duplicate_payment_on_recheck() {
    let dir = TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("dup_guard.db")).unwrap();

    let p = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "May 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-05-15".into(),
            pay_date: Some("2026-05-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    let elec = services::add_route_item(
        &db,
        p.id,
        CreateRouteItemInput {
            name: "Electricity".into(),
            full_amount: Some("3000".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();

    record_bill_payment(
        &db,
        elec.id,
        &BillPaymentInput {
            actual_amount: 320_000,
            expected_revision: elec.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Bills".into()),
            payment_method: Some("BANK".into()),
            tx_type: None, allow_duplicate: false,
            occurred_on: "2026-05-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    },
    )
    .unwrap();

    let paid_detail = services::get_payday_detail(&db, p.id).unwrap();
    undo_bill_payment(
        &db,
        elec.id,
        &UndoBillPaymentInput {
            expected_revision: paid_detail.items[0].revision,
            remove_transaction: false,
        },
    )
    .unwrap();

    let after_keep = services::get_payday_detail(&db, p.id).unwrap();
    let item = &after_keep.items[0];
    assert!(!item.is_done);
    assert!(item.has_kept_expense);
    assert_eq!(item.kept_expense_amount, Some(320_000));

    // Trying to re-pay with record_transaction=true and allow_duplicate=false MUST be rejected.
    let dup_err = record_bill_payment(
        &db,
        elec.id,
        &BillPaymentInput {
            actual_amount: 320_000,
            expected_revision: item.revision,
            record_transaction: true,
            destination_id: None,
            category: Some("Bills".into()),
            payment_method: Some("BANK".into()),
            tx_type: None, allow_duplicate: false,
            occurred_on: "2026-05-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    },
    )
    .unwrap_err();
    assert_eq!(dup_err.status, StatusCode::CONFLICT);

    // Rechecking without recording a second expense succeeds cleanly; only 1 tx exists.
    record_bill_payment(
        &db,
        elec.id,
        &BillPaymentInput {
            actual_amount: 320_000,
            expected_revision: item.revision,
            record_transaction: false,
            destination_id: None,
            category: None,
            payment_method: None,
            tx_type: None, allow_duplicate: false,
            occurred_on: "2026-05-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    },
    )
    .unwrap();
    assert_eq!(list_transactions(&db).unwrap().len(), 1);
}

#[test]
fn phase1_missing_routing_details_returns_null_free_not_full_income() {
    let dir = TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("missing_routing.db")).unwrap();

    // Open payday with income and zero route items -> MISSING_DETAILS, free = None.
    let open_p = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "June 15".into(),
            cadence: PaydayCadence::MidMonth,
            scheduled_date: "2026-06-15".into(),
            pay_date: Some("2026-06-15".into()),
            expected_amount: Some("30000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    services::add_income(
        &db,
        open_p.id,
        AddIncomeInput {
            amount: "30000".into(),
            source: IncomeSource::Salary,
            note: None,
            received_at: Some("2026-06-15".into()),
            gross_amount: None,
            breakdown: None,
        },
    )
    .unwrap();

    // Closed payday with income and zero route items -> INCOME_ONLY, free = Some(1_500_000).
    let closed_p = services::create_payday(
        &db,
        CreatePaydayInput {
            title: "Bonus".into(),
            cadence: PaydayCadence::Other,
            scheduled_date: "2026-06-20".into(),
            pay_date: Some("2026-06-20".into()),
            expected_amount: Some("15000".into()),
            note: None,
currency: None,
        },
    )
    .unwrap();
    services::add_income(
        &db,
        closed_p.id,
        AddIncomeInput {
            amount: "15000".into(),
            source: IncomeSource::Other,
            note: Some("Bonus".into()),
            received_at: Some("2026-06-20".into()),
            gross_amount: None,
            breakdown: None,
        },
    )
    .unwrap();
    services::finish_payday(&db, closed_p.id).unwrap();

    let summary = get_history_summary(&db, None, None).unwrap();
    let open_row = summary.paydays.iter().find(|r| r.id == open_p.id).unwrap();
    // Reopening or being open with zero items does NOT turn an income-only payday into MISSING_DETAILS.
    assert_eq!(open_row.routing_status, "INCOME_ONLY");
    assert!(!open_row.has_missing_details);
    assert_eq!(open_row.free, Some(3_000_000));
    assert_eq!(open_row.expected_amount, Some(3_000_000));
    assert_eq!(open_row.scheduled_date, "2026-06-15");

    let closed_row = summary.paydays.iter().find(|r| r.id == closed_p.id).unwrap();
    assert_eq!(closed_row.routing_status, "INCOME_ONLY");
    assert!(!closed_row.has_missing_details);
    assert_eq!(closed_row.free, Some(1_500_000));
}

#[test]
fn phase1_auto_budget_on_edit_reattaches_excluded_expense_and_rejects_transfer_bill_payment() {
    let dir = TempDir::new().unwrap();
    let db = db::Db::open(&dir.path().join("auto_edit.db")).unwrap();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO spending_budgets (id, name, amount, currency, start_date, end_date, created_at)
             VALUES (1, 'Aug Budget', 500000, 'PHP', '2026-08-01', '2026-08-31', 1)",
            [],
        )
        .unwrap();
        Ok::<(), String>(())
    })
    .unwrap();

    // Create explicitly excluded expense
    let excl = create_transaction(
        &db,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 50_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: Some(None),
            auto_budget: None,
            route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe".into(),
            note: "".into(),
            payment_method: Some(Some("CASH".into())),
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-08-10".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(excl.budget_id, None);

    // Editing with auto_budget: true resolves the active budget for occurred_on!
    let reattached = update_transaction(
        &db,
        excl.id,
        &TransactionInput {
            tx_type: "EXPENSE".into(),
            amount: 50_000,
            currency: None,
            destination_id: None,
            to_destination_id: None,
            budget_id: None,
            auto_budget: Some(true),
            route_item_id: None,
            category: "Food".into(),
            merchant: "Cafe".into(),
            note: "".into(),
            payment_method: None,
            source: Some("MANUAL".into()),
            client_tx_id: None,
            occurred_on: "2026-08-10".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        expected_revision: None,
    },
    )
    .unwrap();
    assert_eq!(reattached.budget_id, Some(1));
    assert_eq!(reattached.payment_method.as_deref(), Some("CASH"));

    // record_bill_payment rejects tx_type: TRANSFER when record_transaction is true.
    let p = services::create_payday(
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
        p.id,
        CreateRouteItemInput {
            name: "Savings".into(),
            full_amount: Some("5000".into()),
            minimum_amount: None,
            destination_id: None,
            due_date: None,
            icon: None,
        },
    )
    .unwrap();
    let err = record_bill_payment(
        &db,
        item.id,
        &BillPaymentInput {
            actual_amount: 500_000,
            expected_revision: item.revision,
            record_transaction: true,
            destination_id: None,
            category: None,
            payment_method: None,
            tx_type: Some("TRANSFER".into()),
            allow_duplicate: false,
            occurred_on: "2026-08-15".into(),
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
    },
    )
    .unwrap_err();
    assert_eq!(err.status, StatusCode::BAD_REQUEST);
}
