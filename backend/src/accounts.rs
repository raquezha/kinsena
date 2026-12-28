//! Account credentials are stored separately from financial records.
//! This module does not enable multi-user access on its own.

use crate::auth::MIN_ADMIN_PASSWORD_CHARS;
use crate::db::Db;
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use rusqlite::{OptionalExtension, params};

/// Check an enabled account. No financial session is issued here.
pub fn verify_password(db: &Db, username: &str, password: &str) -> Result<bool, String> {
	let hash = db.with_conn(|conn| {
		conn.query_row(
			"SELECT password_hash FROM users WHERE username = ?1 AND enabled = 1",
			[username.trim()],
			|row| row.get::<_, String>(0),
		)
		.optional()
		.map_err(|e| e.to_string())
	})?;
	let Some(hash) = hash else { return Ok(false) };
	let parsed = PasswordHash::new(&hash).map_err(|e| e.to_string())?;
	Ok(Argon2::default()
		.verify_password(password.as_bytes(), &parsed)
		.is_ok())
}

/// Verifies password regardless of enabled/banned flags so login can return 403 only after proof.
pub fn verify_password_any_status(db: &Db, username: &str, password: &str) -> Result<bool, String> {
	let hash = db.with_conn(|conn| {
		conn.query_row(
			"SELECT password_hash FROM users WHERE username = ?1",
			[username.trim()],
			|row| row.get::<_, String>(0),
		)
		.optional()
		.map_err(|e| e.to_string())
	})?;
	let Some(hash) = hash else { return Ok(false) };
	let parsed = PasswordHash::new(&hash).map_err(|e| e.to_string())?;
	Ok(Argon2::default()
		.verify_password(password.as_bytes(), &parsed)
		.is_ok())
}

/// Provisioning is invoked only by an authenticated owner.
pub fn create_user(
	db: &Db,
	username: &str,
	password: &str,
	role: &str,
	created_at: i64,
) -> Result<i64, String> {
	let username = username.trim();
	if username.is_empty() || username.chars().count() > 64 {
		return Err("Invalid username".into());
	}
	let owner_conflict: bool = db
		.with_conn(|conn| {
			conn.query_row(
				"SELECT EXISTS(SELECT 1 FROM owner_profile WHERE id = 1 AND username = ?1 COLLATE NOCASE)",
				[username],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())
		})
		.unwrap_or(false);
	if owner_conflict {
		return Err("Username is already in use".into());
	}
	if !matches!(role, "user" | "demo") {
		return Err("Invalid role".into());
	}
	if password.chars().count() < MIN_ADMIN_PASSWORD_CHARS {
		return Err(format!(
			"Password must contain at least {MIN_ADMIN_PASSWORD_CHARS} characters"
		));
	}
	let mut salt_bytes = [0u8; 16];
	rand::RngCore::fill_bytes(&mut rand::rng(), &mut salt_bytes);
	let salt = SaltString::encode_b64(&salt_bytes).map_err(|e| e.to_string())?;
	let hash = Argon2::default()
		.hash_password(password.as_bytes(), &salt)
		.map_err(|e| e.to_string())?
		.to_string();
	db.with_conn(|conn| {
		conn.execute(
			"INSERT INTO users (username, password_hash, role, created_at) VALUES (?1, ?2, ?3, ?4)",
			params![username, hash, role, created_at],
		)
		.map_err(|e| e.to_string())?;
		Ok(conn.last_insert_rowid())
	})
}

pub fn reset_password(db: &Db, id: i64, password: &str) -> Result<bool, String> {
	if password.chars().count() < MIN_ADMIN_PASSWORD_CHARS {
		return Err(format!(
			"Password must contain at least {MIN_ADMIN_PASSWORD_CHARS} characters"
		));
	}
	let mut bytes = [0u8; 16];
	rand::RngCore::fill_bytes(&mut rand::rng(), &mut bytes);
	let salt = SaltString::encode_b64(&bytes).map_err(|e| e.to_string())?;
	let hash = Argon2::default()
		.hash_password(password.as_bytes(), &salt)
		.map_err(|e| e.to_string())?
		.to_string();
	db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		let n = tx
			.execute(
				"UPDATE users SET password_hash = ?1 WHERE id = ?2 AND role IN ('user', 'demo')",
				params![hash, id],
			)
			.map_err(|e| e.to_string())?;
		if n == 0 {
			return Ok(false);
		}
		tx.execute("DELETE FROM sessions WHERE user_id = ?1", [id])
			.map_err(|e| e.to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(true)
	})
}

/// Spend the same work on unknown users to avoid disclosing account existence.
pub fn verify_unknown(password: &str) -> Result<(), String> {
	let salt = SaltString::encode_b64(&[0u8; 16]).map_err(|e| e.to_string())?;
	Argon2::default()
		.hash_password(password.as_bytes(), &salt)
		.map_err(|e| e.to_string())?;
	Ok(())
}
