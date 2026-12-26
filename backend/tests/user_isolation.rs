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
		password_file: Some(password_file),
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
	let (status, _) = request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(owner),
		Some(json!({"title":"ADMIN BLOCKED","cadence":"OTHER","scheduledDate":"2026-12-15"})),
	)
	.await;
	assert_eq!(status, StatusCode::FORBIDDEN);
	for (name, role) in [("person", "user"), ("other", "user"), ("demo", "demo")] {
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
	let (_, other_login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"other","passphrase":"a securely long password"})),
	)
	.await;
	let other = other_login["token"].as_str().unwrap();
	let (status, other_payday) = request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(other),
		Some(json!({"title":"PRIVATE","cadence":"OTHER","scheduledDate":"2026-12-15"})),
	)
	.await;
	assert_eq!(status, StatusCode::CREATED);
	let other_id = other_payday["id"].as_i64().unwrap();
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
			&format!("/api/v1/paydays/{other_id}"),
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
	let (_, other_list) = request(&app, "GET", "/api/v1/paydays", Some(other), None).await;
	assert!(!other_list.to_string().contains("USER"));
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
		Some(other),
		Some(json!({"title":"OTHER CHANGE","cadence":"OTHER","scheduledDate":"2026-12-17"})),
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
	assert!(second_initial.as_array().unwrap().len() >= 60, "demo should seed 3 years of semi-monthly paydays");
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
		password_file: Some(password_file),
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
		password_file: Some(password_file),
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

#[tokio::test]
async fn demo_session_resets_after_logout_and_new_login() {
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
	let app = build_app(init_state(&cfg).unwrap(), None);
	let (_, login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	let owner = login["token"].as_str().unwrap();
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/users",
			Some(owner),
			Some(json!({"username":"demo","password":"a securely long password","role":"demo"})),
		)
		.await
		.0,
		StatusCode::CREATED
	);
	let demo_login = || json!({"username":"demo","passphrase":"a securely long password"});

	// First demo session creates a custom payday.
	let (st, s1) = request(&app, "POST", "/api/v1/auth/login", None, Some(demo_login())).await;
	assert_eq!(st, StatusCode::OK);
	let t1 = s1["token"].as_str().unwrap().to_string();
	let (created_st, _) = request(
		&app,
		"POST",
		"/api/v1/paydays",
		Some(&t1),
		Some(json!({"title":"Temp Demo Payday","cadence":"OTHER","scheduledDate":"2026-12-20"})),
	)
	.await;
	assert_eq!(created_st, StatusCode::CREATED);

	// Logout destroys the first demo session and its in-memory DB.
	assert_eq!(
		request(&app, "POST", "/api/v1/auth/logout", Some(&t1), None)
			.await
			.0,
		StatusCode::NO_CONTENT
	);
	assert_eq!(
		request(&app, "GET", "/api/v1/paydays", Some(&t1), None)
			.await
			.0,
		StatusCode::UNAUTHORIZED
	);

	// A new demo login starts completely fresh with zero leftover paydays.
	let (_, s2) = request(&app, "POST", "/api/v1/auth/login", None, Some(demo_login())).await;
	let t2 = s2["token"].as_str().unwrap();
	let (_, list) = request(&app, "GET", "/api/v1/paydays", Some(t2), None).await;
	let titles: Vec<&str> = list
		.as_array()
		.unwrap()
		.iter()
		.filter_map(|p| p["title"].as_str())
		.collect();
	assert!(!titles.contains(&"Temp Demo Payday"), "demo mutations must never persist across sessions");
}

