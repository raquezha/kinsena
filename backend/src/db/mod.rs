pub mod backup;
pub mod migrations;

use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Db {
	conn: Arc<Mutex<Connection>>,
}

impl Db {
	pub fn open(path: &Path) -> Result<Self, String> {
		if let Some(parent) = path.parent()
			&& !parent.as_os_str().is_empty()
		{
			std::fs::create_dir_all(parent)
				.map_err(|e| format!("Failed to create db directory: {e}"))?;
		}
		let conn = Connection::open(path).map_err(|e| format!("Failed to open SQLite: {e}"))?;
		conn.execute_batch(
			"
			PRAGMA journal_mode = WAL;
			PRAGMA foreign_keys = ON;
			PRAGMA busy_timeout = 5000;
			",
		)
		.map_err(|e| format!("Failed to configure SQLite pragmas: {e}"))?;

		if migrations::pending_count(&conn)? > 0 {
			let applied = migrations::applied_version(&conn)?;
			let target = migrations::latest_version();
			if let Some(backup_path) =
				backup::backup_before_migration(&conn, path, applied, target)?
			{
				eprintln!(
					"Created pre-migration backup: {} (v{applied} -> v{target})",
					backup_path.display()
				);
			}
		}

		migrations::run_all(&conn)?;
		#[cfg(unix)]
		lock_db_permissions(path);
		Ok(Self {
			conn: Arc::new(Mutex::new(conn)),
		})
	}

	pub fn in_memory() -> Result<Self, String> {
		let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
		conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
			.map_err(|e| e.to_string())?;
		migrations::run_all(&conn)?;
		Ok(Self { conn: Arc::new(Mutex::new(conn)) })
	}

	pub fn with_conn<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T, String>) -> Result<T, String> {
		let mut guard = self
			.conn
			.lock()
			.map_err(|_| "Database lock poisoned".to_string())?;
		f(&mut guard)
	}
}

#[cfg(unix)]
fn lock_db_permissions(path: &Path) {
	use std::os::unix::fs::PermissionsExt;
	for suffix in ["", "-wal", "-shm"] {
		let candidate = if suffix.is_empty() {
			path.to_path_buf()
		} else {
			std::path::PathBuf::from(format!("{}{suffix}", path.display()))
		};
		if candidate.exists() {
			let _ = std::fs::set_permissions(&candidate, std::fs::Permissions::from_mode(0o600));
		}
	}
}

#[cfg(all(test, unix))]
mod tests {
	use super::Db;
	use std::os::unix::fs::PermissionsExt;

	#[test]
	fn database_files_are_locked_to_owner_only() {
		let dir = tempfile::TempDir::new().unwrap();
		let path = dir.path().join("kinsena.db");
		let _db = Db::open(&path).unwrap();
		let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
		assert_eq!(mode, 0o600, "SQLite DB file must be readable/writable only by owner");
	}
}
