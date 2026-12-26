use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use kinsena_server::config::Config;
use kinsena_server::{build_app, init_state};
use tempfile::TempDir;
use tower::ServiceExt;

async fn json_req(
	app: &axum::Router,
	method: &str,
	uri: &str,
	token: Option<&str>,
	body: Option<&str>,
) -> (StatusCode, serde_json::Value) {
	let mut builder = Request::builder().method(method).uri(uri);
	if let Some(t) = token {
		builder = builder.header(AUTHORIZATION, format!("Bearer {t}"));
	}
	if body.is_some() {
		builder = builder.header(CONTENT_TYPE, "application/json");
	}
	let req = builder
		.body(match body {
			Some(b) => Body::from(b.to_string()),
			None => Body::empty(),
		})
		.unwrap();

	let res = app.clone().oneshot(req).await.unwrap();
	let status = res.status();
	let bytes = res.into_body().collect().await.unwrap().to_bytes();
	let val = if bytes.is_empty() {
		serde_json::Value::Null
	} else {
		serde_json::from_slice(&bytes).unwrap()
	};
	(status, val)
}

#[tokio::test]
async fn end_to_end_payday_routing_workflow() {
	let dir = TempDir::new().unwrap();
	let pw = dir.path().join("password.txt");
	std::fs::write(&pw, "correct-horse-battery-staple").unwrap();
	let cfg = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("kinsena.db"),
		password_file: Some(pw),
		static_dir: None,
	};
	let app = build_app(init_state(&cfg).unwrap(), None);

	// 1. Login as admin, create a private user, and sign in as that user for financial routes.
	let (s, admin_login) = json_req(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(r#"{"passphrase":"correct-horse-battery-staple"}"#),
	)
	.await;
	assert_eq!(s, StatusCode::OK);
	let admin_token = admin_login["token"].as_str().unwrap().to_string();
	let (s, _) = json_req(
		&app,
		"POST",
		"/api/v1/users",
		Some(&admin_token),
		Some(r#"{"username":"alice","password":"alice-very-long-passphrase","role":"user"}"#),
	)
	.await;
	assert_eq!(s, StatusCode::CREATED);
	let (s, login) = json_req(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(r#"{"username":"alice","passphrase":"alice-very-long-passphrase"}"#),
	)
	.await;
	assert_eq!(s, StatusCode::OK);
	let token = login["token"].as_str().unwrap().to_string();

	// 2. Create destination + recurring default
	let (s, dest) = json_req(
		&app,
		"POST",
		"/api/v1/destinations",
		Some(&token),
		Some(r#"{"name":"BPI Savings","kind":"ACCOUNT"}"#),
	)
	.await;
	assert_eq!(s, StatusCode::CREATED);
	let dest_id = dest["id"].as_i64().unwrap();

	let (s, _tmpl) = json_req(
		&app,
		"POST",
		"/api/v1/defaults",
		Some(&token),
		Some(&format!(
			r#"{{"name":"Internet","defaultAmount":"1,500.00","fundFrom":"EVERY","destinationId":{dest_id}}}"#
		)),
	)
	.await;
	assert_eq!(s, StatusCode::CREATED);

	// 3. Create payday, sync defaults, add income
	let (s, payday) = json_req(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(&token),
		Some(r#"{"title":"Dec 15 Payday","cadence":"MID_MONTH","scheduledDate":"2026-12-15"}"#),
	)
	.await;
	assert_eq!(s, StatusCode::CREATED);
	let payday_id = payday["id"].as_i64().unwrap();

	let (s, detail) = json_req(
		&app,
		"POST",
		&format!("/api/v1/paydays/{payday_id}/sync-defaults"),
		Some(&token),
		None,
	)
	.await;
	assert_eq!(s, StatusCode::OK);
	assert_eq!(detail["items"].as_array().unwrap().len(), 1);
	// EVERY template splits 1,500.00 -> 750.00 (75000 cents)
	assert_eq!(detail["items"][0]["fullAmount"], 75_000);
	let item_id = detail["items"][0]["id"].as_i64().unwrap();

	let (s, detail) = json_req(
		&app,
		"POST",
		&format!("/api/v1/paydays/{payday_id}/incomes"),
		Some(&token),
		Some(r#"{"amount":"25,000.00","source":"SALARY"}"#),
	)
	.await;
	assert_eq!(s, StatusCode::CREATED);
	assert_eq!(detail["summary"]["moneyIn"], 2_500_000);

	// 4. Decide FULL + toggle done + finish
	let (s, item) = json_req(
		&app,
		"POST",
		&format!("/api/v1/items/{item_id}/decide"),
		Some(&token),
		Some(r#"{"decision":"FULL"}"#),
	)
	.await;
	assert_eq!(s, StatusCode::OK);
	assert_eq!(item["chosenAmount"], 75_000);
	let (_, before_route) = json_req(
		&app,
		"GET",
		&format!("/api/v1/paydays/{payday_id}"),
		Some(&token),
		None,
	)
	.await;
	assert_eq!(before_route["summary"]["routed"], 0);

	let (s, item) = json_req(
		&app,
		"POST",
		&format!("/api/v1/items/{item_id}/toggle-done"),
		Some(&token),
		None,
	)
	.await;
	assert_eq!(s, StatusCode::OK);
	assert_eq!(item["isDone"], true);

	let (s, finished) = json_req(
		&app,
		"POST",
		&format!("/api/v1/paydays/{payday_id}/finish"),
		Some(&token),
		None,
	)
	.await;
	assert_eq!(s, StatusCode::OK);
	assert_eq!(finished["isClosed"], true);

	// 5. Activity log recorded decide, toggle done, finish
	let (s, events) = json_req(&app, "GET", "/api/v1/activity", Some(&token), None).await;
	assert_eq!(s, StatusCode::OK);
	assert_eq!(events.as_array().unwrap().len(), 3);
}
