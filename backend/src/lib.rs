pub mod accounts;
pub mod api;
pub mod auth;
pub mod config;
pub mod db;
pub mod domain;
pub mod error;
pub mod icons;
pub mod ports;
pub mod services;
pub mod state;

use auth::AuthService;
use axum::body::Body;
use axum::http::header::{HOST, ORIGIN};
use axum::http::{HeaderValue, Method, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::extract::State;
use axum::Router;
use db::Db;
use state::AppState;
use tower_http::services::{ServeDir, ServeFile};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_axum::router::OpenApiRouter;
use utoipa_scalar::{Scalar, Servable};

struct SecurityAddon;

impl Modify for SecurityAddon {
	fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
		if let Some(components) = openapi.components.as_mut() {
			components.add_security_scheme(
				"bearer_auth",
				SecurityScheme::Http(
					HttpBuilder::new()
						.scheme(HttpAuthScheme::Bearer)
						.bearer_format("token")
						.build(),
				),
			);
		}
	}
}

#[derive(OpenApi)]
#[openapi(
	modifiers(&SecurityAddon),
	info(
		title = "Kinsena API",
		version = env!("CARGO_PKG_VERSION"),
		description = "Payday routing checklist API for bills, statements, transfers, and history."
	),
	tags(
		(name = "system", description = "Service health and metadata"),
		(name = "auth", description = "Passphrase authentication and sessions"),
		(name = "paydays", description = "Payday cycles, money-in, and checklist sync"),
		(name = "items", description = "Checklist item decisions and completion"),
		(name = "defaults", description = "Recurring templates and destinations"),
		(name = "settings", description = "Currency, pay rules, and holidays"),
		(name = "history", description = "Activity feed")
	)
)]
pub struct ApiDoc;

async fn sync_notifier(State(state): State<AppState>, req: Request<Body>, next: Next) -> Response {
	let should_notify = req.uri().path().starts_with("/api/v1/")
		&& matches!(req.method(), &Method::POST | &Method::PUT | &Method::PATCH | &Method::DELETE)
		&& !req.uri().path().starts_with("/api/v1/auth/")
		&& req.uri().path() != "/api/v1/paydays/ensure-upcoming";
	let client = req
		.headers()
		.get("x-kinsena-client")
		.and_then(|value| value.to_str().ok())
		.unwrap_or("")
		.to_string();
	let (parts, body) = req.into_parts();
	let path = parts.uri.path().to_string();
	let method = parts.method.clone();
	let session_info = auth::extract_token_from_parts(&parts, state.auth.cookie_name())
		.and_then(|token| state.auth.workspace(&token).ok().map(|(_, key, role)| (key, role)));
	let is_admin_allowed_path = path == "/api/v1/health"
		|| path.starts_with("/api/v1/auth/")
		|| path.starts_with("/api/v1/admin/")
		|| path == "/api/v1/users"
		|| path.starts_with("/api/v1/users/")
		|| path == "/api/v1/profile"
		|| path.starts_with("/api/v1/profile/");
	if path.starts_with("/api/v1/")
		&& !is_admin_allowed_path
		&& session_info.as_ref().is_some_and(|(_, role)| role == "admin")
	{
		return Response::builder()
			.status(StatusCode::FORBIDDEN)
			.header("content-type", "application/json")
			.body(Body::from(
				r#"{"error":"Admin accounts cannot access financial data"}"#,
			))
			.unwrap();
	}
	let is_mutating = matches!(
		method,
		Method::POST | Method::PUT | Method::PATCH | Method::DELETE
	);
	let exempt_from_maintenance = path.starts_with("/api/v1/auth/")
		|| path.starts_with("/api/v1/admin/")
		|| path.starts_with("/api/v1/users")
		|| path.starts_with("/api/v1/profile");
	if is_mutating && !exempt_from_maintenance && path.starts_with("/api/v1/") {
		let (_, _, _, maintenance) = state.auth.server_limits();
		if maintenance && session_info.as_ref().is_none_or(|(_, role)| role != "admin") {
			return Response::builder()
				.status(StatusCode::SERVICE_UNAVAILABLE)
				.header("content-type", "application/json")
				.body(Body::from(
					r#"{"error":"Server is in maintenance mode. Try again shortly."}"#,
				))
				.unwrap();
		}
	}
	let workspace = session_info.map(|(key, _)| key);
	let response = next.run(Request::from_parts(parts, body)).await;
	if should_notify && response.status().is_success()
		&& let Some(workspace) = workspace {
		let _ = state.sync_events.send((workspace, client));
	}
	response
}

