use crate::{
	auth::now_ms,
	db::Db,
	error::AppError,
	services::record_activity,
};
use chrono::NaiveDate;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const MAX_AMOUNT: i64 = 1_000_000_000_000;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransactionInput {
	#[serde(rename = "type")]
	pub tx_type: String,
	pub amount: i64,
	#[serde(default)]
	pub currency: Option<String>,
	#[serde(default)]
	pub destination_id: Option<i64>,
	#[serde(default)]
	pub to_destination_id: Option<i64>,
	#[serde(default)]
	pub budget_id: Option<i64>,
	#[serde(default)]
	pub route_item_id: Option<i64>,
	#[serde(default)]
	pub category: String,
	#[serde(default)]
	pub merchant: String,
	#[serde(default)]
	pub note: String,
	#[serde(default)]
	pub source: Option<String>,
	#[serde(default)]
	pub client_tx_id: Option<String>,
	pub occurred_on: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
	pub id: i64,
	#[serde(rename = "type")]
	pub tx_type: String,
	pub amount: i64,
	pub currency: String,
	pub destination_id: Option<i64>,
	pub to_destination_id: Option<i64>,
	pub budget_id: Option<i64>,
	pub route_item_id: Option<i64>,
	pub category: String,
	pub merchant: String,
	pub note: String,
	pub source: String,
	pub client_tx_id: Option<String>,
	pub occurred_on: String,
	pub revision: i64,
	pub created_at: i64,
	pub updated_at: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BillPaymentInput {
	pub actual_amount: i64,
	pub expected_revision: i64,
	#[serde(default = "default_true")]
	pub record_transaction: bool,
	#[serde(default)]
	pub destination_id: Option<i64>,
	#[serde(default)]
	pub category: Option<String>,
	pub occurred_on: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UndoBillPaymentInput {
	pub expected_revision: i64,
}

fn default_true() -> bool {
	true
}

fn date_valid(value: &str) -> bool {
	NaiveDate::parse_from_str(value, "%Y-%m-%d")
		.is_ok_and(|d| d.format("%Y-%m-%d").to_string() == value)
}

fn tx_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Transaction> {
	Ok(Transaction {
		id: r.get(0)?,
		tx_type: r.get(1)?,
		amount: r.get(2)?,
		currency: r.get(3)?,
		destination_id: r.get(4)?,
		to_destination_id: r.get(5)?,
		budget_id: r.get(6)?,
		route_item_id: r.get(7)?,
		category: r.get(8)?,
		merchant: r.get(9)?,
		note: r.get(10)?,
		source: r.get(11)?,
		client_tx_id: r.get(12)?,
		occurred_on: r.get(13)?,
		revision: r.get(14)?,
		created_at: r.get(15)?,
		updated_at: r.get(16)?,
	})
}

const SELECT_COLS: &str = "id, type, amount, currency, destination_id, to_destination_id,
    budget_id, route_item_id, category, merchant, note, source, client_tx_id,
    occurred_on, revision, created_at, updated_at";

pub fn validate_tx(input: &TransactionInput) -> Result<(), AppError> {
	if !matches!(input.tx_type.as_str(), "EXPENSE" | "INCOME" | "TRANSFER" | "REFUND") {
		return Err(AppError::bad_request("Invalid transaction type"));
	}
	if input.amount <= 0 || input.amount > MAX_AMOUNT {
		return Err(AppError::bad_request("Amount must be greater than zero"));
	}
	if !date_valid(&input.occurred_on) {
		return Err(AppError::bad_request("Enter a valid YYYY-MM-DD date"));
	}
	if input.category.chars().count() > 50
		|| input.merchant.chars().count() > 100
		|| input.note.chars().count() > 500
	{
		return Err(AppError::bad_request("Text field exceeds maximum length"));
	}
	if let Some(c) = input.currency.as_deref().map(str::trim).filter(|s| !s.is_empty())
		&& (c.len() != 3 || !c.chars().all(|ch| ch.is_ascii_alphabetic()))
	{
		return Err(AppError::bad_request("Currency must be a 3-letter ISO code"));
	}
	if input.tx_type == "TRANSFER" {
		match (input.destination_id, input.to_destination_id) {
			(Some(a), Some(b)) if a != b => {}
			_ => {
				return Err(AppError::bad_request(
					"Transfers require two distinct destinations",
				));
			}
		}
	}
	if input.route_item_id.is_some() && input.budget_id.is_some() {
		return Err(AppError::bad_request(
			"Reserved bill payments cannot also consume a spending budget",
		));
	}
	if !matches!(input.tx_type.as_str(), "EXPENSE" | "REFUND") && input.budget_id.is_some() {
		return Err(AppError::bad_request(
			"Only expenses and refunds may attach to a spending budget",
		));
	}
	if let Some(src) = &input.source
		&& !matches!(src.as_str(), "MANUAL" | "PAYDAY" | "IMPORT" | "AI")
	{
		return Err(AppError::bad_request("Invalid transaction source"));
	}
	Ok(())
}

fn resolve_budget_id(
	conn: &rusqlite::Connection,
	input: &TransactionInput,
) -> Result<Option<i64>, String> {
	if input.budget_id.is_some()
		|| input.route_item_id.is_some()
		|| !matches!(input.tx_type.as_str(), "EXPENSE" | "REFUND")
	{
		return Ok(input.budget_id);
	}
	conn.query_row(
		"SELECT id FROM spending_budgets
		 WHERE ?1 BETWEEN start_date AND end_date
		 ORDER BY start_date DESC, id DESC LIMIT 1",
		params![input.occurred_on],
		|r| r.get::<_, i64>(0),
	)
	.optional()
	.map_err(|e| e.to_string())
}

pub fn list_transactions(db: &Db) -> Result<Vec<Transaction>, AppError> {
	let sql = format!(
		"SELECT {SELECT_COLS} FROM transactions WHERE deleted_at IS NULL ORDER BY occurred_on DESC, id DESC"
	);
	db.with_conn(|conn| {
		let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], tx_row)
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		Ok(rows)
	})
	.map_err(AppError::internal)
}

