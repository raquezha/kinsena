use crate::{
	auth::now_ms,
	db::Db,
	domain::{
		Decision,
		budgets::{BudgetParticipation, resolve_budget_participation},
		currency::{currencies_match, parse_currency},
		dates::is_valid_iso_date,
		measurements,
		money::MAX_AMOUNT_CENTS,
	},
	error::AppError,
	services::{apply_item_done_transition, open_payday_cadence, row_to_item, ITEM_BY_ID},
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const MAX_AMOUNT: i64 = MAX_AMOUNT_CENTS;

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
	T: Deserialize<'de>,
	D: serde::Deserializer<'de>,
{
	Deserialize::deserialize(deserializer).map(Some)
}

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
	/// Tri-state: omitted = auto-match on create (EXPENSE only) / preserve on update,
	/// explicit `null` = exclude from budget, number = attach to budget.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<i64>)]
	pub budget_id: Option<Option<i64>>,
	#[serde(default)]
	pub route_item_id: Option<i64>,
	/// Tri-state auto-budget participation:
	/// - `Some(true)`: auto-match active confirmed-currency budget covering `occurredOn` (EXPENSE only).
	/// - `Some(false)`: explicitly exclude from any budget (`budgetId: null`).
	/// - `None` (omitted): auto-match on create (EXPENSE only); preserve on update.
	#[serde(default)]
	pub auto_budget: Option<bool>,
	#[serde(default)]
	pub category: String,
	#[serde(default)]
	pub merchant: String,
	#[serde(default)]
	pub note: String,
	/// Tri-state: omitted = unknown on create / preserve on update, explicit `null` = clear.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<String>)]
	pub payment_method: Option<Option<String>>,
	/// Tri-state decimal quantity string (up to 3 decimal places). Explicit "0" is preserved.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<String>)]
	pub quantity: Option<Option<String>>,
	/// Tri-state unit: preset ("kWh", "m³", "kg", "L") or validated custom label (max 24 chars).
	/// Required when quantity is set.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<String>)]
	pub unit: Option<Option<String>>,
	/// Tri-state ISO YYYY-MM-DD billing period start. Requires billingPeriodEnd when set.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<String>)]
	pub billing_period_start: Option<Option<String>>,
	/// Tri-state ISO YYYY-MM-DD billing period end. Requires billingPeriodStart when set.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<String>)]
	pub billing_period_end: Option<Option<String>>,
	#[serde(default)]
	pub source: Option<String>,
	#[serde(default)]
	pub client_tx_id: Option<String>,
	/// Optional optimistic concurrency check on update.
	/// Omitted keeps older-client compatibility; stale revision returns 409 Conflict.
	#[serde(default)]
	pub expected_revision: Option<i64>,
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
	pub detached_from_route_item_id: Option<i64>,
	pub purchase_group_id: Option<i64>,
	pub category: String,
	pub merchant: String,
	pub note: String,
	pub payment_method: Option<String>,
	pub quantity: Option<String>,
	pub unit: Option<String>,
	pub billing_period_start: Option<String>,
	pub billing_period_end: Option<String>,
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
	#[serde(default)]
	pub payment_method: Option<String>,
	#[serde(default)]
	pub quantity: Option<String>,
	#[serde(default)]
	pub unit: Option<String>,
	#[serde(default)]
	pub billing_period_start: Option<String>,
	#[serde(default)]
	pub billing_period_end: Option<String>,
	#[serde(default)]
	pub allow_duplicate: bool,
	/// Explicit transaction classification when recording a payment. Only "EXPENSE" is recorded
	/// through this route; transfers and settlements must remain unrecorded or use /transactions.
	#[serde(default)]
	pub tx_type: Option<String>,
	pub occurred_on: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UndoBillPaymentInput {
	pub expected_revision: i64,
	/// True (default): uncheck and soft-delete the linked expense.
	/// False: uncheck only and keep the expense as an independent transaction.
	#[serde(default = "default_true")]
	pub remove_transaction: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LinkTransactionInput {
	pub transaction_id: i64,
	/// False (default): preserve the existing expense's budget membership.
	/// True: explicitly exclude the linked expense from its spending budget.
	#[serde(default)]
	pub exclude_from_budget: bool,
	/// Optional optimistic concurrency check against the route item revision.
	#[serde(default)]
	pub expected_revision: Option<i64>,
	/// Optional optimistic concurrency check against the transaction revision.
	#[serde(default)]
	pub expected_tx_revision: Option<i64>,
}

fn default_true() -> bool {
	true
}

fn date_valid(value: &str) -> bool {
	is_valid_iso_date(value)
}

fn normalize_payment_method(value: Option<&str>) -> Option<String> {
	value
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string)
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
		detached_from_route_item_id: r.get(8)?,
		purchase_group_id: r.get(9)?,
		category: r.get(10)?,
		merchant: r.get(11)?,
		note: r.get(12)?,
		payment_method: r.get(13)?,
		quantity: r.get::<_, Option<i64>>(14)?.map(measurements::format_quantity_scaled),
		unit: r.get(15)?,
		billing_period_start: r.get(16)?,
		billing_period_end: r.get(17)?,
		source: r.get(18)?,
		client_tx_id: r.get(19)?,
		occurred_on: r.get(20)?,
		revision: r.get(21)?,
		created_at: r.get(22)?,
		updated_at: r.get(23)?,
	})
}

