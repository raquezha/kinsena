pub mod budgets;
pub mod history;
pub mod models;
pub mod spending;
pub mod transactions;

use crate::auth::now_ms;
use crate::db::Db;
use crate::domain::{
    Decision, DestinationKind, FundFrom, HolidayKind, IncomeSource, PayRule, PaydayCadence,
    due_date_for_payday, parse_amount, parse_iso_date, parse_optional_amount, ph_national_holidays,
    shift_pay_date, split_every_amount, template_fits_payday,
};
use crate::error::AppError;
use chrono::{Datelike, NaiveDate};
use models::*;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashMap;

fn map_err(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

fn record_activity(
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

fn row_to_payday(row: &Row<'_>) -> Result<Payday, rusqlite::Error> {
    Ok(Payday {
        id: row.get(0)?,
        title: row.get(1)?,
        cadence: PaydayCadence::from_db(&row.get::<_, String>(2)?),
        scheduled_date: row.get(3)?,
        pay_date: row.get(4)?,
        expected_amount: row.get(5)?,
        received_amount: row.get(6)?,
        received_at: row.get(7)?,
        note: row.get(8)?,
        is_closed: row.get::<_, i64>(9)? != 0,
        currency: row.get(10)?,
        created_at: row.get(11)?,
    })
}

fn ensure_payday_is_open(conn: &Connection, payday_id: i64) -> Result<(), String> {
	let is_closed: Option<i64> = conn
		.query_row("SELECT is_closed FROM paydays WHERE id = ?1", [payday_id], |r| r.get(0))
		.optional()
		.map_err(|e| e.to_string())?;
	match is_closed {
		None => Err("NOT_FOUND".to_string()),
		Some(1) => Err("CLOSED".to_string()),
		_ => Ok(())
	}
}

const ITEM_BY_ID: &str = "SELECT id, payday_id, destination_id, name, full_amount,
    full_amount_expr, minimum_amount, chosen_amount, decision, decision_reason,
    due_date, is_done, sort_order, template_id, icon, revision
    FROM route_items WHERE id = ?1";

fn row_to_item(row: &Row<'_>) -> Result<RouteItem, rusqlite::Error> {
    Ok(RouteItem {
        id: row.get(0)?,
        payday_id: row.get(1)?,
        destination_id: row.get(2)?,
        name: row.get(3)?,
        full_amount: row.get(4)?,
        full_amount_expr: row.get(5)?,
        minimum_amount: row.get(6)?,
        chosen_amount: row.get(7)?,
        decision: Decision::from_db(&row.get::<_, String>(8)?),
        decision_reason: row.get(9)?,
        due_date: row.get(10)?,
        is_done: row.get::<_, i64>(11)? != 0,
        sort_order: row.get(12)?,
        template_id: row.get(13)?,
        icon: row.get(14)?,
        revision: row.get(15)?,
        linked_transaction_id: None,
        actual_paid_amount: None,
        paid_on: None,
        payment_method: None,
        has_kept_expense: false,
        kept_expense_amount: None,
    })
}

/// The reservation for a checklist item, independent of any actual payment.
fn effective_item_amount(item: &RouteItem) -> i64 {
    match item.decision {
        Decision::Skipped => 0,
        Decision::Pending => item.full_amount,
        _ => item.chosen_amount,
    }
}

fn compute_summary(incomes: &[PaydayIncome], items: &[RouteItem]) -> PaydaySummary {
    let money_in: i64 = incomes.iter().map(|i| i.amount).sum();
    let mut planned: i64 = 0;
    let mut routed: i64 = 0;
    let mut checked_amount: i64 = 0;
    let mut open_amount: i64 = 0;
    let mut actual_paid_total: i64 = 0;
    let mut linked_payment_count = 0usize;
    let mut done_count = 0usize;
    let mut open_count = 0usize;
    let mut blank_count = 0usize;

    for item in items {
        if let Some(actual) = item.actual_paid_amount {
            actual_paid_total += actual;
            linked_payment_count += 1;
        }
        if item.decision != Decision::Skipped {
            if item.full_amount == 0 && item.full_amount_expr.as_deref().unwrap_or("").is_empty() {
                blank_count += 1;
            }
            planned += item.full_amount;
            let effective = effective_item_amount(item);
            if item.is_done {
                routed += item.chosen_amount;
                checked_amount += effective;
                done_count += 1;
            } else {
                open_amount += effective;
                open_count += 1;
            }
        }
    }

    PaydaySummary {
        money_in,
        planned,
        routed,
        left_to_route: money_in - routed,
        effective_planned: checked_amount + open_amount,
        checked_amount,
        open_amount,
        actual_paid_total,
        linked_payment_count,
        done_count,
        open_count,
        blank_count,
    }
}

pub fn list_paydays(db: &Db, closed: Option<bool>) -> Result<Vec<Payday>, AppError> {
    db.with_conn(|conn| {
		let sql = match closed {
			Some(true) => "SELECT id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, note, is_closed, currency, created_at FROM paydays WHERE is_closed = 1 ORDER BY pay_date DESC, id DESC",
			Some(false) => "SELECT id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, note, is_closed, currency, created_at FROM paydays WHERE is_closed = 0 ORDER BY pay_date ASC, id ASC",
			None => "SELECT id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, note, is_closed, currency, created_at FROM paydays ORDER BY pay_date DESC, id DESC",
		};
		let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], row_to_payday)
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		Ok(rows)
	})
	.map_err(AppError::internal)
}

