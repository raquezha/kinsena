use crate::db::Db;
use crate::error::AppError;
use axum::extract::FromRequestParts;
use axum::http::header::{AUTHORIZATION, COOKIE, HOST};
use axum::http::request::Parts;
use blake2::{Blake2b, Digest};
use blake2::digest::consts::U32;
use rand::RngCore;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

pub const MIN_PASSPHRASE_CHARS: usize = 16;
pub const MIN_ADMIN_PASSWORD_CHARS: usize = 8;

pub const SESSION_TTL_MS: i64 = 7 * 24 * 3600 * 1000;
pub const DEMO_SESSION_TTL_MS: i64 = 3600 * 1000;
const MAX_FAILURES_PER_WINDOW: usize = 10;
const FAILURE_WINDOW: Duration = Duration::from_secs(60);
const MAX_FAILURE_BUCKETS: usize = 512;

#[derive(Clone)]
pub struct AuthService {
	expected_passphrase_digest: Option<[u8; 32]>,
	db: Db,
	failures: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
	cookie_name: String,
	workspace_dir: Arc<PathBuf>,
	workspaces: Arc<Mutex<HashMap<String, Db>>>,
}

impl AuthService {
	pub fn from_default(db: Db, workspace_dir: PathBuf) -> Self {
		let cookie_name = std::env::var("KINSENA_SESSION_COOKIE")
			.ok()
			.map(|s| s.trim().to_string())
			.filter(|s| !s.is_empty())
			.unwrap_or_else(|| "kinsena_session".to_string());
		Self {
			expected_passphrase_digest: None,
			db,
			failures: Arc::new(Mutex::new(HashMap::new())),
			cookie_name,
			workspace_dir: Arc::new(workspace_dir),
			workspaces: Arc::new(Mutex::new(HashMap::new())),
		}
	}

	pub fn from_password_file(path: &Path, db: Db, workspace_dir: PathBuf) -> Result<Self, String> {
		let raw = std::fs::read_to_string(path)
			.map_err(|e| format!("Cannot read KINSENA_PASSWORD_FILE {}: {e}", path.display()))?;
		let trimmed = raw.trim();
		if trimmed.chars().count() < MIN_PASSPHRASE_CHARS {
			return Err(format!(
				"Passphrase in {} must be at least {MIN_PASSPHRASE_CHARS} characters",
				path.display()
			));
		}
		let cookie_name = std::env::var("KINSENA_SESSION_COOKIE")
			.ok()
			.map(|s| s.trim().to_string())
			.filter(|s| !s.is_empty())
			.unwrap_or_else(|| "kinsena_session".to_string());

		let expected_passphrase_digest: [u8; 32] =
			Blake2b::<U32>::digest(trimmed.as_bytes()).into();

		Ok(Self {
			expected_passphrase_digest: Some(expected_passphrase_digest),
			db,
			failures: Arc::new(Mutex::new(HashMap::new())),
			cookie_name,
			workspace_dir: Arc::new(workspace_dir),
			workspaces: Arc::new(Mutex::new(HashMap::new())),
		})
	}

	pub fn cookie_name(&self) -> &str {
		&self.cookie_name
	}

	pub fn login(&self, candidate: &str) -> Result<String, AppError> {
		self.login_user(None, candidate)
	}

	pub fn owner_username(&self) -> String {
		use rusqlite::OptionalExtension;
		self.db
			.with_conn(|conn| {
				conn.query_row("SELECT username FROM owner_profile WHERE id = 1", [], |r| {
					r.get::<_, String>(0)
				})
				.optional()
				.map_err(|e| e.to_string())
			})
			.ok()
			.flatten()
			.unwrap_or_else(|| "admin".to_string())
	}