pub fn create_transaction(db: &Db, input: &TransactionInput) -> Result<Transaction, AppError> {
	validate_tx(input)?;
	let now = now_ms();
	let source = input.source.clone().unwrap_or_else(|| "MANUAL".into());
	let client_key = input
		.client_tx_id
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);

	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		if let Some(ref key) = client_key {
			let sql = format!(
				"SELECT deleted_at, {SELECT_COLS} FROM transactions WHERE client_tx_id = ?1"
			);
			let existing: Option<(Option<i64>, Transaction)> = tx
				.query_row(&sql, params![key], |r| {
					let deleted_at: Option<i64> = r.get(0)?;
					Ok((
						deleted_at,
						Transaction {
							id: r.get(1)?,
							tx_type: r.get(2)?,
							amount: r.get(3)?,
							currency: r.get(4)?,
							destination_id: r.get(5)?,
							to_destination_id: r.get(6)?,
							budget_id: r.get(7)?,
							route_item_id: r.get(8)?,
							category: r.get(9)?,
							merchant: r.get(10)?,
							note: r.get(11)?,
							source: r.get(12)?,
							client_tx_id: r.get(13)?,
							occurred_on: r.get(14)?,
							revision: r.get(15)?,
							created_at: r.get(16)?,
							updated_at: r.get(17)?,
						},
					))
				})
				.optional()
				.map_err(|e| e.to_string())?;
			if let Some((deleted_at, row)) = existing {
				if deleted_at.is_some() {
					return Err("DELETED_IDEM".to_string());
				}
				return Ok(row);
			}
		}

		let resolved_budget = resolve_budget_id(&tx, input)?;
		let currency = match input.currency.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
			Some(c) => c.to_uppercase(),
			None => tx
				.query_row("SELECT currency FROM settings LIMIT 1", [], |r| r.get(0))
				.optional()
				.map_err(|e| e.to_string())?
				.unwrap_or_else(|| "PHP".into()),
		};

		tx.execute(
			"INSERT INTO transactions (
			     type, amount, currency, destination_id, to_destination_id,
			     budget_id, route_item_id, category, merchant, note,
			     source, client_tx_id, occurred_on, created_at, updated_at
			 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
			params![
				input.tx_type,
				input.amount,
				currency,
				input.destination_id,
				input.to_destination_id,
				resolved_budget,
				input.route_item_id,
				input.category.trim(),
				input.merchant.trim(),
				input.note.trim(),
				source,
				client_key,
				input.occurred_on,
				now,
			],
		)
		.map_err(|e| format!("BAD_REF:{e}"))?;

		let id = tx.last_insert_rowid();
		let sql = format!("SELECT {SELECT_COLS} FROM transactions WHERE id = ?1");
		let saved = tx.query_row(&sql, params![id], tx_row).map_err(|e| e.to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(saved)
	})
	.map_err(|e| {
		if e == "DELETED_IDEM" {
			AppError {
				status: axum::http::StatusCode::CONFLICT,
				message: "This transaction key belongs to a deleted transaction.".into(),
			}
		} else if e.starts_with("BAD_REF:") {
			AppError::bad_request("Invalid budget, destination, or route item reference")
		} else {
			AppError::internal(e)
		}
	})
}

