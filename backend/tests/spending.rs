use axum::{
	body::Body,
	http::{Request, StatusCode, header::AUTHORIZATION},
};
use http_body_util::BodyExt;
use kinsena_server::{build_app, config::Config, init_state};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

async fn call(
	app: &axum::Router,
	method: &str,
	path: &str,
	token: Option<&str>,
	body: Option<Value>,
) -> (StatusCode, Value) {
	let mut builder = Request::builder().method(method).uri(path);
	if let Some(token) = token {
		builder = builder.header(AUTHORIZATION, format!("Bearer {token}"));
	}
	if body.is_some() {
		builder = builder.header("content-type", "application/json");
	}
	let res = app
		.clone()
		.oneshot(
			builder
				.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
				.unwrap(),
		)
		.await
		.unwrap();
	let status = res.status();
	let bytes = res.into_body().collect().await.unwrap().to_bytes();
	(
		status,
		if bytes.is_empty() {
			Value::Null
		} else {
			serde_json::from_slice(&bytes).unwrap()
		},
	)
}
fn entry(kind: &str, amount: i64, date: &str) -> Value {
	json!({"type":kind,"amount":amount,"category":"Food","merchant":"Cafe","note":"","occurredOn":date})
}
fn setup() -> (TempDir, axum::Router) {
	let dir = TempDir::new().unwrap();
	let password = dir.path().join("password");
	std::fs::write(&password, "correct-horse-battery-staple").unwrap();
	let cfg = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("data.db"),
		password_file: Some(password),
		static_dir: None,
	};
	(dir, build_app(init_state(&cfg).unwrap(), None))
}