pub fn get_payday_detail(db: &Db, payday_id: i64) -> Result<PaydayDetail, AppError> {
    db.with_conn(|conn| {
		let payday = conn
			.query_row(
				"SELECT id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, note, is_closed, currency, created_at FROM paydays WHERE id = ?1",
				[payday_id],
				row_to_payday,
			)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "NOT_FOUND".to_string())?;

		let mut inc_stmt = conn
			.prepare("SELECT id, payday_id, amount, source, note, received_at, gross_amount, breakdown_json, created_at FROM payday_incomes WHERE payday_id = ?1 ORDER BY id ASC")
			.map_err(|e| e.to_string())?;
		let incomes = inc_stmt
			.query_map([payday_id], |r| {
				let breakdown_json: Option<String> = r.get(7)?;
				let breakdown = breakdown_json
					.as_deref()
					.and_then(|raw| serde_json::from_str::<Vec<PayslipLine>>(raw).ok())
					.filter(|v| !v.is_empty());
				Ok(PaydayIncome {
					id: r.get(0)?,
					payday_id: r.get(1)?,
					amount: r.get(2)?,
					source: IncomeSource::from_db(&r.get::<_, String>(3)?),
					note: r.get(4)?,
					received_at: r.get(5)?,
					gross_amount: r.get(6)?,
					breakdown,
					created_at: r.get(8)?,
				})
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;

		let mut item_stmt = conn
			.prepare(
				"SELECT ri.id, ri.payday_id, ri.destination_id, ri.name, ri.full_amount, ri.full_amount_expr,
				        ri.minimum_amount, ri.chosen_amount, ri.decision, ri.decision_reason, ri.due_date,
				        ri.is_done, ri.sort_order, ri.template_id, ri.icon, ri.revision,
				        t.id, t.amount, t.occurred_on, t.payment_method,
				        (SELECT kt.amount FROM transactions kt
				         WHERE kt.detached_from_route_item_id = ri.id AND kt.deleted_at IS NULL AND kt.type = 'EXPENSE'
				         ORDER BY kt.id DESC LIMIT 1)
				 FROM route_items ri
				 LEFT JOIN transactions t
				   ON t.route_item_id = ri.id AND t.deleted_at IS NULL AND t.type = 'EXPENSE'
				 WHERE ri.payday_id = ?1
				 ORDER BY CASE WHEN ri.decision = 'SKIPPED' THEN 2 WHEN ri.is_done = 1 THEN 1 ELSE 0 END ASC, ri.sort_order ASC, ri.id ASC",
			)
			.map_err(|e| e.to_string())?;
		let items = item_stmt
			.query_map([payday_id], |row| {
				let mut item = row_to_item(row)?;
				item.linked_transaction_id = row.get(16)?;
				item.actual_paid_amount = row.get(17)?;
				item.paid_on = row.get(18)?;
				item.payment_method = row.get(19)?;
				let kept_amount: Option<i64> = row.get(20)?;
				item.has_kept_expense = kept_amount.is_some();
				item.kept_expense_amount = kept_amount;
				Ok(item)
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;

		let summary = compute_summary(&incomes, &items);
		let spending_budget_id = conn.query_row(
			"SELECT id FROM spending_budgets WHERE payday_id = ?1 AND (SELECT spending_enabled FROM settings WHERE id = 1)", [payday_id], |r| r.get(0),
		).optional().map_err(|e| e.to_string())?;
		Ok(PaydayDetail {
			spending_budget_id,
			payday,
			incomes,
			items,
			summary,
		})
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Payday not found")
		} else {
			AppError::internal(e)
		}
	})
}

pub fn create_payday(db: &Db, input: CreatePaydayInput) -> Result<Payday, AppError> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::bad_request("Title is required"));
    }
    let scheduled = parse_iso_date(&input.scheduled_date).map_err(AppError::bad_request)?;
    let pay_date = match input.pay_date.as_deref() {
        Some(d) if !d.trim().is_empty() => parse_iso_date(d).map_err(AppError::bad_request)?,
        _ => {
            let settings = get_settings(db)?;
            let holidays_map = load_holiday_map(db)?;
            let overrides_map = load_override_map(db)?;
            shift_pay_date(scheduled, &settings.pay_rule, &holidays_map, &overrides_map)
        }
    };
    let expected =
        parse_optional_amount(input.expected_amount.as_deref()).map_err(AppError::bad_request)?;
    let note = input
        .note
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let settings = get_settings(db)?;
    let currency = match input.currency.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => crate::domain::currency::parse_currency(raw).map_err(AppError::bad_request)?,
        None => crate::domain::currency::parse_currency(&settings.currency).map_err(AppError::bad_request)?,
    };
    let now = now_ms();

    let id = db
		.with_conn(|conn| {
			conn.execute(
				"INSERT INTO paydays (title, cadence, scheduled_date, pay_date, expected_amount, note, is_closed, currency, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8)",
				params![
					title,
					input.cadence.as_str(),
					scheduled.format("%Y-%m-%d").to_string(),
					pay_date.format("%Y-%m-%d").to_string(),
					expected,
					note,
					currency,
					now
				],
			)
			.map_err(|e| e.to_string())?;
			Ok(conn.last_insert_rowid())
		})
		.map_err(|e| {
			if e == "NOT_FOUND" {
				AppError::not_found("Payday not found")
			} else if e == "CLOSED" {
				AppError::bad_request("This payday is finished")
			} else {
				AppError::internal(e)
			}
		})?;

    Ok(get_payday_detail(db, id)?.payday)
}

pub fn delete_payday(db: &Db, id: i64) -> Result<(), AppError> {
	db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		let meta: Option<(String, i64)> = tx
			.query_row("SELECT cadence, is_closed FROM paydays WHERE id = ?1", [id], |r| {
				Ok((r.get(0)?, r.get(1)?))
			})
			.optional()
			.map_err(|e| e.to_string())?;
		let (cadence, is_closed) = match meta {
			None => return Err("NOT_FOUND".to_string()),
			Some(row) => row,
		};
		if is_closed != 0 {
			return Err("CLOSED".to_string());
		}
		if cadence != "OTHER" {
			return Err("NOT_CUSTOM".to_string());
		}

		let completed_item_ids: Vec<i64> = {
			let mut stmt = tx
				.prepare("SELECT id FROM route_items WHERE payday_id = ?1 AND is_done = 1 AND template_id IS NOT NULL")
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([id], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			let mut ids = Vec::new();
			for row in rows {
				ids.push(row.map_err(|e| e.to_string())?);
			}
			ids
		};
		for item_id in completed_item_ids {
			let item = tx.query_row(ITEM_BY_ID, [item_id], row_to_item)
				.map_err(|e| e.to_string())?;
			if let Some(tid) = item.template_id
				&& completion_counted(&tx, &item, Some(&cadence))?
			{
				tx.execute(
					"UPDATE template_items SET installments_completed = MAX(0, installments_completed - 1) WHERE id = ?1",
					[tid],
				).map_err(|e| e.to_string())?;
			}
		}

		tx.execute("DELETE FROM activity_events WHERE payday_id = ?1", [id])
			.map_err(|e| e.to_string())?;
		tx.execute("DELETE FROM payday_incomes WHERE payday_id = ?1", [id])
			.map_err(|e| e.to_string())?;
		// Preserve provenance on surviving expenses when a payday is deleted (Phase 2 Decision #3).
		tx.execute(
			"UPDATE transactions SET source = 'PAYDAY'
			 WHERE deleted_at IS NULL
			   AND (route_item_id IN (SELECT id FROM route_items WHERE payday_id = ?1)
			        OR detached_from_route_item_id IN (SELECT id FROM route_items WHERE payday_id = ?1))",
			[id],
		)
		.map_err(|e| e.to_string())?;
		tx.execute("DELETE FROM route_items WHERE payday_id = ?1", [id])
			.map_err(|e| e.to_string())?;
		tx.execute("DELETE FROM paydays WHERE id = ?1", [id])
			.map_err(|e| e.to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Payday not found")
		} else if e == "CLOSED" {
			AppError::bad_request("Reopen this payday before deleting it")
		} else if e == "NOT_CUSTOM" {
			AppError::bad_request("Only one-off custom paydays can be deleted")
		} else {
			AppError::internal(e)
		}
	})
}

