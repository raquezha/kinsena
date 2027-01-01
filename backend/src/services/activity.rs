//! Activity feed recording and listing.

use crate::auth::now_ms;
use crate::db::Db;
use crate::error::AppError;
use crate::services::common::map_err;
use crate::services::models::ActivityEvent;
use rusqlite::{Connection, params};

pub(crate) fn record_activity(
    conn: &Connection,
    action: &str,
    payday_id: Option<i64>,
    entity_type: &str,
    entity_id: Option<i64>,
    summary: &str,
) -> Result<(), rusqlite::Error> {
    conn.execute(
		"INSERT INTO activity_events (created_at, action, payday_id, entity_type, entity_id, summary) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
		params![now_ms(), action, payday_id, entity_type, entity_id, summary],
	)?;
    Ok(())
}

pub fn list_activity(db: &Db, limit: i64) -> Result<Vec<ActivityEvent>, AppError> {
    let clamped = limit.clamp(1, 500);
    db.with_conn(|conn| {
		let mut stmt = conn
			.prepare("SELECT id, created_at, action, payday_id, entity_type, entity_id, summary FROM activity_events ORDER BY created_at DESC, id DESC LIMIT ?1")
			.map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([clamped], |r| {
				Ok(ActivityEvent {
					id: r.get(0)?,
					created_at: r.get(1)?,
					action: r.get(2)?,
					payday_id: r.get(3)?,
					entity_type: r.get(4)?,
					entity_id: r.get(5)?,
					summary: r.get(6)?,
				})
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		Ok(rows)
	})
	.map_err(map_err)
}