#[tokio::test]
async fn budgets_entries_and_refunds_are_isolated_and_recalculated() {
	let (_dir, app) = setup();
	assert_eq!(
		call(&app, "GET", "/api/v1/transactions", None, None)
			.await
			.0,
		StatusCode::UNAUTHORIZED
	);
	let (_, admin_login) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	let admin = admin_login["token"].as_str().unwrap();
	call(
		&app,
		"POST",
		"/api/v1/users",
		Some(admin),
		Some(json!({"username":"tester","password":"tester-very-long-passphrase","role":"user"})),
	)
	.await;
	let (_, login) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"tester","passphrase":"tester-very-long-passphrase"})),
	)
	.await;
	let owner = login["token"].as_str().unwrap();
	// Entries work without a payday or budget.
	let (status, first) = call(
		&app,
		"POST",
		"/api/v1/transactions",
		Some(owner),
		Some(entry("EXPENSE", 18000, "2026-07-16")),
	)
	.await;
	assert_eq!(status, StatusCode::CREATED);
	let id = first["id"].as_i64().unwrap();
	let budget =
		json!({"name":"July 15","amount":1200000,"startDate":"2026-07-15","endDate":"2026-07-30"});
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/spending/budgets",
			Some(owner),
			Some(budget.clone())
		)
		.await
		.0,
		StatusCode::CREATED
	);
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/spending/budgets",
			Some(owner),
			Some(budget)
		)
		.await
		.0,
		StatusCode::BAD_REQUEST
	);
	// Unspecified refund (omitted budgetId) must NOT silently credit an unrelated spending budget.
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/transactions",
			Some(owner),
			Some(entry("REFUND", 5000, "2026-07-18"))
		)
		.await
		.0,
		StatusCode::CREATED
	);
	let (_, budgets) = call(&app, "GET", "/api/v1/spending/budgets", Some(owner), None).await;
	assert_eq!(budgets[0]["netSpent"], 0);
	let budget_id = budgets[0]["id"].as_i64().unwrap();
	let mut linked_refund = entry("REFUND", 5000, "2026-07-18");
	linked_refund["budgetId"] = json!(budget_id);
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/transactions",
			Some(owner),
			Some(linked_refund)
		)
		.await
		.0,
		StatusCode::CREATED
	);
	let (_, budgets) = call(&app, "GET", "/api/v1/spending/budgets", Some(owner), None).await;
	assert_eq!(budgets[0]["netSpent"], -5000);
	assert_eq!(
		call(
			&app,
			"PUT",
			&format!("/api/v1/transactions/{id}"),
			Some(owner),
			Some(entry("EXPENSE", 22000, "2026-08-01"))
		)
		.await
		.0,
		StatusCode::OK
	);
	let (_, budgets) = call(&app, "GET", "/api/v1/spending/budgets", Some(owner), None).await;
	assert_eq!(budgets[0]["netSpent"], -5000);
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/transactions",
			Some(owner),
			Some(entry("EXPENSE", 0, "2026-07-16"))
		)
		.await
		.0,
		StatusCode::BAD_REQUEST
	);
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/transactions",
			Some(owner),
			Some(entry("EXPENSE", 100, "2026-02-30"))
		)
		.await
		.0,
		StatusCode::BAD_REQUEST
	);
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/users",
			Some(admin),
			Some(json!({"username":"other","password":"a securely long password","role":"user"}))
		)
		.await
		.0,
		StatusCode::CREATED
	);
	let (_, other) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"other","passphrase":"a securely long password"})),
	)
	.await;
	let other = other["token"].as_str().unwrap();
	let (_, other_entries) = call(&app, "GET", "/api/v1/transactions", Some(other), None).await;
	assert_eq!(other_entries.as_array().unwrap().len(), 0);
	assert_eq!(
		call(
			&app,
			"DELETE",
			&format!("/api/v1/transactions/{id}"),
			Some(other),
			None
		)
		.await
		.0,
		StatusCode::NOT_FOUND
	);
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/users",
			Some(admin),
			Some(json!({"username":"demo","password":"a securely long password","role":"demo"}))
		)
		.await
		.0,
		StatusCode::CREATED
	);
	let (_, demo) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"demo","passphrase":"a securely long password"})),
	)
	.await;
	let demo = demo["token"].as_str().unwrap();
	let (_, demo_budgets) = call(&app, "GET", "/api/v1/spending/budgets", Some(demo), None).await;
	assert_eq!(demo_budgets[0]["amount"], 1_200_000);
	assert_eq!(demo_budgets[0]["netSpent"], 175_000);
	let (_, demo_entries) = call(&app, "GET", "/api/v1/transactions", Some(demo), None).await;
	assert_eq!(demo_entries.as_array().unwrap().len(), 3);
	let budget_id = budgets[0]["id"].as_i64().unwrap();
	assert_eq!(
		call(
			&app,
			"DELETE",
			&format!("/api/v1/spending/budgets/{budget_id}"),
			Some(owner),
			None
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);
	assert_eq!(
		call(&app, "GET", "/api/v1/transactions", Some(owner), None)
			.await
			.1
			.as_array()
			.unwrap()
			.len(),
		3
	);
	assert_eq!(
		call(
			&app,
			"DELETE",
			&format!("/api/v1/transactions/{id}"),
			Some(owner),
			None
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);
}

#[tokio::test]
async fn a_payday_seeds_one_independent_budget_without_booking_a_payment() {
	let (_dir, app) = setup();
	let (_, admin_login) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	let admin = admin_login["token"].as_str().unwrap();
	call(
		&app,
		"POST",
		"/api/v1/users",
		Some(admin),
		Some(json!({"username":"tester","password":"tester-very-long-passphrase","role":"user"})),
	)
	.await;
	let (_, login) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"tester","passphrase":"tester-very-long-passphrase"})),
	)
	.await;
	let auth = login["token"].as_str();
	let (_, payday) = call(
		&app,
		"POST",
		"/api/v1/paydays",
		auth,
		Some(json!({"title":"July","scheduledDate":"2026-07-15","cadence":"MID_MONTH"})),
	)
	.await;
	let path = format!("/api/v1/paydays/{}", payday["id"]);
	let (_, item) = call(
		&app,
		"POST",
		&format!("{path}/items"),
		auth,
		Some(json!({"name":"Rent","fullAmount":"12000"})),
	)
	.await;
	let budgets = "/api/v1/spending/budgets";
	let entries = "/api/v1/transactions";
	let mut budget = json!({"paydayId":payday["id"],"name":"Daily","amount":1200000,
		"startDate":"2026-07-15","endDate":"2026-07-30"});
	let create = |body| call(&app, "POST", budgets, auth, Some(body));
	assert_eq!(create(budget.clone()).await.0, StatusCode::BAD_REQUEST);
	call(
		&app,
		"POST",
		&format!("{path}/incomes"),
		auth,
		Some(json!({"source":"SALARY","amount":"25000"})),
	)
	.await;
	let mut too_much = budget.clone();
	too_much["amount"] = json!(1300001);
	assert_eq!(create(too_much).await.0, StatusCode::BAD_REQUEST);
	let (status, saved) = create(budget.clone()).await;
	assert_eq!(status, StatusCode::CREATED);
	let (_, detail) = call(&app, "GET", &path, auth, None).await;
	assert_eq!(detail["spendingBudgetId"], saved["id"]);

	let settings = "/api/v1/settings";
	let (_, off) = call(&app, "PATCH", settings, auth, Some(json!({"spendingEnabled":false}))).await;
	assert_eq!(off["spendingEnabled"], false);
	call(&app, "PATCH", settings, auth, Some(json!({"currency":"PHP"}))).await;
	for path in [budgets, entries] {
		assert_eq!(call(&app, "GET", path, auth, None).await.0, StatusCode::FORBIDDEN);
	}
	assert_eq!(create(budget.clone()).await.0, StatusCode::FORBIDDEN);
	assert_eq!(call(&app, "DELETE", &format!("{budgets}/{}", saved["id"]), auth, None).await.0, StatusCode::FORBIDDEN);
	let (status, hidden) = call(&app, "GET", &path, auth, None).await;
	assert_eq!(status, StatusCode::OK);
	assert!(hidden["spendingBudgetId"].is_null());
	call(&app, "PATCH", settings, auth, Some(json!({"spendingEnabled":true}))).await;
	let (_, restored) = call(&app, "GET", &path, auth, None).await;
	assert_eq!(restored["spendingBudgetId"], saved["id"]);
	assert_eq!(detail["summary"]["moneyIn"], 2500000);
	budget["startDate"] = json!("2026-08-01");
	budget["endDate"] = json!("2026-08-15");
	assert_eq!(create(budget).await.0, StatusCode::BAD_REQUEST);

	let done = format!("/api/v1/items/{}/done", item["id"]);
	for (revision, paid) in [(0, true), (0, true), (1, false), (2, true)] {
		assert_eq!(
			call(
				&app,
				"PUT",
				&done,
				auth,
				Some(json!({"isDone":paid,"expectedRevision":revision}))
			)
			.await
			.0,
			StatusCode::OK
		);
	}
	assert_eq!(call(&app, "GET", entries, auth, None).await.1, json!([]));
	assert_eq!(
		call(&app, "POST", &format!("{path}/finish"), auth, None)
			.await
			.0,
		StatusCode::OK
	);
	call(
		&app,
		"POST",
		entries,
		auth,
		Some(entry("EXPENSE", 18000, "2026-07-19")),
	)
	.await;
	let (_, list) = call(&app, "GET", budgets, auth, None).await;
	assert_eq!(list[0]["paydayTitle"], "July");
	assert_eq!(list[0]["amount"], 1200000);
	assert_eq!(list[0]["netSpent"], 18000);
}