pub fn update_transaction(
	db: &Db,
	id: i64,
	input: &TransactionInput,
) -> Result<Transaction, AppError> {
	validate_tx(input)?;
	let now = now_ms();
	db.with_conn(|conn| {
		let resolved_budget = resolve_budget_id(conn, input)?;
		let n = conn
			.execute(
				"UPDATE transactions
				 SET type = ?1, amount = ?2, destination_id = ?3, to_destination_id = ?4,
				     budget_id = ?5, route_item_id = ?6, category = ?7, merchant = ?8,
				     note = ?9, occurred_on = ?10, updated_at = ?11
				 WHERE id = ?12 AND deleted_at IS NULL",
				params![
					input.tx_type,
					input.amount,
					input.destination_id,
					input.to_destination_id,
					resolved_budget,
					input.route_item_id,
					input.category.trim(),
					input.merchant.trim(),
					input.note.trim(),
					input.occurred_on,
					now,
					id,
				],
			)
			.map_err(|e| format!("BAD_REF:{e}"))?;
		if n == 0 {
			return Ok(None);
		}
		let sql = format!("SELECT {SELECT_COLS} FROM transactions WHERE id = ?1");
		conn.query_row(&sql, params![id], tx_row)
			.optional()
			.map_err(|e| e.to_string())
	})
	.map_err(|e| {
		if e.starts_with("BAD_REF:") {
			AppError::bad_request("Invalid budget, destination, or route item reference")
		} else {
			AppError::internal(e)
		}
	})?
	.ok_or_else(|| AppError::not_found("Transaction not found"))
}

pub fn delete_transaction(db: &Db, id: i64) -> Result<(), AppError> {
	let now = now_ms();
	let updated = db
		.with_conn(|conn| {
			conn.execute(
				"UPDATE transactions SET deleted_at = ?1, updated_at = ?1
				 WHERE id = ?2 AND deleted_at IS NULL",
				params![now, id],
			)
			.map_err(|e| e.to_string())
		})
		.map_err(AppError::internal)?;
	if updated == 0 {
		return Err(AppError::not_found("Transaction not found"));
	}
	Ok(())
}