pub fn add_income(
    db: &Db,
    payday_id: i64,
    input: AddIncomeInput,
) -> Result<PaydayDetail, AppError> {
    let parsed = parse_amount(Some(&input.amount)).map_err(AppError::bad_request)?;
    if parsed.cents <= 0 {
        return Err(AppError::bad_request("Enter an amount greater than zero"));
    }
    let received_at = match input.received_at.as_deref() {
        Some(d) if !d.trim().is_empty() => {
            parse_iso_date(d).map_err(AppError::bad_request)?;
            d.trim().to_string()
        }
        _ => chrono::Utc::now()
            .date_naive()
            .format("%Y-%m-%d")
            .to_string(),
    };
    let note = input
        .note
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if input.source == IncomeSource::Other && note.is_none() {
        return Err(AppError::bad_request("Describe other income"));
    }
    let gross_amount =
        parse_optional_amount(input.gross_amount.as_deref()).map_err(AppError::bad_request)?;
    let breakdown_json = match input.breakdown {
        Some(lines) => {
            let cleaned: Vec<PayslipLine> = lines
                .into_iter()
                .filter_map(|line| {
                    let label = line.label.trim().to_string();
                    if label.is_empty() || line.amount <= 0 {
                        None
                    } else {
                        Some(PayslipLine {
                            label,
                            amount: line.amount,
                            kind: line.kind,
                            minutes: line.minutes.filter(|&m| m > 0),
                        })
                    }
                })
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(serde_json::to_string(&cleaned).map_err(|e| AppError::internal(e.to_string()))?)
            }
        }
        None => None,
    };
    let now = now_ms();

    db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		let is_closed: Option<i64> = tx
			.query_row("SELECT is_closed FROM paydays WHERE id = ?1", [payday_id], |r| r.get(0))
			.optional()
			.map_err(|e| e.to_string())?;
		match is_closed {
			None => return Err("NOT_FOUND".to_string()),
			Some(1) => return Err("CLOSED".to_string()),
			_ => {}
		}

		tx.execute(
			"INSERT INTO payday_incomes (payday_id, amount, source, note, received_at, gross_amount, breakdown_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
			params![payday_id, parsed.cents, input.source.as_str(), note, received_at, gross_amount, breakdown_json, now],
		)
		.map_err(|e| e.to_string())?;

		tx.execute(
			"UPDATE paydays SET received_amount = (SELECT COALESCE(SUM(amount), 0) FROM payday_incomes WHERE payday_id = ?1), received_at = (SELECT MIN(received_at) FROM payday_incomes WHERE payday_id = ?1) WHERE id = ?1",
			[payday_id],
		)
		.map_err(|e| e.to_string())?;

		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Payday not found")
		} else if e == "CLOSED" {
			AppError::bad_request("This payday is finished")
		} else {
			AppError::internal(e)
		}
	})?;

    get_payday_detail(db, payday_id)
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
			let is_closed: Option<i64> = tx
				.query_row("SELECT is_closed FROM paydays WHERE id = ?1", [payday_id], |r| r.get(0))
				.optional()
				.map_err(|e| e.to_string())?;
			match is_closed {
				None => return Err("NOT_FOUND".to_string()),
				Some(1) => return Err("CLOSED".to_string()),
				_ => {}
			}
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
		.map_err(|e| {
			if e == "NOT_FOUND" {
				AppError::not_found("Payday not found")
			} else if e == "CLOSED" {
				AppError::bad_request("This payday is finished")
			} else {
				AppError::internal(e)
			}
		})?;

    db.with_conn(|conn| {
		conn.query_row(ITEM_BY_ID, [id], row_to_item)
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
			.ok_or_else(|| "NOT_FOUND".to_string())?;

		if let Some(pid) = item.payday_id {
			let is_closed: i64 = tx
				.query_row("SELECT is_closed FROM paydays WHERE id = ?1", [pid], |r| r.get(0))
				.map_err(|e| e.to_string())?;
			if is_closed != 0 {
				return Err("CLOSED".to_string());
			}
		}

		// Skipping a checked item (especially one with payment evidence) must not
		// silently turn a completion into a new reservation.
		if item.is_done && input.decision == Decision::Skipped {
			return Err("CHECKED".into());
		}

		if move_to_next {
			let pid = item.payday_id.ok_or_else(|| "NO_PAYDAY".to_string())?;
			let cur_payday = tx
				.query_row(
					"SELECT id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, note, is_closed, currency, created_at FROM paydays WHERE id = ?1",
					[pid],
					row_to_payday,
				)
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
					let cur_currency = crate::domain::currency::parse_currency(&settings.as_ref().unwrap().currency)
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
		let reason = input.reason.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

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
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Route item not found")
		} else if e == "CLOSED" {
			AppError::bad_request("This payday is finished")
		} else if e == "NO_PAYDAY" {
			AppError::bad_request("Assign this item to a payday first")
		} else if e == "CHECKED" {
			AppError::bad_request("Unmark this item before skipping or moving it.")
		} else {
			AppError::internal(e)
		}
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
fn apply_item_done_transition(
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
		).map_err(|e| e.to_string())?;
		record_activity(
			conn,
			"decide",
			item.payday_id,
			"route_item",
			Some(item.id),
			&format!("Chose full for {}", item.name),
		).map_err(|e| e.to_string())?;
	} else {
		conn.execute(
			"UPDATE route_items SET is_done = ?1 WHERE id = ?2",
			params![if next_done { 1 } else { 0 }, item.id],
		).map_err(|e| e.to_string())?;
	}

	if let Some(tid) = item.template_id && should_step {
		let delta: i64 = if next_done { 1 } else { -1 };
		conn.execute(
			"UPDATE template_items SET installments_completed = MAX(0, installments_completed + ?1) WHERE id = ?2",
			params![delta, tid],
		).map_err(|e| e.to_string())?;
	}

	// This separate update follows the state-change reset trigger and does not
	// bump the public item revision a second time.
	conn.execute(
		"UPDATE route_items SET installment_step = ?1 WHERE id = ?2",
		params![if next_done { Some(i64::from(should_step)) } else { None }, item.id],
	).map_err(|e| e.to_string())?;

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
	).map_err(|e| e.to_string())?;
	Ok(())
}

fn installment_eligible(
	conn: &Connection, item: &RouteItem, payday_cadence: Option<&str>,
) -> Result<bool, String> {
	let Some(tid) = item.template_id else { return Ok(false); };
	let meta: Option<(String, i64, Option<i64>)> = conn.query_row(
		"SELECT fund_from, installment_per_payday, installment_count FROM template_items WHERE id = ?1",
		[tid],
		|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
	).optional().map_err(|e| e.to_string())?;
	Ok(meta.is_some_and(|(fund_from, per_payday, count)| {
		count.is_some()
			&& (per_payday != 0 || !(fund_from == "EVERY" && payday_cadence == Some("MID_MONTH")))
	}))
}

/// Older /pay versions marked items without advancing installments. The first mark since
/// the last unmark or move distinguishes old /pay ("TOGGLE_DONE") from the normal checklist transition.
/// Do not retroactively advance any completed installments in historical records.
fn completion_counted(
	conn: &Connection, item: &RouteItem, payday_cadence: Option<&str>,
) -> Result<bool, String> {
	let recorded_step: Option<i64> = conn.query_row(
		"SELECT installment_step FROM route_items WHERE id = ?1",
		[item.id],
		|r| r.get(0),
	).map_err(|e| e.to_string())?;
	if let Some(step) = recorded_step {
		return Ok(step == 1);
	}
	// Preserve legacy inference only where the original step was not recorded.
	if !installment_eligible(conn, item, payday_cadence)? {
		return Ok(false);
	}

	let first_mark: Option<String> = conn.query_row(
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
	).optional().map_err(|e| e.to_string())?;
	// Older records may predate activity. A pending checked item is normally a legacy
	// payment in that case; for explicit decisions, retain previous undo behavior.
	Ok(match first_mark.as_deref() {
		Some("TOGGLE_DONE") => false,
		Some(_) => true,
		None => item.decision != Decision::Pending,
	})
}