const SELECT_COLS: &str = "id, type, amount, currency, destination_id, to_destination_id,
    budget_id, route_item_id, detached_from_route_item_id, purchase_group_id, category, merchant, note, payment_method,
    quantity_scaled, unit, billing_period_start, billing_period_end,
    source, client_tx_id, occurred_on, revision, created_at, updated_at";

fn normalize_opt_date(value: Option<&str>) -> Option<String> {
	value
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string)
}

fn resolve_measurement_field(
	input: &Option<Option<String>>,
	existing: Option<i64>,
) -> Result<Option<i64>, AppError> {
	match input {
		None => Ok(existing),
		Some(None) => Ok(None),
		Some(Some(raw)) if raw.trim().is_empty() => Ok(None),
		Some(Some(raw)) => measurements::parse_quantity_scaled(raw)
			.map(Some)
			.map_err(AppError::bad_request),
	}
}

fn resolve_unit_field(
	input: &Option<Option<String>>,
	existing: Option<String>,
) -> Result<Option<String>, AppError> {
	match input {
		None => Ok(existing),
		Some(None) => Ok(None),
		Some(Some(raw)) if raw.trim().is_empty() => Ok(None),
		Some(Some(raw)) => measurements::normalize_unit(raw)
			.map(Some)
			.map_err(AppError::bad_request),
	}
}

fn resolve_period_field(
	input: &Option<Option<String>>,
	existing: Option<String>,
) -> Option<String> {
	match input {
		None => existing,
		Some(None) => None,
		Some(Some(raw)) => normalize_opt_date(Some(raw.as_str())),
	}
}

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
	if let Some(Some(pm)) = &input.payment_method
		&& pm.chars().count() > 50
	{
		return Err(AppError::bad_request("Payment method exceeds maximum length"));
	}
	if let Some(c) = input.currency.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
		parse_currency(c).map_err(AppError::bad_request)?;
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
	let explicit_budget = matches!(input.budget_id, Some(Some(_)));
	if !matches!(input.tx_type.as_str(), "EXPENSE" | "REFUND") && explicit_budget {
		return Err(AppError::bad_request(
			"Only expenses and refunds may attach to a spending budget",
		));
	}
	if input.route_item_id.is_some() && input.tx_type != "EXPENSE" {
		return Err(AppError::bad_request(
			"Only expense entries may be linked to a Payday item",
		));
	}
	if let Some(src) = &input.source
		&& !matches!(src.as_str(), "MANUAL" | "PAYDAY" | "IMPORT" | "AI")
	{
		return Err(AppError::bad_request("Invalid transaction source"));
	}
	let has_any_measurement = matches!(input.quantity, Some(Some(_)))
		|| matches!(input.unit, Some(Some(_)))
		|| matches!(input.billing_period_start, Some(Some(_)))
		|| matches!(input.billing_period_end, Some(Some(_)));
	if !matches!(input.tx_type.as_str(), "EXPENSE" | "REFUND") && has_any_measurement {
		return Err(AppError::bad_request(
			"Quantity and billing period apply only to expenses and refunds",
		));
	}
	Ok(())
}