#[tokio::test]
async fn recap_computes_categories_planned_vs_actual_and_carryover() {
	let (_dir, app) = setup();
	let (_, admin_login) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	let admin = admin_login["token"].as_str().unwrap();
	call(
		&app,
		"POST",
		"/api/v1/users",
		Some(admin),
		Some(json!({"username":"tester","password":"tester-very-long-passphrase","role":"user"})),
	)
	.await;
	let (_, login) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"tester","passphrase":"tester-very-long-passphrase"})),
	)
	.await;
	let owner = login["token"].as_str().unwrap();

	let (_, payday) = call(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(owner),
		Some(json!({"title":"July 15","cadence":"MID_MONTH","scheduledDate":"2026-07-15"})),
	)
	.await;
	let pid = payday["id"].as_i64().unwrap();
	call(
		&app,
		"POST",
		&format!("/api/v1/paydays/{pid}/incomes"),
		Some(owner),
		Some(json!({"source":"SALARY","amount":"50000"})),
	)
	.await;
	let (_, item) = call(
		&app,
		"POST",
		&format!("/api/v1/paydays/{pid}/items"),
		Some(owner),
		Some(json!({"name":"Meralco","fullAmount":"2500"})),
	)
	.await;
	let item_id = item["id"].as_i64().unwrap();
	let rev = item["revision"].as_i64().unwrap();

	let (st, b1) = call(
		&app,
		"POST",
		"/api/v1/spending/budgets",
		Some(owner),
		Some(json!({
			"paydayId": pid,
			"name": "July 15-30",
			"amount": 100000,
			"startDate": "2026-07-15",
			"endDate": "2026-07-30"
		})),
	)
	.await;
	assert_eq!(st, StatusCode::CREATED);
	let b1_id = b1["id"].as_i64().unwrap();

	call(
		&app,
		"POST",
		"/api/v1/transactions",
		Some(owner),
		Some(json!({"type":"EXPENSE","amount":40000,"budgetId":b1_id,"category":"Food","merchant":"Lunch","occurredOn":"2026-07-16"})),
	)
	.await;
	call(
		&app,
		"POST",
		"/api/v1/transactions",
		Some(owner),
		Some(json!({"type":"REFUND","amount":10000,"budgetId":b1_id,"category":"Food","merchant":"Lunch","occurredOn":"2026-07-17"})),
	)
	.await;

	// Pay reserved bill Meralco for 2,450 (50 less than planned). Must not affect discretionary budget.
	let (pay_st, _) = call(
		&app,
		"POST",
		&format!("/api/v1/items/{item_id}/pay"),
		Some(owner),
		Some(json!({
			"actualAmount": 245000,
			"expectedRevision": rev,
			"recordTransaction": true,
			"occurredOn": "2026-07-19"
		})),
	)
	.await;
	assert_eq!(pay_st, StatusCode::OK);
	let (_, detail) = call(
		&app, "GET", &format!("/api/v1/paydays/{pid}"), Some(owner), None,
	).await;
	assert_eq!(detail["items"][0]["decision"], "FULL");
	assert_eq!(detail["items"][0]["chosenAmount"], 250000);
	assert_eq!(detail["summary"]["effectivePlanned"], 250000);
	assert_eq!(detail["summary"]["checkedAmount"], 250000);
	assert_eq!(detail["summary"]["openAmount"], 0);

	let (st, recap) = call(
		&app,
		"GET",
		&format!("/api/v1/spending/budgets/{b1_id}/recap"),
		Some(owner),
		None,
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	assert_eq!(recap["netSpent"], 30000);
	assert_eq!(recap["remaining"], 70000);
	assert_eq!(recap["isOverspent"], false);
	assert_eq!(recap["topCategories"][0]["category"], "Food");
	assert_eq!(recap["topCategories"][0]["amount"], 30000);
	assert_eq!(recap["paydayVariance"]["plannedTotal"], 250000);
	assert_eq!(recap["paydayVariance"]["actualTotal"], 245000);
	assert_eq!(recap["paydayVariance"]["variance"], -5000);

	// Carry over remaining 700 into the next budget.
	let (_, b2) = call(
		&app,
		"POST",
		"/api/v1/spending/budgets",
		Some(owner),
		Some(json!({
			"name": "Aug 1-15",
			"amount": 50000,
			"startDate": "2026-08-01",
			"endDate": "2026-08-15"
		})),
	)
	.await;
	let b2_id = b2["id"].as_i64().unwrap();

	let (bad_self, _) = call(
		&app,
		"POST",
		&format!("/api/v1/spending/budgets/{b1_id}/carryover"),
		Some(owner),
		Some(json!({"targetBudgetId": b1_id})),
	)
	.await;
	assert_eq!(bad_self, StatusCode::BAD_REQUEST);

	let (co_st, co) = call(
		&app,
		"POST",
		&format!("/api/v1/spending/budgets/{b1_id}/carryover"),
		Some(owner),
		Some(json!({"targetBudgetId": b2_id})),
	)
	.await;
	assert_eq!(co_st, StatusCode::OK);
	assert_eq!(co["carriedAmount"], 70000);

	let (_, list) = call(&app, "GET", "/api/v1/spending/budgets", Some(owner), None).await;
	let updated_b2 = list
		.as_array()
		.unwrap()
		.iter()
		.find(|b| b["id"] == b2_id)
		.unwrap();
	assert_eq!(updated_b2["amount"], 120000);
}