	pub fn verify_owner_password(&self, candidate: &str) -> Result<bool, String> {
		use argon2::{Argon2, password_hash::{PasswordHash, PasswordVerifier}};
		use rusqlite::OptionalExtension;

		let stored_hash: Option<String> = self
			.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT password_hash FROM owner_profile WHERE id = 1",
					[],
					|r| r.get::<_, Option<String>>(0),
				)
				.optional()
				.map_err(|e| e.to_string())
			})?
			.flatten()
			.filter(|h| !h.is_empty());

		if let Some(hash) = stored_hash {
			let parsed = PasswordHash::new(&hash).map_err(|e| e.to_string())?;
			return Ok(Argon2::default()
				.verify_password(candidate.trim().as_bytes(), &parsed)
				.is_ok());
		}

		if let Some(expected) = self.expected_passphrase_digest {
			let cand_digest: [u8; 32] = Blake2b::<U32>::digest(candidate.trim().as_bytes()).into();
			return Ok(bool::from(cand_digest.ct_eq(&expected)));
		}

		// Default bootstrap credentials (admin / admin) when neither a saved hash
		// nor KINSENA_PASSWORD_FILE is configured.
		let cand_digest: [u8; 32] = Blake2b::<U32>::digest(candidate.trim().as_bytes()).into();
		let default_digest: [u8; 32] = Blake2b::<U32>::digest(b"admin").into();
		Ok(bool::from(cand_digest.ct_eq(&default_digest)))
	}

	pub fn change_owner_password(
		&self,
		current_password: &str,
		new_password: &str,
		keep_token: &str,
	) -> Result<(), AppError> {
		use argon2::{Argon2, password_hash::{PasswordHasher, SaltString}};

		let new_trimmed = new_password.trim();
		if new_trimmed.chars().count() < MIN_ADMIN_PASSWORD_CHARS {
			return Err(AppError::bad_request(format!(
				"New password must be at least {MIN_ADMIN_PASSWORD_CHARS} characters."
			)));
		}
		if new_trimmed.chars().count() > 256 {
			return Err(AppError::bad_request(
				"New password must be 256 characters or fewer.",
			));
		}
		let valid = self
			.verify_owner_password(current_password)
			.map_err(AppError::internal)?;
		if !valid {
			return Err(AppError::unauthorized("Current password is incorrect."));
		}

		let mut salt_bytes = [0u8; 16];
		rand::rng().fill_bytes(&mut salt_bytes);
		let salt = SaltString::encode_b64(&salt_bytes)
			.map_err(|e| AppError::internal(e.to_string()))?;
		let hash = Argon2::default()
			.hash_password(new_trimmed.as_bytes(), &salt)
			.map_err(|e| AppError::internal(e.to_string()))?
			.to_string();

		let keep_hash = hash_token(keep_token);
		let now = now_ms();
		self.db
			.with_conn(|conn| {
				let tx = conn.transaction().map_err(|e| e.to_string())?;
				tx.execute(
					"UPDATE owner_profile
					 SET password_hash = ?1, must_change_password = 0, updated_at = ?2
					 WHERE id = 1",
					rusqlite::params![hash, now],
				)
				.map_err(|e| e.to_string())?;
				tx.execute(
					"DELETE FROM sessions WHERE user_id IS NULL AND token != ?1",
					[keep_hash],
				)
				.map_err(|e| e.to_string())?;
				tx.commit().map_err(|e| e.to_string())?;
				Ok(())
			})
			.map_err(AppError::internal)
	}

	pub fn change_user_password(
		&self,
		user_id: i64,
		current_password: &str,
		new_password: &str,
		keep_token: &str,
	) -> Result<(), AppError> {
		use argon2::{Argon2, password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString}};

		let new_trimmed = new_password.trim();
		if new_trimmed.chars().count() < MIN_ADMIN_PASSWORD_CHARS {
			return Err(AppError::bad_request(format!(
				"New password must be at least {MIN_ADMIN_PASSWORD_CHARS} characters."
			)));
		}
		if new_trimmed.chars().count() > 256 {
			return Err(AppError::bad_request(
				"New password must be 256 characters or fewer.",
			));
		}
		let stored_hash: String = self
			.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT password_hash FROM users WHERE id = ?1 AND role = 'user'",
					[user_id],
					|r| r.get::<_, String>(0),
				)
				.map_err(|e| e.to_string())
			})
			.map_err(AppError::internal)?;
		let parsed = PasswordHash::new(&stored_hash).map_err(|e| AppError::internal(e.to_string()))?;
		if Argon2::default()
			.verify_password(current_password.trim().as_bytes(), &parsed)
			.is_err()
		{
			return Err(AppError::unauthorized("Current password is incorrect."));
		}

		let mut salt_bytes = [0u8; 16];
		rand::rng().fill_bytes(&mut salt_bytes);
		let salt = SaltString::encode_b64(&salt_bytes)
			.map_err(|e| AppError::internal(e.to_string()))?;
		let hash = Argon2::default()
			.hash_password(new_trimmed.as_bytes(), &salt)
			.map_err(|e| AppError::internal(e.to_string()))?
			.to_string();

		let keep_hash = hash_token(keep_token);
		self.db
			.with_conn(|conn| {
				let tx = conn.transaction().map_err(|e| e.to_string())?;
				tx.execute(
					"UPDATE users SET password_hash = ?1 WHERE id = ?2 AND role = 'user'",
					rusqlite::params![hash, user_id],
				)
				.map_err(|e| e.to_string())?;
				tx.execute(
					"DELETE FROM sessions WHERE user_id = ?1 AND token != ?2",
					rusqlite::params![user_id, keep_hash],
				)
				.map_err(|e| e.to_string())?;
				tx.commit().map_err(|e| e.to_string())?;
				Ok(())
			})
			.map_err(AppError::internal)
	}

	pub fn owner_uses_default_password(&self) -> bool {
		use rusqlite::OptionalExtension;
		if self.expected_passphrase_digest.is_some() {
			return false;
		}
		self.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT password_hash FROM owner_profile WHERE id = 1",
					[],
					|r| r.get::<_, Option<String>>(0),
				)
				.optional()
				.map_err(|e| e.to_string())
			})
			.ok()
			.flatten()
			.flatten()
			.filter(|h| !h.is_empty())
			.is_none()
	}

	pub fn remove_user_workspace(&self, user_id: i64) {
		if let Ok(mut spaces) = self.workspaces.lock() {
			spaces.remove(&format!("user:{user_id}"));
		}
		let base = self.workspace_dir.join(format!("{user_id}.db"));
		for suffix in ["", "-wal", "-shm"] {
			let path = if suffix.is_empty() {
				base.clone()
			} else {
				PathBuf::from(format!("{}{suffix}", base.display()))
			};
			let _ = std::fs::remove_file(path);
		}
	}

	pub fn demo_enabled(&self) -> bool {
		use rusqlite::OptionalExtension;
		self.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT demo_enabled FROM server_settings WHERE id = 1",
					[],
					|r| r.get::<_, i64>(0),
				)
				.optional()
				.map_err(|e| e.to_string())
			})
			.ok()
			.flatten()
			.map(|v| v != 0)
			.unwrap_or(true)
	}

	pub fn server_name(&self) -> String {
		use rusqlite::OptionalExtension;
		self.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT COALESCE(NULLIF(TRIM(server_name), ''), 'Kinsena') FROM server_settings WHERE id = 1",
					[],
					|r| r.get::<_, String>(0),
				)
				.optional()
				.map_err(|e| e.to_string())
			})
			.ok()
			.flatten()
			.unwrap_or_else(|| "Kinsena".to_string())
	}

	pub fn default_currency(&self) -> String {
		use rusqlite::OptionalExtension;
		self.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT COALESCE(NULLIF(TRIM(default_currency), ''), 'PHP') FROM server_settings WHERE id = 1",
					[],
					|r| r.get::<_, String>(0),
				)
				.optional()
				.map_err(|e| e.to_string())
			})
			.ok()
			.flatten()
			.unwrap_or_else(|| "PHP".to_string())
	}

	pub fn server_limits(&self) -> (i64, usize, usize, bool) {
		use rusqlite::OptionalExtension;
		self.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT COALESCE(session_ttl_days, 7), COALESCE(max_failed_logins, 10),
					        COALESCE(max_demo_sessions, 32), COALESCE(maintenance_mode, 0)
					 FROM server_settings WHERE id = 1",
					[],
					|r| {
						Ok((
							r.get::<_, i64>(0)?.clamp(1, 365),
							r.get::<_, i64>(1)?.clamp(3, 100) as usize,
							r.get::<_, i64>(2)?.clamp(1, 200) as usize,
							r.get::<_, i64>(3)? != 0,
						))
					},
				)
				.optional()
				.map_err(|e| e.to_string())
			})
			.ok()
			.flatten()
			.unwrap_or((7, MAX_FAILURES_PER_WINDOW, 32, false))
	}

	pub fn revoke_all_user_sessions(&self) -> Result<usize, AppError> {
		if let Ok(mut spaces) = self.workspaces.lock() {
			spaces.retain(|k, _| !k.starts_with("demo:"));
		}
		self.db
			.with_conn(|conn| {
				conn.execute("DELETE FROM sessions WHERE user_id IS NOT NULL", [])
					.map_err(|e| e.to_string())
			})
			.map_err(AppError::internal)
	}

	pub fn login_user(&self, username: Option<&str>, candidate: &str) -> Result<String, AppError> {
		let configured_owner = self.owner_username();
		let owner_login = username
			.map(|u| u.trim().is_empty() || u.trim().eq_ignore_ascii_case(&configured_owner))
			.unwrap_or(true);
		let bucket = if owner_login {
			"owner".to_string()
		} else {
			username.unwrap_or("").trim().to_lowercase()
		};
		let (_, max_failures, _, _) = self.server_limits();
		if self.is_rate_limited(&bucket, max_failures) {
			return Err(AppError::too_many_requests(
				"Too many failed sign-in attempts. Wait a minute and try again.",
			));
		}

		let account = if owner_login {
			None
		} else {
			self.db
				.with_conn(|conn| {
					use rusqlite::OptionalExtension;
					conn.query_row(
						"SELECT id, role, COALESCE(banned, 0), enabled FROM users WHERE username = ?1 AND role IN ('user', 'demo')",
						[username.unwrap().trim()],
						|r| {
							Ok((
								r.get::<_, i64>(0)?,
								r.get::<_, String>(1)?,
								r.get::<_, i64>(2)? != 0,
								r.get::<_, i64>(3)? != 0,
							))
						},
					)
					.optional()
					.map_err(|e| e.to_string())
				})
				.map_err(AppError::internal)?
		};
		let matches = if owner_login {
			self.verify_owner_password(candidate)
				.map_err(AppError::internal)?
		} else if account.is_some() {
			crate::accounts::verify_password_any_status(&self.db, username.unwrap(), candidate)
				.map_err(AppError::internal)?
		} else {
			crate::accounts::verify_unknown(candidate).map_err(AppError::internal)?;
			false
		};

		if !matches {
			self.record_failure(&bucket);
			return Err(AppError::unauthorized("Wrong passphrase"));
		}

		let account = if let Some((id, role, banned, enabled)) = account {
			if banned {
				return Err(AppError {
					status: axum::http::StatusCode::FORBIDDEN,
					message: "This account has been banned.".into(),
				});
			}
			if !enabled {
				return Err(AppError::unauthorized("Wrong passphrase"));
			}
			if role == "demo" && !self.demo_enabled() {
				return Err(AppError {
					status: axum::http::StatusCode::FORBIDDEN,
					message: "Demo access is disabled by the server administrator.".into(),
				});
			}
			Some((id, role))
		} else {
			None
		};

		self.reset_failures(&bucket);
		self.issue_session(account)
	}

	pub fn login_demo(&self) -> Result<String, AppError> {
		use rusqlite::OptionalExtension;
		if !self.demo_enabled() {
			return Err(AppError {
				status: axum::http::StatusCode::FORBIDDEN,
				message: "Demo access is disabled by the server administrator.".into(),
			});
		}
		let demo_id = self
			.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT id FROM users WHERE role = 'demo' AND enabled = 1 AND COALESCE(banned, 0) = 0 ORDER BY id ASC LIMIT 1",
					[],
					|row| row.get::<_, i64>(0),
				)
				.optional()
				.map_err(|e| e.to_string())
			})
			.map_err(AppError::internal)?;
		let demo_id = match demo_id {
			Some(id) => id,
			None => {
				let any_demo = self
					.db
					.with_conn(|conn| {
						conn.query_row(
							"SELECT EXISTS(SELECT 1 FROM users WHERE role = 'demo')",
							[],
							|row| row.get::<_, bool>(0),
						)
						.map_err(|e| e.to_string())
					})
					.map_err(AppError::internal)?;
				if any_demo {
					return Err(AppError {
						status: axum::http::StatusCode::FORBIDDEN,
						message: "Demo access is disabled by the server administrator.".into(),
					});
				}
				let mut pw_bytes = [0u8; 24];
				rand::rng().fill_bytes(&mut pw_bytes);
				let pw = pw_bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
				crate::accounts::create_user(&self.db, "demo", &pw, "demo", now_ms())
					.map_err(AppError::internal)?
			}
		};
		self.issue_session(Some((demo_id, "demo".into())))
	}

	pub fn session_identity(&self, token: &str) -> Option<(Option<i64>, String)> {
		use rusqlite::OptionalExtension;
		let token_hash = hash_token(token);
		self.db.with_conn(|conn| {
            conn.query_row(
                "SELECT s.user_id, COALESCE(u.role, 'admin') FROM sessions s LEFT JOIN users u ON u.id = s.user_id WHERE s.token = ?1 AND s.expires_at > ?2 AND (s.user_id IS NULL OR (u.enabled = 1 AND COALESCE(u.banned, 0) = 0 AND u.role IN ('user', 'demo')))",
                rusqlite::params![token_hash, now_ms()], |row| Ok((row.get(0)?, row.get(1)?))
            ).optional().map_err(|e| e.to_string())
        }).ok().flatten()
	}

	pub fn is_valid_session(&self, token: &str) -> bool {
		let Some((id, role)) = self.session_identity(token) else {
			return false;
		};
		role != "demo"
			|| self
				.workspaces
				.lock()
				.map(|w| w.contains_key(&format!("demo:{}", hash_token(token))))
				.unwrap_or(false)
				&& id.is_some()
	}

	pub fn workspace(&self, token: &str) -> Result<(Db, String, String), AppError> {
		let (id, role) = self
			.session_identity(token)
			.ok_or_else(|| AppError::unauthorized("Session expired or invalid"))?;
		let Some(id) = id else {
			return Ok((self.db.clone(), "owner".into(), role));
		};
		let key = if role == "demo" {
			format!("demo:{}", hash_token(token))
		} else {
			format!("user:{id}")
		};
		let mut workspaces = self
			.workspaces
			.lock()
			.map_err(|_| AppError::internal("Workspace lock unavailable"))?;
		if let Some(db) = workspaces.get(&key) {
			return Ok((db.clone(), key, role));
		}
		if role == "demo" {
			return Err(AppError::unauthorized("Demo session expired"));
		}
		std::fs::create_dir_all(self.workspace_dir.as_ref())
			.map_err(|e| AppError::internal(e.to_string()))?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			std::fs::set_permissions(
				self.workspace_dir.as_ref(),
				std::fs::Permissions::from_mode(0o700),
			)
			.map_err(|e| AppError::internal(e.to_string()))?;
		}
		let path = self.workspace_dir.join(format!("{id}.db"));
		let initialized = self
			.db
			.with_conn(|conn| {
				conn.query_row(
					"SELECT workspace_initialized FROM users WHERE id = ?1",
					[id],
					|row| row.get::<_, i64>(0),
				)
				.map_err(|e| e.to_string())
			})
			.map_err(AppError::internal)?
			!= 0;
		if initialized && !path.exists() {
			return Err(AppError::internal(
				"User database is missing. Restore it from backup.",
			));
		}
		let db = Db::open(&path).map_err(AppError::internal)?;
		if !initialized {
			let cur = self.default_currency();
			let _ = db.with_conn(|conn| {
				conn.execute("UPDATE settings SET currency = ?1 WHERE id = 1", [cur])
					.map_err(|e| e.to_string())
			});
		}
		self.db
			.with_conn(|conn| {
				conn.execute(
					"UPDATE users SET workspace_initialized = 1 WHERE id = ?1",
					[id],
				)
				.map_err(|e| e.to_string())?;
				Ok(())
			})
			.map_err(AppError::internal)?;
		workspaces.insert(key.clone(), db.clone());
		Ok((db, key, role))
	}

	pub fn reset_demo(&self, token: &str) -> Result<(), AppError> {
		let (_, role) = self
			.session_identity(token)
			.ok_or_else(|| AppError::unauthorized("Session expired"))?;
		if role != "demo" {
			return Err(AppError {
				status: axum::http::StatusCode::FORBIDDEN,
				message: "Demo access required".into(),
			});
		}
		let db = Db::in_memory().map_err(AppError::internal)?;
		seed_demo(&db).map_err(AppError::internal)?;
		let mut map = self
			.workspaces
			.lock()
			.map_err(|_| AppError::internal("Workspace unavailable"))?;
		let key = format!("demo:{}", hash_token(token));
		if !map.contains_key(&key) {
			return Err(AppError::unauthorized("Demo session expired"));
		}
		map.insert(key, db);
		Ok(())
	}

	pub fn revoke_session(&self, token: &str) -> Result<(), AppError> {
		if token.is_empty() {
			return Ok(());
		}
		let token_hash = hash_token(token);
		if let Ok(mut workspaces) = self.workspaces.lock() {
			workspaces.remove(&format!("demo:{token_hash}"));
		}
		self.db
			.with_conn(|conn| {
				conn.execute("DELETE FROM sessions WHERE token = ?1", [token_hash])
					.map_err(|e| e.to_string())?;
				Ok(())
			})
			.map_err(AppError::internal)
	}

	fn issue_session(&self, account: Option<(i64, String)>) -> Result<String, AppError> {
		let mut bytes = [0u8; 32];
		rand::rng().fill_bytes(&mut bytes);
		let token = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
		let token_hash = hash_token(&token);
		let now = now_ms();
		let (session_ttl_days, _, max_demo_sessions, _) = self.server_limits();
		let is_demo = account.as_ref().is_some_and(|(_, role)| role == "demo");
		let expires_at = now + if is_demo {
			DEMO_SESSION_TTL_MS
		} else {
			session_ttl_days * 24 * 3600 * 1000
		};

		self.db
			.with_conn(|conn| {
				conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", [now])
					.map_err(|e| e.to_string())?;
				conn.execute(
					"INSERT INTO sessions (token, expires_at, user_id) VALUES (?1, ?2, ?3)",
					rusqlite::params![token_hash, expires_at, account.as_ref().map(|(id, _)| *id)],
				)
				.map_err(|e| e.to_string())?;
				Ok(())
			})
			.map_err(AppError::internal)?;

		if account.as_ref().is_some_and(|(_, role)| role == "demo") {
			let setup = (|| -> Result<(), AppError> {
				// Serialize cleanup and insertion so simultaneous logins cannot evict
				// each other's newly created in-memory workspaces.
				let mut spaces = self
					.workspaces
					.lock()
					.map_err(|_| AppError::internal("Workspace lock unavailable"))?;
				let active = self.db.with_conn(|conn| {
                    let mut stmt = conn.prepare("SELECT s.token FROM sessions s JOIN users u ON u.id = s.user_id WHERE u.role = 'demo' AND u.enabled = 1 AND s.expires_at > ?1").map_err(|e| e.to_string())?;
                    let rows = stmt.query_map([now], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
                    rows.collect::<Result<std::collections::HashSet<_>,_>>().map_err(|e| e.to_string())
                }).map_err(AppError::internal)?;
				spaces.retain(|key, _| {
					key.strip_prefix("demo:")
						.map(|t| active.contains(t))
						.unwrap_or(true)
				});
				if spaces.keys().filter(|key| key.starts_with("demo:")).count() >= max_demo_sessions {
					return Err(AppError::too_many_requests(
						"Demo is busy. Please try again later.",
					));
				}
				let db = Db::in_memory().map_err(AppError::internal)?;
				seed_demo(&db).map_err(AppError::internal)?;
				spaces.insert(format!("demo:{token_hash}"), db);
				Ok(())
			})();
			if let Err(error) = setup {
				self.revoke_session(&token)?;
				return Err(error);
			}
		}

		Ok(token)
	}

	fn is_rate_limited(&self, bucket: &str, max_failures: usize) -> bool {
		let Ok(mut guard) = self.failures.lock() else {
			return false;
		};
		if let Some(queue) = guard.get_mut(bucket) {
			prune_failures(queue);
			let limited = queue.len() >= max_failures;
			if queue.is_empty() {
				guard.remove(bucket);
			}
			return limited;
		}
		false
	}

	fn record_failure(&self, bucket: &str) {
		if let Ok(mut guard) = self.failures.lock() {
			if guard.len() >= MAX_FAILURE_BUCKETS && !guard.contains_key(bucket) {
				guard.retain(|_, q| {
					prune_failures(q);
					!q.is_empty()
				});
			}
			if guard.len() < MAX_FAILURE_BUCKETS || guard.contains_key(bucket) {
				let queue = guard.entry(bucket.to_string()).or_default();
				prune_failures(queue);
				queue.push_back(Instant::now());
			}
		}
	}

	fn reset_failures(&self, bucket: &str) {
		if let Ok(mut guard) = self.failures.lock() {
			guard.remove(bucket);
		}
	}
}