#[tokio::test]
async fn owner_can_rename_profile_keep_data_and_admin_controls_server_settings() {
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
	let app = build_app(init_state(&cfg).unwrap(), None);

	// Sign in as initial default admin username and create data.
	let (_, login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"admin","passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	let admin = login["token"].as_str().unwrap().to_string();
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/paydays",
			Some(&admin),
			Some(json!({"title":"Blocked For Admin","cadence":"OTHER","scheduledDate":"2026-12-15"})),
		)
		.await
		.0,
		StatusCode::FORBIDDEN
	);

	// Rename admin -> alex while keeping displayName.
	let (st, prof) = request(
		&app,
		"PATCH",
		"/api/v1/profile",
		Some(&admin),
		Some(json!({"username":"alex","displayName":"Alex"})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	assert_eq!(prof["username"], "alex");
	assert_eq!(prof["displayName"], "Alex");
	assert_eq!(prof["role"], "admin");

	// Old username "owner" no longer logs in as admin.
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"owner","passphrase":"correct-horse-battery-staple"})),
		)
		.await
		.0,
		StatusCode::UNAUTHORIZED
	);

	// New username "alex" logs in and still cannot access financial data.
	let (st, relogin) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"alex","passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	let alex = relogin["token"].as_str().unwrap();
	assert_eq!(
		request(&app, "GET", "/api/v1/paydays", Some(alex), None).await.0,
		StatusCode::FORBIDDEN
	);

	// Create a regular user (even named "owner" now that admin renamed!) and a demo user.
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/users",
			Some(alex),
			Some(json!({"username":"owner","password":"a securely long password","role":"user"})),
		)
		.await
		.0,
		StatusCode::CREATED
	);
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/users",
			Some(alex),
			Some(json!({"username":"demo","password":"a securely long password","role":"demo"})),
		)
		.await
		.0,
		StatusCode::CREATED
	);

	let (_, reg_login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"owner","passphrase":"a securely long password"})),
	)
	.await;
	let reg_tok = reg_login["token"].as_str().unwrap();
	assert_eq!(
		request(&app, "GET", "/api/v1/admin/settings", Some(reg_tok), None)
			.await
			.0,
		StatusCode::FORBIDDEN
	);

	// Admin disables demo access; subsequent demo logins are blocked.
	let (st, srv) = request(
		&app,
		"PATCH",
		"/api/v1/admin/settings",
		Some(alex),
		Some(json!({"serverName":"Home Kinsena","demoEnabled":false})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	assert_eq!(srv["serverName"], "Home Kinsena");
	assert_eq!(srv["demoEnabled"], false);

	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"demo","passphrase":"a securely long password"})),
		)
		.await
		.0,
		StatusCode::FORBIDDEN
	);
}

