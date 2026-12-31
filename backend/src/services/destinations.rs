//! Destination account/wallet persistence and balances.

use crate::auth::now_ms;
use crate::db::Db;
use crate::domain::DestinationKind;
use crate::error::AppError;
use crate::services::common::{map_err, map_service_err};
use crate::services::models::{CreateDestinationInput, Destination, UpdateDestinationInput};
use rusqlite::params;

pub fn list_destinations(db: &Db) -> Result<Vec<Destination>, AppError> {
    db.with_conn(|conn| {
		let mut stmt = conn
			.prepare(
				"SELECT d.id, d.name, d.kind, COALESCE(d.opening_balance, 0),
				        COALESCE(d.opening_balance, 0) + COALESCE((
				            SELECT SUM(
				                CASE
				                    WHEN t.destination_id = d.id AND t.type IN ('INCOME', 'REFUND') THEN t.amount
				                    WHEN t.destination_id = d.id AND t.type IN ('EXPENSE', 'TRANSFER') THEN -t.amount
				                    WHEN t.to_destination_id = d.id AND t.type = 'TRANSFER' THEN t.amount
				                    ELSE 0
				                END
				            )
				            FROM transactions t
				            WHERE t.deleted_at IS NULL
				              AND (t.destination_id = d.id OR t.to_destination_id = d.id)
				        ), 0),
				        d.is_archived, d.created_at
				 FROM destinations d
				 WHERE d.is_archived = 0
				 ORDER BY d.id ASC",
			)
			.map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], |r| {
				Ok(Destination {
					id: r.get(0)?,
					name: r.get(1)?,
					kind: DestinationKind::from_db(&r.get::<_, String>(2)?),
					opening_balance: r.get(3)?,
					current_balance: r.get(4)?,
					is_archived: r.get::<_, i64>(5)? != 0,
					created_at: r.get(6)?,
				})
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		Ok(rows)
	})
	.map_err(map_err)
}

pub fn create_destination(db: &Db, input: CreateDestinationInput) -> Result<Destination, AppError> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::bad_request("Destination name is required"));
    }
    let opening_balance = input.opening_balance.unwrap_or(0);
    let now = now_ms();
    let id = db
		.with_conn(|conn| {
			conn.execute(
				"INSERT INTO destinations (name, kind, opening_balance, is_archived, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
				params![name, input.kind.as_str(), opening_balance, now],
			)
			.map_err(|e| e.to_string())?;
			Ok(conn.last_insert_rowid())
		})
		.map_err(map_err)?;

    list_destinations(db)?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or_else(|| AppError::internal("Created destination missing"))
}

pub fn update_destination(
    db: &Db,
    dest_id: i64,
    input: UpdateDestinationInput,
) -> Result<Destination, AppError> {
    let cur = list_destinations(db)?
        .into_iter()
        .find(|d| d.id == dest_id)
        .ok_or_else(|| AppError::not_found("Destination not found"))?;
    let name = input
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(cur.name);
    let kind = input.kind.unwrap_or(cur.kind);
    let opening_balance = input.opening_balance.unwrap_or(cur.opening_balance);
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE destinations SET name = ?1, kind = ?2, opening_balance = ?3 WHERE id = ?4",
            params![name, kind.as_str(), opening_balance, dest_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(map_err)?;
    list_destinations(db)?
        .into_iter()
        .find(|d| d.id == dest_id)
        .ok_or_else(|| AppError::not_found("Destination not found"))
}

pub fn archive_destination(db: &Db, dest_id: i64) -> Result<(), AppError> {
    db.with_conn(|conn| {
        let changed = conn
            .execute(
                "UPDATE destinations SET is_archived = 1 WHERE id = ?1",
                [dest_id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("DESTINATION_NOT_FOUND".to_string());
        }
        Ok(())
    })
    .map_err(map_service_err)
}
