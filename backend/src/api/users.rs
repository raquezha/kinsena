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
#[serde(rename_all = "camelCase")]
pub struct User {
	id: i64,
	username: String,
	role: String,
	enabled: bool,
	banned: bool,
	ban_reason: String,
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
	session_ttl_days: i64,
	max_failed_logins: i64,
	max_demo_sessions: i64,
	maintenance_mode: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateServerSettingsInput {
	server_name: Option<String>,
	demo_enabled: Option<bool>,
	registration_open: Option<bool>,
	default_currency: Option<String>,
	session_ttl_days: Option<i64>,
	max_failed_logins: Option<i64>,
	max_demo_sessions: Option<i64>,
	maintenance_mode: Option<bool>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfoResponse {
	version: &'static str,
	schema_version: i64,
	database_size_bytes: u64,
	user_count: i64,
	active_sessions: i64,
	demo_sessions: i64,
	backup_count: usize,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RevokeAllResponse {
	revoked: usize,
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
				"SELECT server_name, demo_enabled, registration_open, default_currency,
				        COALESCE(session_ttl_days, 7), COALESCE(max_failed_logins, 10),
				        COALESCE(max_demo_sessions, 32), COALESCE(maintenance_mode, 0)
				 FROM server_settings WHERE id = 1",
				[],
				|r| {
					Ok(ServerSettingsResponse {
						server_name: r.get(0)?,
						demo_enabled: r.get::<_, i64>(1)? != 0,
						registration_open: r.get::<_, i64>(2)? != 0,
						default_currency: r.get(3)?,
						session_ttl_days: r.get(4)?,
						max_failed_logins: r.get(5)?,
						max_demo_sessions: r.get(6)?,
						maintenance_mode: r.get::<_, i64>(7)? != 0,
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
	if let Some(days) = input.session_ttl_days
		&& !(1..=365).contains(&days)
	{
		return Err(AppError::bad_request(
			"Session lifetime must be between 1 and 365 days.",
		));
	}
	if let Some(max_fail) = input.max_failed_logins
		&& !(3..=100).contains(&max_fail)
	{
		return Err(AppError::bad_request(
			"Max failed logins must be between 3 and 100.",
		));
	}
	if let Some(max_demo) = input.max_demo_sessions
		&& !(1..=200).contains(&max_demo)
	{
		return Err(AppError::bad_request(
			"Max demo sessions must be between 1 and 200.",
		));
	}
	let now = now_ms();
	let updated = state
		.db
		.with_conn(|conn| {
			let cur: (String, i64, i64, String, i64, i64, i64, i64) = conn
				.query_row(
					"SELECT server_name, demo_enabled, registration_open, default_currency,
					        COALESCE(session_ttl_days, 7), COALESCE(max_failed_logins, 10),
					        COALESCE(max_demo_sessions, 32), COALESCE(maintenance_mode, 0)
					 FROM server_settings WHERE id = 1",
					[],
					|r| {
						Ok((
							r.get(0)?,
							r.get(1)?,
							r.get(2)?,
							r.get(3)?,
							r.get(4)?,
							r.get(5)?,
							r.get(6)?,
							r.get(7)?,
						))
					},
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
			let session_ttl_days = input.session_ttl_days.unwrap_or(cur.4);
			let max_failed_logins = input.max_failed_logins.unwrap_or(cur.5);
			let max_demo_sessions = input.max_demo_sessions.unwrap_or(cur.6);
			let maintenance_mode = input.maintenance_mode.unwrap_or(cur.7 != 0);
			conn.execute(
				"UPDATE server_settings
				 SET server_name = ?1, demo_enabled = ?2, registration_open = ?3,
				     default_currency = ?4, session_ttl_days = ?5, max_failed_logins = ?6,
				     max_demo_sessions = ?7, maintenance_mode = ?8, updated_at = ?9
				 WHERE id = 1",
				rusqlite::params![
					server_name,
					if demo_enabled { 1 } else { 0 },
					if registration_open { 1 } else { 0 },
					default_currency,
					session_ttl_days,
					max_failed_logins,
					max_demo_sessions,
					if maintenance_mode { 1 } else { 0 },
					now
				],
			)
			.map_err(|e| e.to_string())?;
			if !demo_enabled {
				conn.execute(
					"DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE role = 'demo')",
					[],
				)
				.map_err(|e| e.to_string())?;
			}
			Ok(ServerSettingsResponse {
				server_name,
				demo_enabled,
				registration_open,
				default_currency,
				session_ttl_days,
				max_failed_logins,
				max_demo_sessions,
				maintenance_mode,
			})
		})
		.map_err(AppError::internal)?;
	Ok(Json(updated))
}

#[utoipa::path(get, path = "/admin/info", tag = "auth", security(("bearer_auth" = [])),
responses((status = 200, description = "Server status summary (admin only)", body = ServerInfoResponse)))]
pub async fn get_server_info(
	auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<ServerInfoResponse>, AppError> {
	require_owner(&auth)?;
	let now = now_ms();
	let (schema_version, user_count, active_sessions, demo_sessions) = state
		.db
		.with_conn(|conn| {
			let schema_version: i64 = conn
				.query_row(
					"SELECT COALESCE(MAX(id), 0) FROM schema_migrations",
					[],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			let user_count: i64 = conn
				.query_row(
					"SELECT COUNT(*) FROM users WHERE role != 'owner'",
					[],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			let active_sessions: i64 = conn
				.query_row(
					"SELECT COUNT(*) FROM sessions WHERE expires_at > ?1",
					[now],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			let demo_sessions: i64 = conn
				.query_row(
					"SELECT COUNT(*) FROM sessions s JOIN users u ON u.id = s.user_id
					 WHERE u.role = 'demo' AND s.expires_at > ?1",
					[now],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			Ok((schema_version, user_count, active_sessions, demo_sessions))
		})
		.map_err(AppError::internal)?;
	let database_size_bytes = std::fs::metadata(&state.db_path)
		.map(|m| m.len())
		.unwrap_or(0);
	let backup_count = crate::db::backup::list_backups(&state.db_path)
		.map(|b| b.len())
		.unwrap_or(0);
	Ok(Json(ServerInfoResponse {
		version: env!("CARGO_PKG_VERSION"),
		schema_version,
		database_size_bytes,
		user_count,
		active_sessions,
		demo_sessions,
		backup_count,
	}))
}

#[utoipa::path(get, path = "/admin/backups", tag = "auth", security(("bearer_auth" = [])),
responses((status = 200, description = "Available SQLite backups (admin only)", body = [crate::db::backup::BackupInfo])))]
pub async fn list_backups_endpoint(
	auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<Vec<crate::db::backup::BackupInfo>>, AppError> {
	require_owner(&auth)?;
	let backups = crate::db::backup::list_backups(&state.db_path).map_err(AppError::internal)?;
	Ok(Json(backups))
}

#[utoipa::path(post, path = "/admin/backups", tag = "auth", security(("bearer_auth" = [])),
responses((status = 201, description = "Backup created (admin only)", body = crate::db::backup::BackupInfo)))]
pub async fn create_backup_endpoint(
	auth: AuthSession,
	State(state): State<AppState>,
) -> Result<(StatusCode, Json<crate::db::backup::BackupInfo>), AppError> {
	require_owner(&auth)?;
	let now = now_ms();
	let dir = crate::db::backup::backups_dir(&state.db_path);
	let stem = state
		.db_path
		.file_stem()
		.and_then(|s| s.to_str())
		.unwrap_or("kinsena");
	let filename = format!("{stem}.manual-{now}.db");
	let dest = dir.join(&filename);
	crate::db::backup::create_backup(&state.db_path, &dest).map_err(AppError::internal)?;
	let size_bytes = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
	Ok((
		StatusCode::CREATED,
		Json(crate::db::backup::BackupInfo {
			filename,
			size_bytes,
			modified_ms: now as u64,
		}),
	))
}

#[utoipa::path(post, path = "/admin/sessions/revoke-all", tag = "auth", security(("bearer_auth" = [])),
responses((status = 200, description = "All non-admin sessions revoked", body = RevokeAllResponse)))]
pub async fn revoke_all_sessions(
	auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<RevokeAllResponse>, AppError> {
	require_owner(&auth)?;
	let revoked = state.auth.revoke_all_user_sessions()?;
	Ok(Json(RevokeAllResponse { revoked }))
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
					"SELECT id, username, role, enabled, COALESCE(banned, 0), COALESCE(ban_reason, '')
					 FROM users WHERE role != 'owner' ORDER BY id",
				)
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| {
					Ok(User {
						id: r.get(0)?,
						username: r.get(1)?,
						role: r.get(2)?,
						enabled: r.get::<_, i64>(3)? != 0,
						banned: r.get::<_, i64>(4)? != 0,
						ban_reason: r.get(5)?,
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
			banned: false,
			ban_reason: String::new(),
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
			let eligible: bool = tx.query_row(
				"SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1 AND role IN ('user','demo'))",
				[id], |row| row.get(0),
			).map_err(|e| e.to_string())?;
			if !eligible {
				return Ok(0);
			}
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
	if permanent {
		state.auth.remove_user_workspace(id);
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
		.map_err(|_| AppError::bad_request("Password must be at least 8 characters"))?;
	if !found {
		return Err(AppError::not_found("Account not found"));
	}
	Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UserStatus {
	enabled: Option<bool>,
	banned: Option<bool>,
	ban_reason: Option<String>,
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
	let reason = input
		.ban_reason
		.map(|r| r.trim().chars().take(200).collect::<String>());
	let changed = state
		.db
		.with_conn(|conn| {
			let tx = conn.transaction().map_err(|e| e.to_string())?;
			let n = match input.banned {
				Some(true) => tx
					.execute(
						"UPDATE users SET enabled = 0, banned = 1, ban_reason = ?1
						 WHERE id = ?2 AND role IN ('user','demo')",
						rusqlite::params![reason.unwrap_or_default(), id],
					)
					.map_err(|e| e.to_string())?,
				Some(false) => tx
					.execute(
						"UPDATE users SET enabled = 1, banned = 0, ban_reason = ''
						 WHERE id = ?1 AND role IN ('user','demo')",
						[id],
					)
					.map_err(|e| e.to_string())?,
				None => {
					let Some(en) = input.enabled else {
						return Ok(0);
					};
					let is_banned: Option<bool> = tx
						.query_row(
							"SELECT COALESCE(banned, 0) FROM users WHERE id = ?1 AND role IN ('user','demo')",
							[id],
							|r| Ok(r.get::<_, i64>(0)? != 0),
						)
						.ok();
					if en && is_banned == Some(true) {
						return Err("BANNED".into());
					}
					tx.execute(
						"UPDATE users SET enabled = ?1 WHERE id = ?2 AND role IN ('user','demo') AND COALESCE(banned, 0) = 0",
						rusqlite::params![en, id],
					)
					.map_err(|e| e.to_string())?
				}
			};
			let revoke = input.banned == Some(true) || input.enabled == Some(false);
			if n > 0 && revoke {
				tx.execute("DELETE FROM sessions WHERE user_id = ?1", [id])
					.map_err(|e| e.to_string())?;
			}
			tx.commit().map_err(|e| e.to_string())?;
			Ok(n)
		})
		.map_err(|e| {
			if e == "BANNED" {
				AppError {
					status: StatusCode::CONFLICT,
					message: "Unban the account before enabling it.".into(),
				}
			} else {
				AppError::internal(e)
			}
		})?;
	if changed == 0 {
		return Err(AppError::not_found("Account not found"));
	}
	Ok(StatusCode::NO_CONTENT)
}
#[utoipa::path(put, path = "/profile/password", tag = "auth", security(("bearer_auth" = [])), request_body = ChangeOwnPasswordInput,
responses((status = 204, description = "Password updated and other sessions revoked")))]
pub async fn change_own_password(
	auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<ChangeOwnPasswordInput>,
) -> Result<StatusCode, AppError> {
	if auth.role == "demo" {
		return Err(AppError {
			status: StatusCode::FORBIDDEN,
			message: "Demo password cannot be changed.".into(),
		});
	}
	if auth.role == "admin" {
		state
			.auth
			.change_owner_password(&input.current_password, &input.new_password, &auth.token)?;
		return Ok(StatusCode::NO_CONTENT);
	}
	let user_id = state
		.auth
		.session_identity(&auth.token)
		.and_then(|(id, _)| id)
		.ok_or_else(|| AppError::unauthorized("Session expired"))?;
	state.auth.change_user_password(
		user_id,
		&input.current_password,
		&input.new_password,
		&auth.token,
	)?;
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
		.routes(routes!(get_server_info))
		.routes(routes!(list_backups_endpoint, create_backup_endpoint))
		.routes(routes!(revoke_all_sessions))
}