fn open_payday_cadence(conn: &Connection, payday_id: Option<i64>) -> Result<Option<String>, String> {
	if let Some(pid) = payday_id {
		let (is_closed, cadence): (i64, String) = conn.query_row(
			"SELECT is_closed, cadence FROM paydays WHERE id = ?1",
			[pid],
			|r| Ok((r.get(0)?, r.get(1)?)),
		).map_err(|e| e.to_string())?;
		if is_closed != 0 {
			return Err("CLOSED".into());
		}
		Ok(Some(cadence))
	} else {
		Ok(None)
	}
}

fn change_item_done(db: &Db, item_id: i64, input: Option<SetDoneInput>) -> Result<RouteItem, AppError> {
    db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;
		let item = tx
			.query_row(ITEM_BY_ID, [item_id], row_to_item)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "NOT_FOUND".to_string())?;

		let payday_cadence = open_payday_cadence(&tx, item.payday_id)?;

		let next_done = match input {
			Some(request) if request.is_done == item.is_done => return Ok(item),
			Some(request) if request.expected_revision != item.revision => return Err("STALE".into()),
			Some(request) => request.is_done,
			None => !item.is_done,
		};
		apply_item_done_transition(&tx, &item, payday_cadence.as_deref(), next_done)?;

		let updated = tx.query_row(ITEM_BY_ID, [item_id], row_to_item)
		.map_err(|e| e.to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(updated)
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Route item not found")
		} else if e == "STALE" {
			AppError {
				status: axum::http::StatusCode::CONFLICT,
				message: "Item changed. Refresh before confirming again.".into(),
			}
		} else if e == "CLOSED" {
			AppError::bad_request("This payday is finished")
		} else if e == "SKIPPED" {
			AppError::bad_request("Restore a skipped item before checking it off.")
		} else {
			AppError::internal(e)
		}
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
    .map_err(|e| {
        if e == "NOT_FOUND" {
            AppError::not_found("Payday not found")
        } else if e == "CLOSED" {
            AppError::bad_request("This payday is finished")
        } else {
            AppError::internal(e)
        }
    })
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
            .ok_or_else(|| "NOT_FOUND".to_string())?;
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
    .map_err(|e| {
        if e == "NOT_FOUND" {
            AppError::not_found("Route item not found")
        } else if e == "CLOSED" {
            AppError::bad_request("This payday is finished")
        } else {
            AppError::internal(e)
        }
    })
}

pub fn finish_payday(db: &Db, payday_id: i64) -> Result<Payday, AppError> {
    db.with_conn(|conn| {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let title: Option<String> = tx
            .query_row(
                "SELECT title FROM paydays WHERE id = ?1",
                [payday_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(title) = title else {
            return Err("NOT_FOUND".to_string());
        };
        ensure_payday_is_open(&tx, payday_id)?;
        tx.execute(
            "UPDATE paydays SET is_closed = 1 WHERE id = ?1",
            [payday_id],
        )
        .map_err(|e| e.to_string())?;
        record_activity(
            &tx,
            "finish",
            Some(payday_id),
            "payday",
            Some(payday_id),
            &format!("Finished {title}"),
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(|e| {
        if e == "NOT_FOUND" {
            AppError::not_found("Payday not found")
        } else if e == "CLOSED" {
            AppError::bad_request("This payday is finished")
        } else {
            AppError::internal(e)
        }
    })?;

    Ok(get_payday_detail(db, payday_id)?.payday)
}

pub fn sync_defaults_to_payday(db: &Db, payday_id: i64) -> Result<PaydayDetail, AppError> {
    db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		let payday = tx
			.query_row(
				"SELECT id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, note, is_closed, currency, created_at FROM paydays WHERE id = ?1",
				[payday_id],
				row_to_payday,
			)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "NOT_FOUND".to_string())?;
		if payday.is_closed {
			return Err("CLOSED".to_string());
		}

		let scheduled = parse_iso_date(&payday.scheduled_date)?;
		let is_first_half = payday.cadence == PaydayCadence::MidMonth;

		let mut tmpl_stmt = tx
			.prepare("SELECT id, name, default_amount, minimum_amount, due_day, fund_from, destination_id, installment_count, installments_completed, installment_per_payday, is_active, icon, is_archived, balance_snapshot, balance_updated_at, created_at FROM template_items WHERE is_archived = 0 AND is_active = 1 ORDER BY id ASC")
			.map_err(|e| e.to_string())?;
		let templates = tmpl_stmt
			.query_map([], |r| {
				Ok(TemplateItem {
					id: r.get(0)?,
					name: r.get(1)?,
					default_amount: r.get(2)?,
					minimum_amount: r.get(3)?,
					due_day: r.get(4)?,
					fund_from: FundFrom::from_db(&r.get::<_, String>(5)?),
					destination_id: r.get(6)?,
					installment_count: r.get(7)?,
					installments_completed: r.get(8)?,
					installment_per_payday: r.get::<_, i64>(9)? != 0,
					is_active: r.get::<_, i64>(10)? != 0,
					icon: r.get(11)?,
					is_archived: r.get::<_, i64>(12)? != 0,
					balance_snapshot: r.get(13)?,
					balance_updated_at: r.get(14)?,
					created_at: r.get(15)?,
				})
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		drop(tmpl_stmt);

		let mut sort: i64 = tx
			.query_row(
				"SELECT COALESCE(MAX(sort_order), 0) FROM route_items WHERE payday_id = ?1",
				[payday_id],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())?;

		for t in templates {
			if let Some(count) = t.installment_count
				&& t.installments_completed >= count
			{
				continue;
			}
			if !template_fits_payday(t.fund_from, t.due_day, payday.cadence, scheduled) {
				continue;
			}
			let already: Option<i64> = tx
				.query_row(
					"SELECT id FROM route_items WHERE payday_id = ?1 AND template_id = ?2",
					params![payday_id, t.id],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			if already.is_some() {
				continue;
			}

			let due_date = due_date_for_payday(t.fund_from, t.due_day, payday.cadence, scheduled);
			let (full, full_expr, minimum) = match (t.fund_from, t.installment_per_payday, t.default_amount) {
				(FundFrom::Every, false, Some(amt)) => {
					let share = split_every_amount(amt, is_first_half);
					let min_share = t.minimum_amount.map(|m| split_every_amount(m, is_first_half));
					(share, Some(format!("{}.{:02}", share / 100, share % 100)), min_share)
				}
				(FundFrom::Every, false, None) => {
					let min_share = t.minimum_amount.map(|m| split_every_amount(m, is_first_half));
					(0, None, min_share)
				}
				(_, _, Some(amt)) => (amt, Some(format!("{}.{:02}", amt / 100, amt % 100)), t.minimum_amount),
				(_, _, None) => (0, None, t.minimum_amount),
			};
			sort += 1;
			tx.execute(
				"INSERT INTO route_items (payday_id, destination_id, name, full_amount, full_amount_expr, minimum_amount, chosen_amount, decision, due_date, is_done, sort_order, template_id, icon) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 'PENDING', ?7, 0, ?8, ?9, ?10)",
				params![payday_id, t.destination_id, t.name, full, full_expr, minimum, due_date, sort, t.id, t.icon],
			)
			.map_err(|e| e.to_string())?;
		}

		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Payday not found")
		} else if e == "CLOSED" {
			AppError::bad_request("This payday is finished")
		} else {
			AppError::internal(e)
		}
	})?;

    get_payday_detail(db, payday_id)
}

pub fn list_templates(db: &Db) -> Result<Vec<TemplateItem>, AppError> {
    db.with_conn(|conn| {
		let mut stmt = conn
			.prepare("SELECT id, name, default_amount, minimum_amount, due_day, fund_from, destination_id, installment_count, installments_completed, installment_per_payday, is_active, icon, is_archived, balance_snapshot, balance_updated_at, created_at FROM template_items WHERE is_archived = 0 ORDER BY id ASC")
			.map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], |r| {
				Ok(TemplateItem {
					id: r.get(0)?,
					name: r.get(1)?,
					default_amount: r.get(2)?,
					minimum_amount: r.get(3)?,
					due_day: r.get(4)?,
					fund_from: FundFrom::from_db(&r.get::<_, String>(5)?),
					destination_id: r.get(6)?,
					installment_count: r.get(7)?,
					installments_completed: r.get(8)?,
					installment_per_payday: r.get::<_, i64>(9)? != 0,
					is_active: r.get::<_, i64>(10)? != 0,
					icon: r.get(11)?,
					is_archived: r.get::<_, i64>(12)? != 0,
					balance_snapshot: r.get(13)?,
					balance_updated_at: r.get(14)?,
					created_at: r.get(15)?,
				})
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		Ok(rows)
	})
	.map_err(map_err)
}

pub fn create_template(db: &Db, input: CreateTemplateInput) -> Result<TemplateItem, AppError> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::bad_request("Template name is required"));
    }
    let default_amount =
        parse_optional_amount(input.default_amount.as_deref()).map_err(AppError::bad_request)?;
    let minimum_amount =
        parse_optional_amount(input.minimum_amount.as_deref()).map_err(AppError::bad_request)?;
    let balance_snapshot =
        parse_optional_amount(input.balance_snapshot.as_deref()).map_err(AppError::bad_request)?;
    let balance_updated_at = input
        .balance_updated_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let now = now_ms();

    let installment_count = input.installment_count.filter(|&c| c >= 1);
    let installments_completed = match installment_count {
        Some(count) => input.installments_completed.unwrap_or(0).clamp(0, count),
        None => 0,
    };
    let installment_per_payday = input.installment_per_payday.unwrap_or(false)
        && input.fund_from == FundFrom::Every
        && installment_count.is_some();
    let id = db
		.with_conn(|conn| {
			conn.execute(
				"INSERT INTO template_items (name, default_amount, minimum_amount, due_day, fund_from, destination_id, installment_count, installments_completed, installment_per_payday, is_active, icon, is_archived, balance_snapshot, balance_updated_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10, 0, ?11, ?12, ?13)",
				params![
					name,
					default_amount,
					minimum_amount,
					input.due_day,
					input.fund_from.as_str(),
					input.destination_id,
					installment_count,
					installments_completed,
					if installment_per_payday { 1 } else { 0 },
					input.icon,
					balance_snapshot,
					balance_updated_at,
					now
				],
			)
			.map_err(|e| e.to_string())?;
			Ok(conn.last_insert_rowid())
		})
		.map_err(|e| {
			if e == "NOT_FOUND" {
				AppError::not_found("Payday not found")
			} else if e == "CLOSED" {
				AppError::bad_request("This payday is finished")
			} else {
				AppError::internal(e)
			}
		})?;

    if input.apply_to_open.unwrap_or(true) {
        for p in list_paydays(db, Some(false))? {
            let _ = sync_defaults_to_payday(db, p.id);
        }
    }

    list_templates(db)?
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| AppError::internal("Created template missing"))
}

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
        .map_err(|e| {
            if e == "NOT_FOUND" {
                AppError::not_found("Payday not found")
            } else if e == "CLOSED" {
                AppError::bad_request("This payday is finished")
            } else {
                AppError::internal(e)
            }
        })?;

    list_destinations(db)?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or_else(|| AppError::internal("Created destination missing"))
}

