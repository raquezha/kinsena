//! Shared SQLite mappers, guards, and error translators for Payday services.

use crate::domain::{Decision, PaydayCadence};
use crate::error::AppError;
use crate::services::models::{Payday, RouteItem};
use rusqlite::{Connection, OptionalExtension, Row};

pub(crate) const PAYDAY_COLUMNS: &str = "id, title, cadence, scheduled_date, pay_date, expected_amount, received_amount, received_at, note, is_closed, currency, created_at";

pub(crate) const ITEM_BY_ID: &str = "SELECT id, payday_id, destination_id, name, full_amount,
    full_amount_expr, minimum_amount, chosen_amount, decision, decision_reason,
    due_date, is_done, sort_order, template_id, icon, revision
    FROM route_items WHERE id = ?1";

pub(crate) fn map_err(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

pub(crate) fn map_service_err(e: String) -> AppError {
    match e.as_str() {
        "NOT_FOUND" => AppError::not_found("Resource not found"),
        "PAYDAY_NOT_FOUND" => AppError::not_found("Payday not found"),
        "ITEM_NOT_FOUND" => AppError::not_found("Route item not found"),
        "INCOME_NOT_FOUND" => AppError::not_found("Income entry not found"),
        "TEMPLATE_NOT_FOUND" => AppError::not_found("Default item not found"),
        "DESTINATION_NOT_FOUND" => AppError::not_found("Destination not found"),
        "HOLIDAY_NOT_FOUND" => AppError::not_found("Holiday not found"),
        "CLOSED" => AppError::bad_request("This payday is finished"),
        "NOT_LATEST_CLOSED" => {
            AppError::bad_request("Only the most recent finished payday can be reopened")
        }
        "HAS_PAID_BILLS" => {
            AppError::bad_request("Payday has paid items or recorded income and cannot be deleted")
        }
        "IMMUTABLE_CURRENCY" => AppError::bad_request(
            "This payday's currency is already confirmed and cannot be changed.",
        ),
        "STALE_REVISION" => {
            AppError::conflict("Item changed on another device; refresh and try again")
        }
        _ => AppError::internal(e),
    }
}

pub(crate) fn row_to_payday(row: &Row<'_>) -> Result<Payday, rusqlite::Error> {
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

pub(crate) fn row_to_item(row: &Row<'_>) -> Result<RouteItem, rusqlite::Error> {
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

pub(crate) fn ensure_payday_is_open(conn: &Connection, payday_id: i64) -> Result<(), String> {
    let is_closed: Option<i64> = conn
        .query_row(
            "SELECT is_closed FROM paydays WHERE id = ?1",
            [payday_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match is_closed {
        None => Err("PAYDAY_NOT_FOUND".to_string()),
        Some(1) => Err("CLOSED".to_string()),
        _ => Ok(()),
    }
}

pub(crate) fn open_payday_cadence(
    conn: &Connection,
    payday_id: Option<i64>,
) -> Result<Option<String>, String> {
    if let Some(pid) = payday_id {
        let (is_closed, cadence): (i64, String) = conn
            .query_row(
                "SELECT is_closed, cadence FROM paydays WHERE id = ?1",
                [pid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        if is_closed != 0 {
            return Err("CLOSED".into());
        }
        Ok(Some(cadence))
    } else {
        Ok(None)
    }
}
