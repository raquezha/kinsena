use axum::{
	body::Body,
	http::{Request, StatusCode, header::AUTHORIZATION},
};
use http_body_util::BodyExt;
use kinsena_server::{build_app, config::Config, init_state};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

async fn request(
	app: &axum::Router,
	method: &str,
	uri: &str,
	token: Option<&str>,
	json: Option<Value>,
) -> (StatusCode, Value) {
	let mut builder = Request::builder().method(method).uri(uri);
	if let Some(token) = token {
		builder = builder.header(AUTHORIZATION, format!("Bearer {token}"));
	}
	if json.is_some() {
		builder = builder.header("content-type", "application/json");
	}
	let response = app
		.clone()
		.oneshot(
			builder
				.body(Body::from(json.map(|v| v.to_string()).unwrap_or_default()))
				.unwrap(),
		)
		.await
		.unwrap();
	let status = response.status();
	let body = response.into_body().collect().await.unwrap().to_bytes();
	(
		status,
		if body.is_empty() {
			Value::Null
		} else {
			serde_json::from_slice(&body).unwrap()
		},
	)
}
#[tokio::test]
async fn owner_users_and_demo_sessions_are_isolated() {
	let dir = TempDir::new().unwrap();
	let password_file = dir.path().join("password");
	std::fs::write(&password_file, "correct-horse-battery-staple").unwrap();
	let config = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("kinsena.db"),
		password_file,
		static_dir: None,
	};
	let app = build_app(init_state(&config).unwrap(), None);
	let (status, value) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	assert_eq!(status, StatusCode::OK);
	let owner = value["token"].as_str().unwrap();
	let (status, owner_payday) = request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(owner),
		Some(json!({"title":"PRIVATE","cadence":"OTHER","scheduledDate":"2026-12-15"})),
	)
	.await;
	assert_eq!(status, StatusCode::CREATED);
	let owner_id = owner_payday["id"].as_i64().unwrap();
	for (name, role) in [("person", "user"), ("demo", "demo")] {
		let (status, _) = request(
			&app,
			"POST",
			"/api/v1/users",
			Some(owner),
			Some(json!({"username":name,"password":"a securely long password","role":role})),
		)
		.await;
		assert_eq!(status, StatusCode::CREATED);
	}
	let (_, user) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"person","passphrase":"a securely long password"})),
	)
	.await;
	let user = user["token"].as_str().unwrap();
	assert_eq!(
		request(&app, "GET", "/api/v1/users", Some(user), None)
			.await
			.0,
		StatusCode::FORBIDDEN
	);
	assert_eq!(
		request(
			&app,
			"GET",
			&format!("/api/v1/paydays/{owner_id}"),
			Some(user),
			None
		)
		.await
		.0,
		StatusCode::NOT_FOUND
	);
	let (status, _) = request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(user),
		Some(json!({"title":"USER","cadence":"OTHER","scheduledDate":"2026-12-15"})),
	)
	.await;
	assert_eq!(status, StatusCode::CREATED);
	let restarted = build_app(init_state(&config).unwrap(), None);
	let (_, persisted) = request(&restarted, "GET", "/api/v1/paydays", Some(user), None).await;
	assert!(persisted.to_string().contains("USER"));
	let (_, owner_list) = request(&app, "GET", "/api/v1/paydays", Some(owner), None).await;
	assert!(!owner_list.to_string().contains("USER"));
	let response = app
		.clone()
		.oneshot(
			Request::builder()
				.uri("/api/v1/sync/events")
				.header(AUTHORIZATION, format!("Bearer {user}"))
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	let mut stream = response.into_body();
	request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(owner),
		Some(json!({"title":"OWNER CHANGE","cadence":"OTHER","scheduledDate":"2026-12-17"})),
	)
	.await;
	assert!(
		tokio::time::timeout(std::time::Duration::from_millis(250), stream.frame())
			.await
			.is_err()
	);
	request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(user),
		Some(json!({"title":"USER CHANGE","cadence":"OTHER","scheduledDate":"2026-12-18"})),
	)
	.await;
	let frame = tokio::time::timeout(std::time::Duration::from_secs(2), stream.frame())
		.await
		.unwrap()
		.unwrap()
		.unwrap()
		.into_data()
		.unwrap();
	assert!(
		std::str::from_utf8(&frame)
			.unwrap()
			.contains("event: changed")
	);
	let (_, first) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"demo","passphrase":"a securely long password"})),
	)
	.await;
	let first = first["token"].as_str().unwrap();
	assert_eq!(
		request(&app, "GET", "/api/v1/users", Some(first), None)
			.await
			.0,
		StatusCode::FORBIDDEN
	);
	let (_, second) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"demo","passphrase":"a securely long password"})),
	)
	.await;
	let second = second["token"].as_str().unwrap();
	let (_, second_initial) = request(&app, "GET", "/api/v1/paydays", Some(second), None).await;
	assert!(second_initial.to_string().contains("Sample payday"));
	let sample_id = second_initial
		.as_array()
		.unwrap()
		.iter()
		.find(|p| p["title"] == "Sample payday")
		.unwrap()["id"]
		.as_i64()
		.unwrap();
	let (_, sample) = request(
		&app,
		"GET",
		&format!("/api/v1/paydays/{sample_id}"),
		Some(second),
		None,
	)
	.await;
	assert_eq!(sample["summary"]["moneyIn"], 5_000_000);
	request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(first),
		Some(json!({"title":"DEMO CHANGE","cadence":"OTHER","scheduledDate":"2026-12-15"})),
	)
	.await;
	let (_, second_after) = request(&app, "GET", "/api/v1/paydays", Some(second), None).await;
	assert!(!second_after.to_string().contains("DEMO CHANGE"));
	assert_eq!(
		request(&app, "POST", "/api/v1/auth/demo/reset", Some(first), None)
			.await
			.0,
		StatusCode::NO_CONTENT
	);
	let (_, reset) = request(&app, "GET", "/api/v1/paydays", Some(first), None).await;
	assert!(!reset.to_string().contains("DEMO CHANGE"));
	let (_, users) = request(&app, "GET", "/api/v1/users", Some(owner), None).await;
	let id = users
		.as_array()
		.unwrap()
		.iter()
		.find(|u| u["username"] == "person")
		.unwrap()["id"]
		.as_i64()
		.unwrap();
	assert_eq!(
		request(
			&app,
			"PUT",
			&format!("/api/v1/users/{id}/password"),
			Some(owner),
			Some(json!({"password":"another long secure password"}))
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);
	assert_eq!(
		request(&app, "GET", "/api/v1/paydays", Some(user), None)
			.await
			.0,
		StatusCode::UNAUTHORIZED
	);
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"person","passphrase":"a securely long password"}))
		)
		.await
		.0,
		StatusCode::UNAUTHORIZED
	);
	let (status, reauth) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"person","passphrase":"another long secure password"})),
	)
	.await;
	assert_eq!(status, StatusCode::OK);
	let user = reauth["token"].as_str().unwrap();
	assert_eq!(
		request(
			&app,
			"DELETE",
			&format!("/api/v1/users/{id}"),
			Some(owner),
			None
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);
	assert_eq!(
		request(&app, "GET", "/api/v1/paydays", Some(user), None)
			.await
			.0,
		StatusCode::UNAUTHORIZED
	);
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/users",
			None,
			Some(json!({"username":"x","password":"a securely long password","role":"user"}))
		)
		.await
		.0,
		StatusCode::UNAUTHORIZED
	);
}