fn auto_match_budget_id(
	conn: &rusqlite::Connection,
	occurred_on: &str,
	tx_currency: &str,
) -> Result<Option<i64>, String> {
	conn.query_row(
		"SELECT id FROM spending_budgets
		 WHERE ?1 BETWEEN start_date AND end_date
		   AND currency IS NOT NULL
		   AND UPPER(TRIM(currency)) = UPPER(TRIM(?2))
		 ORDER BY start_date DESC, id DESC LIMIT 1",
		params![occurred_on, tx_currency],
		|r| r.get::<_, i64>(0),
	)
	.optional()
	.map_err(|e| e.to_string())
}

fn validate_explicit_budget_currency(
	conn: &rusqlite::Connection,
	budget_id: i64,
	tx_currency: &str,
) -> Result<i64, String> {
	let budget_currency: Option<Option<String>> = conn
		.query_row(
			"SELECT currency FROM spending_budgets WHERE id = ?1",
			[budget_id],
			|r| r.get(0),
		)
		.optional()
		.map_err(|e| e.to_string())?;
	let Some(budget_currency) = budget_currency else {
		return Err("BAD_REF:budget not found".to_string());
	};
	let Some(confirmed) = budget_currency.filter(|s| !s.trim().is_empty()) else {
		return Err(
			"VALIDATION:Confirm this budget's currency before attaching new expenses.".to_string(),
		);
	};
	if !currencies_match(&confirmed, tx_currency) {
		return Err(
			"VALIDATION:Expense currency must match the budget currency.".to_string(),
		);
	}
	Ok(budget_id)
}

fn resolve_budget_id_for_create(
	conn: &rusqlite::Connection,
	input: &TransactionInput,
	tx_currency: &str,
) -> Result<Option<i64>, String> {
	let participation = resolve_budget_participation(
		&input.tx_type,
		input.route_item_id.is_some(),
		input.budget_id,
		input.auto_budget,
		false,
	)
	.map_err(|m| format!("VALIDATION:{m}"))?;
	match participation {
		BudgetParticipation::Excluded | BudgetParticipation::Preserve => Ok(None),
		BudgetParticipation::Specific(id) => {
			validate_explicit_budget_currency(conn, id, tx_currency).map(Some)
		}
		BudgetParticipation::AutoMatch => {
			auto_match_budget_id(conn, &input.occurred_on, tx_currency)
		}
	}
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
							detached_from_route_item_id: r.get(9)?,
							purchase_group_id: r.get(10)?,
							category: r.get(11)?,
							merchant: r.get(12)?,
							note: r.get(13)?,
							payment_method: r.get(14)?,
							quantity: r.get::<_, Option<i64>>(15)?.map(measurements::format_quantity_scaled),
							unit: r.get(16)?,
							billing_period_start: r.get(17)?,
							billing_period_end: r.get(18)?,
							source: r.get(19)?,
							client_tx_id: r.get(20)?,
							occurred_on: r.get(21)?,
							revision: r.get(22)?,
							created_at: r.get(23)?,
							updated_at: r.get(24)?,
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

		let currency = match input.currency.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
			Some(c) => parse_currency(c).map_err(|m| format!("VALIDATION:{m}"))?,
			None => {
				let raw: String = tx
					.query_row("SELECT currency FROM settings LIMIT 1", [], |r| r.get(0))
					.optional()
					.map_err(|e| e.to_string())?
					.unwrap_or_else(|| "PHP".into());
				parse_currency(&raw).map_err(|m| format!("VALIDATION:{m}"))?
			}
		};
		let resolved_budget = resolve_budget_id_for_create(&tx, input, &currency)?;
		let payment_method = input
			.payment_method
			.as_ref()
			.and_then(|opt| normalize_payment_method(opt.as_deref()));
		let quantity_scaled = resolve_measurement_field(&input.quantity, None)
			.map_err(|e| format!("VALIDATION:{}", e.message))?;
		let unit = resolve_unit_field(&input.unit, None)
			.map_err(|e| format!("VALIDATION:{}", e.message))?;
		let billing_period_start = resolve_period_field(&input.billing_period_start, None);
		let billing_period_end = resolve_period_field(&input.billing_period_end, None);
		measurements::validate_measurement_pair(quantity_scaled, unit.as_deref())
			.map_err(|m| format!("VALIDATION:{m}"))?;
		measurements::validate_billing_period(
			billing_period_start.as_deref(),
			billing_period_end.as_deref(),
		)
		.map_err(|m| format!("VALIDATION:{m}"))?;

		tx.execute(
			"INSERT INTO transactions (
			     type, amount, currency, destination_id, to_destination_id,
			     budget_id, route_item_id, category, merchant, note, payment_method,
			     quantity_scaled, unit, billing_period_start, billing_period_end,
			     source, client_tx_id, occurred_on, created_at, updated_at
			 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?19)",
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
				payment_method,
				quantity_scaled,
				unit,
				billing_period_start,
				billing_period_end,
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
		} else if let Some(msg) = e.strip_prefix("VALIDATION:") {
			AppError::bad_request(msg.to_string())
		} else if e.starts_with("BAD_REF:") {
			AppError::bad_request("Invalid budget, destination, or route item reference")
		} else {
			AppError::internal(e)
		}
	})
}