pub fn get_settings(db: &Db) -> Result<Settings, AppError> {
    db.with_conn(|conn| {
        conn.query_row(
			"SELECT currency, mid_month_salary, month_end_salary, pay_rule, spending_enabled FROM settings WHERE id = 1",
			[],
			|r| {
				let currency: String = r.get(0)?;
				let mid: Option<i64> = r.get(1)?;
				let end: Option<i64> = r.get(2)?;
				let rule_raw: Option<String> = r.get(3)?;
				let pay_rule = rule_raw
					.as_deref()
					.and_then(|s| serde_json::from_str::<PayRule>(s).ok())
					.map(|pr| pr.normalized())
					.unwrap_or_default();
				Ok(Settings {
					spending_enabled: r.get(4)?,
					currency,
					mid_month_salary: mid,
					month_end_salary: end,
					pay_rule,
				})
			},
		)
		.map_err(|e| e.to_string())
    })
    .map_err(map_err)
}

pub fn update_settings(db: &Db, input: UpdateSettingsInput) -> Result<Settings, AppError> {
    let cur = get_settings(db)?;
    let currency = match input.currency.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => crate::domain::currency::parse_currency(raw).map_err(AppError::bad_request)?,
        None => cur.currency,
    };
    let mid = match input.mid_month_salary {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.mid_month_salary,
    };
    let end = match input.month_end_salary {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.month_end_salary,
    };
    let pay_rule_changed = input.pay_rule.is_some();
    let rule = input
        .pay_rule
        .map(|r| r.normalized())
        .unwrap_or(cur.pay_rule);
    let rule_json = serde_json::to_string(&rule).map_err(map_err)?;
    db.with_conn(|conn| {
		conn.execute(
			"UPDATE settings SET currency = ?1, mid_month_salary = ?2, month_end_salary = ?3, pay_rule = ?4, spending_enabled = COALESCE(?5, spending_enabled) WHERE id = 1",
			params![currency, mid, end, rule_json, input.spending_enabled],
		)
		.map_err(|e| e.to_string())?;
		if pay_rule_changed {
			// Remove empty, unreceived scheduled open paydays so ensure_upcoming creates clean slots for the new rule
			conn.execute(
				"DELETE FROM paydays WHERE is_closed = 0 AND cadence IN ('MID_MONTH', 'MONTH_END') AND received_amount IS NULL AND NOT EXISTS (SELECT 1 FROM route_items WHERE payday_id = paydays.id) AND NOT EXISTS (SELECT 1 FROM payday_incomes WHERE payday_id = paydays.id)",
				[],
			)
			.map_err(|e| e.to_string())?;
		}
		Ok(())
	})
	.map_err(map_err)?;

    get_settings(db)
}

pub fn list_holidays(db: &Db) -> Result<Vec<Holiday>, AppError> {
    list_holidays_for_year(db, None)
}

pub fn list_holidays_for_year(db: &Db, year: Option<i32>) -> Result<Vec<Holiday>, AppError> {
    let mut rows = db
        .with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, date, name, kind, created_at FROM holidays ORDER BY date ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(Holiday {
                        id: r.get(0)?,
                        date: r.get(1)?,
                        name: r.get(2)?,
                        kind: HolidayKind::from_db(&r.get::<_, String>(3)?),
                        created_at: r.get(4)?,
                    })
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            Ok(rows)
        })
        .map_err(map_err)?;

    let mut seen: std::collections::HashSet<(String, String)> = rows
        .iter()
        .map(|h| (h.date.clone(), h.name.clone()))
        .collect();
    let cur_year = chrono::Local::now().year();
    let (start_year, end_year) = match year {
        Some(y) => {
            let clamped = y.clamp(2000, 2100);
            (clamped - 1, clamped + 1)
        }
        None => (cur_year, cur_year + 1),
    };
    for y in start_year..=end_year {
        for (date, name) in ph_national_holidays(y) {
            let iso = date.format("%Y-%m-%d").to_string();
            if seen.insert((iso.clone(), name.to_string())) {
                let synthetic_id = -((y as i64) * 10_000
                    + (date.month() as i64) * 100
                    + (date.day() as i64));
                rows.push(Holiday {
                    id: synthetic_id,
                    date: iso,
                    name: name.to_string(),
                    kind: HolidayKind::National,
                    created_at: 0,
                });
            }
        }
    }
    rows.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.name.cmp(&b.name)));
    Ok(rows)
}