#[tokio::test]
async fn configured_admin_login_and_password_change_flow() {
	let dir = TempDir::new().unwrap();
	let mut cfg = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("default_admin.db"),
		password_file: None,
		static_dir: None,
	};
	// Default admin/admin boots cleanly with usingDefaultPassword = true and can change password.
	let default_app = build_app(init_state(&cfg).unwrap(), None);
	let (st, def_login) = request(
		&default_app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"admin","passphrase":"admin"})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	let def_tok = def_login["token"].as_str().unwrap();
	let (_, def_prof) = request(&default_app, "GET", "/api/v1/profile", Some(def_tok), None).await;
	assert_eq!(def_prof["usingDefaultPassword"], true);
	assert_eq!(
		request(
			&default_app,
			"PUT",
			"/api/v1/profile/password",
			Some(def_tok),
			Some(json!({"currentPassword":"admin","newPassword":"changed-from-default-pw"})),
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);
	assert_eq!(
		request(
			&default_app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"admin","passphrase":"admin"})),
		)
		.await
		.0,
		StatusCode::UNAUTHORIZED
	);
	assert_eq!(
		request(
			&default_app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"admin","passphrase":"changed-from-default-pw"})),
		)
		.await
		.0,
		StatusCode::OK
	);

	// Fresh DB with KINSENA_PASSWORD_FILE overrides default credentials.
	cfg.db_path = dir.path().join("configured_admin.db");
	let file = dir.path().join("password");
	std::fs::write(&file, "configured-owner-password").unwrap();
	cfg.password_file = Some(file);
	let app = build_app(init_state(&cfg).unwrap(), None);

	// Configured owner can start two sessions.
	let (st, login_a) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"admin","passphrase":"configured-owner-password"})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	let tok_a = login_a["token"].as_str().unwrap().to_string();

	let (st, login_b) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"admin","passphrase":"configured-owner-password"})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	let tok_b = login_b["token"].as_str().unwrap().to_string();

	// Profile reports usingDefaultPassword = false before change.
	let (st, prof) = request(&app, "GET", "/api/v1/profile", Some(&tok_a), None).await;
	assert_eq!(st, StatusCode::OK);
	assert_eq!(prof["username"], "admin");
	assert_eq!(prof["usingDefaultPassword"], false);

	// Wrong current password rejected.
	assert_eq!(
		request(
			&app,
			"PUT",
			"/api/v1/profile/password",
			Some(&tok_a),
			Some(json!({"currentPassword":"wrong","newPassword":"new-strong-password"})),
		)
		.await
		.0,
		StatusCode::UNAUTHORIZED
	);

	// Too-short new password rejected.
	assert_eq!(
		request(
			&app,
			"PUT",
			"/api/v1/profile/password",
			Some(&tok_a),
			Some(json!({"currentPassword":"configured-owner-password","newPassword":"short"})),
		)
		.await
		.0,
		StatusCode::BAD_REQUEST
	);

	// Change password succeeds, keeps current session, revokes other session.
	assert_eq!(
		request(
			&app,
			"PUT",
			"/api/v1/profile/password",
			Some(&tok_a),
			Some(json!({"currentPassword":"configured-owner-password","newPassword":"new-strong-password"})),
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);

	let (st, prof_after) = request(&app, "GET", "/api/v1/profile", Some(&tok_a), None).await;
	assert_eq!(st, StatusCode::OK);
	assert_eq!(prof_after["usingDefaultPassword"], false);

	assert_eq!(
		request(&app, "GET", "/api/v1/profile", Some(&tok_b), None)
			.await
			.0,
		StatusCode::UNAUTHORIZED,
		"other admin session must be revoked on password change"
	);

	cfg.password_file = None;
	let app = build_app(init_state(&cfg).unwrap(), None);
	// Saved credentials survive restart without the bootstrap file.
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"admin","passphrase":"configured-owner-password"})),
		)
		.await
		.0,
		StatusCode::UNAUTHORIZED
	);

	// New password works cleanly.
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"admin","passphrase":"new-strong-password"})),
		)
		.await
		.0,
		StatusCode::OK
	);

	// Admin info, manual backup, and maintenance mode work as expected.
	let (st, info) = request(&app, "GET", "/api/v1/admin/info", Some(&tok_a), None).await;
	assert_eq!(st, StatusCode::OK);
	assert_eq!(info["schemaVersion"], 16);

	let (st, bk) = request(&app, "POST", "/api/v1/admin/backups", Some(&tok_a), None).await;
	assert_eq!(st, StatusCode::CREATED);
	assert!(bk["filename"].as_str().unwrap().contains("manual-"));

	let (st, list) = request(&app, "GET", "/api/v1/admin/backups", Some(&tok_a), None).await;
	assert_eq!(st, StatusCode::OK);
	assert!(!list.as_array().unwrap().is_empty());

	// Create a regular user and verify maintenance mode blocks their writes and revoke-all signs them out.
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/users",
			Some(&tok_a),
			Some(json!({"username":"maria","password":"a securely long password","role":"user"})),
		)
		.await
		.0,
		StatusCode::CREATED
	);
	let (_, maria_login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"maria","passphrase":"a securely long password"})),
	)
	.await;
	let maria_tok = maria_login["token"].as_str().unwrap();

	let (st, srv) = request(
		&app,
		"PATCH",
		"/api/v1/admin/settings",
		Some(&tok_a),
		Some(json!({"maintenanceMode":true,"sessionTtlDays":14,"maxFailedLogins":5,"maxDemoSessions":10})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	assert_eq!(srv["maintenanceMode"], true);
	assert_eq!(srv["sessionTtlDays"], 14);
	assert_eq!(srv["maxFailedLogins"], 5);
	assert_eq!(srv["maxDemoSessions"], 10);

	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/paydays",
			Some(maria_tok),
			Some(json!({"title":"Blocked","cadence":"OTHER","scheduledDate":"2026-12-15"})),
		)
		.await
		.0,
		StatusCode::SERVICE_UNAVAILABLE
	);

	let (st, rev) = request(&app, "POST", "/api/v1/admin/sessions/revoke-all", Some(&tok_a), None).await;
	assert_eq!(st, StatusCode::OK);
	assert!(rev["revoked"].as_u64().unwrap() >= 1);

	assert_eq!(
		request(&app, "GET", "/api/v1/paydays", Some(maria_tok), None).await.0,
		StatusCode::UNAUTHORIZED
	);
	assert_eq!(
		request(&app, "GET", "/api/v1/admin/info", Some(&tok_a), None).await.0,
		StatusCode::OK,
		"admin session stays active after revoke-all"
	);
}

