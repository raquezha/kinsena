//! Payday lifecycle, scheduling, summary computation, and income management.

use crate::auth::now_ms;
use crate::db::Db;
use crate::domain::currency::{currencies_match, parse_currency};
use crate::domain::{
    Decision, IncomeSource, PayRule, PaydayCadence, parse_amount, parse_iso_date,
    parse_optional_amount, shift_pay_date,
};
use crate::error::AppError;
use crate::services::activity::record_activity;
use crate::services::common::{
    ITEM_BY_ID, PAYDAY_COLUMNS, ensure_payday_is_open, map_err, map_service_err, row_to_item,
    row_to_payday,
};
use crate::services::defaults::sync_defaults_to_payday;
use crate::services::models::{
    AddIncomeInput, CreatePaydayInput, Payday, PaydayDetail, PaydayIncome, PaydaySummary,
    PayslipLine, RouteItem, UpdateIncomeBreakdownInput, UpdatePaydayInput,
};
use crate::services::route_items::{completion_counted, effective_item_amount};
use crate::services::settings::{get_settings, load_holiday_map, load_override_map};
use chrono::{Datelike, NaiveDate};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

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

fn clean_breakdown_json(breakdown: Option<Vec<PayslipLine>>) -> Result<Option<String>, AppError> {
    let Some(lines) = breakdown else {
        return Ok(None);
    };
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
        Ok(None)
    } else {
        serde_json::to_string(&cleaned).map(Some).map_err(map_err)
    }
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

pub(crate) fn next_scheduled_slot(
    after: NaiveDate,
    rule: &PayRule,
) -> (NaiveDate, PaydayCadence, String) {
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

pub fn list_paydays(db: &Db, closed: Option<bool>) -> Result<Vec<Payday>, AppError> {
    db.with_conn(|conn| {
		let sql = match closed {
			Some(true) => format!(
				"SELECT {PAYDAY_COLUMNS} FROM paydays WHERE is_closed = 1 ORDER BY pay_date DESC, id DESC"
			),
			Some(false) => format!(
				"SELECT {PAYDAY_COLUMNS} FROM paydays WHERE is_closed = 0 ORDER BY pay_date ASC, id ASC"
			),
			None => format!(
				"SELECT {PAYDAY_COLUMNS} FROM paydays ORDER BY pay_date DESC, id DESC"
			),
		};
		let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], row_to_payday)
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		Ok(rows)
	})
	.map_err(map_err)
}

pub fn get_payday_detail(db: &Db, payday_id: i64) -> Result<PaydayDetail, AppError> {
    db.with_conn(|conn| {
		let payday_sql = format!("SELECT {PAYDAY_COLUMNS} FROM paydays WHERE id = ?1");
		let payday = conn
			.query_row(&payday_sql, [payday_id], row_to_payday)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "PAYDAY_NOT_FOUND".to_string())?;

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
		let spending_budget_id = conn
			.query_row(
				"SELECT id FROM spending_budgets WHERE payday_id = ?1 AND (SELECT spending_enabled FROM settings WHERE id = 1)",
				[payday_id],
				|r| r.get(0),
			)
			.optional()
			.map_err(|e| e.to_string())?;
		Ok(PaydayDetail {
			spending_budget_id,
			payday,
			incomes,
			items,
			summary,
		})
	})
	.map_err(map_service_err)
}

pub fn create_payday(db: &Db, input: CreatePaydayInput) -> Result<Payday, AppError> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::bad_request("Title is required"));
    }
    let scheduled = parse_iso_date(&input.scheduled_date).map_err(AppError::bad_request)?;
    let settings = get_settings(db)?;
    let pay_date = match input.pay_date.as_deref() {
        Some(d) if !d.trim().is_empty() => parse_iso_date(d).map_err(AppError::bad_request)?,
        _ => {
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
    let currency = match input
        .currency
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => parse_currency(raw).map_err(AppError::bad_request)?,
        None => parse_currency(&settings.currency).map_err(AppError::bad_request)?,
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
		.map_err(map_err)?;

    Ok(get_payday_detail(db, id)?.payday)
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
			None => return Err("PAYDAY_NOT_FOUND".to_string()),
			Some(row) => row,
		};
		if is_closed != 0 {
			return Err("CLOSED_DELETE".to_string());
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
			let item = tx
				.query_row(ITEM_BY_ID, [item_id], row_to_item)
				.map_err(|e| e.to_string())?;
			if let Some(tid) = item.template_id
				&& completion_counted(&tx, &item, Some(&cadence))?
			{
				tx.execute(
					"UPDATE template_items SET installments_completed = MAX(0, installments_completed - 1) WHERE id = ?1",
					[tid],
				)
				.map_err(|e| e.to_string())?;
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
	.map_err(|e| match e.as_str() {
		"CLOSED_DELETE" => AppError::bad_request("Reopen this payday before deleting it"),
		"NOT_CUSTOM" => AppError::bad_request("Only one-off custom paydays can be deleted"),
		_ => map_service_err(e),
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
            return Err("PAYDAY_NOT_FOUND".to_string());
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
    .map_err(map_service_err)?;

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
    .map_err(map_service_err)?;
    Ok(get_payday_detail(db, payday_id)?.payday)
}

/// One-time confirmation of a legacy (`currency: NULL`) payday's currency.
/// Confirmed payday currencies are immutable.
pub fn confirm_payday_currency(
    db: &Db,
    payday_id: i64,
    raw_currency: &str,
) -> Result<Payday, AppError> {
    let confirmed = parse_currency(raw_currency).map_err(AppError::bad_request)?;
    let updated = db
        .with_conn(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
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
                if currencies_match(&current, &confirmed) {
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
        .map_err(map_service_err)?;
    if updated == 0 {
        return Err(AppError::not_found("Payday not found"));
    }
    Ok(get_payday_detail(db, payday_id)?.payday)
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
							let pay_date = shift_pay_date(
								sched,
								&settings.pay_rule,
								&holidays_map,
								&overrides_map,
							);
							let title = format!(
								"{} Payday",
								sched.format("%B %e").to_string().replace("  ", " ")
							);
							let cur_currency =
								parse_currency(&settings.currency).map_err(|e| e.to_string())?;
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
    let breakdown_json = clean_breakdown_json(input.breakdown)?;
    let now = now_ms();

    db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		ensure_payday_is_open(&tx, payday_id)?;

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
	.map_err(map_service_err)?;

    get_payday_detail(db, payday_id)
}

pub fn update_income_breakdown(
    db: &Db,
    payday_id: i64,
    income_id: i64,
    input: UpdateIncomeBreakdownInput,
) -> Result<PaydayDetail, AppError> {
    let gross_amount =
        parse_optional_amount(input.gross_amount.as_deref()).map_err(AppError::bad_request)?;
    let breakdown_json = clean_breakdown_json(input.breakdown)?;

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
			return Err("INCOME_NOT_FOUND".to_string());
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
				let new_title = format!("{}", parsed_date.format("%B %e")).replace("  ", " ");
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
	.map_err(map_service_err)?;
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
			return Err("INCOME_NOT_FOUND".to_string());
		}
		tx.execute(
			"UPDATE paydays SET received_amount = (SELECT CASE WHEN COUNT(*) = 0 THEN NULL ELSE SUM(amount) END FROM payday_incomes WHERE payday_id = ?1), received_at = (SELECT MIN(received_at) FROM payday_incomes WHERE payday_id = ?1) WHERE id = ?1",
			[payday_id],
		)
		.map_err(|e| e.to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(map_service_err)?;
    get_payday_detail(db, payday_id)
}