pub fn add_holiday(db: &Db, input: CreateHolidayInput) -> Result<Holiday, AppError> {
    parse_iso_date(&input.date).map_err(AppError::bad_request)?;
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::bad_request("Holiday name is required"));
    }
    let now = now_ms();
    let id = db
        .with_conn(|conn| {
            conn.execute(
                "INSERT INTO holidays (date, name, kind, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![input.date.trim(), name, input.kind.as_str(), now],
            )
            .map_err(|e| e.to_string())?;
            Ok(conn.last_insert_rowid())
        })
        .map_err(|e| {
            if e == "NOT_FOUND" {
                AppError::not_found("Payday not found")
            } else if e == "CLOSED" {
                AppError::bad_request("This payday is finished")
            } else {
                AppError::internal(e)
            }
        })?;

    list_holidays(db)?
        .into_iter()
        .find(|h| h.id == id)
        .ok_or_else(|| AppError::internal("Created holiday missing"))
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

fn load_holiday_map(db: &Db) -> Result<HashMap<NaiveDate, HolidayKind>, AppError> {
    let mut map = HashMap::new();
    let cur_year = chrono::Local::now().year();
    for year in (cur_year - 1)..=(cur_year + 5) {
        for (date, _) in ph_national_holidays(year) {
            map.insert(date, HolidayKind::National);
        }
    }
    for h in list_holidays(db)? {
        if let Ok(d) = parse_iso_date(&h.date) {
            map.entry(d).or_insert(h.kind);
        }
    }
    Ok(map)
}