fn prune_failures(queue: &mut VecDeque<Instant>) {
	let cutoff = Instant::now() - FAILURE_WINDOW;
	while let Some(front) = queue.front() {
		if *front < cutoff {
			queue.pop_front();
		} else {
			break;
		}
	}
}

pub fn hash_token(token: &str) -> String {
	let digest = Blake2b::<U32>::digest(token.as_bytes());
	digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn now_ms() -> i64 {
	SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.unwrap_or_default()
		.as_millis() as i64
}

pub fn extract_token_from_parts(parts: &Parts, cookie_name: &str) -> Option<String> {
	if let Some(auth) = parts
		.headers
		.get(AUTHORIZATION)
		.and_then(|v| v.to_str().ok())
		&& let Some(token) = auth.strip_prefix("Bearer ").map(str::trim)
		&& !token.is_empty()
	{
		return Some(token.to_string());
	}

	if let Some(cookie_hdr) = parts.headers.get(COOKIE).and_then(|v| v.to_str().ok()) {
		for pair in cookie_hdr.split(';') {
			let trimmed = pair.trim();
			if let Some((name, val)) = trimmed.split_once('=')
				&& name.trim() == cookie_name
				&& !val.trim().is_empty()
			{
				return Some(val.trim().to_string());
			}
		}
	}
	None
}

pub fn needs_secure_cookie(parts: &Parts) -> bool {
	if std::env::var("KINSENA_COOKIE_SECURE").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true")) {
		return true;
	}
	if std::env::var("KINSENA_INSECURE_HTTP").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true")) {
		return false;
	}
	let host = parts
		.headers
		.get(HOST)
		.and_then(|v| v.to_str().ok())
		.unwrap_or("")
		.to_lowercase();
	let hostname = if host.starts_with('[') {
		host.split(']')
			.next()
			.map(|s| format!("{s}]"))
			.unwrap_or(host)
	} else {
		host.split(':').next().unwrap_or("").to_string()
	};
	!matches!(hostname.as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

#[derive(Clone)]
pub struct AuthSession {
	pub token: String,
	pub db: Db,
	pub workspace: String,
	pub role: String,
}

impl FromRequestParts<crate::state::AppState> for AuthSession {
	type Rejection = AppError;

	async fn from_request_parts(
		parts: &mut Parts,
		state: &crate::state::AppState,
	) -> Result<Self, Self::Rejection> {
		let token = extract_token_from_parts(parts, state.auth.cookie_name())
			.ok_or_else(|| AppError::unauthorized("Authentication required"))?;
		let (db, workspace, role) = state.auth.workspace(&token)?;
		Ok(Self {
			token,
			db,
			workspace,
			role,
		})
	}
}

fn seed_demo(db: &Db) -> Result<(), String> {
	use chrono::Datelike;

	let today = chrono::Local::now().date_naive();
	let now = now_ms();

	let last_day_of_month = |year: i32, month: u32| -> u32 {
		let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
		chrono::NaiveDate::from_ymd_opt(ny, nm, 1)
			.unwrap()
			.pred_opt()
			.unwrap()
			.day()
	};

	db.with_conn(|conn| {
		// Destinations for routing.
		let mut dest_ids: HashMap<&str, i64> = HashMap::new();
		for (name, kind, opening) in [
			("BDO", "ACCOUNT", 3500000_i64),
			("GCash", "ACCOUNT", 450000_i64),
			("Pag-IBIG", "ACCOUNT", 1800000_i64),
			("Meralco", "BILLER", 0_i64),
			("DCTV", "BILLER", 0_i64),
		] {
			conn.execute(
				"INSERT INTO destinations (name, kind, opening_balance, created_at) VALUES (?1, ?2, ?3, ?4)",
				rusqlite::params![name, kind, opening, now],
			)
			.map_err(|e| e.to_string())?;
			dest_ids.insert(name, conn.last_insert_rowid());
		}

		// Recurring templates for routing.
		let template_defs = [
			("Rent", 1200000_i64, "BEFORE_DUE", "BDO", "home"),
			("Electricity", 250000_i64, "BEFORE_DUE", "Meralco", "zap"),
			("Internet", 150000_i64, "BEFORE_DUE", "DCTV", "wifi"),
			("Credit card", 600000_i64, "BEFORE_DUE", "BDO", "credit-card"),
			("Emergency savings", 800000_i64, "EVERY", "Pag-IBIG", "piggy-bank"),
		];
		let mut tmpl_ids: Vec<i64> = Vec::new();
		for (name, amount, fund_from, dest_name, icon) in template_defs {
			let dest_id = dest_ids.get(dest_name).copied();
			conn.execute(
				"INSERT INTO template_items (name, default_amount, fund_from, destination_id, is_active, icon, is_archived, created_at)
				 VALUES (?1, ?2, ?3, ?4, 1, ?5, 0, ?6)",
				rusqlite::params![name, amount, fund_from, dest_id, icon, now],
			)
			.map_err(|e| e.to_string())?;
			tmpl_ids.push(conn.last_insert_rowid());
		}

		// Generate 3 years of historical semi-monthly paydays before today.
		let mut y = today.year() - 3;
		let mut m = today.month();
		let mut idx = 0usize;
		let mut last_year_with_13th: Option<i32> = None;

		loop {
			if (y, m) > (today.year(), today.month()) {
				break;
			}
			let end_day = last_day_of_month(y, m).min(30);
			for (slot, pay_day, cadence) in [(0usize, 15u32, "MID_MONTH"), (1usize, end_day, "MONTH_END")] {
				let Some(date) = chrono::NaiveDate::from_ymd_opt(y, m, pay_day) else {
					continue;
				};
				if date >= today {
					continue;
				}
				let iso = date.format("%Y-%m-%d").to_string();
				let title = format!("{} {}", date.format("%B"), pay_day);

				// Gradual salary progression across 3 years (in centavos per half-month).
				let months_ago = (today.year() - y) * 12 + (today.month() as i32 - m as i32);
				let basic: i64 = if months_ago > 24 {
					2100000 // ₱42k/mo
				} else if months_ago > 12 {
					2400000 // ₱48k/mo
				} else {
					2750000 // ₱55k/mo
				};

				let sss: i64 = 56250;
				let philhealth: i64 = 52500;
				let pagibig: i64 = 10000;
				let tax: i64 = if months_ago > 24 {
					145000
				} else if months_ago > 12 {
					185000
				} else {
					235000
				};
				// Add realistic occasional lateness deductions with exact minutes for Insights.
				let late_mins: Option<i64> = match idx % 5 {
					1 => Some(12),
					3 => Some(28),
					_ => None,
				};
				let late_amt: i64 = late_mins.unwrap_or(0) * 150; // ₱1.50/min in centavos

				let mut lines = vec![
					serde_json::json!({"label":"Basic Pay","amount":basic,"kind":"EARNING"}),
					serde_json::json!({"label":"SSS","amount":sss,"kind":"DEDUCTION"}),
					serde_json::json!({"label":"PhilHealth","amount":philhealth,"kind":"DEDUCTION"}),
					serde_json::json!({"label":"Pag-IBIG","amount":pagibig,"kind":"DEDUCTION"}),
					serde_json::json!({"label":"Withholding Tax","amount":tax,"kind":"DEDUCTION"}),
				];
				if let Some(mins) = late_mins {
					lines.push(serde_json::json!({
						"label":"Late",
						"amount":late_amt,
						"kind":"DEDUCTION",
						"minutes":mins
					}));
				}
				let total_deductions = sss + philhealth + pagibig + tax + late_amt;
				let net_salary = basic - total_deductions;
				let breakdown_json = serde_json::to_string(&lines).map_err(|e| e.to_string())?;

				let is_december_13th = m == 12 && slot == 0 && last_year_with_13th != Some(y);
				let thirteenth_amt = if is_december_13th {
					last_year_with_13th = Some(y);
					basic * 2 // Full month basic pay
				} else {
					0
				};
				let received = net_salary + thirteenth_amt;
				let closed_ms = date
					.and_hms_opt(18, 0, 0)
					.map(|dt| dt.and_utc().timestamp_millis())
					.unwrap_or(now);

				conn.execute(
					"INSERT INTO paydays (title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, is_closed, currency, created_at)
					 VALUES (?1, ?2, ?3, ?3, ?4, ?4, ?3, 1, 'PHP', ?5)",
					rusqlite::params![title, cadence, iso, received, closed_ms],
				)
				.map_err(|e| e.to_string())?;
				let pid = conn.last_insert_rowid();

				conn.execute(
					"INSERT INTO payday_incomes (payday_id, amount, source, note, received_at, gross_amount, breakdown_json, created_at)
					 VALUES (?1, ?2, 'SALARY', 'Monthly salary', ?3, ?4, ?5, ?6)",
					rusqlite::params![pid, net_salary, iso, basic, breakdown_json, closed_ms],
				)
				.map_err(|e| e.to_string())?;

				if is_december_13th {
					conn.execute(
						"INSERT INTO payday_incomes (payday_id, amount, source, note, received_at, gross_amount, created_at)
						 VALUES (?1, ?2, 'OTHER', '13th Month Pay', ?3, ?2, ?4)",
						rusqlite::params![pid, thirteenth_amt, iso, closed_ms],
					)
					.map_err(|e| e.to_string())?;
				}

				// Route items on each historical payday.
				let route_rows: Vec<(usize, &str, i64, &str, &str, &str)> = if slot == 0 {
					vec![
						(0, "Rent", 600000, "BDO", "FULL", "home"),
						(1, "Electricity", 220000 + ((idx % 4) as i64 * 15000), "Meralco", "FULL", "zap"),
						(4, "Emergency savings", 400000, "Pag-IBIG", "FULL", "piggy-bank"),
					]
				} else {
					vec![
						(0, "Rent", 600000, "BDO", "FULL", "home"),
						(2, "Internet", 150000, "DCTV", "FULL", "wifi"),
						(3, "Credit card", 350000 + ((idx % 3) as i64 * 50000), "BDO", if idx.is_multiple_of(7) { "MIN" } else { "FULL" }, "credit-card"),
						(4, "Emergency savings", 400000, "Pag-IBIG", "FULL", "piggy-bank"),
					]
				};
				for (order, (t_idx, name, amt, dest_name, decision, icon)) in route_rows.into_iter().enumerate() {
					let dest_id = dest_ids.get(dest_name).copied();
					let tmpl_id = tmpl_ids.get(t_idx).copied();
					let chosen = if decision == "MIN" { amt / 2 } else { amt };
					conn.execute(
						"INSERT INTO route_items (payday_id, destination_id, name, full_amount, minimum_amount, chosen_amount, decision, is_done, sort_order, template_id, icon)
						 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9, ?10)",
						rusqlite::params![pid, dest_id, name, amt, amt / 2, chosen, decision, order as i64, tmpl_id, icon],
					)
					.map_err(|e| e.to_string())?;
				}
				idx += 1;
			}

			if m == 12 {
				y += 1;
				m = 1;
			} else {
				m += 1;
			}
		}

		// Active current payday with payslip breakdown, routing, and everyday spending.
		let day = today.format("%Y-%m-%d").to_string();
		let active_gross = 5500000_i64;
		let active_lines = serde_json::json!([
			{"label":"Basic Pay","amount":active_gross,"kind":"EARNING"},
			{"label":"SSS","amount":112500,"kind":"DEDUCTION"},
			{"label":"PhilHealth","amount":105000,"kind":"DEDUCTION"},
			{"label":"Pag-IBIG","amount":20000,"kind":"DEDUCTION"},
			{"label":"Withholding Tax","amount":258000,"kind":"DEDUCTION"},
			{"label":"Late","amount":4500,"kind":"DEDUCTION","minutes":30}
		])
		.to_string();

		conn.execute(
			"INSERT INTO paydays (title, cadence, scheduled_date, pay_date, expected_amount, received_amount, currency, created_at)
			 VALUES ('Sample payday', 'OTHER', ?1, ?1, 5000000, 5000000, 'PHP', ?2)",
			rusqlite::params![day, now],
		)
		.map_err(|e| e.to_string())?;
		let id = conn.last_insert_rowid();
		conn.execute(
			"INSERT INTO payday_incomes (payday_id, amount, source, note, received_at, gross_amount, breakdown_json, created_at)
			 VALUES (?1, 5000000, 'SALARY', 'Current salary', ?2, ?3, ?4, ?5)",
			rusqlite::params![id, day, active_gross, active_lines, now],
		)
		.map_err(|e| e.to_string())?;

		let end = (today + chrono::Duration::days(15))
			.format("%Y-%m-%d")
			.to_string();
		conn.execute(
			"INSERT INTO spending_budgets (name, amount, currency, start_date, end_date, created_at, payday_id)
			 VALUES ('Everyday spending', 1200000, 'PHP', ?1, ?2, ?3, ?4)",
			rusqlite::params![day, end, now, id],
		)
		.map_err(|e| e.to_string())?;
		let budget_id = conn.last_insert_rowid();
		for (category, merchant, amount) in [
			("Food", "Coffee", 18000),
			("Transport", "Grab", 32000),
			("Groceries", "Market", 125000),
		] {
			conn.execute(
				"INSERT INTO transactions (type, amount, budget_id, category, merchant, source, occurred_on, created_at, updated_at)
				 VALUES ('EXPENSE', ?1, ?2, ?3, ?4, 'MANUAL', ?5, ?6, ?6)",
				rusqlite::params![amount, budget_id, category, merchant, day, now],
			)
			.map_err(|e| e.to_string())?;
		}
		for (order, (name, amount, dest_name, icon)) in [
			("Rent", 1200000, "BDO", "home"),
			("Electricity", 250000, "Meralco", "zap"),
			("Savings", 1000000, "Pag-IBIG", "piggy-bank"),
		]
		.into_iter()
		.enumerate()
		{
			let dest_id = dest_ids.get(dest_name).copied();
			conn.execute(
				"INSERT INTO route_items (payday_id, destination_id, name, full_amount, chosen_amount, decision, is_done, sort_order, icon)
				 VALUES (?1, ?2, ?3, ?4, ?4, 'FULL', 0, ?5, ?6)",
				rusqlite::params![id, dest_id, name, amount, order as i64, icon],
			)
			.map_err(|e| e.to_string())?;
		}
		Ok(())
	})
}

#[cfg(test)]
mod tests {
	use super::needs_secure_cookie;
	use axum::http::header::HOST;
	use axum::http::Request;

	fn parts_with_host(host: &str) -> axum::http::request::Parts {
		let (parts, _) = Request::builder()
			.uri("/api/v1/auth/login")
			.header(HOST, host)
			.body(())
			.unwrap()
			.into_parts();
		parts
	}

	#[test]
	fn secure_cookie_only_skips_loopback_by_default() {
		assert!(!needs_secure_cookie(&parts_with_host("localhost:8080")));
		assert!(!needs_secure_cookie(&parts_with_host("127.0.0.1:8080")));
		assert!(!needs_secure_cookie(&parts_with_host("[::1]:8080")));
		assert!(needs_secure_cookie(&parts_with_host("example.com")));
		assert!(needs_secure_cookie(&parts_with_host("100.64.0.1:8080")));
	}
}