struct ExistingTxState {
	currency: String,
	budget_id: Option<i64>,
	payment_method: Option<String>,
	route_item_id: Option<i64>,
	quantity_scaled: Option<i64>,
	unit: Option<String>,
	billing_period_start: Option<String>,
	billing_period_end: Option<String>,
	revision: i64,
}

pub fn update_transaction(
	db: &Db,
	id: i64,
	input: &TransactionInput,
) -> Result<Transaction, AppError> {
	validate_tx(input)?;
	let now = now_ms();
	db.with_conn(|conn| {
		let existing: Option<ExistingTxState> = conn
			.query_row(
				"SELECT currency, budget_id, payment_method, route_item_id,
				        quantity_scaled, unit, billing_period_start, billing_period_end, revision
				 FROM transactions WHERE id = ?1 AND deleted_at IS NULL",
				params![id],
				|r| {
					Ok(ExistingTxState {
						currency: r.get(0)?,
						budget_id: r.get(1)?,
						payment_method: r.get(2)?,
						route_item_id: r.get(3)?,
						quantity_scaled: r.get(4)?,
						unit: r.get(5)?,
						billing_period_start: r.get(6)?,
						billing_period_end: r.get(7)?,
						revision: r.get(8)?,
					})
				},
			)
			.optional()
			.map_err(|e| e.to_string())?;
		let Some(prev) = existing else {
			return Ok(None);
		};
		if let Some(expected_rev) = input.expected_revision
			&& prev.revision != expected_rev
		{
			return Err("CONFLICT".to_string());
		}
		if let Some(raw_cur) = input.currency.as_deref().map(str::trim).filter(|s| !s.is_empty())
			&& !currencies_match(raw_cur, &prev.currency)
		{
			return Err(
				"VALIDATION:Transaction currency cannot be changed after creation.".to_string(),
			);
		}
		// Preserve existing route_item_id when omitted so editing a linked expense cannot
		// accidentally break its Payday association. Detaching uses /items/{id}/undo-pay.
		let resolved_route_item_id = input.route_item_id.or(prev.route_item_id);
		if resolved_route_item_id.is_some() && input.tx_type != "EXPENSE" {
			return Err("VALIDATION:Only expense entries may remain linked to a Payday item".to_string());
		}
		let participation = resolve_budget_participation(
			&input.tx_type,
			resolved_route_item_id.is_some(),
			input.budget_id,
			input.auto_budget,
			true,
		)
		.map_err(|m| format!("VALIDATION:{m}"))?;
		let resolved_budget = match participation {
			BudgetParticipation::Excluded => None,
			BudgetParticipation::Preserve => prev.budget_id,
			BudgetParticipation::AutoMatch => {
				auto_match_budget_id(conn, &input.occurred_on, &prev.currency)?
			}
			BudgetParticipation::Specific(bid) => {
				// Preserve existing historical association on unrelated edits even if the
				// budget is legacy unconfirmed or mismatched; validate all new attachments.
				if prev.budget_id == Some(bid) {
					Some(bid)
				} else {
					Some(validate_explicit_budget_currency(conn, bid, &prev.currency)?)
				}
			}
		};
		let resolved_pm = match &input.payment_method {
			Some(opt) => normalize_payment_method(opt.as_deref()),
			None => prev.payment_method,
		};
		// Tri-state measurement updates: omitted preserves existing values for older clients.
		let (resolved_qty, resolved_unit, resolved_p_start, resolved_p_end) =
			if !matches!(input.tx_type.as_str(), "EXPENSE" | "REFUND") {
				(None, None, None, None)
			} else {
				let qty = resolve_measurement_field(&input.quantity, prev.quantity_scaled)
					.map_err(|e| format!("VALIDATION:{}", e.message))?;
				let unit = resolve_unit_field(&input.unit, prev.unit)
					.map_err(|e| format!("VALIDATION:{}", e.message))?;
				let p_start = resolve_period_field(&input.billing_period_start, prev.billing_period_start);
				let p_end = resolve_period_field(&input.billing_period_end, prev.billing_period_end);
				measurements::validate_measurement_pair(qty, unit.as_deref())
					.map_err(|m| format!("VALIDATION:{m}"))?;
				measurements::validate_billing_period(p_start.as_deref(), p_end.as_deref())
					.map_err(|m| format!("VALIDATION:{m}"))?;
				(qty, unit, p_start, p_end)
			};
		let n = conn
			.execute(
				"UPDATE transactions
				 SET type = ?1, amount = ?2, destination_id = ?3, to_destination_id = ?4,
				     budget_id = ?5, route_item_id = ?6, category = ?7, merchant = ?8,
				     note = ?9, payment_method = ?10, occurred_on = ?11, updated_at = ?12,
				     quantity_scaled = ?13, unit = ?14, billing_period_start = ?15, billing_period_end = ?16
				 WHERE id = ?17 AND deleted_at IS NULL",
				params![
					input.tx_type,
					input.amount,
					input.destination_id,
					input.to_destination_id,
					resolved_budget,
					resolved_route_item_id,
					input.category.trim(),
					input.merchant.trim(),
					input.note.trim(),
					resolved_pm,
					input.occurred_on,
					now,
					resolved_qty,
					resolved_unit,
					resolved_p_start,
					resolved_p_end,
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
		if e == "CONFLICT" {
			AppError {
				status: axum::http::StatusCode::CONFLICT,
				message: "Expense changed on another device. Refresh and try again.".into(),
			}
		} else if let Some(msg) = e.strip_prefix("VALIDATION:") {
			AppError::bad_request(msg.to_string())
		} else if e.starts_with("BAD_REF:") {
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
	if input.record_transaction
		&& let Some(kind) = input.tx_type.as_deref()
		&& kind != "EXPENSE"
	{
		return Err(AppError::bad_request(
			"Transfers and settlements cannot be recorded as purchase expenses here",
		));
	}
	if let Some(cat) = input.category.as_deref()
		&& cat.chars().count() > 50
	{
		return Err(AppError::bad_request("Category exceeds maximum length"));
	}
	if let Some(pm) = input.payment_method.as_deref()
		&& pm.chars().count() > 50
	{
		return Err(AppError::bad_request("Payment method exceeds maximum length"));
	}
	let payment_method = normalize_payment_method(input.payment_method.as_deref());
	let quantity_scaled = match input.quantity.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
		Some(raw) => Some(measurements::parse_quantity_scaled(raw).map_err(AppError::bad_request)?),
		None => None,
	};
	let unit = match input.unit.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
		Some(raw) => Some(measurements::normalize_unit(raw).map_err(AppError::bad_request)?),
		None => None,
	};
	let billing_period_start = normalize_opt_date(input.billing_period_start.as_deref());
	let billing_period_end = normalize_opt_date(input.billing_period_end.as_deref());
	if input.record_transaction {
		measurements::validate_measurement_pair(quantity_scaled, unit.as_deref())
			.map_err(AppError::bad_request)?;
		measurements::validate_billing_period(
			billing_period_start.as_deref(),
			billing_period_end.as_deref(),
		)
		.map_err(AppError::bad_request)?;
	}
	let now = now_ms();
	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		let item = tx
			.query_row(ITEM_BY_ID, [item_id], row_to_item)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "NOT_FOUND".to_string())?;
		let cadence = open_payday_cadence(&tx, item.payday_id)?;
		if item.decision == Decision::Skipped {
			return Err("SKIPPED".to_string());
		}
		if item.revision != input.expected_revision {
			return Err("CONFLICT".to_string());
		}
		if item.is_done && input.record_transaction {
			// Idempotent retry: if an active linked transaction with matching amount already exists, return it.
			let sql = format!(
				"SELECT {SELECT_COLS} FROM transactions
				 WHERE route_item_id = ?1 AND deleted_at IS NULL AND type = 'EXPENSE' LIMIT 1"
			);
			if let Some(existing) = tx
				.query_row(&sql, params![item_id], tx_row)
				.optional()
				.map_err(|e| e.to_string())?
			{
				if existing.amount == input.actual_amount {
					return Ok(Some(existing));
				}
				return Err("CONFLICT_TX:already has a different active payment transaction".to_string());
			}
		}
		if input.record_transaction && !input.allow_duplicate {
			let kept_amount: Option<i64> = tx
				.query_row(
					"SELECT amount FROM transactions
					 WHERE detached_from_route_item_id = ?1 AND deleted_at IS NULL AND type = 'EXPENSE'
					 ORDER BY id DESC LIMIT 1",
					params![item_id],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			if kept_amount.is_some() {
				return Err("DUPLICATE_KEPT".to_string());
			}
		}
		if item.is_done && !input.record_transaction {
			return Ok(None);
		}
		if item.is_done {
			// Adding actual payment evidence to an already checked item still changes its
			// revision, but must not advance the installment counter or mark it twice.
			tx.execute("UPDATE route_items SET is_done = 1 WHERE id = ?1", [item_id])
				.map_err(|e| e.to_string())?;
		} else {
			apply_item_done_transition(&tx, &item, cadence.as_deref(), true)?;
		}

		let saved_tx = if input.record_transaction {
			let currency: String = match item.payday_id {
				Some(pid) => {
					let raw: Option<String> = tx
						.query_row("SELECT currency FROM paydays WHERE id = ?1", [pid], |r| r.get(0))
						.optional()
						.map_err(|e| e.to_string())?
						.flatten();
					match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
						Some(c) => parse_currency(c).map_err(|m| format!("VALIDATION:{m}"))?,
						None => {
							return Err(
								"VALIDATION:Confirm this payday's currency before recording payments."
									.to_string(),
							);
						}
					}
				}
				None => {
					return Err(
						"VALIDATION:Item has no parent payday with a confirmed currency."
							.to_string(),
					);
				}
			};
			let dest_id = input.destination_id.or(item.destination_id);
			let category = input.category.as_deref().unwrap_or("Bills").trim();

			tx.execute(
				"INSERT INTO transactions (
				     type, amount, currency, destination_id, budget_id, route_item_id,
				     category, merchant, payment_method,
				     quantity_scaled, unit, billing_period_start, billing_period_end,
				     source, occurred_on, created_at, updated_at
				 ) VALUES ('EXPENSE', ?1, ?2, ?3, NULL, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'PAYDAY', ?12, ?13, ?13)",
				params![
					input.actual_amount,
					currency,
					dest_id,
					item_id,
					category,
					item.name,
					payment_method,
					quantity_scaled,
					unit,
					billing_period_start,
					billing_period_end,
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
		"DUPLICATE_KEPT" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "A kept expense already exists for this item. Check off without recording a second expense, or confirm a separate payment.".into(),
		},
		s if s.starts_with("CONFLICT_TX:") => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "This bill already has an active payment transaction.".into(),
		},
		s if s.starts_with("BAD_REF:") => {
			AppError::bad_request("Invalid destination reference")
		}
		s if s.starts_with("VALIDATION:") => AppError::bad_request(&s["VALIDATION:".len()..]),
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

		let item = tx
			.query_row(ITEM_BY_ID, [item_id], row_to_item)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "NOT_FOUND".to_string())?;
		let cadence = open_payday_cadence(&tx, item.payday_id)?;
		if item.revision != input.expected_revision {
			return Err("CONFLICT".to_string());
		}
		apply_item_done_transition(&tx, &item, cadence.as_deref(), false)?;

		let undone_txs = if input.remove_transaction {
			tx.execute(
				"UPDATE transactions SET deleted_at = ?1, updated_at = ?1
				 WHERE route_item_id = ?2 AND deleted_at IS NULL",
				params![now, item_id],
			)
			.map_err(|e| e.to_string())?
		} else {
			// Uncheck only (keep expense): detach from the route item and record provenance so
			// the expense stays intact and rechecking cannot silently duplicate it.
			tx.execute(
				"UPDATE transactions
				 SET route_item_id = NULL, detached_from_route_item_id = ?2, updated_at = ?1
				 WHERE route_item_id = ?2 AND deleted_at IS NULL",
				params![now, item_id],
			)
			.map_err(|e| e.to_string())?
		};

		if !item.is_done && undone_txs > 0 {
			// The checklist was already open; only the linked transaction changed.
			tx.execute("UPDATE route_items SET is_done = 0 WHERE id = ?1", [item_id])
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
		"DUPLICATE_KEPT" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "A kept expense already exists for this item. Check off without recording a second expense, or confirm a separate payment.".into(),
		},
		_ => AppError::internal(e),
	})
}

