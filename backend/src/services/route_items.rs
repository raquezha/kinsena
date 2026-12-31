//! Route items, allocation decisions, checklist transitions, and installment tracking.

use crate::auth::now_ms;
use crate::db::Db;
use crate::domain::currency::parse_currency;
use crate::domain::{
    Decision, parse_amount, parse_iso_date, parse_optional_amount, shift_pay_date,
};
use crate::error::AppError;
use crate::services::activity::record_activity;
use crate::services::common::{
    ITEM_BY_ID, PAYDAY_COLUMNS, ensure_payday_is_open, map_err, map_service_err,
    open_payday_cadence, row_to_item, row_to_payday,
};
use crate::services::models::{
    CreateRouteItemInput, DecideItemInput, RouteItem, SetDoneInput, UpdateRouteItemInput,
};
use crate::services::paydays::next_scheduled_slot;
use crate::services::settings::{get_settings, load_holiday_map, load_override_map};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;

/// The reservation for a checklist item, independent of any actual payment.
pub(crate) fn effective_item_amount(item: &RouteItem) -> i64 {
    match item.decision {
        Decision::Skipped => 0,
        Decision::Pending => item.full_amount,
        _ => item.chosen_amount,
    }
}

pub fn add_route_item(
    db: &Db,
    payday_id: i64,
    input: CreateRouteItemInput,
) -> Result<RouteItem, AppError> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::bad_request("Item name is required"));
    }
    let parsed_full = parse_amount(input.full_amount.as_deref()).map_err(AppError::bad_request)?;
    let min_amount =
        parse_optional_amount(input.minimum_amount.as_deref()).map_err(AppError::bad_request)?;
    let due_date = match input.due_date.as_deref() {
        Some(d) if !d.trim().is_empty() => {
            parse_iso_date(d).map_err(AppError::bad_request)?;
            Some(d.trim().to_string())
        }
        _ => None,
    };
    let expr = if parsed_full.expression.is_empty() {
        None
    } else {
        Some(parsed_full.expression)
    };

    let id = db
		.with_conn(|conn| {
			let tx = conn.transaction().map_err(|e| e.to_string())?;
			ensure_payday_is_open(&tx, payday_id)?;
			let max_sort: i64 = tx
				.query_row(
					"SELECT COALESCE(MAX(sort_order), 0) FROM route_items WHERE payday_id = ?1",
					[payday_id],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;

			tx.execute(
				"INSERT INTO route_items (payday_id, destination_id, name, full_amount, full_amount_expr, minimum_amount, chosen_amount, decision, due_date, is_done, sort_order, icon) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 'PENDING', ?7, 0, ?8, ?9)",
				params![
					payday_id,
					input.destination_id,
					name,
					parsed_full.cents,
					expr,
					min_amount,
					due_date,
					max_sort + 1,
					input.icon
				],
			)
			.map_err(|e| e.to_string())?;
			let item_id = tx.last_insert_rowid();
			record_activity(
				&tx,
				"add item",
				Some(payday_id),
				"route_item",
				Some(item_id),
				&format!("Added {name}"),
			)
			.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(item_id)
		})
		.map_err(map_service_err)?;

    db.with_conn(|conn| {
        conn.query_row(ITEM_BY_ID, [id], row_to_item)
            .map_err(|e| e.to_string())
    })
    .map_err(map_err)
}

