//! Destination account/wallet persistence and balances.

use crate::auth::now_ms;
use crate::db::Db;
use crate::domain::currency::normalize_currency;
use crate::domain::DestinationKind;
use crate::error::AppError;
use crate::services::common::{map_err, map_service_err};
use crate::services::models::{
    CreateDestinationInput, Destination, DestinationCurrencyBalance, UpdateDestinationInput,
};
use rusqlite::params;
use std::collections::BTreeMap;

pub fn list_destinations(db: &Db) -> Result<Vec<Destination>, AppError> {
    db.with_conn(|conn| {
        let mut balances: BTreeMap<(i64, String), (i64, usize)> = BTreeMap::new();
        {
            let mut bstmt = conn
                .prepare(
                    "SELECT t.destination_id, t.to_destination_id, t.type, t.amount, t.currency
                     FROM transactions t
                     WHERE t.deleted_at IS NULL",
                )
                .map_err(|e| e.to_string())?;
            let brows = bstmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, Option<i64>>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for row in brows {
                let (dest_id, to_dest_id, tx_type, amount, raw_cur) =
                    row.map_err(|e| e.to_string())?;
                let cur = normalize_currency(&raw_cur);
                if cur.is_empty() {
                    continue;
                }
                match (tx_type.as_str(), dest_id, to_dest_id) {
                    ("INCOME" | "REFUND", Some(did), _) => {
                        let e = balances.entry((did, cur)).or_insert((0, 0));
                        e.0 += amount;
                        e.1 += 1;
                    }
                    ("EXPENSE", Some(did), _) => {
                        let e = balances.entry((did, cur)).or_insert((0, 0));
                        e.0 -= amount;
                        e.1 += 1;
                    }
                    ("TRANSFER", from, to) => {
                        if let Some(did) = from {
                            let e = balances.entry((did, cur.clone())).or_insert((0, 0));
                            e.0 -= amount;
                            e.1 += 1;
                        }
                        if let Some(did) = to {
                            let e = balances.entry((did, cur)).or_insert((0, 0));
                            e.0 += amount;
                            e.1 += 1;
                        }
                    }
                    _ => {}
                }
            }
        }

        let mut stmt = conn
            .prepare(
                "SELECT d.id, d.name, d.kind, COALESCE(d.opening_balance, 0),
                        d.is_archived, d.created_at
                 FROM destinations d
                 WHERE d.is_archived = 0
                 ORDER BY d.id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let mut balances_by_currency = Vec::new();
                for ((did, cur), (bal, cnt)) in &balances {
                    if *did == id {
                        balances_by_currency.push(DestinationCurrencyBalance {
                            currency: cur.clone(),
                            balance: *bal,
                            transaction_count: *cnt,
                        });
                    }
                }
                let opening_balance: i64 = r.get(3)?;
                let (current_balance, current_balance_currency) = if opening_balance == 0 {
                    match balances_by_currency.as_slice() {
                        [] => (Some(0), None),
                        [single] => (Some(single.balance), Some(single.currency.clone())),
                        _ => (None, None),
                    }
                } else {
                    (None, None)
                };
                Ok(Destination {
                    id,
                    name: r.get(1)?,
                    kind: DestinationKind::from_db(&r.get::<_, String>(2)?),
                    opening_balance,
                    opening_balance_currency_known: false,
                    current_balance,
                    current_balance_currency,
                    balances_by_currency,
                    is_archived: r.get::<_, i64>(4)? != 0,
                    created_at: r.get(5)?,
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
