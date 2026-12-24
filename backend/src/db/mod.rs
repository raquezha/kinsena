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

		migrations::run_all(&conn)?;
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