/// Links an existing active EXPENSE transaction (standalone or previously kept) to a Payday
/// route item without creating a second transaction or modifying the route item's plan.
/// By default, the transaction keeps its existing budget membership (Decision #2).
pub fn link_transaction_to_item(
	db: &Db,
	item_id: i64,
	input: &LinkTransactionInput,
) -> Result<Transaction, AppError> {
	let now = now_ms();
	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		let item = tx
			.query_row(ITEM_BY_ID, [item_id], row_to_item)
			.optional()
			.map_err(|e| e.to_string())?
			.ok_or_else(|| "ITEM_NOT_FOUND".to_string())?;
		if item.decision == Decision::Skipped {
			return Err("SKIPPED".to_string());
		}

		struct LinkTarget {
			tx_type: String,
			currency: String,
			route_item_id: Option<i64>,
			budget_id: Option<i64>,
			revision: i64,
			detached_from_route_item_id: Option<i64>,
		}

		let target: Option<LinkTarget> = tx
			.query_row(
				"SELECT type, currency, route_item_id, budget_id, revision, detached_from_route_item_id
				 FROM transactions WHERE id = ?1 AND deleted_at IS NULL",
				params![input.transaction_id],
				|r| {
					Ok(LinkTarget {
						tx_type: r.get(0)?,
						currency: r.get(1)?,
						route_item_id: r.get(2)?,
						budget_id: r.get(3)?,
						revision: r.get(4)?,
						detached_from_route_item_id: r.get(5)?,
					})
				},
			)
			.optional()
			.map_err(|e| e.to_string())?;
		let Some(LinkTarget {
			tx_type,
			currency: tx_currency,
			route_item_id: current_route_item_id,
			budget_id: current_budget_id,
			revision: current_tx_rev,
			detached_from_route_item_id: current_detached,
		}) = target
		else {
			return Err("TX_NOT_FOUND".to_string());
		};
		if tx_type != "EXPENSE" {
			return Err("NOT_EXPENSE".to_string());
		}
		match item.payday_id {
			Some(pid) => {
				let raw: Option<String> = tx
					.query_row("SELECT currency FROM paydays WHERE id = ?1", [pid], |r| r.get(0))
					.optional()
					.map_err(|e| e.to_string())?
					.flatten();
				match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
					Some(payday_cur) => {
						if !currencies_match(&tx_currency, payday_cur) {
							return Err(
								"VALIDATION:Expense currency does not match this payday's currency."
									.to_string(),
							);
						}
					}
					None => {
						return Err(
							"VALIDATION:Confirm this payday's currency before linking expenses."
								.to_string(),
						);
					}
				}
			}
			None => {
				return Err(
					"VALIDATION:Item has no parent payday with a confirmed currency."
						.to_string(),
				);
			}
		}
		if let Some(other_id) = current_route_item_id
			&& other_id != item_id
		{
			return Err("TX_ALREADY_LINKED".to_string());
		}
		// Idempotent retry: if this exact transaction is already linked to this item with the
		// requested budget state, return it without bumping revision again.
		let already_linked_matches = current_route_item_id == Some(item_id)
			&& current_detached.is_none()
			&& (!input.exclude_from_budget || current_budget_id.is_none());
		if already_linked_matches {
			let sql = format!("SELECT {SELECT_COLS} FROM transactions WHERE id = ?1");
			let saved = tx
				.query_row(&sql, params![input.transaction_id], tx_row)
				.map_err(|e| e.to_string())?;
			return Ok(saved);
		}
		if let Some(expected_rev) = input.expected_revision
			&& item.revision != expected_rev
		{
			return Err("STALE_ITEM".to_string());
		}
		if let Some(expected_tx_rev) = input.expected_tx_revision
			&& current_tx_rev != expected_tx_rev
		{
			return Err("STALE_TX".to_string());
		}

		let existing_on_item: Option<i64> = tx
			.query_row(
				"SELECT id FROM transactions WHERE route_item_id = ?1 AND deleted_at IS NULL LIMIT 1",
				params![item_id],
				|r| r.get(0),
			)
			.optional()
			.map_err(|e| e.to_string())?;
		if let Some(existing_id) = existing_on_item
			&& existing_id != input.transaction_id
		{
			return Err("ITEM_ALREADY_LINKED".to_string());
		}

		if input.exclude_from_budget {
			tx.execute(
				"UPDATE transactions
				 SET route_item_id = ?1, detached_from_route_item_id = NULL, budget_id = NULL, updated_at = ?2
				 WHERE id = ?3 AND deleted_at IS NULL",
				params![item_id, now, input.transaction_id],
			)
			.map_err(|e| e.to_string())?;
		} else {
			tx.execute(
				"UPDATE transactions
				 SET route_item_id = ?1, detached_from_route_item_id = NULL, updated_at = ?2
				 WHERE id = ?3 AND deleted_at IS NULL",
				params![item_id, now, input.transaction_id],
			)
			.map_err(|e| e.to_string())?;
		}

		let sql = format!("SELECT {SELECT_COLS} FROM transactions WHERE id = ?1");
		let saved = tx
			.query_row(&sql, params![input.transaction_id], tx_row)
			.map_err(|e| e.to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(saved)
	})
	.map_err(|e| match e.as_str() {
		"ITEM_NOT_FOUND" => AppError::not_found("Route item not found"),
		"TX_NOT_FOUND" => AppError::not_found("Expense not found"),
		"SKIPPED" => AppError::bad_request("Restore a skipped item before linking an expense."),
		"NOT_EXPENSE" => AppError::bad_request("Only expense entries can be linked to a Payday item."),
		"TX_ALREADY_LINKED" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "This expense is already linked to another Payday item.".into(),
		},
		"ITEM_ALREADY_LINKED" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "This Payday item already has a linked expense.".into(),
		},
		"STALE_ITEM" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "Item changed on another device. Refresh and try again.".into(),
		},
		"STALE_TX" => AppError {
			status: axum::http::StatusCode::CONFLICT,
			message: "Expense changed on another device. Refresh and try again.".into(),
		},
		other => {
			if let Some(msg) = other.strip_prefix("VALIDATION:") {
				AppError::bad_request(msg)
			} else {
				AppError::internal(e)
			}
		}
	})
}