#[tokio::test]
async fn admin_cannot_access_financial_data_and_can_ban_users() {
	let dir = TempDir::new().unwrap();
	let password_file = dir.path().join("password");
	std::fs::write(&password_file, "correct-horse-battery-staple").unwrap();
	let cfg = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("ban_test.db"),
		password_file: Some(password_file),
		static_dir: None,
	};
	let app = build_app(init_state(&cfg).unwrap(), None);

	let (st, login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"admin","passphrase":"correct-horse-battery-staple"})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	let admin = login["token"].as_str().unwrap();

	for path in [
		"/api/v1/paydays",
		"/api/v1/transactions",
		"/api/v1/spending/budgets",
		"/api/v1/destinations",
		"/api/v1/defaults",
	] {
		let (status, _) = request(&app, "GET", path, Some(admin), None).await;
		assert_eq!(status, StatusCode::FORBIDDEN, "admin must be blocked from {path}");
	}

	let (st, created) = request(
		&app,
		"POST",
		"/api/v1/users",
		Some(admin),
		Some(json!({"username":"jordan","password":"a securely long password","role":"user"})),
	)
	.await;
	assert_eq!(st, StatusCode::CREATED);
	let jordan_id = created["id"].as_i64().unwrap();

	let (st, jordan_login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"jordan","passphrase":"a securely long password"})),
	)
	.await;
	assert_eq!(st, StatusCode::OK);
	let jordan_tok = jordan_login["token"].as_str().unwrap();

	let (st, _) = request(
		&app,
		"PATCH",
		&format!("/api/v1/users/{jordan_id}"),
		Some(admin),
		Some(json!({"banned":true,"banReason":"Chargeback abuse"})),
	)
	.await;
	assert_eq!(st, StatusCode::NO_CONTENT);

	assert_eq!(
		request(&app, "GET", "/api/v1/paydays", Some(jordan_tok), None)
			.await
			.0,
		StatusCode::UNAUTHORIZED,
		"banning must immediately revoke active sessions"
	);
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"jordan","passphrase":"a securely long password"})),
		)
		.await
		.0,
		StatusCode::FORBIDDEN,
		"banned user must be rejected at login with 403"
	);

	let (_, users) = request(&app, "GET", "/api/v1/users", Some(admin), None).await;
	let row = users
		.as_array()
		.unwrap()
		.iter()
		.find(|u| u["username"] == "jordan")
		.unwrap();
	assert_eq!(row["banned"], true);
	assert_eq!(row["banReason"], "Chargeback abuse");

	let (st, _) = request(
		&app,
		"PATCH",
		&format!("/api/v1/users/{jordan_id}"),
		Some(admin),
		Some(json!({"banned":false})),
	)
	.await;
	assert_eq!(st, StatusCode::NO_CONTENT);

	let (_, users_after) = request(&app, "GET", "/api/v1/users", Some(admin), None).await;
	let row_after = users_after
		.as_array()
		.unwrap()
		.iter()
		.find(|u| u["username"] == "jordan")
		.unwrap();
	assert_eq!(row_after["banned"], false);
	assert_eq!(row_after["banReason"], "");

	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"jordan","passphrase":"a securely long password"})),
		)
		.await
		.0,
		StatusCode::OK
	);
}

#[tokio::test]
async fn regular_user_can_change_password_with_8_char_minimum() {
	let dir = TempDir::new().unwrap();
	let cfg = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path: dir.path().join("user_pw.db"),
		password_file: None,
		static_dir: None,
	};
	let app = build_app(init_state(&cfg).unwrap(), None);

	let (_, admin_login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"admin","passphrase":"admin"})),
	)
	.await;
	let admin = admin_login["token"].as_str().unwrap();

	for (name, role) in [("mika", "user"), ("demo", "demo")] {
		assert_eq!(
			request(
				&app,
				"POST",
				"/api/v1/users",
				Some(admin),
				Some(json!({"username":name,"password":"initial-strong-password","role":role})),
			)
			.await
			.0,
			StatusCode::CREATED
		);
	}

	let (_, mika_a) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"mika","passphrase":"initial-strong-password"})),
	)
	.await;
	let tok_a = mika_a["token"].as_str().unwrap();
	let (_, mika_b) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"mika","passphrase":"initial-strong-password"})),
	)
	.await;
	let tok_b = mika_b["token"].as_str().unwrap();

	assert_eq!(
		request(
			&app,
			"PUT",
			"/api/v1/profile/password",
			Some(tok_a),
			Some(json!({"currentPassword":"wrong","newPassword":"newpass8"})),
		)
		.await
		.0,
		StatusCode::UNAUTHORIZED
	);
	assert_eq!(
		request(
			&app,
			"PUT",
			"/api/v1/profile/password",
			Some(tok_a),
			Some(json!({"currentPassword":"initial-strong-password","newPassword":"short"})),
		)
		.await
		.0,
		StatusCode::BAD_REQUEST
	);
	assert_eq!(
		request(
			&app,
			"PUT",
			"/api/v1/profile/password",
			Some(tok_a),
			Some(json!({"currentPassword":"initial-strong-password","newPassword":"newpass8"})),
		)
		.await
		.0,
		StatusCode::NO_CONTENT
	);
	assert_eq!(
		request(&app, "GET", "/api/v1/profile", Some(tok_b), None)
			.await
			.0,
		StatusCode::UNAUTHORIZED,
		"other user session must be revoked on password change"
	);
	assert_eq!(
		request(
			&app,
			"POST",
			"/api/v1/auth/login",
			None,
			Some(json!({"username":"mika","passphrase":"newpass8"})),
		)
		.await
		.0,
		StatusCode::OK
	);

	let (_, demo_login) = request(
		&app,
		"POST",
		"/api/v1/auth/login",
		None,
		Some(json!({"username":"demo","passphrase":"initial-strong-password"})),
	)
	.await;
	let demo_tok = demo_login["token"].as_str().unwrap();
	assert_eq!(
		request(
			&app,
			"PUT",
			"/api/v1/profile/password",
			Some(demo_tok),
			Some(json!({"currentPassword":"initial-strong-password","newPassword":"newpass8"})),
		)
		.await
		.0,
		StatusCode::FORBIDDEN
	);
}