/// Atomically marks a reserved route item paid and optionally records a linked transaction
/// (`budget_id = NULL`, so it never double-counts against a discretionary spending budget).
pub fn record_bill_payment(
	db: &Db,
	item_id: i64,
	input: &BillPaymentInput,
) -> Result<Option<Transaction>, AppError> {
	if input.actual_amount <= 0 || input.actual_amount > MAX_AMOUNT {
		return Err(AppError::bad_request("Actual payment must be greater than zero"));
	}
	if !date_valid(&input.occurred_on) {
		return Err(AppError::bad_request("Enter a valid YYYY-MM-DD date"));
	}
	if let Some(cat) = input.category.as_deref()
		&& cat.chars().count() > 50
	{
		return Err(AppError::bad_request("Category exceeds maximum length"));
	}
	let now = now_ms();
	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		type PaymentItemRow = (Option<i64>, String, i64, Option<i64>, String, i64, i64);
		let row: Option<PaymentItemRow> = tx
			.query_row(
				"SELECT r.payday_id, r.name, r.revision, r.destination_id, r.decision,
				        COALESCE(p.is_closed, 0), r.is_done
				 FROM route_items r
				 LEFT JOIN paydays p ON p.id = r.payday_id
				 WHERE r.id = ?1",
				params![item_id],
				|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
			)
			.optional()
			.map_err(|e| e.to_string())?;
		let Some((payday_id, name, revision, item_dest, decision, is_closed, is_done)) = row else {
			return Err("NOT_FOUND".to_string());
		};
		if is_closed != 0 {
			return Err("CLOSED".to_string());
		}
		if decision == "SKIPPED" {
			return Err("SKIPPED".to_string());
		}
		if revision != input.expected_revision {
			return Err("CONFLICT".to_string());
		}
		if is_done != 0 && !input.record_transaction {
			return Ok(None);
		}

		tx.execute(
			"UPDATE route_items SET is_done = 1 WHERE id = ?1",
			params![item_id],
		)
		.map_err(|e| e.to_string())?;

		let saved_tx = if input.record_transaction {
			let currency: String = tx
				.query_row("SELECT currency FROM settings LIMIT 1", [], |r| r.get(0))
				.optional()
				.map_err(|e| e.to_string())?
				.unwrap_or_else(|| "PHP".into());
			let dest_id = input.destination_id.or(item_dest);
			let category = input.category.as_deref().unwrap_or("Bills").trim();

			tx.execute(
				"INSERT INTO transactions (
				     type, amount, currency, destination_id, budget_id, route_item_id,
				     category, merchant, source, occurred_on, created_at, updated_at
				 ) VALUES ('EXPENSE', ?1, ?2, ?3, NULL, ?4, ?5, ?6, 'PAYDAY', ?7, ?8, ?8)",
				params![
					input.actual_amount,
					currency,
					dest_id,
					item_id,
					category,
					name,
					input.occurred_on,
					now,
				],
			)
			.map_err(|e| {
				let msg = e.to_string();
				if msg.contains("UNIQUE") {
					format!("CONFLICT_TX:{msg}")
				} else {
					format!("BAD_REF:{msg}")
				}
			})?;
			let tx_id = tx.last_insert_rowid();
			let sql = format!("SELECT {SELECT_COLS} FROM transactions WHERE id = ?1");
			Some(tx.query_row(&sql, params![tx_id], tx_row).map_err(|e| e.to_string())?)
		} else {
			None
		};

		record_activity(
			&tx,
			"TOGGLE_DONE",
			payday_id,
			"route_item",
			Some(item_id),
			&format!("Marked {name} paid"),
		)
		.map_err(|e| e.to_string())?;

		tx.commit().map_err(|e| e.to_string())?;
		Ok(saved_tx)
	})
	.map_err(|e| match e.as_str() {
		"NOT_FOUND" => AppError::not_found("Route item not found"),
		"CLOSED" => AppError::bad_request("Cannot modify a closed payday."),
		"SKIPPED" => AppError::bad_request("Restore a skipped item before marking it paid."),
		"CONFLICT" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "Item changed on another device. Refresh and try again.".into(),
		},
		s if s.starts_with("CONFLICT_TX:") => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "This bill already has an active payment transaction.".into(),
		},
		s if s.starts_with("BAD_REF:") => {
			AppError::bad_request("Invalid destination reference")
		}
		_ => AppError::internal(e),
	})
}

/// Atomically unmarks a reserved route item and soft-deletes its linked active transaction.
pub fn undo_bill_payment(
	db: &Db,
	item_id: i64,
	input: &UndoBillPaymentInput,
) -> Result<(), AppError> {
	let now = now_ms();
	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		let row: Option<(Option<i64>, String, i64, i64, i64)> = tx
			.query_row(
				"SELECT r.payday_id, r.name, r.revision, COALESCE(p.is_closed, 0), r.is_done
				 FROM route_items r
				 LEFT JOIN paydays p ON p.id = r.payday_id
				 WHERE r.id = ?1",
				params![item_id],
				|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
			)
			.optional()
			.map_err(|e| e.to_string())?;
		let Some((payday_id, name, revision, is_closed, is_done)) = row else {
			return Err("NOT_FOUND".to_string());
		};
		if is_closed != 0 {
			return Err("CLOSED".to_string());
		}
		if revision != input.expected_revision {
			return Err("CONFLICT".to_string());
		}

		tx.execute(
			"UPDATE route_items SET is_done = 0 WHERE id = ?1",
			params![item_id],
		)
		.map_err(|e| e.to_string())?;

		let undone_txs = tx
			.execute(
				"UPDATE transactions SET deleted_at = ?1, updated_at = ?1
				 WHERE route_item_id = ?2 AND deleted_at IS NULL",
				params![now, item_id],
			)
			.map_err(|e| e.to_string())?;

		if is_done != 0 || undone_txs > 0 {
			record_activity(
				&tx,
				"TOGGLE_DONE",
				payday_id,
				"route_item",
				Some(item_id),
				&format!("Unmarked {name}"),
			)
			.map_err(|e| e.to_string())?;
		}

		tx.commit().map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(|e| match e.as_str() {
		"NOT_FOUND" => AppError::not_found("Route item not found"),
		"CLOSED" => AppError::bad_request("Cannot modify a closed payday."),
		"CONFLICT" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "Item changed on another device. Refresh and try again.".into(),
		},
		_ => AppError::internal(e),
	})
}
