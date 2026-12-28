use crate::auth::{
	extract_token_from_parts, needs_secure_cookie, AuthSession, DEMO_SESSION_TTL_MS, SESSION_TTL_MS,
};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
	pub passphrase: String,
	pub username: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct LoginResponse {
	pub token: String,
	pub token_type: &'static str,
	pub expires_in_seconds: i64,
}

#[derive(Serialize, ToSchema)]
pub struct SessionResponse {
	pub authenticated: bool,
	pub role: String,
}

#[utoipa::path(
	post,
	path = "/auth/login",
	tag = "auth",
	request_body = LoginRequest,
	responses(
		(status = 200, description = "Authenticated; returns Bearer token and sets session cookie", body = LoginResponse),
		(status = 401, description = "Wrong passphrase"),
		(status = 429, description = "Too many failed attempts")
	)
)]
pub async fn login(
	State(state): State<AppState>,
	req: Request<axum::body::Body>,
) -> Result<impl IntoResponse, AppError> {
	let (parts, body) = req.into_parts();
	let bytes = axum::body::to_bytes(body, 16 * 1024)
		.await
		.map_err(|_| AppError::bad_request("Invalid request body"))?;
	let payload: LoginRequest =
		serde_json::from_slice(&bytes).map_err(|_| AppError::bad_request("Invalid JSON"))?;

	let token = state.auth.login_user(payload.username.as_deref(), &payload.passphrase)?;
	let max_age = SESSION_TTL_MS / 1000;
	let secure = if needs_secure_cookie(&parts) {
		"; Secure"
	} else {
		""
	};
	let cookie = format!(
		"{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}{}",
		state.auth.cookie_name(),
		token,
		max_age,
		secure
	);

	let mut headers = HeaderMap::new();
	if let Ok(val) = HeaderValue::from_str(&cookie) {
		headers.insert(SET_COOKIE, val);
	}

	Ok((
		StatusCode::OK,
		headers,
		Json(LoginResponse {
			token,
			token_type: "Bearer",
			expires_in_seconds: max_age,
		}),
	))
}

#[utoipa::path(
	post,
	path = "/auth/logout",
	tag = "auth",
	responses(
		(status = 204, description = "Session revoked and cookie cleared")
	)
)]
pub async fn logout(
	State(state): State<AppState>,
	req: Request<axum::body::Body>,
) -> Result<impl IntoResponse, AppError> {
	let (parts, _) = req.into_parts();
	if let Some(token) = extract_token_from_parts(&parts, state.auth.cookie_name()) {
		state.auth.revoke_session(&token)?;
	}
	let secure = if needs_secure_cookie(&parts) {
		"; Secure"
	} else {
		""
	};
	let clear = format!(
		"{}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0{}",
		state.auth.cookie_name(),
		secure
	);
	let mut headers = HeaderMap::new();
	if let Ok(val) = HeaderValue::from_str(&clear) {
		headers.insert(SET_COOKIE, val);
	}
	Ok((StatusCode::NO_CONTENT, headers))
}

#[utoipa::path(
	get,
	path = "/auth/session",
	tag = "auth",
	responses(
		(status = 200, description = "Current session is valid", body = SessionResponse),
		(status = 401, description = "Missing or expired session")
	)
)]
pub async fn session(auth: AuthSession) -> Json<SessionResponse> {
	Json(SessionResponse {
		authenticated: true,
		role: auth.role,
	})
}


#[utoipa::path(
	post,
	path = "/auth/demo",
	tag = "auth",
	responses(
		(status = 200, description = "Started isolated demo session", body = LoginResponse),
		(status = 403, description = "Demo access is disabled"),
		(status = 404, description = "No demo account configured"),
		(status = 429, description = "Demo is busy")
	)
)]
pub async fn start_demo(
	State(state): State<AppState>,
	req: Request<axum::body::Body>,
) -> Result<impl IntoResponse, AppError> {
	let (parts, _) = req.into_parts();
	let token = state.auth.login_demo()?;
	let max_age = DEMO_SESSION_TTL_MS / 1000;
	let secure = if needs_secure_cookie(&parts) {
		"; Secure"
	} else {
		""
	};
	let cookie = format!(
		"{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}{}",
		state.auth.cookie_name(),
		token,
		max_age,
		secure
	);
	let mut headers = HeaderMap::new();
	if let Ok(val) = HeaderValue::from_str(&cookie) {
		headers.insert(SET_COOKIE, val);
	}
	Ok((
		StatusCode::OK,
		headers,
		Json(LoginResponse {
			token,
			token_type: "Bearer",
			expires_in_seconds: max_age,
		}),
	))
}

#[utoipa::path(post, path = "/auth/demo/reset", tag = "auth", security(("bearer_auth" = [])), responses((status = 204, description = "Demo data restored")))]
pub async fn reset_demo(auth: AuthSession, State(state): State<AppState>) -> Result<StatusCode, AppError> {
    state.auth.reset_demo(&auth.token)?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(login))
		.routes(routes!(start_demo))
		.routes(routes!(logout))
		.routes(routes!(session))
        .routes(routes!(reset_demo))
}
