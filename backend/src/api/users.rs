use crate::{
	accounts,
	auth::{AuthSession, now_ms},
	error::AppError,
	state::AppState,
};
use axum::{
	Json,
	extract::{Path, Query, State},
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
	if auth.role != "admin" {
		return Err(AppError {
			status: StatusCode::FORBIDDEN,
			message: "Admin access required".into(),
		});
	}
	Ok(())
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProfileResponse {
	username: String,
	display_name: String,
	role: String,
	using_default_password: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeOwnPasswordInput {
	current_password: String,
	new_password: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileInput {
	username: Option<String>,
	display_name: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettingsResponse {
	server_name: String,
	demo_enabled: bool,
	registration_open: bool,
	default_currency: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateServerSettingsInput {
	server_name: Option<String>,
	demo_enabled: Option<bool>,
	registration_open: Option<bool>,
	default_currency: Option<String>,
}

#[utoipa::path(get, path = "/profile", tag = "auth", security(("bearer_auth" = [])),
responses((status = 200, description = "Current account profile", body = ProfileResponse)))]
pub async fn get_profile(
	auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<ProfileResponse>, AppError> {
	if auth.role == "demo" {
		return Ok(Json(ProfileResponse {
			username: "demo".into(),
			display_name: "Demo account".into(),
			role: "demo".into(),
			using_default_password: false,
		}));
	}
	if let Some((Some(user_id), _)) = state.auth.session_identity(&auth.token) {
		let (username, display_name): (String, String) = state
			.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT username, COALESCE(display_name, '') FROM users WHERE id = ?1",
					[user_id],
					|r| Ok((r.get(0)?, r.get(1)?)),
				)
				.map_err(|e| e.to_string())
			})
			.map_err(AppError::internal)?;
		return Ok(Json(ProfileResponse {
			username,
			display_name,
			role: "user".into(),
			using_default_password: false,
		}));
	}
	let (username, display_name): (String, String) = state
		.db
		.with_conn(|conn| {
			conn.query_row(
				"SELECT username, COALESCE(display_name, '') FROM owner_profile WHERE id = 1",
				[],
				|r| Ok((r.get(0)?, r.get(1)?)),
			)
			.map_err(|e| e.to_string())
		})
		.map_err(AppError::internal)?;
	Ok(Json(ProfileResponse {
		username,
		display_name,
		role: "admin".into(),
		using_default_password: state.auth.owner_uses_default_password(),
	}))
}

#[utoipa::path(patch, path = "/profile", tag = "auth", security(("bearer_auth" = [])), request_body = UpdateProfileInput,
responses((status = 200, description = "Profile updated", body = ProfileResponse)))]
pub async fn update_profile(
	auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<UpdateProfileInput>,
) -> Result<Json<ProfileResponse>, AppError> {
	if auth.role == "demo" {
		return Err(AppError {
			status: StatusCode::FORBIDDEN,
			message: "Demo profile cannot be edited.".into(),
		});
	}
	let new_user = input.username.map(|u| u.trim().to_string());
	if let Some(ref u) = new_user
		&& (u.is_empty() || u.chars().count() > 64)
	{
		return Err(AppError::bad_request(
			"Username must be between 1 and 64 characters.",
		));
	}
	let new_display = input.display_name.map(|d| d.trim().to_string());
	if let Some(ref d) = new_display
		&& d.chars().count() > 80
	{
		return Err(AppError::bad_request(
			"Display name must be 80 characters or fewer.",
		));
	}
	let now = now_ms();
	let session_user_id = state.auth.session_identity(&auth.token).and_then(|(id, _)| id);

	let result = state.db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		if let Some(uid) = session_user_id {
			let (cur_u, cur_d): (String, String) = tx
				.query_row(
					"SELECT username, COALESCE(display_name, '') FROM users WHERE id = ?1",
					[uid],
					|r| Ok((r.get(0)?, r.get(1)?)),
				)
				.map_err(|e| e.to_string())?;
			let target_u = new_user.unwrap_or(cur_u);
			let target_d = new_display.unwrap_or(cur_d);
			let clash: bool = tx
				.query_row(
					"SELECT EXISTS(SELECT 1 FROM owner_profile WHERE id = 1 AND username = ?1 COLLATE NOCASE)
					     OR EXISTS(SELECT 1 FROM users WHERE id != ?2 AND username = ?1 COLLATE NOCASE)",
					rusqlite::params![target_u, uid],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			if clash {
				return Err("USERNAME_TAKEN".into());
			}
			tx.execute(
				"UPDATE users SET username = ?1, display_name = ?2 WHERE id = ?3",
				rusqlite::params![target_u, target_d, uid],
			)
			.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(ProfileResponse {
				username: target_u,
				display_name: target_d,
				role: "user".into(),
				using_default_password: false,
			})
		} else {
			let (cur_u, cur_d): (String, String) = tx
				.query_row(
					"SELECT username, COALESCE(display_name, '') FROM owner_profile WHERE id = 1",
					[],
					|r| Ok((r.get(0)?, r.get(1)?)),
				)
				.map_err(|e| e.to_string())?;
			let target_u = new_user.unwrap_or(cur_u);
			let target_d = new_display.unwrap_or(cur_d);
			let clash: bool = tx
				.query_row(
					"SELECT EXISTS(SELECT 1 FROM users WHERE username = ?1 COLLATE NOCASE)",
					[target_u.as_str()],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			if clash {
				return Err("USERNAME_TAKEN".into());
			}
			tx.execute(
				"UPDATE owner_profile SET username = ?1, display_name = ?2, updated_at = ?3 WHERE id = 1",
				rusqlite::params![target_u, target_d, now],
			)
			.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(ProfileResponse {
				username: target_u,
				display_name: target_d,
				role: "admin".into(),
				using_default_password: state.auth.owner_uses_default_password(),
			})
		}
	});
	result.map(Json).map_err(|e| {
		if e == "USERNAME_TAKEN" {
			AppError {
				status: StatusCode::CONFLICT,
				message: "That username is already taken.".into(),
			}
		} else {
			AppError::internal(e)
		}
	})
}