async fn security_and_origin_guard(req: Request<Body>, next: Next) -> Response {
	let method = req.method().clone();
	let is_mutating = matches!(
		method,
		Method::POST | Method::PUT | Method::PATCH | Method::DELETE
	);
	if is_mutating {
		if let Some(fetch_site) = req
			.headers()
			.get("sec-fetch-site")
			.and_then(|v| v.to_str().ok())
			&& fetch_site.trim().eq_ignore_ascii_case("cross-site")
		{
			return Response::builder()
				.status(StatusCode::FORBIDDEN)
				.body(Body::from(r#"{"error":"Cross-site request blocked"}"#))
				.unwrap();
		}
		if let Some(origin) = req.headers().get(ORIGIN).and_then(|v| v.to_str().ok()) {
			let origin = origin.trim();
			let host = req
				.headers()
				.get(HOST)
				.and_then(|v| v.to_str().ok())
				.map(str::trim)
				.unwrap_or("");
			let allowed = std::env::var("KINSENA_ALLOWED_ORIGINS")
				.ok()
				.map(|raw| {
					raw.split(',')
						.map(str::trim)
						.filter(|s| !s.is_empty())
						.any(|entry| entry.eq_ignore_ascii_case(origin))
				});
			let origin_ok = if let Some(in_list) = allowed {
				in_list
			} else {
				let rest = origin
					.strip_prefix("https://")
					.or_else(|| origin.strip_prefix("http://"));
				match rest {
					Some(authority) if !authority.contains('/') && !host.is_empty() => {
						authority.eq_ignore_ascii_case(host)
					}
					_ => false,
				}
			};
			if !origin_ok {
				return Response::builder()
					.status(StatusCode::FORBIDDEN)
					.body(Body::from(r#"{"error":"Cross-site request blocked"}"#))
					.unwrap();
			}
		}
	}

	let path = req.uri().path().to_string();
	let mut res = next.run(req).await;
	let headers = res.headers_mut();
	headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
	headers.insert(
		"x-content-type-options",
		HeaderValue::from_static("nosniff"),
	);
	headers.insert("referrer-policy", HeaderValue::from_static("same-origin"));
	headers.insert(
		"permissions-policy",
		HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
	);
	if path.starts_with("/api/v1/") {
		headers.insert(
			"content-security-policy",
			HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
		);
	} else if path != "/docs" {
		headers.insert(
			"content-security-policy",
			HeaderValue::from_static(
				"default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
			),
		);
	}
	res
}

pub fn build_app(state: AppState, static_dir: Option<&str>) -> Router {
	let (api_router, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
		.nest("/api/v1", api::router())
		.with_state(state.clone())
		.split_for_parts();

	let mut app = api_router
		.merge(Scalar::with_url("/docs", api.clone()))
		.route(
			"/openapi.json",
			axum::routing::get(move || async move { axum::Json(api) }),
		);

	if let Some(dir) = static_dir {
		let index = format!("{dir}/index.html");
		app = app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)));
	}

	app.layer(middleware::from_fn(security_and_origin_guard))
		.layer(middleware::from_fn_with_state(state, sync_notifier))
}

pub fn init_state(config: &config::Config) -> Result<AppState, String> {
	let db = Db::open(&config.db_path)?;
	let workspace_dir = config.db_path.with_extension("workspaces");
	let auth = match &config.password_file {
		Some(path) => AuthService::from_password_file(path, db.clone(), workspace_dir)?,
		None => AuthService::from_default(db.clone(), workspace_dir),
	};
	if auth.owner_uses_default_password() {
		eprintln!(
			"WARNING: Kinsena started with default admin credentials (admin / admin). Sign in and change the password in Admin > Security, or set KINSENA_PASSWORD_FILE."
		);
	}
	let (sync_events, _) = tokio::sync::broadcast::channel(32);
	Ok(AppState {
		db,
		auth,
		db_path: config.db_path.clone(),
		sync_events,
	})
}
