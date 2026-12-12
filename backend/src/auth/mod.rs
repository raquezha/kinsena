use crate::db::Db;
use crate::error::AppError;
use axum::extract::FromRequestParts;
use axum::http::header::{AUTHORIZATION, COOKIE, HOST};
use axum::http::request::Parts;
use rand::RngCore;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

pub const MIN_PASSPHRASE_CHARS: usize = 16;
pub const SESSION_TTL_MS: i64 = 7 * 24 * 3600 * 1000;
const MAX_FAILURES_PER_WINDOW: usize = 10;
const FAILURE_WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct AuthService {
	expected_passphrase: Arc<Vec<u8>>,
	db: Db,
	failures: Arc<Mutex<VecDeque<Instant>>>,
	cookie_name: String,
}

impl AuthService {
	pub fn from_password_file(path: &Path, db: Db) -> Result<Self, String> {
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

		Ok(Self {
			expected_passphrase: Arc::new(trimmed.as_bytes().to_vec()),
			db,
			failures: Arc::new(Mutex::new(VecDeque::new())),
			cookie_name,
		})
	}

	pub fn cookie_name(&self) -> &str {
		&self.cookie_name
	}

	pub fn login(&self, candidate: &str) -> Result<String, AppError> {
		if self.is_rate_limited() {
			return Err(AppError::too_many_requests(
				"Too many failed sign-in attempts. Wait a minute and try again.",
			));
		}

		let cand_bytes = candidate.trim().as_bytes();
		let expected = &self.expected_passphrase;
		let matches = cand_bytes.len() == expected.len()
			&& bool::from(cand_bytes.ct_eq(expected.as_slice()));

		if !matches {
			self.record_failure();
			return Err(AppError::unauthorized("Wrong passphrase"));
		}

		self.reset_failures();
		self.issue_session()
	}

	pub fn is_valid_session(&self, token: &str) -> bool {
		if token.is_empty() {
			return false;
		}
		let now = now_ms();
		self.db
			.with_conn(|conn| {
				let mut stmt = conn
					.prepare("SELECT expires_at FROM sessions WHERE token = ?1")
					.map_err(|e| e.to_string())?;
				let mut rows = stmt.query([token]).map_err(|e| e.to_string())?;
				let Some(row) = rows.next().map_err(|e| e.to_string())? else {
					return Ok(false);
				};
				let expires_at: i64 = row.get(0).map_err(|e| e.to_string())?;
				drop(rows);
				drop(stmt);
				if expires_at > now {
					return Ok(true);
				}
				conn.execute("DELETE FROM sessions WHERE token = ?1", [token])
					.map_err(|e| e.to_string())?;
				Ok(false)
			})
			.unwrap_or(false)
	}

	pub fn revoke_session(&self, token: &str) -> Result<(), AppError> {
		if token.is_empty() {
			return Ok(());
		}
		self.db
			.with_conn(|conn| {
				conn.execute("DELETE FROM sessions WHERE token = ?1", [token])
					.map_err(|e| e.to_string())?;
				Ok(())
			})
			.map_err(AppError::internal)
	}

	fn issue_session(&self) -> Result<String, AppError> {
		let mut bytes = [0u8; 32];
		rand::rng().fill_bytes(&mut bytes);
		let token = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
		let now = now_ms();
		let expires_at = now + SESSION_TTL_MS;

		self.db
			.with_conn(|conn| {
				conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", [now])
					.map_err(|e| e.to_string())?;
				conn.execute(
					"INSERT INTO sessions (token, expires_at) VALUES (?1, ?2)",
					rusqlite::params![token, expires_at],
				)
				.map_err(|e| e.to_string())?;
				Ok(())
			})
			.map_err(AppError::internal)?;

		Ok(token)
	}

	fn is_rate_limited(&self) -> bool {
		let Ok(mut guard) = self.failures.lock() else {
			return false;
		};
		prune_failures(&mut guard);
		guard.len() >= MAX_FAILURES_PER_WINDOW
	}

	fn record_failure(&self) {
		if let Ok(mut guard) = self.failures.lock() {
			prune_failures(&mut guard);
			guard.push_back(Instant::now());
		}
	}

	fn reset_failures(&self) {
		if let Ok(mut guard) = self.failures.lock() {
			guard.clear();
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

pub fn now_ms() -> i64 {
	SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.unwrap_or_default()
		.as_millis() as i64
}

pub fn extract_token_from_parts(parts: &Parts, cookie_name: &str) -> Option<String> {
	if let Some(auth) = parts.headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok())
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
	let host = parts
		.headers
		.get(HOST)
		.and_then(|v| v.to_str().ok())
		.unwrap_or("")
		.to_lowercase();
	let hostname = if host.starts_with('[') {
		host.split(']').next().map(|s| format!("{s}]")).unwrap_or(host)
	} else {
		host.split(':').next().unwrap_or("").to_string()
	};
	if matches!(hostname.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
		return false;
	}
	!is_tailnet_ipv4(&hostname)
}

fn is_tailnet_ipv4(hostname: &str) -> bool {
	let parts: Vec<&str> = hostname.split('.').collect();
	if parts.len() != 4 || parts[0] != "100" {
		return false;
	}
	matches!(parts[1].parse::<u8>(), Ok(64..=127))
}

#[derive(Clone, Debug)]
pub struct AuthSession {
	pub token: String,
}

impl FromRequestParts<crate::state::AppState> for AuthSession {
	type Rejection = AppError;

	async fn from_request_parts(
		parts: &mut Parts,
		state: &crate::state::AppState,
	) -> Result<Self, Self::Rejection> {
		let token = extract_token_from_parts(parts, state.auth.cookie_name())
			.ok_or_else(|| AppError::unauthorized("Authentication required"))?;
		if !state.auth.is_valid_session(&token) {
			return Err(AppError::unauthorized("Session expired or invalid"));
		}
		Ok(Self { token })
	}
}