pub fn update_payday(
    db: &Db,
    payday_id: i64,
    input: UpdatePaydayInput,
) -> Result<Payday, AppError> {
    let cur = get_payday_detail(db, payday_id)?.payday;
    let expected = match input.expected_amount {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.expected_amount,
    };
    if cur.is_closed {
        return Err(AppError::bad_request("This payday is finished"));
    }
    let note = match input.note {
        Some(n) => {
            let trimmed = n.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => cur.note,
    };
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE paydays SET expected_amount = ?1, note = ?2 WHERE id = ?3",
            params![expected, note, payday_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(map_err)?;
    Ok(get_payday_detail(db, payday_id)?.payday)
}

pub fn reopen_payday(db: &Db, payday_id: i64) -> Result<Payday, AppError> {
    db.with_conn(|conn| {
        let latest_closed_id: Option<i64> = conn
			.query_row(
				"SELECT id FROM paydays WHERE is_closed = 1 ORDER BY pay_date DESC, id DESC LIMIT 1",
				[],
				|r| r.get(0),
			)
			.optional()
			.map_err(|e| e.to_string())?;
        if latest_closed_id != Some(payday_id) {
            return Err("NOT_LATEST_CLOSED".to_string());
        }
        conn.execute(
            "UPDATE paydays SET is_closed = 0 WHERE id = ?1",
            [payday_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(|e| {
        if e == "NOT_LATEST_CLOSED" {
            AppError::bad_request("Only the most recent finished payday can be reopened")
        } else {
            AppError::internal(e)
        }
    })?;
    Ok(get_payday_detail(db, payday_id)?.payday)
}

/// One-time confirmation of a legacy (`currency: NULL`) payday's currency.
/// Confirmed payday currencies are immutable.
pub fn confirm_payday_currency(
    db: &Db,
    payday_id: i64,
    raw_currency: &str,
) -> Result<Payday, AppError> {
    let confirmed = crate::domain::currency::parse_currency(raw_currency)
        .map_err(AppError::bad_request)?;
    let updated = db
        .with_conn(|conn| {
            let tx = conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(|e| e.to_string())?;
            let existing: Option<Option<String>> = tx
                .query_row(
                    "SELECT currency FROM paydays WHERE id = ?1",
                    [payday_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            let Some(current_opt) = existing else {
                return Ok(0usize);
            };
            if let Some(current) = current_opt {
                if crate::domain::currency::currencies_match(&current, &confirmed) {
                    return Ok(1usize);
                }
                return Err("IMMUTABLE_CURRENCY".to_string());
            }
            let n = tx
                .execute(
                    "UPDATE paydays SET currency = ?1 WHERE id = ?2",
                    params![confirmed, payday_id],
                )
                .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(n)
        })
        .map_err(|e| match e.as_str() {
            "IMMUTABLE_CURRENCY" => AppError::bad_request(
                "This payday's currency is already confirmed and cannot be changed.",
            ),
            _ => AppError::internal(e),
        })?;
    if updated == 0 {
        return Err(AppError::not_found("Payday not found"));
    }
    Ok(get_payday_detail(db, payday_id)?.payday)
}

fn clamp_day(year: i32, month: u32, day: u8) -> NaiveDate {
    let mut d = day as u32;
    loop {
        if let Some(date) = NaiveDate::from_ymd_opt(year, month, d) {
            return date;
        }
        d -= 1;
    }
}

fn next_scheduled_slot(after: NaiveDate, rule: &PayRule) -> (NaiveDate, PaydayCadence, String) {
    let [d1, d2] = rule.days_of_month;
    let first_this = clamp_day(after.year(), after.month(), d1);
    if first_this > after {
        return (
            first_this,
            PaydayCadence::MidMonth,
            format!(
                "{} Payday",
                first_this.format("%B %e").to_string().replace("  ", " ")
            ),
        );
    }
    let second_this = clamp_day(after.year(), after.month(), d2);
    if second_this > after {
        return (
            second_this,
            PaydayCadence::MonthEnd,
            format!(
                "{} Payday",
                second_this.format("%B %e").to_string().replace("  ", " ")
            ),
        );
    }
    let (ny, nm) = if after.month() == 12 {
        (after.year() + 1, 1)
    } else {
        (after.year(), after.month() + 1)
    };
    let first_next = clamp_day(ny, nm, d1);
    (
        first_next,
        PaydayCadence::MidMonth,
        format!(
            "{} Payday",
            first_next.format("%B %e").to_string().replace("  ", " ")
        ),
    )
}

pub fn ensure_upcoming_paydays(db: &Db, today_iso: &str) -> Result<Vec<Payday>, AppError> {
    let today = parse_iso_date(today_iso).map_err(AppError::bad_request)?;
    let settings = get_settings(db)?;
    let holidays_map = load_holiday_map(db)?;
    let overrides_map = load_override_map(db)?;
    let [d1, d2] = settings.pay_rule.days_of_month;

    let mut slots = Vec::with_capacity(2);
    for (day, cadence) in [(d1, PaydayCadence::MidMonth), (d2, PaydayCadence::MonthEnd)] {
        let mut offset = 0_i32;
        loop {
            let total_m = (today.year() * 12 + today.month() as i32 - 1) + offset;
            let y = total_m / 12;
            let m = (total_m % 12 + 1) as u32;
            let sched = clamp_day(y, m, day);
            if sched >= today {
                slots.push((offset, day, cadence));
                break;
            }
            offset += 1;
        }
    }

    let newly_created_ids = db
		.with_conn(|conn| {
			let tx = conn.transaction().map_err(|e| e.to_string())?;
			let mut created = Vec::new();
			for (start_offset, day, cadence) in slots {
				let mut offset = start_offset;
				for _ in 0..48 {
					let total_m = (today.year() * 12 + today.month() as i32 - 1) + offset;
					let y = total_m / 12;
					let m = (total_m % 12 + 1) as u32;
					let sched = clamp_day(y, m, day);
					let sched_str = sched.format("%Y-%m-%d").to_string();
					let existing: Option<(i64, i64)> = tx
						.query_row(
							"SELECT id, is_closed FROM paydays WHERE scheduled_date = ?1",
							[&sched_str],
							|r| Ok((r.get(0)?, r.get(1)?)),
						)
						.optional()
						.map_err(|e| e.to_string())?;
					match existing {
						Some((_, 1)) => {
							offset += 1;
							continue;
						}
						Some((_, _)) => break,
						None => {
							let pay_date =
								shift_pay_date(sched, &settings.pay_rule, &holidays_map, &overrides_map);
							let title = format!(
								"{} Payday",
								sched.format("%B %e").to_string().replace("  ", " ")
							);
							let cur_currency = crate::domain::currency::parse_currency(&settings.currency)
								.map_err(|e| e.to_string())?;
							tx.execute(
								"INSERT INTO paydays (title, cadence, scheduled_date, pay_date, is_closed, currency, created_at) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
								params![
									title,
									cadence.as_str(),
									sched_str,
									pay_date.format("%Y-%m-%d").to_string(),
									cur_currency,
									now_ms()
								],
							)
							.map_err(|e| e.to_string())?;
							created.push(tx.last_insert_rowid());
							break;
						}
					}
				}
			}
			tx.commit().map_err(|e| e.to_string())?;
			Ok(created)
		})
		.map_err(map_err)?;

    for pid in newly_created_ids {
        let _ = sync_defaults_to_payday(db, pid);
    }

    list_paydays(db, Some(false))
}

pub fn update_income_breakdown(
    db: &Db,
    payday_id: i64,
    income_id: i64,
    input: UpdateIncomeBreakdownInput,
) -> Result<PaydayDetail, AppError> {
    let gross_amount =
        parse_optional_amount(input.gross_amount.as_deref()).map_err(AppError::bad_request)?;
    let breakdown_json = match input.breakdown {
        Some(lines) => {
            let cleaned: Vec<PayslipLine> = lines
                .into_iter()
                .filter_map(|line| {
                    let label = line.label.trim().to_string();
                    if label.is_empty() || line.amount <= 0 {
                        None
                    } else {
                        Some(PayslipLine {
                            label,
                            amount: line.amount,
                            kind: line.kind,
                            minutes: line.minutes.filter(|&m| m > 0),
                        })
                    }
                })
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(serde_json::to_string(&cleaned).map_err(|e| AppError::internal(e.to_string()))?)
            }
        }
        None => None,
    };

    let new_amount = match input.amount.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            let parsed = parse_amount(Some(raw)).map_err(AppError::bad_request)?;
            if parsed.cents <= 0 {
                return Err(AppError::bad_request("Amount must be greater than zero"));
            }
            Some(parsed.cents)
        }
        _ => None,
    };
    let new_received_at = match input.received_at.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            parse_iso_date(raw).map_err(AppError::bad_request)?;
            Some(raw.trim().to_string())
        }
        _ => None,
    };

    // Allowed on finished paydays for metadata corrections (breakdown, date, or net sync).
    db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		let changed = tx
			.execute(
				"UPDATE payday_incomes SET gross_amount = ?1, breakdown_json = ?2 WHERE id = ?3 AND payday_id = ?4",
				params![gross_amount, breakdown_json, income_id, payday_id],
			)
			.map_err(|e| e.to_string())?;
		if changed == 0 {
			return Err("NOT_FOUND".to_string());
		}
		if let Some(cents) = new_amount {
			tx.execute(
				"UPDATE payday_incomes SET amount = ?1 WHERE id = ?2 AND payday_id = ?3",
				params![cents, income_id, payday_id],
			)
			.map_err(|e| e.to_string())?;
			tx.execute(
				"UPDATE paydays SET received_amount = (SELECT COALESCE(SUM(amount), 0) FROM payday_incomes WHERE payday_id = ?1) WHERE id = ?1",
				[payday_id],
			)
			.map_err(|e| e.to_string())?;
		}
		if let Some(ref date) = new_received_at {
			tx.execute(
				"UPDATE payday_incomes SET received_at = ?1 WHERE id = ?2 AND payday_id = ?3",
				params![date, income_id, payday_id],
			)
			.map_err(|e| e.to_string())?;
			tx.execute(
				"UPDATE paydays SET received_at = (SELECT MIN(received_at) FROM payday_incomes WHERE payday_id = ?1) WHERE id = ?1",
				[payday_id],
			)
			.map_err(|e| e.to_string())?;
			let item_count: i64 = tx
				.query_row(
					"SELECT COUNT(*) FROM route_items WHERE payday_id = ?1",
					[payday_id],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			if item_count == 0 {
				let parsed_date = parse_iso_date(date).map_err(|e| e.to_string())?;
				let new_title = format!(
					"{}",
					parsed_date.format("%B %e")
				)
				.replace("  ", " ");
				let new_cadence = if parsed_date.day() <= 20 {
					PaydayCadence::MidMonth
				} else {
					PaydayCadence::MonthEnd
				};
				tx.execute(
					"UPDATE paydays SET pay_date = ?1, scheduled_date = ?1, title = ?2, cadence = ?3 WHERE id = ?4",
					params![date, new_title, new_cadence.as_str(), payday_id],
				)
				.map_err(|e| e.to_string())?;
			}
		}
		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Income entry not found")
		} else {
			AppError::internal(e)
		}
	})?;
    get_payday_detail(db, payday_id)
}

pub fn remove_income(db: &Db, payday_id: i64, income_id: i64) -> Result<PaydayDetail, AppError> {
    db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		ensure_payday_is_open(&tx, payday_id)?;
		let changed = tx
			.execute(
				"DELETE FROM payday_incomes WHERE id = ?1 AND payday_id = ?2",
				params![income_id, payday_id],
			)
			.map_err(|e| e.to_string())?;
		if changed == 0 {
			return Err("NOT_FOUND".to_string());
		}
		tx.execute(
			"UPDATE paydays SET received_amount = (SELECT CASE WHEN COUNT(*) = 0 THEN NULL ELSE SUM(amount) END FROM payday_incomes WHERE payday_id = ?1), received_at = (SELECT MIN(received_at) FROM payday_incomes WHERE payday_id = ?1) WHERE id = ?1",
			[payday_id],
		)
		.map_err(|e| e.to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Income entry not found")
		} else if e == "CLOSED" {
			AppError::bad_request("This payday is finished")
		} else {
			AppError::internal(e)
		}
	})?;
    get_payday_detail(db, payday_id)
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
            .map_err(|e| match e.as_str() {
                "NOT_FOUND" => AppError::not_found("Payday not found"),
                "CLOSED" => AppError::bad_request("This payday is finished"),
                _ => AppError::internal(e),
            })?;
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
    // omit = keep, Some(None) = clear, Some(Some(id)) = set
    let destination_id = match input.destination_id {
        None => cur.destination_id,
        Some(v) => v,
    };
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
            if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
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

