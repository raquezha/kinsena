use crate::{
	accounts,
	auth::{AuthSession, now_ms},
	error::AppError,
	state::AppState,
};
use axum::{
	Json,
	extract::{Path, State},
	http::StatusCode,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Deserialize, ToSchema)]
pub struct CreateUser {
	username: String,
	password: String,
	role: String,
}
#[derive(Serialize, ToSchema)]
pub struct User {
	id: i64,
	username: String,
	role: String,
	enabled: bool,
}
fn require_owner(auth: &AuthSession) -> Result<(), AppError> {
	if auth.role != "owner" {
		return Err(AppError {
			status: StatusCode::FORBIDDEN,
			message: "Owner access required".into(),
		});
	}
	Ok(())
}
#[utoipa::path(get, path = "/users", tag = "auth", security(("bearer_auth" = [])),
responses((status = 200, description = "Owner-managed accounts", body = [User])))]
pub async fn list(
	auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<Vec<User>>, AppError> {
	require_owner(&auth)?;
	let users = state
		.db
		.with_conn(|conn| {
			let mut stmt = conn
				.prepare(
					"SELECT id, username, role, enabled FROM users WHERE role != 'owner' ORDER BY id",
				)
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| {
					Ok(User {
						id: r.get(0)?,
						username: r.get(1)?,
						role: r.get(2)?,
						enabled: r.get::<_, i64>(3)? != 0,
					})
				})
				.map_err(|e| e.to_string())?;
			rows.collect::<Result<Vec<_>, _>>()
				.map_err(|e| e.to_string())
		})
		.map_err(AppError::internal)?;
	Ok(Json(users))
}
#[utoipa::path(post, path = "/users", tag = "auth", security(("bearer_auth" = [])), request_body = CreateUser,
responses((status = 201, description = "Account created", body = User)))]
pub async fn create(
	auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<CreateUser>,
) -> Result<(StatusCode, Json<User>), AppError> {
	require_owner(&auth)?;
	let id = accounts::create_user(
		&state.db,
		&input.username,
		&input.password,
		&input.role,
		now_ms(),
	)
	.map_err(|_| {
		AppError::bad_request("Could not create account. Check username, role, and password.")
	})?;
	Ok((
		StatusCode::CREATED,
		Json(User {
			id,
			username: input.username.trim().to_owned(),
			role: input.role,
			enabled: true,
		}),
	))
}
#[utoipa::path(delete, path = "/users/{id}", tag = "auth", security(("bearer_auth" = [])),
params(("id" = i64, Path, description = "Account id")), responses((status = 204, description = "Account disabled")))]
pub async fn disable(
	auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	require_owner(&auth)?;
	let changed = state
		.db
		.with_conn(|conn| {
			let tx = conn.transaction().map_err(|e| e.to_string())?;
			let n = tx
				.execute(
					"UPDATE users SET enabled = 0 WHERE id = ?1 AND role IN ('user','demo')",
					[id],
				)
				.map_err(|e| e.to_string())?;
			tx.execute("DELETE FROM sessions WHERE user_id = ?1", [id])
				.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(n)
		})
		.map_err(AppError::internal)?;
	if changed == 0 {
		return Err(AppError::not_found("Account not found"));
	}
	Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct PasswordUpdate {
	password: String,
}
#[utoipa::path(put, path = "/users/{id}/password", tag = "auth", security(("bearer_auth" = [])),
params(("id" = i64, Path, description = "Account id")), request_body = PasswordUpdate,
responses((status = 204, description = "Password changed and sessions revoked")))]
pub async fn password(
	auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
	Json(input): Json<PasswordUpdate>,
) -> Result<StatusCode, AppError> {
	require_owner(&auth)?;
	let found = accounts::reset_password(&state.db, id, &input.password)
		.map_err(|_| AppError::bad_request("Password must be at least 16 characters"))?;
	if !found {
		return Err(AppError::not_found("Account not found"));
	}
	Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct UserStatus {
	enabled: bool,
}
#[utoipa::path(patch, path = "/users/{id}", tag = "auth", security(("bearer_auth" = [])),
params(("id" = i64, Path, description = "Account id")), request_body = UserStatus,
responses((status = 204, description = "Account status updated")))]
pub async fn set_status(
	auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
	Json(input): Json<UserStatus>,
) -> Result<StatusCode, AppError> {
	require_owner(&auth)?;
	let changed = state
		.db
		.with_conn(|conn| {
			let tx = conn.transaction().map_err(|e| e.to_string())?;
			let n = tx
				.execute(
					"UPDATE users SET enabled = ?1 WHERE id = ?2 AND role IN ('user','demo')",
					rusqlite::params![input.enabled, id],
				)
				.map_err(|e| e.to_string())?;
			if !input.enabled {
				tx.execute("DELETE FROM sessions WHERE user_id = ?1", [id])
					.map_err(|e| e.to_string())?;
			}
			tx.commit().map_err(|e| e.to_string())?;
			Ok(n)
		})
		.map_err(AppError::internal)?;
	if changed == 0 {
		return Err(AppError::not_found("Account not found"));
	}
	Ok(StatusCode::NO_CONTENT)
}
pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(list, create))
		.routes(routes!(disable, set_status))
		.routes(routes!(password))
}
