//! Default recurring obligations (templates) and syncing into open paydays.

use crate::auth::now_ms;
use crate::db::Db;
use crate::domain::{
    FundFrom, PaydayCadence, due_date_for_payday, parse_iso_date, parse_optional_amount,
    split_every_amount, template_fits_payday,
};
use crate::error::AppError;
use crate::services::common::{
    PAYDAY_COLUMNS, list_open_payday_ids, map_err, map_service_err, row_to_payday,
};
use crate::services::models::{CreateTemplateInput, TemplateItem, UpdateTemplateInput};
use rusqlite::{OptionalExtension, Row, params};

const TEMPLATE_COLUMNS: &str = "id, name, default_amount, minimum_amount, due_day, fund_from, destination_id, installment_count, installments_completed, installment_per_payday, is_active, icon, is_archived, balance_snapshot, balance_updated_at, created_at";

fn row_to_template(r: &Row<'_>) -> Result<TemplateItem, rusqlite::Error> {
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
}

fn normalize_installments(
    fund_from: FundFrom,
    raw_count: Option<i64>,
    raw_completed: i64,
    raw_per_payday: bool,
) -> (Option<i64>, i64, bool) {
    let count = raw_count.filter(|&c| c >= 1);
    let completed = match count {
        Some(c) => raw_completed.clamp(0, c),
        None => 0,
    };
    let per_payday = raw_per_payday && fund_from == FundFrom::Every && count.is_some();
    (count, completed, per_payday)
}

pub(crate) fn sync_templates_into_payday(db: &Db, payday_id: i64) -> Result<(), AppError> {
    db.with_conn(|conn| {
		let tx = conn.transaction().map_err(|e| e.to_string())?;
		let sql = format!("SELECT {PAYDAY_COLUMNS} FROM paydays WHERE id = ?1");
		let payday = tx
			.query_row(&sql, [payday_id], row_to_payday)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "PAYDAY_NOT_FOUND".to_string())?;
		if payday.is_closed {
			return Err("CLOSED".to_string());
		}

		let scheduled = parse_iso_date(&payday.scheduled_date)?;
		let is_first_half = payday.cadence == PaydayCadence::MidMonth;

		let tmpl_sql = format!(
			"SELECT {TEMPLATE_COLUMNS} FROM template_items WHERE is_archived = 0 AND is_active = 1 ORDER BY id ASC"
		);
		let mut tmpl_stmt = tx.prepare(&tmpl_sql).map_err(|e| e.to_string())?;
		let templates = tmpl_stmt
			.query_map([], row_to_template)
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
			let (full, full_expr, minimum) =
				match (t.fund_from, t.installment_per_payday, t.default_amount) {
					(FundFrom::Every, false, Some(amt)) => {
						let share = split_every_amount(amt, is_first_half);
						let min_share =
							t.minimum_amount.map(|m| split_every_amount(m, is_first_half));
						(
							share,
							Some(format!("{}.{:02}", share / 100, share % 100)),
							min_share,
						)
					}
					(FundFrom::Every, false, None) => {
						let min_share =
							t.minimum_amount.map(|m| split_every_amount(m, is_first_half));
						(0, None, min_share)
					}
					(_, _, Some(amt)) => (
						amt,
						Some(format!("{}.{:02}", amt / 100, amt % 100)),
						t.minimum_amount,
					),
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
	.map_err(map_service_err)
}

pub fn list_templates(db: &Db) -> Result<Vec<TemplateItem>, AppError> {
    db.with_conn(|conn| {
        let sql = format!(
            "SELECT {TEMPLATE_COLUMNS} FROM template_items WHERE is_archived = 0 ORDER BY id ASC"
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], row_to_template)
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

    let (installment_count, installments_completed, installment_per_payday) =
        normalize_installments(
            input.fund_from,
            input.installment_count,
            input.installments_completed.unwrap_or(0),
            input.installment_per_payday.unwrap_or(false),
        );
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
		.map_err(map_err)?;

    if input.apply_to_open.unwrap_or(true) {
        let open_ids = db
            .with_conn(|conn| list_open_payday_ids(conn))
            .map_err(map_err)?;
        for pid in open_ids {
            let _ = sync_templates_into_payday(db, pid);
        }
    }

    list_templates(db)?
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| AppError::internal("Created template missing"))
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
    let destination_id = input.destination_id.unwrap_or(cur.destination_id);
    let (installment_count, installments_completed, installment_per_payday) =
        normalize_installments(
            fund_from,
            input.installment_count.unwrap_or(cur.installment_count),
            input
                .installments_completed
                .unwrap_or(cur.installments_completed),
            input
                .installment_per_payday
                .unwrap_or(cur.installment_per_payday),
        );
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
    let balance_snapshot = match input.balance_snapshot {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.balance_snapshot,
    };
    let balance_updated_at = match input.balance_updated_at {
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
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
            return Err("TEMPLATE_NOT_FOUND".to_string());
        }
        Ok(())
    })
    .map_err(map_service_err)
}
