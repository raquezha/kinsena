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
	json!({"kind":kind,"amount":amount,"category":"Food","merchant":"Cafe","paymentMethod":"","note":"","occurredOn":date})
}
#[tokio::test]
async fn budgets_entries_and_refunds_are_isolated_and_recalculated() {
	let dir = TempDir::new().unwrap();
	let password = dir.path().join("password");
	std::fs::write(&password, "correct-horse-battery-staple").unwrap();
	let cfg = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("data.db"),
		password_file: password,
		static_dir: None,
	};
	let app = build_app(init_state(&cfg).unwrap(), None);
	assert_eq!(
		call(&app, "GET", "/api/v1/spending/entries", None, None)
			.await
			.0,
		StatusCode::UNAUTHORIZED
	);
	let (_, login) = call(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	let owner = login["token"].as_str().unwrap();
	// Entries work without a payday or budget.
	let (status, first) = call(
		&app,
		"POST",
		"/api/v1/spending/entries",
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
	assert_eq!(
		call(
			&app,
			"POST",
			"/api/v1/spending/entries",
			Some(owner),
			Some(entry("REFUND", 5000, "2026-07-18"))
		)
		.await
		.0,
		StatusCode::CREATED
	);
	let (_, budgets) = call(&app, "GET", "/api/v1/spending/budgets", Some(owner), None).await;
	assert_eq!(budgets[0]["netSpent"], 13000);
	assert_eq!(
		call(
			&app,
			"PUT",
			&format!("/api/v1/spending/entries/{id}"),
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
			"/api/v1/spending/entries",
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
			"/api/v1/spending/entries",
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
			Some(owner),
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
	let (_, other_entries) = call(&app, "GET", "/api/v1/spending/entries", Some(other), None).await;
	assert_eq!(other_entries.as_array().unwrap().len(), 0);
	assert_eq!(
		call(
			&app,
			"DELETE",
			&format!("/api/v1/spending/entries/{id}"),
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
			Some(owner),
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
	let (_, demo_entries) = call(&app, "GET", "/api/v1/spending/entries", Some(demo), None).await;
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
		call(&app, "GET", "/api/v1/spending/entries", Some(owner), None)
			.await
			.1
			.as_array()
			.unwrap()
			.len(),
		2
	);
	assert_eq!(
		call(
			&app,
			"DELETE",
			&format!("/api/v1/spending/entries/{id}"),
			Some(owner),
			None
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);
}
