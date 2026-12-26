use axum::body::Body;
use axum::http::header::{AUTHORIZATION, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use kinsena_server::config::Config;
use kinsena_server::{build_app, init_state};
use tempfile::TempDir;
use tower::ServiceExt;

fn test_app() -> (TempDir, axum::Router) {
	let dir = TempDir::new().unwrap();
	let pw_path = dir.path().join("password.txt");
	std::fs::write(&pw_path, "correct-horse-battery-staple\n").unwrap();
	let db_path = dir.path().join("kinsena.db");
	let cfg = Config {
		host: "127.0.0.1".into(),
		port: 8080,
		db_path,
		password_file: Some(pw_path),
		static_dir: None,
	};
	let state = init_state(&cfg).unwrap();
	(dir, build_app(state, None))
}

#[tokio::test]
async fn sync_requires_auth_and_notifies_clients_without_ids() {
	let (_dir, app) = test_app();
	let request = || Request::builder().uri("/api/v1/sync/events").body(Body::empty()).unwrap();
	assert_eq!(app.clone().oneshot(request()).await.unwrap().status(), StatusCode::UNAUTHORIZED);

	let admin_login = app.clone().oneshot(
		Request::builder().method("POST").uri("/api/v1/auth/login")
			.header("content-type", "application/json")
			.body(Body::from(r#"{"passphrase":"correct-horse-battery-staple"}"#)).unwrap()
	).await.unwrap();
	let body = admin_login.into_body().collect().await.unwrap().to_bytes();
	let admin_login: serde_json::Value = serde_json::from_slice(&body).unwrap();
	let admin_auth = format!("Bearer {}", admin_login["token"].as_str().unwrap());
	let create_user = app.clone().oneshot(
		Request::builder().method("POST").uri("/api/v1/users")
			.header(AUTHORIZATION, &admin_auth).header("content-type", "application/json")
			.body(Body::from(r#"{"username":"tester","password":"a securely long password","role":"user"}"#)).unwrap()
	).await.unwrap();
	assert_eq!(create_user.status(), StatusCode::CREATED);

	let login = app.clone().oneshot(
		Request::builder().method("POST").uri("/api/v1/auth/login")
			.header("content-type", "application/json")
			.body(Body::from(r#"{"username":"tester","passphrase":"a securely long password"}"#)).unwrap()
	).await.unwrap();
	let body = login.into_body().collect().await.unwrap().to_bytes();
	let login: serde_json::Value = serde_json::from_slice(&body).unwrap();
	let auth = format!("Bearer {}", login["token"].as_str().unwrap());
	let response = app.clone().oneshot(
		Request::builder().uri("/api/v1/sync/events").header(AUTHORIZATION, &auth)
			.body(Body::empty()).unwrap()
	).await.unwrap();
	assert_eq!(response.status(), StatusCode::OK);
	let mut stream = response.into_body();

	let mutation = app.clone().oneshot(
		Request::builder().method("POST").uri("/api/v1/paydays")
			.header(AUTHORIZATION, &auth).header("content-type", "application/json")
			.body(Body::from(r#"{"title":"Sync","cadence":"OTHER","scheduledDate":"2026-12-15"}"#)).unwrap()
	).await.unwrap();
	assert_eq!(mutation.status(), StatusCode::CREATED);
	let frame = tokio::time::timeout(std::time::Duration::from_secs(2), stream.frame())
		.await.unwrap().unwrap().unwrap().into_data().unwrap();
	assert!(std::str::from_utf8(&frame).unwrap().contains("event: changed"));

	let logout = app.clone().oneshot(
		Request::builder().method("POST").uri("/api/v1/auth/logout")
			.header(AUTHORIZATION, &auth).body(Body::empty()).unwrap()
	).await.unwrap();
	assert_eq!(logout.status(), StatusCode::NO_CONTENT);
	let login = app.clone().oneshot(
		Request::builder().method("POST").uri("/api/v1/auth/login")
			.header("content-type", "application/json")
			.body(Body::from(r#"{"username":"tester","passphrase":"a securely long password"}"#)).unwrap()
	).await.unwrap();
	let body = login.into_body().collect().await.unwrap().to_bytes();
	let login: serde_json::Value = serde_json::from_slice(&body).unwrap();
	let new_auth = format!("Bearer {}", login["token"].as_str().unwrap());
	let mutation = app.oneshot(
		Request::builder().method("POST").uri("/api/v1/paydays")
			.header(AUTHORIZATION, new_auth).header("content-type", "application/json")
			.body(Body::from(r#"{"title":"Another","cadence":"OTHER","scheduledDate":"2026-12-16"}"#)).unwrap()
	).await.unwrap();
	assert_eq!(mutation.status(), StatusCode::CREATED);
	assert!(tokio::time::timeout(std::time::Duration::from_secs(2), stream.frame())
		.await.unwrap().is_none());
}

#[tokio::test]
async fn health_and_openapi_docs_are_served() {
	let (_dir, app) = test_app();

	let res = app
		.clone()
		.oneshot(
			Request::builder()
				.uri("/api/v1/health")
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(res.status(), StatusCode::OK);
	assert_eq!(res.headers().get("x-frame-options").unwrap(), "DENY");
	assert_eq!(res.headers().get("x-content-type-options").unwrap(), "nosniff");
	assert_eq!(res.headers().get("referrer-policy").unwrap(), "same-origin");
	assert_eq!(
		res.headers().get("permissions-policy").unwrap(),
		"camera=(), microphone=(), geolocation=()"
	);
	assert_eq!(
		res.headers().get("content-security-policy").unwrap(),
		"default-src 'none'; frame-ancestors 'none'"
	);
	let body = res.into_body().collect().await.unwrap().to_bytes();
	let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
	assert_eq!(json["status"], "ok");

	let spec_res = app
		.clone()
		.oneshot(
			Request::builder()
				.uri("/openapi.json")
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(spec_res.status(), StatusCode::OK);
	let spec_bytes = spec_res.into_body().collect().await.unwrap().to_bytes();
	let spec: serde_json::Value = serde_json::from_slice(&spec_bytes).unwrap();
	assert_eq!(spec["info"]["title"], "Kinsena API");
	assert!(spec["paths"]["/api/v1/health"].is_object());
	assert!(spec["paths"]["/api/v1/auth/login"].is_object());

	let docs_res = app
		.oneshot(Request::builder().uri("/docs").body(Body::empty()).unwrap())
		.await
		.unwrap();
	assert_eq!(docs_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn login_bearer_cookie_logout_and_rate_limit() {
	let (_dir, app) = test_app();

	// Unauthenticated session check fails
	let unauth = app
		.clone()
		.oneshot(
			Request::builder()
				.uri("/api/v1/auth/session")
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

	// 10 wrong attempts trigger 429 on 11th
	for _ in 0..10 {
		let bad = app
			.clone()
			.oneshot(
				Request::builder()
					.method("POST")
					.uri("/api/v1/auth/login")
					.header("content-type", "application/json")
					.body(Body::from(r#"{"passphrase":"wrong-passphrase-00"}"#))
					.unwrap(),
			)
			.await
			.unwrap();
		assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
	}
	let limited = app
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/login")
				.header("content-type", "application/json")
				.body(Body::from(r#"{"passphrase":"correct-horse-battery-staple"}"#))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);

	// Fresh app for valid login + bearer + cookie + logout
	let (_dir2, app2) = test_app();
	let login_res = app2
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/login")
				.header("host", "127.0.0.1:8080")
				.header("content-type", "application/json")
				.body(Body::from(r#"{"passphrase":"correct-horse-battery-staple"}"#))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(login_res.status(), StatusCode::OK);
	let set_cookie = login_res
		.headers()
		.get(SET_COOKIE)
		.unwrap()
		.to_str()
		.unwrap()
		.to_string();
	assert!(set_cookie.contains("HttpOnly"));
	assert!(!set_cookie.contains("Secure"));

	let login_bytes = login_res.into_body().collect().await.unwrap().to_bytes();
	let login_json: serde_json::Value = serde_json::from_slice(&login_bytes).unwrap();
	let token = login_json["token"].as_str().unwrap().to_string();

	// Bearer auth works
	let ok_bearer = app2
		.clone()
		.oneshot(
			Request::builder()
				.uri("/api/v1/auth/session")
				.header(AUTHORIZATION, format!("Bearer {token}"))
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(ok_bearer.status(), StatusCode::OK);

	// Cookie auth works
	let ok_cookie = app2
		.clone()
		.oneshot(
			Request::builder()
				.uri("/api/v1/auth/session")
				.header(COOKIE, format!("kinsena_session={token}"))
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(ok_cookie.status(), StatusCode::OK);

	// Logout revokes token
	let logout_res = app2
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/logout")
				.header(AUTHORIZATION, format!("Bearer {token}"))
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(logout_res.status(), StatusCode::NO_CONTENT);

	let after_logout = app2
		.oneshot(
			Request::builder()
				.uri("/api/v1/auth/session")
				.header(AUTHORIZATION, format!("Bearer {token}"))
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(after_logout.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn session_tokens_are_stored_hashed_and_hash_cannot_authenticate() {
	let (dir, app) = test_app();
	let login_res = app
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/login")
				.header("content-type", "application/json")
				.body(Body::from(r#"{"passphrase":"correct-horse-battery-staple"}"#))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(login_res.status(), StatusCode::OK);
	let login_bytes = login_res.into_body().collect().await.unwrap().to_bytes();
	let login_json: serde_json::Value = serde_json::from_slice(&login_bytes).unwrap();
	let raw_token = login_json["token"].as_str().unwrap().to_string();

	let conn = rusqlite::Connection::open(dir.path().join("kinsena.db")).unwrap();
	let stored: String = conn
		.query_row("SELECT token FROM sessions LIMIT 1", [], |r| r.get(0))
		.unwrap();
	assert_ne!(stored, raw_token, "raw token must never be persisted");
	assert_eq!(stored, kinsena_server::auth::hash_token(&raw_token));

	// Replaying the stored DB hash as a Bearer token must be rejected.
	let hash_auth = app
		.oneshot(
			Request::builder()
				.uri("/api/v1/auth/session")
				.header(AUTHORIZATION, format!("Bearer {stored}"))
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(hash_auth.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_rate_limit_is_scoped_per_account() {
	let (_dir, app) = test_app();
	// 10 failed attempts on an unknown/other username must not lock out owner.
	for _ in 0..10 {
		let bad = app
			.clone()
			.oneshot(
				Request::builder()
					.method("POST")
					.uri("/api/v1/auth/login")
					.header("content-type", "application/json")
					.body(Body::from(r#"{"username":"someone","passphrase":"wrong-passphrase-00"}"#))
					.unwrap(),
			)
			.await
			.unwrap();
		assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
	}
	let locked = app
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/login")
				.header("content-type", "application/json")
				.body(Body::from(r#"{"username":"someone","passphrase":"wrong-passphrase-00"}"#))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(locked.status(), StatusCode::TOO_MANY_REQUESTS);

	let owner_ok = app
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/login")
				.header("content-type", "application/json")
				.body(Body::from(r#"{"passphrase":"correct-horse-battery-staple"}"#))
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(owner_ok.status(), StatusCode::OK);
}

#[tokio::test]
async fn csrf_guard_blocks_cross_site_null_and_mismatched_origin() {
	let (_dir, app) = test_app();

	let cross_site = app
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/logout")
				.header("sec-fetch-site", "cross-site")
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(cross_site.status(), StatusCode::FORBIDDEN);

	let null_origin = app
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/logout")
				.header("origin", "null")
				.header("host", "127.0.0.1:8080")
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(null_origin.status(), StatusCode::FORBIDDEN);

	let evil_origin = app
		.clone()
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/logout")
				.header("origin", "https://evil.example")
				.header("host", "127.0.0.1:8080")
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(evil_origin.status(), StatusCode::FORBIDDEN);

	let same_origin = app
		.oneshot(
			Request::builder()
				.method("POST")
				.uri("/api/v1/auth/logout")
				.header("origin", "http://127.0.0.1:8080")
				.header("host", "127.0.0.1:8080")
				.header("sec-fetch-site", "same-origin")
				.body(Body::empty())
				.unwrap(),
		)
		.await
		.unwrap();
	assert_eq!(same_origin.status(), StatusCode::NO_CONTENT);
}
