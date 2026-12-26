use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_PRE_MIGRATION_BACKUPS: usize = 10;

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
	pub filename: String,
	pub size_bytes: u64,
	pub modified_ms: u64,
}

pub fn backups_dir(db_path: &Path) -> PathBuf {
	let parent = db_path
		.parent()
		.filter(|p| !p.as_os_str().is_empty())
		.unwrap_or_else(|| Path::new("."));
	parent.join("backups")
}

pub fn list_backups(db_path: &Path) -> Result<Vec<BackupInfo>, String> {
	let dir = backups_dir(db_path);
	if !dir.exists() {
		return Ok(Vec::new());
	}
	let entries = std::fs::read_dir(&dir)
		.map_err(|e| format!("Failed reading backup directory {}: {e}", dir.display()))?;
	let mut out = Vec::new();
	for entry in entries.flatten() {
		let path = entry.path();
		if path.extension().and_then(|s| s.to_str()) != Some("db") {
			continue;
		}
		let Some(filename) = path.file_name().and_then(|n| n.to_str()).map(String::from) else {
			continue;
		};
		let Ok(meta) = entry.metadata() else {
			continue;
		};
		let modified_ms = meta
			.modified()
			.ok()
			.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
			.map(|d| d.as_millis() as u64)
			.unwrap_or(0);
		out.push(BackupInfo {
			filename,
			size_bytes: meta.len(),
			modified_ms,
		});
	}
	out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| b.filename.cmp(&a.filename)));
	Ok(out)
}

pub fn backup_before_migration(
	conn: &Connection,
	db_path: &Path,
	applied_version: i64,
	target_version: i64,
) -> Result<Option<PathBuf>, String> {
	let has_existing_tables: i64 = conn
		.query_row(
			"SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
			[],
			|r| r.get(0),
		)
		.map_err(|e| format!("Failed inspecting database before backup: {e}"))?;

	if has_existing_tables == 0 {
		return Ok(None);
	}

	let parent = db_path
		.parent()
		.filter(|p| !p.as_os_str().is_empty())
		.unwrap_or_else(|| Path::new("."));
	let backup_dir = parent.join("backups");
	std::fs::create_dir_all(&backup_dir)
		.map_err(|e| format!("Failed to create backup directory {}: {e}", backup_dir.display()))?;
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		let _ = std::fs::set_permissions(&backup_dir, std::fs::Permissions::from_mode(0o700));
	}

	let stem = db_path
		.file_stem()
		.and_then(|s| s.to_str())
		.unwrap_or("kinsena");
	let ts = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.unwrap_or_default()
		.as_millis();
	let dest = backup_dir.join(format!("{stem}.pre-v{applied_version}-to-v{target_version}-{ts}.db"));

	vacuum_into(conn, &dest)?;
	lock_file(&dest);
	prune_old_backups(&backup_dir, stem, MAX_PRE_MIGRATION_BACKUPS);

	Ok(Some(dest))
}

pub fn create_backup(db_path: &Path, dest_path: &Path) -> Result<PathBuf, String> {
	if !db_path.exists() {
		return Err(format!("Database does not exist: {}", db_path.display()));
	}
	if let Some(parent) = dest_path.parent()
		&& !parent.as_os_str().is_empty()
	{
		std::fs::create_dir_all(parent)
			.map_err(|e| format!("Failed to create backup directory {}: {e}", parent.display()))?;
	}
	if dest_path.exists() {
		std::fs::remove_file(dest_path)
			.map_err(|e| format!("Failed to replace existing backup {}: {e}", dest_path.display()))?;
	}
	let conn = Connection::open(db_path).map_err(|e| format!("Failed opening DB for backup: {e}"))?;
	vacuum_into(&conn, dest_path)?;
	lock_file(dest_path);
	Ok(dest_path.to_path_buf())
}

pub fn restore_backup(backup_path: &Path, target_path: &Path) -> Result<(), String> {
	if !backup_path.exists() {
		return Err(format!("Backup file not found: {}", backup_path.display()));
	}
	verify_integrity(backup_path)?;

	let parent = target_path
		.parent()
		.filter(|p| !p.as_os_str().is_empty())
		.unwrap_or_else(|| Path::new("."));
	std::fs::create_dir_all(parent)
		.map_err(|e| format!("Failed to create target directory {}: {e}", parent.display()))?;

	let tmp_path = target_path.with_extension("restore-tmp");
	std::fs::copy(backup_path, &tmp_path)
		.map_err(|e| format!("Failed copying backup to {}: {e}", tmp_path.display()))?;
	lock_file(&tmp_path);

	for suffix in ["-wal", "-shm"] {
		let sidecar = PathBuf::from(format!("{}{suffix}", target_path.display()));
		if sidecar.exists() {
			let _ = std::fs::remove_file(&sidecar);
		}
	}

	std::fs::rename(&tmp_path, target_path)
		.map_err(|e| format!("Failed restoring database to {}: {e}", target_path.display()))?;
	lock_file(target_path);
	Ok(())
}

pub fn verify_integrity(db_path: &Path) -> Result<(), String> {
	let conn =
		Connection::open(db_path).map_err(|e| format!("Failed opening {} for check: {e}", db_path.display()))?;
	let result: String = conn
		.query_row("PRAGMA integrity_check;", [], |r| r.get(0))
		.map_err(|e| format!("Integrity check failed for {}: {e}", db_path.display()))?;
	if result != "ok" {
		return Err(format!("Database integrity check failed for {}: {result}", db_path.display()));
	}
	Ok(())
}

fn vacuum_into(conn: &Connection, dest: &Path) -> Result<(), String> {
	let dest_str = dest
		.to_str()
		.ok_or_else(|| "Backup path must be valid UTF-8".to_string())?;
	let escaped = dest_str.replace('\'', "''");
	conn.execute_batch(&format!("VACUUM INTO '{escaped}';"))
		.map_err(|e| format!("Failed creating SQLite snapshot {}: {e}", dest.display()))
}

fn prune_old_backups(dir: &Path, stem: &str, keep: usize) {
	let prefix = format!("{stem}.pre-v");
	let Ok(entries) = std::fs::read_dir(dir) else {
		return;
	};
	let mut files: Vec<PathBuf> = entries
		.filter_map(|e| e.ok().map(|ent| ent.path()))
		.filter(|p| {
			p.file_name()
				.and_then(|n| n.to_str())
				.is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".db"))
		})
		.collect();
	if files.len() <= keep {
		return;
	}
	files.sort();
	let remove_count = files.len() - keep;
	for old in files.into_iter().take(remove_count) {
		let _ = std::fs::remove_file(old);
	}
}

#[cfg(unix)]
fn lock_file(path: &Path) {
	use std::os::unix::fs::PermissionsExt;
	let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn lock_file(_path: &Path) {}