#[tokio::test]
async fn missing_user_database_is_never_recreated_as_empty() {
	let dir = TempDir::new().unwrap();
	let password_file = dir.path().join("password");
	std::fs::write(&password_file, "correct-horse-battery-staple").unwrap();
	let config = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("kinsena.db"),
		password_file,
		static_dir: None,
	};
	let app = build_app(init_state(&config).unwrap(), None);
	let (_, owner) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	let owner = owner["token"].as_str().unwrap();
	let (_, account) = request(
		&app,
		"POST",
		"/api/v1/users",
		Some(owner),
		Some(json!({"username":"missing","password":"a securely long password","role":"user"})),
	)
	.await;
	let id = account["id"].as_i64().unwrap();
	let (_, login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"missing","passphrase":"a securely long password"})),
	)
	.await;
	let token = login["token"].as_str().unwrap();
	assert_eq!(
		request(&app, "GET", "/api/v1/paydays", Some(token), None)
			.await
			.0,
		StatusCode::OK
	);
	drop(app);
	let path = config
		.db_path
		.with_extension("workspaces")
		.join(format!("{id}.db"));
	std::fs::remove_file(&path).unwrap();
	let restarted = build_app(init_state(&config).unwrap(), None);
	assert_eq!(
		request(&restarted, "GET", "/api/v1/paydays", Some(token), None)
			.await
			.0,
		StatusCode::INTERNAL_SERVER_ERROR
	);
	assert!(!path.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn simultaneous_demo_logins_do_not_evict_each_other() {
	let dir = TempDir::new().unwrap();
	let password_file = dir.path().join("password");
	std::fs::write(&password_file, "correct-horse-battery-staple").unwrap();
	let config = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("kinsena.db"),
		password_file,
		static_dir: None,
	};
	let app = build_app(init_state(&config).unwrap(), None);
	let (_, owner) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	request(
		&app,
		"POST",
		"/api/v1/users",
		owner["token"].as_str(),
		Some(json!({"username":"demo","password":"a securely long password","role":"demo"})),
	)
	.await;
	let a = app.clone();
	let b = app.clone();
	let login = || json!({"username":"demo","passphrase":"a securely long password"});
	let (left, right) = tokio::join!(
		tokio::spawn(async move {
			request(&a, "POST", "/api/v1/auth/login", None, Some(login())).await
		}),
		tokio::spawn(async move {
			request(&b, "POST", "/api/v1/auth/login", None, Some(login())).await
		})
	);
	for result in [left.unwrap(), right.unwrap()] {
		assert_eq!(result.0, StatusCode::OK);
		let token = result.1["token"].as_str().unwrap();
		assert_eq!(
			request(&app, "GET", "/api/v1/paydays", Some(token), None)
				.await
				.0,
			StatusCode::OK
		);
	}
}