pub fn update_template(
    db: &Db,
    template_id: i64,
    input: UpdateTemplateInput,
) -> Result<TemplateItem, AppError> {
    let cur = list_templates(db)?
        .into_iter()
        .find(|t| t.id == template_id)
        .ok_or_else(|| AppError::not_found("Template not found"))?;
    let name = input
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(cur.name);
    let default_amount = match input.default_amount {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.default_amount,
    };
    let minimum_amount = match input.minimum_amount {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.minimum_amount,
    };
    let due_day = input.due_day.unwrap_or(cur.due_day);
    let fund_from = input.fund_from.unwrap_or(cur.fund_from);
    // omit = keep, Some(None) = clear, Some(Some(id)) = set
    let destination_id = match input.destination_id {
        None => cur.destination_id,
        Some(v) => v,
    };
    let installment_count = input
        .installment_count
        .unwrap_or(cur.installment_count)
        .filter(|&c| c >= 1);
    let installments_completed = match installment_count {
        Some(count) => input
            .installments_completed
            .unwrap_or(cur.installments_completed)
            .clamp(0, count),
        None => 0,
    };
    let installment_per_payday = input
        .installment_per_payday
        .unwrap_or(cur.installment_per_payday)
        && fund_from == FundFrom::Every
        && installment_count.is_some();
    let icon = match input.icon {
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
        }
        None => cur.icon,
    };
    let balance_snapshot = match input.balance_snapshot {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.balance_snapshot,
    };
    let balance_updated_at = match input.balance_updated_at {
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
        }
        None => cur.balance_updated_at,
    };

    db.with_conn(|conn| {
		conn.execute(
			"UPDATE template_items SET name = ?1, default_amount = ?2, minimum_amount = ?3, due_day = ?4, fund_from = ?5, destination_id = ?6, installment_count = ?7, installments_completed = ?8, installment_per_payday = ?9, icon = ?10, balance_snapshot = ?11, balance_updated_at = ?12 WHERE id = ?13",
			params![name, default_amount, minimum_amount, due_day, fund_from.as_str(), destination_id, installment_count, installments_completed, if installment_per_payday { 1 } else { 0 }, icon, balance_snapshot, balance_updated_at, template_id],
		)
		.map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(map_err)?;

    list_templates(db)?
        .into_iter()
        .find(|t| t.id == template_id)
        .ok_or_else(|| AppError::not_found("Template not found"))
}

pub fn toggle_template_active(db: &Db, template_id: i64) -> Result<TemplateItem, AppError> {
    let cur = list_templates(db)?
        .into_iter()
        .find(|t| t.id == template_id)
        .ok_or_else(|| AppError::not_found("Template not found"))?;
    let next = if cur.is_active { 0 } else { 1 };
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE template_items SET is_active = ?1 WHERE id = ?2",
            params![next, template_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(map_err)?;

    list_templates(db)?
        .into_iter()
        .find(|t| t.id == template_id)
        .ok_or_else(|| AppError::not_found("Template not found"))
}

pub fn archive_template(db: &Db, template_id: i64) -> Result<(), AppError> {
    db.with_conn(|conn| {
        let changed = conn
            .execute(
                "UPDATE template_items SET is_archived = 1 WHERE id = ?1",
                [template_id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("NOT_FOUND".to_string());
        }
        Ok(())
    })
    .map_err(|e| {
        if e == "NOT_FOUND" {
            AppError::not_found("Template not found")
        } else {
            AppError::internal(e)
        }
    })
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
            return Err("NOT_FOUND".to_string());
        }
        Ok(())
    })
    .map_err(|e| {
        if e == "NOT_FOUND" {
            AppError::not_found("Destination not found")
        } else {
            AppError::internal(e)
        }
    })
}

pub fn remove_holiday(db: &Db, holiday_id: i64) -> Result<(), AppError> {
    db.with_conn(|conn| {
        let changed = conn
            .execute("DELETE FROM holidays WHERE id = ?1", [holiday_id])
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("NOT_FOUND".to_string());
        }
        Ok(())
    })
    .map_err(|e| {
        if e == "NOT_FOUND" {
            AppError::not_found("Holiday not found")
        } else {
            AppError::internal(e)
        }
    })
}

pub fn list_pay_overrides(db: &Db) -> Result<Vec<PayDateOverride>, AppError> {
    db.with_conn(|conn| {
        let mut stmt = conn
			.prepare("SELECT scheduled_date, pay_date FROM pay_date_overrides ORDER BY scheduled_date ASC")
			.map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PayDateOverride {
                    scheduled_date: r.get(0)?,
                    pay_date: r.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
    .map_err(map_err)
}

pub fn set_pay_override(db: &Db, input: SetPayOverrideInput) -> Result<PayDateOverride, AppError> {
    parse_iso_date(&input.scheduled_date).map_err(AppError::bad_request)?;
    parse_iso_date(&input.pay_date).map_err(AppError::bad_request)?;
    let sd = input.scheduled_date.trim().to_string();
    let pd = input.pay_date.trim().to_string();
    db.with_conn(|conn| {
		conn.execute(
			"INSERT INTO pay_date_overrides (scheduled_date, pay_date) VALUES (?1, ?2) ON CONFLICT(scheduled_date) DO UPDATE SET pay_date = excluded.pay_date",
			params![sd, pd],
		)
		.map_err(|e| e.to_string())?;
		conn.execute(
			"UPDATE paydays SET pay_date = ?1 WHERE scheduled_date = ?2 AND is_closed = 0",
			params![pd, sd],
		)
		.map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(map_err)?;
    Ok(PayDateOverride {
        scheduled_date: sd,
        pay_date: pd,
    })
}

pub fn clear_pay_override(db: &Db, scheduled_date: &str) -> Result<(), AppError> {
    let sched = parse_iso_date(scheduled_date).map_err(AppError::bad_request)?;
    let settings = get_settings(db)?;
    let holidays_map = load_holiday_map(db)?;
    let mut overrides_map = load_override_map(db)?;
    overrides_map.remove(&sched);
    let recomputed = shift_pay_date(sched, &settings.pay_rule, &holidays_map, &overrides_map)
        .format("%Y-%m-%d")
        .to_string();

    db.with_conn(|conn| {
        conn.execute(
            "DELETE FROM pay_date_overrides WHERE scheduled_date = ?1",
            [scheduled_date.trim()],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE paydays SET pay_date = ?1 WHERE scheduled_date = ?2 AND is_closed = 0",
            params![recomputed, scheduled_date.trim()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(map_err)
}

fn load_override_map(db: &Db) -> Result<HashMap<NaiveDate, NaiveDate>, AppError> {
    db.with_conn(|conn| {
        let mut stmt = conn
            .prepare("SELECT scheduled_date, pay_date FROM pay_date_overrides")
            .map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (s, p) = row.map_err(|e| e.to_string())?;
            if let (Ok(sd), Ok(pd)) = (parse_iso_date(&s), parse_iso_date(&p)) {
                map.insert(sd, pd);
            }
        }
        Ok(map)
    })
    .map_err(map_err)
}
