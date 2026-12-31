//! Application service for spending budgets.
//!
//! All SQL persistence lives here. Financial calculations and currency rules
//! live in `crate::domain::budgets` and `crate::domain::currency`.

use crate::{
	auth::now_ms,
	db::Db,
	domain::{
		budgets::{
			self, BudgetCurrencyStatus, BudgetTxInput, CategorySpend, CurrencyTotal,
		},
		currency::{currencies_match, parse_currency},
		dates::is_valid_iso_date,
		money::MAX_AMOUNT_CENTS,
	},
	error::AppError,
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BudgetInput {
	/// Optional origin on creation. Editing the budget preserves the original link.
	pub payday_id: Option<i64>,
	pub name: String,
	pub amount: i64,
	/// Optional ISO 4217 currency code.
	/// On create: defaults to current `settings.currency`.
	/// On update: omitted preserves existing currency; a legacy `NULL` budget may
	/// transition once to a confirmed currency; confirmed currencies are immutable.
	#[serde(default)]
	pub currency: Option<String>,
	pub start_date: String,
	pub end_date: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmBudgetCurrencyInput {
	pub currency: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
	pub payday_title: Option<String>,
	pub id: i64,
	pub name: String,
	pub amount: i64,
	/// Confirmed ISO 4217 currency code, or `null` for legacy budgets pending confirmation.
	pub currency: Option<String>,
	pub currency_status: BudgetCurrencyStatus,
	pub start_date: String,
	pub end_date: String,
	/// Net spent in the confirmed budget currency. `null` when `currency` is unknown.
	pub net_spent: Option<i64>,
	/// Remaining balance in the confirmed budget currency. `null` when `currency` is unknown.
	pub remaining: Option<i64>,
	pub mismatched_currency_count: usize,
	pub recorded_by_currency: Vec<CurrencyTotal>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BillVariance {
	pub route_item_id: i64,
	pub name: String,
	pub planned_amount: i64,
	pub actual_amount: i64,
	pub variance: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaydayVariance {
	pub payday_id: i64,
	pub payday_title: String,
	pub planned_total: i64,
	pub actual_total: i64,
	pub variance: i64,
	pub bills: Vec<BillVariance>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BudgetRecap {
	pub budget_id: i64,
	pub name: String,
	pub start_date: String,
	pub end_date: String,
	pub budget_amount: i64,
	pub currency: Option<String>,
	pub currency_status: BudgetCurrencyStatus,
	pub total_expenses: Option<i64>,
	pub total_refunds: Option<i64>,
	pub net_spent: Option<i64>,
	pub remaining: Option<i64>,
	pub percent_used: Option<i64>,
	pub is_overspent: Option<bool>,
	pub mismatched_currency_count: usize,
	pub recorded_by_currency: Vec<CurrencyTotal>,
	pub top_categories: Vec<CategorySpend>,
	pub payday_variance: Option<PaydayVariance>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CarryoverInput {
	pub target_budget_id: i64,
	pub amount: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CarryoverResult {
	pub carried_amount: i64,
	pub target_budget_id: i64,
}

fn validate_budget_fields(input: &BudgetInput) -> Result<(), AppError> {
	if input.name.trim().is_empty()
		|| input.name.chars().count() > 80
		|| input.amount < 0
		|| input.amount > MAX_AMOUNT_CENTS
		|| !is_valid_iso_date(&input.start_date)
		|| !is_valid_iso_date(&input.end_date)
		|| input.start_date > input.end_date
	{
		return Err(AppError::bad_request(
			"Enter a valid name, amount, and date range",
		));
	}
	Ok(())
}

fn parse_optional_currency(raw: Option<&str>) -> Result<Option<String>, AppError> {
	match raw.map(str::trim).filter(|s| !s.is_empty()) {
		Some(code) => parse_currency(code).map(Some).map_err(AppError::bad_request),
		None => Ok(None),
	}
}

fn load_budget_transactions(
	conn: &rusqlite::Connection,
	budget_id: Option<i64>,
) -> Result<HashMap<i64, Vec<BudgetTxInput>>, String> {
	let mut by_budget: HashMap<i64, Vec<BudgetTxInput>> = HashMap::new();
	let mut map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(i64, BudgetTxInput)> {
		Ok((
			r.get(0)?,
			BudgetTxInput {
				tx_type: r.get(1)?,
				amount: r.get(2)?,
				currency: r.get(3)?,
				category: r.get(4)?,
			},
		))
	};
	if let Some(bid) = budget_id {
		let mut stmt = conn
			.prepare(
				"SELECT budget_id, type, amount, currency, category
				 FROM transactions
				 WHERE budget_id = ?1 AND deleted_at IS NULL",
			)
			.map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([bid], &mut map_row)
			.map_err(|e| e.to_string())?;
		for row in rows {
			let (id, tx) = row.map_err(|e| e.to_string())?;
			by_budget.entry(id).or_default().push(tx);
		}
	} else {
		let mut stmt = conn
			.prepare(
				"SELECT budget_id, type, amount, currency, category
				 FROM transactions
				 WHERE budget_id IS NOT NULL AND deleted_at IS NULL",
			)
			.map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], &mut map_row)
			.map_err(|e| e.to_string())?;
		for row in rows {
			let (id, tx) = row.map_err(|e| e.to_string())?;
			by_budget.entry(id).or_default().push(tx);
		}
	}
	Ok(by_budget)
}

pub fn list_budgets(db: &Db) -> Result<Vec<Budget>, AppError> {
	db.with_conn(|conn| {
		let mut tx_map = load_budget_transactions(conn, None)?;
		let mut stmt = conn
			.prepare(
				"SELECT b.id, b.name, b.amount, b.currency, b.start_date, b.end_date, p.title
				 FROM spending_budgets b
				 LEFT JOIN paydays p ON p.id = b.payday_id
				 ORDER BY b.start_date DESC, b.id DESC",
			)
			.map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], |r| {
				Ok((
					r.get::<_, i64>(0)?,
					r.get::<_, String>(1)?,
					r.get::<_, i64>(2)?,
					r.get::<_, Option<String>>(3)?,
					r.get::<_, String>(4)?,
					r.get::<_, String>(5)?,
					r.get::<_, Option<String>>(6)?,
				))
			})
			.map_err(|e| e.to_string())?;

		let mut out = Vec::new();
		for row in rows {
			let (id, name, amount, currency, start_date, end_date, payday_title) =
				row.map_err(|e| e.to_string())?;
			let txs = tx_map.remove(&id).unwrap_or_default();
			let totals = budgets::compute_budget_totals(amount, currency.as_deref(), &txs);
			out.push(Budget {
				payday_title,
				id,
				name,
				amount,
				currency,
				currency_status: totals.currency_status,
				start_date,
				end_date,
				net_spent: totals.net_spent,
				remaining: totals.remaining,
				mismatched_currency_count: totals.mismatched_currency_count,
				recorded_by_currency: totals.recorded_by_currency,
			});
		}
		Ok(out)
	})
	.map_err(AppError::internal)
}

pub fn create_budget(db: &Db, input: &BudgetInput) -> Result<i64, AppError> {
	validate_budget_fields(input)?;
	let explicit_currency = parse_optional_currency(input.currency.as_deref())?;

	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		let currency = match explicit_currency {
			Some(c) => c,
			None => {
				let raw: String = tx
					.query_row("SELECT currency FROM settings LIMIT 1", [], |r| r.get(0))
					.optional()
					.map_err(|e| e.to_string())?
					.unwrap_or_else(|| "PHP".into());
				parse_currency(&raw).map_err(|m| format!("VALIDATION:{m}"))?
			}
		};

		if let Some(payday) = input.payday_id {
			// Pending bills reserve their full amount. Routing a bill never reserves it twice.
			let available: Option<i64> = tx
				.query_row(
					"SELECT COALESCE((SELECT SUM(amount) FROM payday_incomes WHERE payday_id=p.id),0)
					 - COALESCE((SELECT SUM(CASE decision WHEN 'PENDING' THEN full_amount ELSE chosen_amount END)
					 FROM route_items WHERE payday_id=p.id AND decision != 'SKIPPED'),0)
					 FROM paydays p WHERE p.id=?1 AND is_closed=0",
					[payday],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some(available) = available else {
				return Err("PAYDAY".into());
			};
			if input.amount <= 0 || input.amount > available {
				return Err("AMOUNT".into());
			}
			let linked: bool = tx
				.query_row(
					"SELECT EXISTS(SELECT 1 FROM spending_budgets WHERE payday_id=?1)",
					[payday],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			if linked {
				return Err("LINKED".into());
			}
		}

		let overlap: bool = tx
			.query_row(
				"SELECT EXISTS(SELECT 1 FROM spending_budgets WHERE start_date <= ?1 AND end_date >= ?2)",
				params![input.end_date, input.start_date],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())?;
		if overlap {
			return Err("OVERLAP".into());
		}

		tx.execute(
			"INSERT INTO spending_budgets (name, amount, currency, start_date, end_date, created_at, payday_id)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
			params![
				input.name.trim(),
				input.amount,
				currency,
				input.start_date,
				input.end_date,
				now_ms(),
				input.payday_id
			],
		)
		.map_err(|e| e.to_string())?;
		let id = tx.last_insert_rowid();
		tx.commit().map_err(|e| e.to_string())?;
		Ok(id)
	})
	.map_err(|e| match e.as_str() {
		"PAYDAY" => AppError::bad_request("Select an open payday."),
		"AMOUNT" => AppError::bad_request("Check the amount left after bills and try again."),
		"LINKED" => AppError::bad_request("This payday already has a budget. Refresh to view it."),
		"OVERLAP" => AppError::bad_request(
			"These dates overlap another budget. Adjust the dates or review Spending.",
		),
		s if s.starts_with("VALIDATION:") => {
			AppError::bad_request(s.trim_start_matches("VALIDATION:").to_string())
		}
		_ => AppError::internal(e),
	})
}

pub fn update_budget(db: &Db, id: i64, input: &BudgetInput) -> Result<(), AppError> {
	validate_budget_fields(input)?;
	let requested_currency = parse_optional_currency(input.currency.as_deref())?;

	let updated = db
		.with_conn(|conn| {
			let tx = conn
				.transaction_with_behavior(TransactionBehavior::Immediate)
				.map_err(|e| e.to_string())?;
			let existing_currency: Option<Option<String>> = tx
				.query_row(
					"SELECT currency FROM spending_budgets WHERE id = ?1",
					[id],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some(existing_currency) = existing_currency else {
				return Ok(0usize);
			};

			let final_currency = match (&existing_currency, &requested_currency) {
				// Confirmed currency is immutable.
				(Some(existing), Some(req)) if !currencies_match(existing, req) => {
					return Err("IMMUTABLE_CURRENCY".into());
				}
				(Some(existing), _) => Some(existing.clone()),
				// Legacy unknown budget may transition once to a confirmed currency.
				(None, Some(req)) => Some(req.clone()),
				(None, None) => None,
			};

			let overlap: bool = tx
				.query_row(
					"SELECT EXISTS(SELECT 1 FROM spending_budgets WHERE id != ?1 AND start_date <= ?2 AND end_date >= ?3)",
					params![id, input.end_date, input.start_date],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			if overlap {
				return Err("OVERLAP".into());
			}
			let n = tx
				.execute(
					"UPDATE spending_budgets
					 SET name = ?1, amount = ?2, currency = ?3, start_date = ?4, end_date = ?5
					 WHERE id = ?6",
					params![
						input.name.trim(),
						input.amount,
						final_currency,
						input.start_date,
						input.end_date,
						id
					],
				)
				.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(n)
		})
		.map_err(|e| match e.as_str() {
			"OVERLAP" => AppError::bad_request("Budget periods cannot overlap"),
			"IMMUTABLE_CURRENCY" => AppError::bad_request(
				"A confirmed budget currency cannot be changed. Create a new budget for another currency.",
			),
			_ => AppError::internal(e),
		})?;
	if updated == 0 {
		return Err(AppError::not_found("Budget not found"));
	}
	Ok(())
}

/// One-time confirmation of a legacy budget's currency (NULL -> confirmed ISO 4217).
pub fn confirm_budget_currency(
	db: &Db,
	id: i64,
	input: &ConfirmBudgetCurrencyInput,
) -> Result<(), AppError> {
	let confirmed = parse_currency(&input.currency).map_err(AppError::bad_request)?;
	let updated = db
		.with_conn(|conn| {
			let tx = conn
				.transaction_with_behavior(TransactionBehavior::Immediate)
				.map_err(|e| e.to_string())?;
			let existing: Option<Option<String>> = tx
				.query_row(
					"SELECT currency FROM spending_budgets WHERE id = ?1",
					[id],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some(existing_currency) = existing else {
				return Ok(0usize);
			};
			if let Some(current) = existing_currency {
				if currencies_match(&current, &confirmed) {
					return Ok(1usize);
				}
				return Err("IMMUTABLE_CURRENCY".into());
			}
			let n = tx
				.execute(
					"UPDATE spending_budgets SET currency = ?1 WHERE id = ?2",
					params![confirmed, id],
				)
				.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(n)
		})
		.map_err(|e| match e.as_str() {
			"IMMUTABLE_CURRENCY" => AppError::bad_request(
				"This budget's currency is already confirmed and cannot be changed.",
			),
			_ => AppError::internal(e),
		})?;
	if updated == 0 {
		return Err(AppError::not_found("Budget not found"));
	}
	Ok(())
}

pub fn delete_budget(db: &Db, id: i64) -> Result<(), AppError> {
	let n = db
		.with_conn(|c| {
			c.execute("DELETE FROM spending_budgets WHERE id = ?1", [id])
				.map_err(|e| e.to_string())
		})
		.map_err(AppError::internal)?;
	if n == 0 {
		return Err(AppError::not_found("Budget not found"));
	}
	Ok(())
}

pub fn get_budget_recap(db: &Db, id: i64) -> Result<BudgetRecap, AppError> {
	struct BudgetHeader {
		name: String,
		start_date: String,
		end_date: String,
		amount: i64,
		currency: Option<String>,
		payday_id: Option<i64>,
	}
	let recap = db
		.with_conn(|conn| {
			let header: Option<BudgetHeader> = conn
				.query_row(
					"SELECT name, start_date, end_date, amount, currency, payday_id
					 FROM spending_budgets WHERE id = ?1",
					[id],
					|r| {
						Ok(BudgetHeader {
							name: r.get(0)?,
							start_date: r.get(1)?,
							end_date: r.get(2)?,
							amount: r.get(3)?,
							currency: r.get(4)?,
							payday_id: r.get(5)?,
						})
					},
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some(BudgetHeader {
				name,
				start_date,
				end_date,
				amount: budget_amount,
				currency,
				payday_id,
			}) = header
			else {
				return Ok(None);
			};

			let txs = load_budget_transactions(conn, Some(id))?
				.remove(&id)
				.unwrap_or_default();
			let totals = budgets::compute_budget_totals(budget_amount, currency.as_deref(), &txs);
			let top_categories = budgets::compute_top_categories(currency.as_deref(), &txs, 5);

			let payday_variance = if let Some(pid) = payday_id {
				let payday_title: Option<String> = conn
					.query_row("SELECT title FROM paydays WHERE id = ?1", [pid], |r| r.get(0))
					.optional()
					.map_err(|e| e.to_string())?;
				if let Some(title) = payday_title {
					let mut bill_stmt = conn
						.prepare(
							"SELECT r.id, r.name,
							        CASE r.decision WHEN 'PENDING' THEN r.full_amount ELSE r.chosen_amount END AS planned,
							        t.amount AS actual
							 FROM route_items r
							 INNER JOIN transactions t
							   ON t.route_item_id = r.id AND t.deleted_at IS NULL AND t.type = 'EXPENSE'
							 WHERE r.payday_id = ?1 AND r.decision != 'SKIPPED'
							 ORDER BY r.sort_order ASC, r.id ASC",
						)
						.map_err(|e| e.to_string())?;
					let bills = bill_stmt
						.query_map([pid], |r| {
							let planned: i64 = r.get(2)?;
							let actual: i64 = r.get(3)?;
							Ok(BillVariance {
								route_item_id: r.get(0)?,
								name: r.get(1)?,
								planned_amount: planned,
								actual_amount: actual,
								variance: actual - planned,
							})
						})
						.map_err(|e| e.to_string())?
						.collect::<Result<Vec<_>, _>>()
						.map_err(|e| e.to_string())?;
					let planned_total: i64 = bills.iter().map(|b| b.planned_amount).sum();
					let actual_total: i64 = bills.iter().map(|b| b.actual_amount).sum();
					Some(PaydayVariance {
						payday_id: pid,
						payday_title: title,
						planned_total,
						actual_total,
						variance: actual_total - planned_total,
						bills,
					})
				} else {
					None
				}
			} else {
				None
			};

			Ok(Some(BudgetRecap {
				budget_id: id,
				name,
				start_date,
				end_date,
				budget_amount,
				currency,
				currency_status: totals.currency_status,
				total_expenses: totals.total_expenses,
				total_refunds: totals.total_refunds,
				net_spent: totals.net_spent,
				remaining: totals.remaining,
				percent_used: totals.percent_used,
				is_overspent: totals.is_overspent,
				mismatched_currency_count: totals.mismatched_currency_count,
				recorded_by_currency: totals.recorded_by_currency,
				top_categories,
				payday_variance,
			}))
		})
		.map_err(AppError::internal)?
		.ok_or_else(|| AppError::not_found("Budget not found"))?;
	Ok(recap)
}

pub fn carryover_budget(
	db: &Db,
	source_id: i64,
	input: &CarryoverInput,
) -> Result<CarryoverResult, AppError> {
	if input.target_budget_id == source_id {
		return Err(AppError::bad_request("Choose a different budget for carryover."));
	}
	let carried = db
		.with_conn(|conn| {
			let tx = conn
				.transaction_with_behavior(TransactionBehavior::Immediate)
				.map_err(|e| e.to_string())?;

			let src: Option<(i64, Option<String>)> = tx
				.query_row(
					"SELECT amount, currency FROM spending_budgets WHERE id = ?1",
					[source_id],
					|r| Ok((r.get(0)?, r.get(1)?)),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some((src_amount, src_currency)) = src else {
				return Err("SRC_NOT_FOUND".into());
			};
			let Some(src_cur) = src_currency else {
				return Err("SRC_UNCONFIRMED".into());
			};

			let target: Option<(i64, Option<String>)> = tx
				.query_row(
					"SELECT amount, currency FROM spending_budgets WHERE id = ?1",
					[input.target_budget_id],
					|r| Ok((r.get(0)?, r.get(1)?)),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some((target_amount, target_currency)) = target else {
				return Err("TARGET_NOT_FOUND".into());
			};
			let Some(target_cur) = target_currency else {
				return Err("TARGET_UNCONFIRMED".into());
			};

			if !currencies_match(&src_cur, &target_cur) {
				return Err("CURRENCY_MISMATCH".into());
			}

			let txs = load_budget_transactions(&tx, Some(source_id))?
				.remove(&source_id)
				.unwrap_or_default();
			let totals = budgets::compute_budget_totals(src_amount, Some(&src_cur), &txs);
			let remaining = totals.remaining.ok_or_else(|| "SRC_UNCONFIRMED".to_string())?;
			if remaining <= 0 {
				return Err("NO_REMAINING".into());
			}
			let amount = input.amount.unwrap_or(remaining);
			if amount <= 0 || amount > remaining {
				return Err("BAD_AMOUNT".into());
			}
			let new_target = target_amount
				.checked_add(amount)
				.filter(|&v| v <= MAX_AMOUNT_CENTS)
				.ok_or_else(|| "BAD_AMOUNT".to_string())?;
			tx.execute(
				"UPDATE spending_budgets SET amount = ?1 WHERE id = ?2",
				params![new_target, input.target_budget_id],
			)
			.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(amount)
		})
		.map_err(|e| match e.as_str() {
			"SRC_NOT_FOUND" | "TARGET_NOT_FOUND" => AppError::not_found("Budget not found"),
			"SRC_UNCONFIRMED" | "TARGET_UNCONFIRMED" => AppError::bad_request(
				"Confirm the budget currency before carrying over funds.",
			),
			"CURRENCY_MISMATCH" => AppError::bad_request(
				"Carryover requires both budgets to share the same currency.",
			),
			"NO_REMAINING" => {
				AppError::bad_request("This budget has no remaining balance to carry over.")
			}
			"BAD_AMOUNT" => AppError::bad_request(
				"Carryover amount must be between 1 and remaining balance.",
			),
			_ => AppError::internal(e),
		})?;
	Ok(CarryoverResult {
		carried_amount: carried,
		target_budget_id: input.target_budget_id,
	})
}
