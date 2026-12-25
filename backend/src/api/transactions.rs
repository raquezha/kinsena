use crate::{
	api::spending::SpendingSession,
	auth::now_ms,
	error::AppError,
};
use axum::{Json, extract::Path, http::StatusCode};
use chrono::NaiveDate;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

const MAX_AMOUNT: i64 = 1_000_000_000_000;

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

fn validate_tx(input: &TransactionInput) -> Result<(), AppError> {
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
	if let Some(src) = &input.source {
		if !matches!(src.as_str(), "MANUAL" | "PAYDAY" | "IMPORT" | "AI") {
			return Err(AppError::bad_request("Invalid transaction source"));
		}
	}
	Ok(())
}

#[utoipa::path(
	get,
	path = "/transactions",
	tag = "transactions",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Active transactions", body = [Transaction]))
)]
pub async fn list_transactions(auth: SpendingSession) -> Result<Json<Vec<Transaction>>, AppError> {
	let sql = format!(
		"SELECT {SELECT_COLS} FROM transactions WHERE deleted_at IS NULL ORDER BY occurred_on DESC, id DESC"
	);
	let items = auth
		.db_ref()
		.with_conn(|conn| {
			let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], tx_row)
				.map_err(|e| e.to_string())?
				.collect::<Result<Vec<_>, _>>()
				.map_err(|e| e.to_string())?;
			Ok(rows)
		})
		.map_err(AppError::internal)?;
	Ok(Json(items))
}

#[utoipa::path(
	post,
	path = "/transactions",
	tag = "transactions",
	security(("bearer_auth" = [])),
	request_body = TransactionInput,
	responses((status = 201, description = "Created transaction", body = Transaction))
)]
pub async fn create_transaction(
	auth: SpendingSession,
	Json(input): Json<TransactionInput>,
) -> Result<(StatusCode, Json<Transaction>), AppError> {
	validate_tx(&input)?;
	let now = now_ms();
	let source = input.source.clone().unwrap_or_else(|| "MANUAL".into());
	let client_key = input
		.client_tx_id
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);

	let created = auth
		.db_ref()
		.with_conn(|conn| {
			let tx = conn.transaction().map_err(|e| e.to_string())?;
			// Retry-safe idempotency: return existing row if client_tx_id was already recorded.
			if let Some(ref key) = client_key {
				let sql = format!(
					"SELECT {SELECT_COLS} FROM transactions WHERE client_tx_id = ?1"
				);
				if let Some(existing) = tx
					.query_row(&sql, params![key], tx_row)
					.optional()
					.map_err(|e| e.to_string())?
				{
					return Ok(existing);
				}
			}

			// Explicit budget_id wins. If omitted on a discretionary expense/refund, auto-assign once at insert.
			let resolved_budget = if input.budget_id.is_some()
				|| input.route_item_id.is_some()
				|| !matches!(input.tx_type.as_str(), "EXPENSE" | "REFUND")
			{
				input.budget_id
			} else {
				tx.query_row(
					"SELECT id FROM spending_budgets
					 WHERE ?1 BETWEEN start_date AND end_date
					 ORDER BY start_date DESC, id DESC LIMIT 1",
					params![input.occurred_on],
					|r| r.get::<_, i64>(0),
				)
				.optional()
				.map_err(|e| e.to_string())?
			};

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
			.map_err(|e| format!("Could not save transaction: {e}"))?;
			let id = tx.last_insert_rowid();
			let sql = format!("SELECT {SELECT_COLS} FROM transactions WHERE id = ?1");
			let saved = tx
				.query_row(&sql, params![id], tx_row)
				.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(saved)
		})
		.map_err(AppError::internal)?;

	Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
	delete,
	path = "/transactions/{id}",
	tag = "transactions",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Transaction ID")),
	responses((status = 204, description = "Soft-deleted transaction"))
)]
pub async fn delete_transaction(
	auth: SpendingSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	let now = now_ms();
	let updated = auth
		.db_ref()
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
	Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<crate::state::AppState> {
	OpenApiRouter::new()
		.routes(routes!(list_transactions, create_transaction))
		.routes(routes!(delete_transaction))
}
