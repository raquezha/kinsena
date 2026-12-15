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
		password_file: pw_path,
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

	let login = app.clone().oneshot(
		Request::builder().method("POST").uri("/api/v1/auth/login")
			.header("content-type", "application/json")
			.body(Body::from(r#"{"passphrase":"correct-horse-battery-staple"}"#)).unwrap()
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
			.body(Body::from(r#"{"passphrase":"correct-horse-battery-staple"}"#)).unwrap()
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
