//! Shared SQLite mappers, guards, and error translators for Payday services.

use crate::domain::paydays::{PaydayItemSummaryInput, compute_available_balance};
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
        "TEMPLATE_NOT_FOUND" => AppError::not_found("Template not found"),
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
        actual_paid_currency: None,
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

pub(crate) fn list_open_payday_ids(conn: &Connection) -> Result<Vec<i64>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM paydays WHERE is_closed = 0 ORDER BY pay_date ASC, id ASC")
        .map_err(|e| e.to_string())?;
    let ids = stmt
        .query_map([], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<i64>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(ids)
}

/// Returns the available balance (`money_in - effective_planned`) for an open payday,
/// or `None` if the payday does not exist or is closed.
/// Executes inside the caller's transaction using the shared domain summary rules.
pub(crate) fn open_payday_available_balance(
    conn: &Connection,
    payday_id: i64,
) -> Result<Option<i64>, String> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM paydays WHERE id = ?1 AND is_closed = 0",
            [payday_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if exists.is_none() {
        return Ok(None);
    }

    let mut inc_stmt = conn
        .prepare("SELECT amount FROM payday_incomes WHERE payday_id = ?1")
        .map_err(|e| e.to_string())?;
    let incomes = inc_stmt
        .query_map([payday_id], |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut item_stmt = conn
        .prepare(
            "SELECT decision, full_amount, chosen_amount
             FROM route_items
             WHERE payday_id = ?1 AND decision != 'SKIPPED'",
        )
        .map_err(|e| e.to_string())?;
    let raw_items = item_stmt
        .query_map([payday_id], |r| {
            Ok((
                Decision::from_db(&r.get::<_, String>(0)?),
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let items: Vec<PaydayItemSummaryInput<'_>> = raw_items
        .iter()
        .map(|&(decision, full_amount, chosen_amount)| PaydayItemSummaryInput {
            decision,
            full_amount,
            full_amount_expr: None,
            chosen_amount,
            is_done: false,
            actual_paid_amount: None,
            actual_paid_currency: None,
        })
        .collect();

    Ok(Some(compute_available_balance(None, incomes, &items)))
}

#[cfg(test)]
mod tests {
    use super::map_service_err;
    use axum::http::StatusCode;

    #[test]
    fn map_service_err_preserves_status_codes_and_messages() {
        let cases = [
            ("NOT_FOUND", StatusCode::NOT_FOUND, "Resource not found"),
            ("PAYDAY_NOT_FOUND", StatusCode::NOT_FOUND, "Payday not found"),
            ("ITEM_NOT_FOUND", StatusCode::NOT_FOUND, "Route item not found"),
            ("INCOME_NOT_FOUND", StatusCode::NOT_FOUND, "Income entry not found"),
            ("TEMPLATE_NOT_FOUND", StatusCode::NOT_FOUND, "Template not found"),
            ("DESTINATION_NOT_FOUND", StatusCode::NOT_FOUND, "Destination not found"),
            ("HOLIDAY_NOT_FOUND", StatusCode::NOT_FOUND, "Holiday not found"),
            ("CLOSED", StatusCode::BAD_REQUEST, "This payday is finished"),
            (
                "NOT_LATEST_CLOSED",
                StatusCode::BAD_REQUEST,
                "Only the most recent finished payday can be reopened",
            ),
            (
                "HAS_PAID_BILLS",
                StatusCode::BAD_REQUEST,
                "Payday has paid items or recorded income and cannot be deleted",
            ),
            (
                "IMMUTABLE_CURRENCY",
                StatusCode::BAD_REQUEST,
                "This payday's currency is already confirmed and cannot be changed.",
            ),
            (
                "STALE_REVISION",
                StatusCode::CONFLICT,
                "Item changed on another device; refresh and try again",
            ),
            (
                "unexpected sqlite failure",
                StatusCode::INTERNAL_SERVER_ERROR,
                "Internal server error",
            ),
        ];
        for (code, expected_status, expected_msg) in cases {
            let err = map_service_err(code.to_string());
            assert_eq!(err.status, expected_status, "code={code}");
            assert_eq!(err.message, expected_msg, "code={code}");
        }
    }

    #[test]
    fn open_payday_available_balance_matches_domain_summary_and_guards_closed() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE paydays (id INTEGER PRIMARY KEY, is_closed INTEGER NOT NULL);
             CREATE TABLE payday_incomes (id INTEGER PRIMARY KEY, payday_id INTEGER NOT NULL, amount INTEGER NOT NULL);
             CREATE TABLE route_items (
                 id INTEGER PRIMARY KEY,
                 payday_id INTEGER NOT NULL,
                 decision TEXT NOT NULL,
                 full_amount INTEGER NOT NULL,
                 chosen_amount INTEGER NOT NULL
             );
             INSERT INTO paydays (id, is_closed) VALUES (1, 0), (2, 1);
             INSERT INTO payday_incomes (payday_id, amount) VALUES (1, 2500000), (1, 50000);
             INSERT INTO route_items (payday_id, decision, full_amount, chosen_amount) VALUES
                 (1, 'PENDING', 500000, 0),
                 (1, 'FULL', 200000, 200000),
                 (1, 'MINIMUM', 150000, 50000),
                 (1, 'CUSTOM', 100000, 75000),
                 (1, 'SKIPPED', 300000, 300000);",
        )
        .unwrap();

        // 2,550,000 - (500,000 + 200,000 + 50,000 + 75,000) = 1,725,000
        assert_eq!(
            super::open_payday_available_balance(&conn, 1).unwrap(),
            Some(1_725_000)
        );
        // Closed and missing paydays return None.
        assert_eq!(super::open_payday_available_balance(&conn, 2).unwrap(), None);
        assert_eq!(
            super::open_payday_available_balance(&conn, 999).unwrap(),
            None
        );
    }
}