#[utoipa::path(get, path = "/admin/settings", tag = "auth", security(("bearer_auth" = [])),
responses((status = 200, description = "Server settings (admin only)", body = ServerSettingsResponse)))]
pub async fn get_server_settings(
	auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<ServerSettingsResponse>, AppError> {
	require_owner(&auth)?;
	let settings = state
		.db
		.with_conn(|conn| {
			conn.query_row(
				"SELECT server_name, demo_enabled, registration_open, default_currency
				 FROM server_settings WHERE id = 1",
				[],
				|r| {
					Ok(ServerSettingsResponse {
						server_name: r.get(0)?,
						demo_enabled: r.get::<_, i64>(1)? != 0,
						registration_open: r.get::<_, i64>(2)? != 0,
						default_currency: r.get(3)?,
					})
				},
			)
			.map_err(|e| e.to_string())
		})
		.map_err(AppError::internal)?;
	Ok(Json(settings))
}

#[utoipa::path(patch, path = "/admin/settings", tag = "auth", security(("bearer_auth" = [])), request_body = UpdateServerSettingsInput,
responses((status = 200, description = "Updated server settings (admin only)", body = ServerSettingsResponse)))]
pub async fn update_server_settings(
	auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<UpdateServerSettingsInput>,
) -> Result<Json<ServerSettingsResponse>, AppError> {
	require_owner(&auth)?;
	if let Some(ref name) = input.server_name
		&& (name.trim().is_empty() || name.chars().count() > 64)
	{
		return Err(AppError::bad_request(
			"Server name must be between 1 and 64 characters.",
		));
	}
	if let Some(ref cur) = input.default_currency {
		let c = cur.trim();
		if c.len() != 3 || !c.chars().all(|ch| ch.is_ascii_alphabetic()) {
			return Err(AppError::bad_request(
				"Default currency must be a 3-letter ISO code.",
			));
		}
	}
	let now = now_ms();
	let updated = state
		.db
		.with_conn(|conn| {
			let cur: (String, i64, i64, String) = conn
				.query_row(
					"SELECT server_name, demo_enabled, registration_open, default_currency
					 FROM server_settings WHERE id = 1",
					[],
					|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
				)
				.map_err(|e| e.to_string())?;
			let server_name = input
				.server_name
				.map(|s| s.trim().to_string())
				.unwrap_or(cur.0);
			let demo_enabled = input.demo_enabled.unwrap_or(cur.1 != 0);
			let registration_open = input.registration_open.unwrap_or(cur.2 != 0);
			let default_currency = input
				.default_currency
				.map(|s| s.trim().to_uppercase())
				.unwrap_or(cur.3);
			conn.execute(
				"UPDATE server_settings
				 SET server_name = ?1, demo_enabled = ?2, registration_open = ?3,
				     default_currency = ?4, updated_at = ?5
				 WHERE id = 1",
				rusqlite::params![
					server_name,
					if demo_enabled { 1 } else { 0 },
					if registration_open { 1 } else { 0 },
					default_currency,
					now
				],
			)
			.map_err(|e| e.to_string())?;
			Ok(ServerSettingsResponse {
				server_name,
				demo_enabled,
				registration_open,
				default_currency,
			})
		})
		.map_err(AppError::internal)?;
	Ok(Json(updated))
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
#[derive(Deserialize, Default, utoipa::IntoParams)]
pub struct DeleteUserQuery {
	permanent: Option<bool>,
}

#[utoipa::path(delete, path = "/users/{id}", tag = "auth", security(("bearer_auth" = [])),
params(("id" = i64, Path, description = "Account id"), DeleteUserQuery), responses((status = 204, description = "Account disabled or deleted")))]
pub async fn disable(
	auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
	Query(query): Query<DeleteUserQuery>,
) -> Result<StatusCode, AppError> {
	require_owner(&auth)?;
	let permanent = query.permanent.unwrap_or(false);
	let changed = state
		.db
		.with_conn(|conn| {
			let tx = conn.transaction().map_err(|e| e.to_string())?;
			tx.execute("DELETE FROM sessions WHERE user_id = ?1", [id])
				.map_err(|e| e.to_string())?;
			let n = if permanent {
				tx.execute(
					"DELETE FROM users WHERE id = ?1 AND role IN ('user','demo')",
					[id],
				)
				.map_err(|e| e.to_string())?
			} else {
				tx.execute(
					"UPDATE users SET enabled = 0 WHERE id = ?1 AND role IN ('user','demo')",
					[id],
				)
				.map_err(|e| e.to_string())?
			};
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
#[utoipa::path(put, path = "/profile/password", tag = "auth", security(("bearer_auth" = [])), request_body = ChangeOwnPasswordInput,
responses((status = 204, description = "Password updated and other admin sessions revoked")))]
pub async fn change_own_password(
	auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<ChangeOwnPasswordInput>,
) -> Result<StatusCode, AppError> {
	require_owner(&auth)?;
	state
		.auth
		.change_owner_password(&input.current_password, &input.new_password, &auth.token)?;
	Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(list, create))
		.routes(routes!(disable, set_status))
		.routes(routes!(password))
		.routes(routes!(get_profile, update_profile))
		.routes(routes!(change_own_password))
		.routes(routes!(get_server_settings, update_server_settings))
}