pub fn update_route_item(
    db: &Db,
    item_id: i64,
    input: UpdateRouteItemInput,
) -> Result<RouteItem, AppError> {
    let cur = db
        .with_conn(|conn| {
            conn.query_row(ITEM_BY_ID, [item_id], row_to_item)
                .optional()
                .map_err(|e| e.to_string())
        })
        .map_err(map_err)?
        .ok_or_else(|| AppError::not_found("Route item not found"))?;
    if let Some(payday_id) = cur.payday_id {
        db.with_conn(|conn| ensure_payday_is_open(conn, payday_id))
            .map_err(map_service_err)?;
    }

    let name = input
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(cur.name);

    let (full_amount, full_expr) = match input.full_amount {
        Some(v) => {
            let parsed = parse_amount(Some(&v)).map_err(AppError::bad_request)?;
            let expr = if parsed.expression.is_empty() {
                None
            } else {
                Some(parsed.expression)
            };
            (parsed.cents, expr)
        }
        None => (cur.full_amount, cur.full_amount_expr),
    };

    let minimum_amount = match input.minimum_amount {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.minimum_amount,
    };
    let destination_id = input.destination_id.unwrap_or(cur.destination_id);
    let due_date = match input.due_date {
        Some(d) if d.trim().is_empty() => None,
        Some(d) => {
            parse_iso_date(&d).map_err(AppError::bad_request)?;
            Some(d.trim().to_string())
        }
        None => cur.due_date,
    };
    let icon = match input.icon {
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        None => cur.icon,
    };
    let chosen_amount = match cur.decision {
        Decision::Full => full_amount,
        Decision::Minimum => minimum_amount.unwrap_or(0),
        _ => cur.chosen_amount,
    };

    db.with_conn(|conn| {
		conn.execute(
			"UPDATE route_items SET name = ?1, full_amount = ?2, full_amount_expr = ?3, minimum_amount = ?4, chosen_amount = ?5, destination_id = ?6, due_date = ?7, icon = ?8 WHERE id = ?9",
			params![name, full_amount, full_expr, minimum_amount, chosen_amount, destination_id, due_date, icon, item_id],
		)
		.map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(map_err)?;

    db.with_conn(|conn| {
        conn.query_row(ITEM_BY_ID, [item_id], row_to_item)
            .map_err(|e| e.to_string())
    })
    .map_err(map_err)
}

pub fn decide_route_item(
    db: &Db,
    item_id: i64,
    input: DecideItemInput,
) -> Result<RouteItem, AppError> {
    let custom =
        parse_optional_amount(input.custom_amount.as_deref()).map_err(AppError::bad_request)?;
    let move_to_next = input.move_to_next.unwrap_or(false) && input.decision == Decision::Skipped;
    let settings = if move_to_next {
        Some(get_settings(db)?)
    } else {
        None
    };
    let holidays_map = if move_to_next {
        load_holiday_map(db)?
    } else {
        HashMap::new()
    };
    let overrides_map = if move_to_next {
        load_override_map(db)?
    } else {
        HashMap::new()
    };

    db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		let item = tx
			.query_row(ITEM_BY_ID, [item_id], row_to_item)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "ITEM_NOT_FOUND".to_string())?;

		if let Some(pid) = item.payday_id {
			ensure_payday_is_open(&tx, pid)?;
		}

		// Skipping a checked item (especially one with payment evidence) must not
		// silently turn a completion into a new reservation.
		if item.is_done && input.decision == Decision::Skipped {
			return Err("CHECKED".into());
		}

		if move_to_next {
			let pid = item.payday_id.ok_or_else(|| "NO_PAYDAY".to_string())?;
			let payday_sql = format!("SELECT {PAYDAY_COLUMNS} FROM paydays WHERE id = ?1");
			let cur_payday = tx
				.query_row(&payday_sql, [pid], row_to_payday)
				.map_err(|e| e.to_string())?;

			let next_id: i64 = match tx
				.query_row(
					"SELECT id FROM paydays WHERE is_closed = 0 AND scheduled_date > ?1 ORDER BY scheduled_date ASC, id ASC LIMIT 1",
					[&cur_payday.scheduled_date],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?
			{
				Some(id) => id,
				None => {
					let rule = &settings.as_ref().unwrap().pay_rule;
					let cur_currency =
						parse_currency(&settings.as_ref().unwrap().currency)
							.map_err(|e| e.to_string())?;
					let cur_sched = parse_iso_date(&cur_payday.scheduled_date)?;
					let (next_sched, next_cadence, next_title) =
						next_scheduled_slot(cur_sched, rule);
					let next_pay = shift_pay_date(next_sched, rule, &holidays_map, &overrides_map);
					tx.execute(
						"INSERT INTO paydays (title, cadence, scheduled_date, pay_date, is_closed, currency, created_at) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
						params![
							next_title,
							next_cadence.as_str(),
							next_sched.format("%Y-%m-%d").to_string(),
							next_pay.format("%Y-%m-%d").to_string(),
							cur_currency,
							now_ms()
						],
					)
					.map_err(|e| e.to_string())?;
					tx.last_insert_rowid()
				}
			};

			tx.execute(
				"UPDATE route_items SET payday_id = ?1, decision = 'PENDING', chosen_amount = 0, decision_reason = NULL, is_done = 0 WHERE id = ?2",
				params![next_id, item_id],
			)
			.map_err(|e| e.to_string())?;
			record_activity(
				&tx,
				"skip",
				item.payday_id,
				"route_item",
				Some(item_id),
				&format!("Moved {} to next payday", item.name),
			)
			.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			return Ok(());
		}

		let chosen = match input.decision {
			Decision::Full => item.full_amount,
			Decision::Minimum => item.minimum_amount.unwrap_or(0),
			Decision::Custom => custom.unwrap_or(0),
			Decision::Skipped | Decision::Pending => 0,
		};
		let reason = input
			.reason
			.map(|s| s.trim().to_string())
			.filter(|s| !s.is_empty());

		tx.execute(
			"UPDATE route_items SET decision = ?1, chosen_amount = ?2, decision_reason = ?3 WHERE id = ?4",
			params![input.decision.as_str(), chosen, reason, item_id],
		)
		.map_err(|e| e.to_string())?;

		let action = if input.decision == Decision::Skipped {
			"skip"
		} else {
			"decide"
		};
		let summary = match input.decision {
			Decision::Full => format!("Chose full for {}", item.name),
			Decision::Minimum => format!("Chose minimum for {}", item.name),
			Decision::Custom => format!("Chose custom for {}", item.name),
			Decision::Skipped => format!("Skipped {}", item.name),
			Decision::Pending => format!("Cleared {}", item.name),
		};
		record_activity(
			&tx,
			action,
			item.payday_id,
			"route_item",
			Some(item_id),
			&summary,
		)
		.map_err(|e| e.to_string())?;

		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(|e| match e.as_str() {
		"NO_PAYDAY" => AppError::bad_request("Assign this item to a payday first"),
		"CHECKED" => AppError::bad_request("Unmark this item before skipping or moving it."),
		_ => map_service_err(e),
	})?;

    db.with_conn(|conn| {
        conn.query_row(ITEM_BY_ID, [item_id], row_to_item)
            .map_err(|e| e.to_string())
    })
    .map_err(map_err)
}

pub fn toggle_item_done(db: &Db, item_id: i64) -> Result<RouteItem, AppError> {
    change_item_done(db, item_id, None)
}

pub fn set_item_done(db: &Db, item_id: i64, input: SetDoneInput) -> Result<RouteItem, AppError> {
    change_item_done(db, item_id, Some(input))
}

/// Changes the checklist and its installment counter together inside the caller's transaction.
/// Both /done and /pay use this after checking the item's revision and payday state.
pub(crate) fn apply_item_done_transition(
    conn: &Connection,
    item: &RouteItem,
    payday_cadence: Option<&str>,
    next_done: bool,
) -> Result<(), String> {
    if next_done == item.is_done {
        return Ok(());
    }
    if next_done && item.decision == Decision::Skipped {
        return Err("SKIPPED".into());
    }

    // Read the old marker before the state transition resets it. Future undos
    // reverse the original step even if the template funding options have changed.
    let should_step = if next_done {
        installment_eligible(conn, item, payday_cadence)?
    } else {
        completion_counted(conn, item, payday_cadence)?
    };

    if next_done && item.decision == Decision::Pending {
        conn.execute(
			"UPDATE route_items SET decision = 'FULL', chosen_amount = full_amount, is_done = 1 WHERE id = ?1",
			[item.id],
		)
		.map_err(|e| e.to_string())?;
        record_activity(
            conn,
            "decide",
            item.payday_id,
            "route_item",
            Some(item.id),
            &format!("Chose full for {}", item.name),
        )
        .map_err(|e| e.to_string())?;
    } else {
        conn.execute(
            "UPDATE route_items SET is_done = ?1 WHERE id = ?2",
            params![if next_done { 1 } else { 0 }, item.id],
        )
        .map_err(|e| e.to_string())?;
    }

    if let Some(tid) = item.template_id
        && should_step
    {
        let delta: i64 = if next_done { 1 } else { -1 };
        conn.execute(
			"UPDATE template_items SET installments_completed = MAX(0, installments_completed + ?1) WHERE id = ?2",
			params![delta, tid],
		)
		.map_err(|e| e.to_string())?;
    }

    // This separate update follows the state-change reset trigger and does not
    // bump the public item revision a second time.
    conn.execute(
        "UPDATE route_items SET installment_step = ?1 WHERE id = ?2",
        params![
            if next_done {
                Some(i64::from(should_step))
            } else {
                None
            },
            item.id
        ],
    )
    .map_err(|e| e.to_string())?;

    record_activity(
        conn,
        "toggle done",
        item.payday_id,
        "route_item",
        Some(item.id),
        &if next_done {
            format!("Marked {} routed", item.name)
        } else {
            format!("Unmarked {}", item.name)
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn installment_eligible(
    conn: &Connection,
    item: &RouteItem,
    payday_cadence: Option<&str>,
) -> Result<bool, String> {
    let Some(tid) = item.template_id else {
        return Ok(false);
    };
    let meta: Option<(String, i64, Option<i64>)> = conn
		.query_row(
			"SELECT fund_from, installment_per_payday, installment_count FROM template_items WHERE id = ?1",
			[tid],
			|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
		)
		.optional()
		.map_err(|e| e.to_string())?;
    Ok(meta.is_some_and(|(fund_from, per_payday, count)| {
        count.is_some()
            && (per_payday != 0 || !(fund_from == "EVERY" && payday_cadence == Some("MID_MONTH")))
    }))
}

pub(crate) fn completion_counted(
    conn: &Connection,
    item: &RouteItem,
    payday_cadence: Option<&str>,
) -> Result<bool, String> {
    let recorded_step: Option<i64> = conn
        .query_row(
            "SELECT installment_step FROM route_items WHERE id = ?1",
            [item.id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if let Some(step) = recorded_step {
        return Ok(step == 1);
    }
    if !installment_eligible(conn, item, payday_cadence)? {
        return Ok(false);
    }

    let first_mark: Option<String> = conn
        .query_row(
            "SELECT action FROM activity_events
		 WHERE entity_type = 'route_item' AND entity_id = ?1
		   AND action IN ('toggle done', 'TOGGLE_DONE') AND summary LIKE 'Marked %'
		   AND id > COALESCE((SELECT MAX(id) FROM activity_events
		     WHERE entity_type = 'route_item' AND entity_id = ?1
		       AND ((action IN ('toggle done', 'TOGGLE_DONE') AND summary LIKE 'Unmarked %')
		            OR (action = 'skip' AND summary LIKE 'Moved % to next payday'))), 0)
		 ORDER BY id ASC LIMIT 1",
            [item.id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(match first_mark.as_deref() {
        Some("TOGGLE_DONE") => false,
        Some(_) => true,
        None => item.decision != Decision::Pending,
    })
}

fn change_item_done(
    db: &Db,
    item_id: i64,
    input: Option<SetDoneInput>,
) -> Result<RouteItem, AppError> {
    db.with_conn(|conn| {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let item = tx
            .query_row(ITEM_BY_ID, [item_id], row_to_item)
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "ITEM_NOT_FOUND".to_string())?;

        let payday_cadence = open_payday_cadence(&tx, item.payday_id)?;

        let next_done = match input {
            Some(request) if request.is_done == item.is_done => return Ok(item),
            Some(request) if request.expected_revision != item.revision => {
                return Err("STALE".into());
            }
            Some(request) => request.is_done,
            None => !item.is_done,
        };
        apply_item_done_transition(&tx, &item, payday_cadence.as_deref(), next_done)?;

        let updated = tx
            .query_row(ITEM_BY_ID, [item_id], row_to_item)
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(updated)
    })
    .map_err(|e| match e.as_str() {
        "STALE" => AppError::conflict("Item changed. Refresh before confirming again."),
        "SKIPPED" => AppError::bad_request("Restore a skipped item before checking it off."),
        _ => map_service_err(e),
    })
}

pub fn reorder_items(db: &Db, payday_id: i64, item_ids: &[i64]) -> Result<(), AppError> {
    db.with_conn(|conn| {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        ensure_payday_is_open(&tx, payday_id)?;
        for (idx, id) in item_ids.iter().enumerate() {
            tx.execute(
                "UPDATE route_items SET sort_order = ?1 WHERE id = ?2 AND payday_id = ?3",
                params![(idx + 1) as i64, id, payday_id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(map_service_err)
}

pub fn remove_route_item(db: &Db, item_id: i64) -> Result<(), AppError> {
    db.with_conn(|conn| {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let item = tx
            .query_row(
                "SELECT payday_id, name FROM route_items WHERE id = ?1",
                [item_id],
                |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "ITEM_NOT_FOUND".to_string())?;
        if let Some(payday_id) = item.0 {
            ensure_payday_is_open(&tx, payday_id)?;
        }

        // Preserve provenance on surviving expenses when a route item is deleted (Phase 2 Decision #3).
        tx.execute(
            "UPDATE transactions SET source = 'PAYDAY'
             WHERE deleted_at IS NULL
               AND (route_item_id = ?1 OR detached_from_route_item_id = ?1)",
            [item_id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM route_items WHERE id = ?1", [item_id])
            .map_err(|e| e.to_string())?;
        record_activity(
            &tx,
            "remove item",
            item.0,
            "route_item",
            Some(item_id),
            &format!("Removed {}", item.1),
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(map_service_err)
}
