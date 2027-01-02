//! Grouped purchases, private receipts, category management, suggestions,
//! and payment method history.
//!
//! All financial calculations stay additive and preserve existing records:
//! - A grouped purchase stores shared context in `purchase_groups` and each
//!   tracked item as a normal row in `transactions` (`purchase_group_id` set).
//! - `checkout_total` is stored strictly for context and NEVER summed into
//!   Spending totals, Budgets, or Review.
//! - Category rename/merge updates active `EXPENSE`/`REFUND` transactions in
//!   one SQLite transaction without altering amounts, dates, units, or links.
//! - Payment method retirement hides a suggestion from autocomplete without
//!   deleting or rewriting any historical transaction label.

use crate::{
	auth::now_ms,
	db::Db,
	domain::{
		budgets::{BudgetParticipation, resolve_budget_participation},
		currency::{currencies_match, parse_currency},
		dates::is_valid_iso_date,
		measurements,
		money::MAX_AMOUNT_CENTS,
	},
	error::AppError,
	services::transactions::Transaction,
};
use axum::http::StatusCode;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use utoipa::ToSchema;

pub const MAX_RECEIPT_BYTES: usize = 5 * 1024 * 1024;
const ALLOWED_RECEIPT_MIMES: &[&str] = &[
	"image/jpeg",
	"image/png",
	"image/webp",
	"application/pdf",
];

// --- Category management ---

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CategorySummary {
	pub name: String,
	pub entry_count: usize,
	pub expense_count: usize,
	pub refund_count: usize,
	pub net_recorded: i64,
	pub last_occurred_on: String,
	pub currency: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenameCategoryInput {
	pub from_category: String,
	pub to_category: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenameCategoryResult {
	pub from_category: String,
	pub to_category: String,
	pub updated_count: usize,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MergeCategoryInput {
	pub source_category: String,
	pub target_category: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MergeCategoryResult {
	pub source_category: String,
	pub target_category: String,
	pub moved_count: usize,
}

fn normalized_category_label(raw: &str) -> String {
	let trimmed = raw.trim();
	if trimmed.is_empty() {
		"Other".to_string()
	} else {
		trimmed.to_string()
	}
}

pub fn list_categories(db: &Db, query: Option<&str>) -> Result<Vec<CategorySummary>, AppError> {
	let needle = query.map(str::trim).filter(|s| !s.is_empty()).map(str::to_ascii_lowercase);
	db.with_conn(|conn| {
		let mut stmt = conn
			.prepare(
				"SELECT category, type, amount, occurred_on, currency
				 FROM transactions
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				 ORDER BY occurred_on DESC, id DESC",
			)
			.map_err(|e| e.to_string())?;

		struct Acc {
			name: String,
			entry_count: usize,
			expense_count: usize,
			refund_count: usize,
			net_recorded: i64,
			last_occurred_on: String,
			currency: String,
		}
		let mut map: BTreeMap<String, Acc> = BTreeMap::new();
		let rows = stmt
			.query_map([], |r| {
				Ok((
					r.get::<_, String>(0)?,
					r.get::<_, String>(1)?,
					r.get::<_, i64>(2)?,
					r.get::<_, String>(3)?,
					r.get::<_, String>(4)?,
				))
			})
			.map_err(|e| e.to_string())?;
		for row in rows {
			let (raw_cat, tx_type, amount, occurred_on, currency) =
				row.map_err(|e| e.to_string())?;
			let name = normalized_category_label(&raw_cat);
			let key = name.to_ascii_lowercase();
			let acc = map.entry(key).or_insert_with(|| Acc {
				name,
				entry_count: 0,
				expense_count: 0,
				refund_count: 0,
				net_recorded: 0,
				last_occurred_on: occurred_on.clone(),
				currency: currency.clone(),
			});
			acc.entry_count += 1;
			if tx_type == "REFUND" {
				acc.refund_count += 1;
				acc.net_recorded -= amount;
			} else {
				acc.expense_count += 1;
				acc.net_recorded += amount;
			}
			if occurred_on > acc.last_occurred_on {
				acc.last_occurred_on = occurred_on;
			}
		}

		let mut list: Vec<CategorySummary> = map
			.into_values()
			.filter(|a| match &needle {
				Some(q) => a.name.to_ascii_lowercase().contains(q),
				None => true,
			})
			.map(|a| CategorySummary {
				name: a.name,
				entry_count: a.entry_count,
				expense_count: a.expense_count,
				refund_count: a.refund_count,
				net_recorded: a.net_recorded,
				last_occurred_on: a.last_occurred_on,
				currency: a.currency,
			})
			.collect();
		list.sort_by(|a, b| {
			b.last_occurred_on
				.cmp(&a.last_occurred_on)
				.then_with(|| b.entry_count.cmp(&a.entry_count))
				.then_with(|| a.name.cmp(&b.name))
		});
		Ok(list)
	})
	.map_err(AppError::internal)
}

pub fn rename_category(
	db: &Db,
	input: &RenameCategoryInput,
) -> Result<RenameCategoryResult, AppError> {
	let from = input.from_category.trim();
	let to = input.to_category.trim();
	if from.is_empty() || to.is_empty() {
		return Err(AppError::bad_request("Category name cannot be empty."));
	}
	if to.chars().count() > 50 {
		return Err(AppError::bad_request("Category name cannot exceed 50 characters."));
	}
	let from_lower = from.to_ascii_lowercase();
	let to_lower = to.to_ascii_lowercase();
	let now = now_ms();

	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		let source_count: i64 = tx
			.query_row(
				"SELECT COUNT(*) FROM transactions
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				   AND LOWER(TRIM(CASE WHEN TRIM(category) = '' THEN 'Other' ELSE category END)) = ?1",
				params![from_lower],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())?;
		if source_count == 0 {
			return Err("NOT_FOUND".to_string());
		}

		// Explicit collision protection: renaming into another existing category must use merge.
		if from_lower != to_lower {
			let target_exists: i64 = tx
				.query_row(
					"SELECT COUNT(*) FROM transactions
					 WHERE deleted_at IS NULL
					   AND type IN ('EXPENSE', 'REFUND')
					   AND LOWER(TRIM(CASE WHEN TRIM(category) = '' THEN 'Other' ELSE category END)) = ?1",
					params![to_lower],
					|r| r.get(0),
				)
				.map_err(|e| e.to_string())?;
			if target_exists > 0 {
				return Err("COLLISION".to_string());
			}
		}

		let updated = tx
			.execute(
				"UPDATE transactions
				 SET category = ?1, updated_at = ?2
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				   AND LOWER(TRIM(CASE WHEN TRIM(category) = '' THEN 'Other' ELSE category END)) = ?3",
				params![to, now, from_lower],
			)
			.map_err(|e| e.to_string())?;

		tx.commit().map_err(|e| e.to_string())?;
		Ok(RenameCategoryResult {
			from_category: from.to_string(),
			to_category: to.to_string(),
			updated_count: updated,
		})
	})
	.map_err(|e| match e.as_str() {
		"NOT_FOUND" => AppError::not_found("Category has no active Spending entries."),
		"COLLISION" => AppError {
			status: StatusCode::CONFLICT,
			message: format!(
				"\"{to}\" already exists. Use Merge if you want to combine both categories."
			),
		},
		_ => AppError::internal(e),
	})
}

pub fn merge_categories(
	db: &Db,
	input: &MergeCategoryInput,
) -> Result<MergeCategoryResult, AppError> {
	let source = input.source_category.trim();
	let target = input.target_category.trim();
	if source.is_empty() || target.is_empty() {
		return Err(AppError::bad_request("Source and target categories are required."));
	}
	if target.chars().count() > 50 {
		return Err(AppError::bad_request("Category name cannot exceed 50 characters."));
	}
	let source_lower = source.to_ascii_lowercase();
	let target_lower = target.to_ascii_lowercase();
	if source_lower == target_lower {
		return Err(AppError::bad_request("Choose a different target category to merge into."));
	}
	let now = now_ms();

	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

		let source_count: i64 = tx
			.query_row(
				"SELECT COUNT(*) FROM transactions
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				   AND LOWER(TRIM(CASE WHEN TRIM(category) = '' THEN 'Other' ELSE category END)) = ?1",
				params![source_lower],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())?;
		if source_count == 0 {
			return Err("NOT_FOUND".to_string());
		}

		let canonical_target: String = tx
			.query_row(
				"SELECT category FROM transactions
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				   AND LOWER(TRIM(CASE WHEN TRIM(category) = '' THEN 'Other' ELSE category END)) = ?1
				 ORDER BY id DESC LIMIT 1",
				params![target_lower],
				|r| r.get::<_, String>(0),
			)
			.optional()
			.map_err(|e| e.to_string())?
			.map(|s| normalized_category_label(&s))
			.unwrap_or_else(|| target.to_string());

		let moved = tx
			.execute(
				"UPDATE transactions
				 SET category = ?1, updated_at = ?2
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				   AND LOWER(TRIM(CASE WHEN TRIM(category) = '' THEN 'Other' ELSE category END)) = ?3",
				params![canonical_target, now, source_lower],
			)
			.map_err(|e| e.to_string())?;

		tx.commit().map_err(|e| e.to_string())?;
		Ok(MergeCategoryResult {
			source_category: source.to_string(),
			target_category: canonical_target,
			moved_count: moved,
		})
	})
	.map_err(|e| match e.as_str() {
		"NOT_FOUND" => AppError::not_found("Source category has no active Spending entries."),
		_ => AppError::internal(e),
	})
}

// --- Suggestions & Payment Methods ---

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MerchantSuggestion {
	pub label: String,
	pub category: String,
	pub payment_method: Option<String>,
	pub last_occurred_on: String,
	pub entry_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMethodSummary {
	pub name: String,
	pub entry_count: usize,
	pub net_recorded: i64,
	pub last_occurred_on: String,
	pub last_currency: String,
	pub retired: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SpendingSuggestions {
	pub categories: Vec<CategorySummary>,
	pub merchants: Vec<MerchantSuggestion>,
	pub payment_methods: Vec<PaymentMethodSummary>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMethodToggleInput {
	pub name: String,
}

pub fn list_payment_methods(
	db: &Db,
	include_retired: bool,
) -> Result<Vec<PaymentMethodSummary>, AppError> {
	db.with_conn(|conn| {
		let mut retired_keys: BTreeSet<String> = BTreeSet::new();
		{
			let mut stmt = conn
				.prepare("SELECT name_key FROM retired_payment_methods")
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| r.get::<_, String>(0))
				.map_err(|e| e.to_string())?;
			for r in rows {
				retired_keys.insert(r.map_err(|e| e.to_string())?);
			}
		}

		let mut stmt = conn
			.prepare(
				"SELECT payment_method, type, amount, occurred_on, currency
				 FROM transactions
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				   AND payment_method IS NOT NULL
				   AND TRIM(payment_method) != ''
				 ORDER BY occurred_on DESC, id DESC",
			)
			.map_err(|e| e.to_string())?;

		struct Acc {
			name: String,
			entry_count: usize,
			net_recorded: i64,
			last_occurred_on: String,
			last_currency: String,
		}
		let mut map: BTreeMap<String, Acc> = BTreeMap::new();
		let rows = stmt
			.query_map([], |r| {
				Ok((
					r.get::<_, String>(0)?,
					r.get::<_, String>(1)?,
					r.get::<_, i64>(2)?,
					r.get::<_, String>(3)?,
					r.get::<_, String>(4)?,
				))
			})
			.map_err(|e| e.to_string())?;
		for row in rows {
			let (raw_pm, tx_type, amount, occurred_on, currency) =
				row.map_err(|e| e.to_string())?;
			let name = raw_pm.trim().to_string();
			if name.is_empty() {
				continue;
			}
			let key = name.to_ascii_lowercase();
			let acc = map.entry(key).or_insert_with(|| Acc {
				name,
				entry_count: 0,
				net_recorded: 0,
				last_occurred_on: occurred_on.clone(),
				last_currency: currency.clone(),
			});
			acc.entry_count += 1;
			if tx_type == "REFUND" {
				acc.net_recorded -= amount;
			} else {
				acc.net_recorded += amount;
			}
			if occurred_on > acc.last_occurred_on {
				acc.last_occurred_on = occurred_on;
				acc.last_currency = currency;
			}
		}

		let mut out: Vec<PaymentMethodSummary> = map
			.into_iter()
			.map(|(k, a)| {
				let retired = retired_keys.contains(&k);
				PaymentMethodSummary {
					name: a.name,
					entry_count: a.entry_count,
					net_recorded: a.net_recorded,
					last_occurred_on: a.last_occurred_on,
					last_currency: a.last_currency,
					retired,
				}
			})
			.filter(|m| include_retired || !m.retired)
			.collect();
		out.sort_by(|a, b| {
			a.retired
				.cmp(&b.retired)
				.then_with(|| b.last_occurred_on.cmp(&a.last_occurred_on))
				.then_with(|| b.entry_count.cmp(&a.entry_count))
				.then_with(|| a.name.cmp(&b.name))
		});
		Ok(out)
	})
	.map_err(AppError::internal)
}

pub fn retire_payment_method(db: &Db, name: &str) -> Result<(), AppError> {
	let trimmed = name.trim();
	if trimmed.is_empty() {
		return Err(AppError::bad_request("Payment method name is required."));
	}
	let key = trimmed.to_ascii_lowercase();
	let now = now_ms();
	db.with_conn(|conn| {
		conn.execute(
			"INSERT INTO retired_payment_methods (name_key, display_name, retired_at)
			 VALUES (?1, ?2, ?3)
			 ON CONFLICT(name_key) DO UPDATE SET display_name = excluded.display_name, retired_at = excluded.retired_at",
			params![key, trimmed, now],
		)
		.map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(AppError::internal)
}

pub fn restore_payment_method(db: &Db, name: &str) -> Result<(), AppError> {
	let key = name.trim().to_ascii_lowercase();
	if key.is_empty() {
		return Err(AppError::bad_request("Payment method name is required."));
	}
	db.with_conn(|conn| {
		conn.execute(
			"DELETE FROM retired_payment_methods WHERE name_key = ?1",
			params![key],
		)
		.map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(AppError::internal)
}

pub fn get_suggestions(db: &Db, query: Option<&str>) -> Result<SpendingSuggestions, AppError> {
	let needle = query.map(str::trim).filter(|s| !s.is_empty()).map(str::to_ascii_lowercase);
	let categories = list_categories(db, query)?;
	let payment_methods: Vec<PaymentMethodSummary> = list_payment_methods(db, false)?
		.into_iter()
		.filter(|pm| match &needle {
			Some(q) => pm.name.to_ascii_lowercase().contains(q),
			None => true,
		})
		.collect();

	let merchants = db
		.with_conn(|conn| {
			let mut stmt = conn
				.prepare(
					"SELECT merchant, category, payment_method, occurred_on
					 FROM transactions
					 WHERE deleted_at IS NULL
					   AND type IN ('EXPENSE', 'REFUND')
					   AND TRIM(merchant) != ''
					 ORDER BY occurred_on DESC, id DESC",
				)
				.map_err(|e| e.to_string())?;
			let mut map: BTreeMap<String, MerchantSuggestion> = BTreeMap::new();
			let rows = stmt
				.query_map([], |r| {
					Ok((
						r.get::<_, String>(0)?,
						r.get::<_, String>(1)?,
						r.get::<_, Option<String>>(2)?,
						r.get::<_, String>(3)?,
					))
				})
				.map_err(|e| e.to_string())?;
			for row in rows {
				let (raw_m, raw_cat, pm, occurred_on) = row.map_err(|e| e.to_string())?;
				let label = raw_m.trim().to_string();
				if label.is_empty() {
					continue;
				}
				let key = label.to_ascii_lowercase();
				let entry = map.entry(key).or_insert_with(|| MerchantSuggestion {
					label,
					category: normalized_category_label(&raw_cat),
					payment_method: pm.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
					last_occurred_on: occurred_on.clone(),
					entry_count: 0,
				});
				entry.entry_count += 1;
				if occurred_on > entry.last_occurred_on {
					entry.last_occurred_on = occurred_on;
				}
			}
			let mut list: Vec<MerchantSuggestion> = map
				.into_values()
				.filter(|m| match &needle {
					Some(q) => m.label.to_ascii_lowercase().contains(q),
					None => true,
				})
				.collect();
			list.sort_by(|a, b| {
				b.last_occurred_on
					.cmp(&a.last_occurred_on)
					.then_with(|| b.entry_count.cmp(&a.entry_count))
					.then_with(|| a.label.cmp(&b.label))
			});
			list.truncate(25);
			Ok(list)
		})
		.map_err(AppError::internal)?;

	Ok(SpendingSuggestions {
		categories,
		merchants,
		payment_methods,
	})
}

// --- Grouped purchases ---

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupItemInput {
	#[serde(default)]
	pub id: Option<i64>,
	#[serde(default = "default_expense")]
	#[serde(rename = "type")]
	pub tx_type: String,
	pub amount: i64,
	#[serde(default)]
	pub category: String,
	#[serde(default)]
	pub merchant: String,
	#[serde(default)]
	pub note: String,
	#[serde(default)]
	pub budget_id: Option<i64>,
	#[serde(default)]
	pub auto_budget: Option<bool>,
	#[serde(default)]
	pub quantity: Option<String>,
	#[serde(default)]
	pub unit: Option<String>,
	#[serde(default)]
	pub billing_period_start: Option<String>,
	#[serde(default)]
	pub billing_period_end: Option<String>,
}

fn default_expense() -> String {
	"EXPENSE".to_string()
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePurchaseGroupInput {
	#[serde(default)]
	pub title: String,
	pub occurred_on: String,
	#[serde(default)]
	pub payment_method: Option<String>,
	#[serde(default)]
	pub note: String,
	/// Optional checkout total stored strictly for context. Never summed into Spending totals.
	#[serde(default)]
	pub checkout_total: Option<i64>,
	#[serde(default)]
	pub currency: Option<String>,
	pub items: Vec<GroupItemInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePurchaseGroupInput {
	#[serde(default)]
	pub title: String,
	pub occurred_on: String,
	#[serde(default)]
	pub payment_method: Option<String>,
	#[serde(default)]
	pub note: String,
	#[serde(default)]
	pub checkout_total: Option<i64>,
	/// Optional full replacement list of items: existing items matching `id` are updated,
	/// omitted existing items are soft-deleted, and items without `id` are inserted.
	#[serde(default)]
	pub items: Option<Vec<GroupItemInput>>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseGroupReceiptMeta {
	pub filename: String,
	pub mime_type: String,
	pub size_bytes: usize,
	pub created_at: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseGroup {
	pub id: i64,
	pub title: String,
	pub occurred_on: String,
	pub payment_method: Option<String>,
	pub note: String,
	/// Context only; never added to `net_recorded`.
	pub checkout_total: Option<i64>,
	pub currency: String,
	pub item_count: usize,
	pub total_expenses: i64,
	pub total_refunds: i64,
	pub net_recorded: i64,
	pub budget_included_net: i64,
	pub excluded_net: i64,
	pub receipt: Option<PurchaseGroupReceiptMeta>,
	pub items: Vec<Transaction>,
	pub created_at: i64,
	pub updated_at: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadReceiptInput {
	pub filename: String,
	pub mime_type: String,
	pub data_base64: String,
}

const TX_SELECT_COLS: &str = "id, type, amount, currency, destination_id, to_destination_id,
    budget_id, route_item_id, detached_from_route_item_id, purchase_group_id, category, merchant, note, payment_method,
    quantity_scaled, unit, billing_period_start, billing_period_end,
    source, client_tx_id, occurred_on, revision, created_at, updated_at";

fn read_tx_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Transaction> {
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

fn validate_group_item(item: &GroupItemInput) -> Result<(), AppError> {
	if !matches!(item.tx_type.as_str(), "EXPENSE" | "REFUND") {
		return Err(AppError::bad_request("Group items must be EXPENSE or REFUND."));
	}
	if item.amount <= 0 || item.amount > MAX_AMOUNT_CENTS {
		return Err(AppError::bad_request("Each item amount must be greater than zero."));
	}
	if item.category.chars().count() > 50
		|| item.merchant.chars().count() > 100
		|| item.note.chars().count() > 500
	{
		return Err(AppError::bad_request("Item text field exceeds maximum length."));
	}
	Ok(())
}

struct ResolvedGroupItem {
	budget_id: Option<i64>,
	quantity_scaled: Option<i64>,
	unit: Option<String>,
	period_start: Option<String>,
	period_end: Option<String>,
}

fn resolve_group_item_fields(
	tx: &rusqlite::Connection,
	occurred_on: &str,
	currency: &str,
	item: &GroupItemInput,
) -> Result<ResolvedGroupItem, String> {
	let budget_opt = item.budget_id.map(Some);
	let participation = resolve_budget_participation(
		&item.tx_type,
		false,
		budget_opt,
		item.auto_budget,
		false,
	)
	.map_err(|m| format!("VALIDATION:{m}"))?;

	let resolved_budget: Option<i64> = match participation {
		BudgetParticipation::Excluded | BudgetParticipation::Preserve => None,
		BudgetParticipation::AutoMatch => tx
			.query_row(
				"SELECT id FROM spending_budgets
				 WHERE ?1 BETWEEN start_date AND end_date
				   AND currency IS NOT NULL
				   AND UPPER(TRIM(currency)) = UPPER(TRIM(?2))
				 ORDER BY start_date DESC, id DESC LIMIT 1",
				params![occurred_on, currency],
				|r| r.get::<_, i64>(0),
			)
			.optional()
			.map_err(|e| e.to_string())?,
		BudgetParticipation::Specific(bid) => {
			let bcur: Option<Option<String>> = tx
				.query_row(
					"SELECT currency FROM spending_budgets WHERE id = ?1",
					[bid],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some(bcur) = bcur else {
				return Err("VALIDATION:Budget not found.".to_string());
			};
			let Some(confirmed) = bcur.filter(|s| !s.trim().is_empty()) else {
				return Err(
					"VALIDATION:Confirm this budget's currency before attaching new expenses."
						.to_string(),
				);
			};
			if !currencies_match(&confirmed, currency) {
				return Err("VALIDATION:Expense currency must match the budget currency.".to_string());
			}
			Some(bid)
		}
	};

	let quantity_scaled = match item.quantity.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
		Some(raw) => Some(measurements::parse_quantity_scaled(raw).map_err(|m| format!("VALIDATION:{m}"))?),
		None => None,
	};
	let unit = match item.unit.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
		Some(raw) => Some(measurements::normalize_unit(raw).map_err(|m| format!("VALIDATION:{m}"))?),
		None => None,
	};
	let p_start = item
		.billing_period_start
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);
	let p_end = item
		.billing_period_end
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);
	measurements::validate_measurement_pair(quantity_scaled, unit.as_deref())
		.map_err(|m| format!("VALIDATION:{m}"))?;
	measurements::validate_billing_period(p_start.as_deref(), p_end.as_deref())
		.map_err(|m| format!("VALIDATION:{m}"))?;
	Ok(ResolvedGroupItem {
		budget_id: resolved_budget,
		quantity_scaled,
		unit,
		period_start: p_start,
		period_end: p_end,
	})
}

fn insert_group_item(
	tx: &rusqlite::Connection,
	group_id: i64,
	occurred_on: &str,
	payment_method: Option<&str>,
	currency: &str,
	item: &GroupItemInput,
	now: i64,
) -> Result<(), String> {
	let resolved = resolve_group_item_fields(tx, occurred_on, currency, item)?;

	let category = item.category.trim();
	let category = if category.is_empty() { "Other" } else { category };

	tx.execute(
		"INSERT INTO transactions (
		     type, amount, currency, budget_id, purchase_group_id,
		     category, merchant, note, payment_method,
		     quantity_scaled, unit, billing_period_start, billing_period_end,
		     source, occurred_on, created_at, updated_at
		 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'MANUAL', ?14, ?15, ?15)",
		params![
			item.tx_type,
			item.amount,
			currency,
			resolved.budget_id,
			group_id,
			category,
			item.merchant.trim(),
			item.note.trim(),
			payment_method,
			resolved.quantity_scaled,
			resolved.unit,
			resolved.period_start.as_deref(),
			resolved.period_end.as_deref(),
			occurred_on,
			now,
		],
	)
	.map_err(|e| e.to_string())?;
	Ok(())
}

fn load_group(conn: &rusqlite::Connection, id: i64) -> Result<Option<PurchaseGroup>, String> {
	let row = conn
		.query_row(
			"SELECT id, title, occurred_on, payment_method, note, checkout_total, currency, created_at, updated_at
			 FROM purchase_groups
			 WHERE id = ?1 AND deleted_at IS NULL",
			params![id],
			|r| {
				Ok((
					r.get::<_, i64>(0)?,
					r.get::<_, String>(1)?,
					r.get::<_, String>(2)?,
					r.get::<_, Option<String>>(3)?,
					r.get::<_, String>(4)?,
					r.get::<_, Option<i64>>(5)?,
					r.get::<_, String>(6)?,
					r.get::<_, i64>(7)?,
					r.get::<_, i64>(8)?,
				))
			},
		)
		.optional()
		.map_err(|e| e.to_string())?;
	let Some((gid, title, occurred_on, payment_method, note, checkout_total, currency, created_at, updated_at)) = row else {
		return Ok(None);
	};

	let receipt: Option<PurchaseGroupReceiptMeta> = conn
		.query_row(
			"SELECT filename, mime_type, size_bytes, created_at
			 FROM purchase_group_receipts
			 WHERE group_id = ?1",
			params![gid],
			|r| {
				Ok(PurchaseGroupReceiptMeta {
					filename: r.get(0)?,
					mime_type: r.get(1)?,
					size_bytes: r.get::<_, i64>(2)?.max(0) as usize,
					created_at: r.get(3)?,
				})
			},
		)
		.optional()
		.map_err(|e| e.to_string())?;

	let sql = format!(
		"SELECT {TX_SELECT_COLS} FROM transactions
		 WHERE purchase_group_id = ?1 AND deleted_at IS NULL
		 ORDER BY id ASC"
	);
	let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
	let items = stmt
		.query_map(params![gid], read_tx_row)
		.map_err(|e| e.to_string())?
		.collect::<Result<Vec<_>, _>>()
		.map_err(|e| e.to_string())?;

	let mut total_expenses = 0i64;
	let mut total_refunds = 0i64;
	let mut budget_included_net = 0i64;
	for it in &items {
		let signed = if it.tx_type == "REFUND" {
			total_refunds += it.amount;
			-it.amount
		} else {
			total_expenses += it.amount;
			it.amount
		};
		if it.budget_id.is_some() {
			budget_included_net += signed;
		}
	}
	let net_recorded = total_expenses - total_refunds;
	let excluded_net = net_recorded - budget_included_net;

	Ok(Some(PurchaseGroup {
		id: gid,
		title,
		occurred_on,
		payment_method,
		note,
		checkout_total,
		currency,
		item_count: items.len(),
		total_expenses,
		total_refunds,
		net_recorded,
		budget_included_net,
		excluded_net,
		receipt,
		items,
		created_at,
		updated_at,
	}))
}

pub fn list_groups(db: &Db) -> Result<Vec<PurchaseGroup>, AppError> {
	db.with_conn(|conn| {
		let mut stmt = conn
			.prepare(
				"SELECT id FROM purchase_groups
				 WHERE deleted_at IS NULL
				 ORDER BY occurred_on DESC, id DESC",
			)
			.map_err(|e| e.to_string())?;
		let ids: Vec<i64> = stmt
			.query_map([], |r| r.get(0))
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;
		let mut out = Vec::with_capacity(ids.len());
		for id in ids {
			if let Some(g) = load_group(conn, id)? {
				out.push(g);
			}
		}
		Ok(out)
	})
	.map_err(AppError::internal)
}

pub fn get_group(db: &Db, id: i64) -> Result<PurchaseGroup, AppError> {
	db.with_conn(|conn| load_group(conn, id))
		.map_err(AppError::internal)?
		.ok_or_else(|| AppError::not_found("Purchase group not found."))
}

pub fn create_group(
	db: &Db,
	input: &CreatePurchaseGroupInput,
) -> Result<PurchaseGroup, AppError> {
	if !is_valid_iso_date(&input.occurred_on) {
		return Err(AppError::bad_request("Enter a valid YYYY-MM-DD purchase date."));
	}
	if input.title.chars().count() > 100 || input.note.chars().count() > 500 {
		return Err(AppError::bad_request("Title or note exceeds maximum length."));
	}
	if let Some(pm) = input.payment_method.as_deref()
		&& pm.chars().count() > 50
	{
		return Err(AppError::bad_request("Payment method exceeds maximum length."));
	}
	if let Some(ct) = input.checkout_total
		&& !(0..=MAX_AMOUNT_CENTS).contains(&ct)
	{
		return Err(AppError::bad_request("Checkout total must be non-negative."));
	}
	if input.items.is_empty() {
		return Err(AppError::bad_request("Add at least one item to the purchase."));
	}
	for item in &input.items {
		validate_group_item(item)?;
	}
	let pm = input
		.payment_method
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty());
	let now = now_ms();

	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;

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

		tx.execute(
			"INSERT INTO purchase_groups (title, occurred_on, payment_method, note, checkout_total, currency, created_at, updated_at)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
			params![
				input.title.trim(),
				input.occurred_on.trim(),
				pm,
				input.note.trim(),
				input.checkout_total,
				currency,
				now,
			],
		)
		.map_err(|e| e.to_string())?;
		let group_id = tx.last_insert_rowid();

		for item in &input.items {
			insert_group_item(
				&tx,
				group_id,
				input.occurred_on.trim(),
				pm,
				&currency,
				item,
				now,
			)?;
		}

		let group = load_group(&tx, group_id)?
			.ok_or_else(|| "Failed loading created purchase group.".to_string())?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(group)
	})
	.map_err(|e| {
		if let Some(msg) = e.strip_prefix("VALIDATION:") {
			AppError::bad_request(msg)
		} else {
			AppError::internal(e)
		}
	})
}

pub fn update_group(
	db: &Db,
	id: i64,
	input: &UpdatePurchaseGroupInput,
) -> Result<PurchaseGroup, AppError> {
	if !is_valid_iso_date(&input.occurred_on) {
		return Err(AppError::bad_request("Enter a valid YYYY-MM-DD purchase date."));
	}
	if input.title.chars().count() > 100 || input.note.chars().count() > 500 {
		return Err(AppError::bad_request("Title or note exceeds maximum length."));
	}
	if let Some(pm) = input.payment_method.as_deref()
		&& pm.chars().count() > 50
	{
		return Err(AppError::bad_request("Payment method exceeds maximum length."));
	}
	if let Some(ct) = input.checkout_total
		&& !(0..=MAX_AMOUNT_CENTS).contains(&ct)
	{
		return Err(AppError::bad_request("Checkout total must be non-negative."));
	}
	if let Some(ref items) = input.items {
		if items.is_empty() {
			return Err(AppError::bad_request(
				"Keep at least one item in the group, or delete the group.",
			));
		}
		for item in items {
			validate_group_item(item)?;
		}
	}
	let pm = input
		.payment_method
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty());
	let now = now_ms();

	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;
		let currency: Option<String> = tx
			.query_row(
				"SELECT currency FROM purchase_groups WHERE id = ?1 AND deleted_at IS NULL",
				params![id],
				|r| r.get(0),
			)
			.optional()
			.map_err(|e| e.to_string())?;
		let Some(currency) = currency else {
			return Ok(None);
		};

		tx.execute(
			"UPDATE purchase_groups
			 SET title = ?1, occurred_on = ?2, payment_method = ?3, note = ?4, checkout_total = ?5, updated_at = ?6
			 WHERE id = ?7 AND deleted_at IS NULL",
			params![
				input.title.trim(),
				input.occurred_on.trim(),
				pm,
				input.note.trim(),
				input.checkout_total,
				now,
				id,
			],
		)
		.map_err(|e| e.to_string())?;

		if let Some(ref items) = input.items {
			let mut existing_ids = Vec::new();
			{
				let mut stmt = tx
					.prepare(
						"SELECT id FROM transactions
						 WHERE purchase_group_id = ?1 AND deleted_at IS NULL",
					)
					.map_err(|e| e.to_string())?;
				let rows = stmt
					.query_map(params![id], |r| r.get::<_, i64>(0))
					.map_err(|e| e.to_string())?;
				for row in rows {
					existing_ids.push(row.map_err(|e| e.to_string())?);
				}
			}
			let kept_ids: BTreeSet<i64> = items.iter().filter_map(|i| i.id).collect();
			for ex_id in &existing_ids {
				if !kept_ids.contains(ex_id) {
					tx.execute(
						"UPDATE transactions SET deleted_at = ?1, updated_at = ?1
						 WHERE id = ?2 AND purchase_group_id = ?3 AND deleted_at IS NULL",
						params![now, ex_id, id],
					)
					.map_err(|e| e.to_string())?;
				}
			}
			for item in items {
				if let Some(item_id) = item.id
					&& existing_ids.contains(&item_id)
				{
					let resolved =
						resolve_group_item_fields(&tx, input.occurred_on.trim(), &currency, item)?;
					let category = item.category.trim();
					let category = if category.is_empty() { "Other" } else { category };
					tx.execute(
						"UPDATE transactions
						 SET type = ?1, amount = ?2, budget_id = ?3, category = ?4, merchant = ?5,
						     note = ?6, payment_method = ?7, occurred_on = ?8, updated_at = ?9,
						     quantity_scaled = ?10, unit = ?11, billing_period_start = ?12, billing_period_end = ?13
						 WHERE id = ?14 AND purchase_group_id = ?15 AND deleted_at IS NULL",
						params![
							item.tx_type,
							item.amount,
							resolved.budget_id,
							category,
							item.merchant.trim(),
							item.note.trim(),
							pm,
							input.occurred_on.trim(),
							now,
							resolved.quantity_scaled,
							resolved.unit,
							resolved.period_start.as_deref(),
							resolved.period_end.as_deref(),
							item_id,
							id,
						],
					)
					.map_err(|e| e.to_string())?;
				} else {
					insert_group_item(
						&tx,
						id,
						input.occurred_on.trim(),
						pm,
						&currency,
						item,
						now,
					)?;
				}
			}
		} else {
			// Keep child item shared context in sync so Spending Review date and payment filters match.
			tx.execute(
				"UPDATE transactions
				 SET occurred_on = ?1, payment_method = ?2, updated_at = ?3
				 WHERE purchase_group_id = ?4 AND deleted_at IS NULL",
				params![input.occurred_on.trim(), pm, now, id],
			)
			.map_err(|e| e.to_string())?;
		}

		let group = load_group(&tx, id)?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(group)
	})
	.map_err(|e| {
		if let Some(msg) = e.strip_prefix("VALIDATION:") {
			AppError::bad_request(msg)
		} else {
			AppError::internal(e)
		}
	})?
	.ok_or_else(|| AppError::not_found("Purchase group not found."))
}

pub fn add_group_item(
	db: &Db,
	group_id: i64,
	item: &GroupItemInput,
) -> Result<PurchaseGroup, AppError> {
	validate_group_item(item)?;
	let now = now_ms();

	db.with_conn(|conn| {
		let tx = conn
			.transaction_with_behavior(TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;
		let meta: Option<(String, Option<String>, String)> = tx
			.query_row(
				"SELECT occurred_on, payment_method, currency
				 FROM purchase_groups
				 WHERE id = ?1 AND deleted_at IS NULL",
				params![group_id],
				|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
			)
			.optional()
			.map_err(|e| e.to_string())?;
		let Some((occurred_on, payment_method, currency)) = meta else {
			return Err("NOT_FOUND".to_string());
		};

		insert_group_item(
			&tx,
			group_id,
			&occurred_on,
			payment_method.as_deref(),
			&currency,
			item,
			now,
		)?;
		tx.execute(
			"UPDATE purchase_groups SET updated_at = ?1 WHERE id = ?2",
			params![now, group_id],
		)
		.map_err(|e| e.to_string())?;
		let group = load_group(&tx, group_id)?;
		tx.commit().map_err(|e| e.to_string())?;
		Ok(group)
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Purchase group not found.")
		} else if let Some(msg) = e.strip_prefix("VALIDATION:") {
			AppError::bad_request(msg)
		} else {
			AppError::internal(e)
		}
	})?
	.ok_or_else(|| AppError::not_found("Purchase group not found."))
}

pub fn delete_group(db: &Db, id: i64, delete_items: bool) -> Result<(), AppError> {
	let now = now_ms();
	let updated = db
		.with_conn(|conn| {
			let tx = conn
				.transaction_with_behavior(TransactionBehavior::Immediate)
				.map_err(|e| e.to_string())?;
			let n = tx
				.execute(
					"UPDATE purchase_groups SET deleted_at = ?1, updated_at = ?1
					 WHERE id = ?2 AND deleted_at IS NULL",
					params![now, id],
				)
				.map_err(|e| e.to_string())?;
			if n == 0 {
				return Ok(0);
			}
			if delete_items {
				tx.execute(
					"UPDATE transactions SET deleted_at = ?1, updated_at = ?1
					 WHERE purchase_group_id = ?2 AND deleted_at IS NULL",
					params![now, id],
				)
				.map_err(|e| e.to_string())?;
			} else {
				tx.execute(
					"UPDATE transactions SET purchase_group_id = NULL, updated_at = ?1
					 WHERE purchase_group_id = ?2 AND deleted_at IS NULL",
					params![now, id],
				)
				.map_err(|e| e.to_string())?;
			}
			tx.execute(
				"DELETE FROM purchase_group_receipts WHERE group_id = ?1",
				params![id],
			)
			.map_err(|e| e.to_string())?;
			tx.commit().map_err(|e| e.to_string())?;
			Ok(n)
		})
		.map_err(AppError::internal)?;
	if updated == 0 {
		return Err(AppError::not_found("Purchase group not found."));
	}
	Ok(())
}

// --- Private receipts (no OCR, strict allowlist, stored inside user DB) ---

fn sanitize_filename(raw: &str) -> String {
	let base = raw
		.rsplit(['/', '\\'])
		.next()
		.unwrap_or("receipt")
		.trim();
	let cleaned: String = base
		.chars()
		.filter(|c| !c.is_control() && *c != '"' && *c != ';' && *c != '\r' && *c != '\n')
		.take(120)
		.collect();
	if cleaned.is_empty() {
		"receipt".to_string()
	} else {
		cleaned
	}
}

fn decode_base64_strict(input: &str) -> Result<Vec<u8>, String> {
	let clean: Vec<u8> = input
		.bytes()
		.filter(|b| !b.is_ascii_whitespace())
		.collect();
	if clean.is_empty() {
		return Err("Receipt data is empty.".into());
	}
	if !clean.len().is_multiple_of(4) {
		return Err("Invalid base64 receipt data.".into());
	}
	let decode_val = |b: u8| -> Result<u8, String> {
		match b {
			b'A'..=b'Z' => Ok(b - b'A'),
			b'a'..=b'z' => Ok(b - b'a' + 26),
			b'0'..=b'9' => Ok(b - b'0' + 52),
			b'+' => Ok(62),
			b'/' => Ok(63),
			_ => Err("Invalid base64 character in receipt data.".into()),
		}
	};
	let mut out = Vec::with_capacity(clean.len() / 4 * 3);
	for chunk in clean.chunks_exact(4) {
		let a = decode_val(chunk[0])?;
		let b = decode_val(chunk[1])?;
		out.push((a << 2) | (b >> 4));
		if chunk[2] != b'=' {
			let c = decode_val(chunk[2])?;
			out.push((b << 4) | (c >> 2));
			if chunk[3] != b'=' {
				let d = decode_val(chunk[3])?;
				out.push((c << 6) | d);
			}
		} else if chunk[3] != b'=' {
			return Err("Invalid base64 padding in receipt data.".into());
		}
	}
	Ok(out)
}

pub fn upload_receipt(
	db: &Db,
	group_id: i64,
	input: &UploadReceiptInput,
) -> Result<PurchaseGroupReceiptMeta, AppError> {
	let mime = input.mime_type.trim().to_ascii_lowercase();
	if !ALLOWED_RECEIPT_MIMES.contains(&mime.as_str()) {
		return Err(AppError::bad_request(
			"Receipts must be JPEG, PNG, WebP, or PDF.",
		));
	}
	let b64 = input
		.data_base64
		.split_once(',')
		.map(|(_, rest)| rest)
		.unwrap_or(&input.data_base64);
	let data = decode_base64_strict(b64).map_err(AppError::bad_request)?;
	if data.len() > MAX_RECEIPT_BYTES {
		return Err(AppError::bad_request("Receipt must be 5 MB or smaller."));
	}
	let filename = sanitize_filename(&input.filename);
	let size_bytes = data.len();
	let now = now_ms();

	db.with_conn(|conn| {
		let exists: Option<i64> = conn
			.query_row(
				"SELECT id FROM purchase_groups WHERE id = ?1 AND deleted_at IS NULL",
				params![group_id],
				|r| r.get(0),
			)
			.optional()
			.map_err(|e| e.to_string())?;
		if exists.is_none() {
			return Err("NOT_FOUND".to_string());
		}
		conn.execute(
			"INSERT INTO purchase_group_receipts (group_id, filename, mime_type, size_bytes, data, created_at)
			 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
			 ON CONFLICT(group_id) DO UPDATE SET
			     filename = excluded.filename,
			     mime_type = excluded.mime_type,
			     size_bytes = excluded.size_bytes,
			     data = excluded.data,
			     created_at = excluded.created_at",
			params![group_id, filename, mime, size_bytes as i64, data, now],
		)
		.map_err(|e| e.to_string())?;
		Ok(PurchaseGroupReceiptMeta {
			filename,
			mime_type: mime,
			size_bytes,
			created_at: now,
		})
	})
	.map_err(|e| {
		if e == "NOT_FOUND" {
			AppError::not_found("Purchase group not found.")
		} else {
			AppError::internal(e)
		}
	})
}

pub fn get_receipt(db: &Db, group_id: i64) -> Result<(String, String, Vec<u8>), AppError> {
	db.with_conn(|conn| {
		conn.query_row(
			"SELECT r.filename, r.mime_type, r.data
			 FROM purchase_group_receipts r
			 JOIN purchase_groups pg ON pg.id = r.group_id
			 WHERE r.group_id = ?1 AND pg.deleted_at IS NULL",
			params![group_id],
			|r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)),
		)
		.optional()
		.map_err(|e| e.to_string())
	})
	.map_err(AppError::internal)?
	.ok_or_else(|| AppError::not_found("Receipt not found."))
}

pub fn delete_receipt(db: &Db, group_id: i64) -> Result<(), AppError> {
	db.with_conn(|conn| {
		conn.execute(
			"DELETE FROM purchase_group_receipts WHERE group_id = ?1",
			params![group_id],
		)
		.map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(AppError::internal)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::services::{
		budgets::{self, BudgetInput},
		spending::{self as review_service, SpendingReviewQuery},
		transactions::{self, TransactionInput},
	};

	fn sample_db() -> Db {
		Db::in_memory().unwrap()
	}

	#[test]
	fn category_rename_collision_and_merge_preserve_history() {
		let db = sample_db();
		let bid = budgets::create_budget(
			&db,
			&BudgetInput {
				name: "Jan".into(),
				amount: 500_000,
				start_date: "2027-01-01".into(),
				end_date: "2027-01-31".into(),
				payday_id: None,
				currency: Some("PHP".into()),
			},
		)
		.unwrap();

		let t1 = transactions::create_transaction(
			&db,
			&TransactionInput {
				tx_type: "EXPENSE".into(),
				amount: 42_000,
				currency: Some("PHP".into()),
				destination_id: None,
				to_destination_id: None,
				budget_id: Some(Some(bid)),
				route_item_id: None,
				auto_budget: None,
				category: "Cat food Iriga".into(),
				merchant: "Pet Shop".into(),
				note: "bag".into(),
				payment_method: Some(Some("Maya Black".into())),
				quantity: Some(Some("2".into())),
				unit: Some(Some("kg".into())),
				billing_period_start: None,
				billing_period_end: None,
				source: None,
				client_tx_id: None,
				expected_revision: None,
				occurred_on: "2027-01-02".into(),
			},
		)
		.unwrap();

		transactions::create_transaction(
			&db,
			&TransactionInput {
				tx_type: "EXPENSE".into(),
				amount: 35_000,
				currency: Some("PHP".into()),
				destination_id: None,
				to_destination_id: None,
				budget_id: Some(None),
				route_item_id: None,
				auto_budget: Some(false),
				category: "Cat litter".into(),
				merchant: "Pet Shop".into(),
				note: "".into(),
				payment_method: Some(Some("BDO credit card".into())),
				quantity: None,
				unit: None,
				billing_period_start: None,
				billing_period_end: None,
				source: None,
				client_tx_id: None,
				expected_revision: None,
				occurred_on: "2027-01-03".into(),
			},
		)
		.unwrap();

		// Used-before categories must NOT include unused defaults like "Fuel".
		let cats = list_categories(&db, None).unwrap();
		assert_eq!(cats.len(), 2);
		assert!(!cats.iter().any(|c| c.name.eq_ignore_ascii_case("Fuel")));

		// Rename collision must return 409 Conflict.
		let err = rename_category(
			&db,
			&RenameCategoryInput {
				from_category: "Cat food Iriga".into(),
				to_category: "Cat litter".into(),
			},
		)
		.unwrap_err();
		assert_eq!(err.status, StatusCode::CONFLICT);

		// Safe rename preserves amount, date, unit, budget_id, payment_method.
		let renamed = rename_category(
			&db,
			&RenameCategoryInput {
				from_category: "Cat food Iriga".into(),
				to_category: "Cat food".into(),
			},
		)
		.unwrap();
		assert_eq!(renamed.updated_count, 1);

		let after = transactions::list_transactions(&db).unwrap();
		let t1_after = after.iter().find(|t| t.id == t1.id).unwrap();
		assert_eq!(t1_after.category, "Cat food");
		assert_eq!(t1_after.amount, 42_000);
		assert_eq!(t1_after.occurred_on, "2027-01-02");
		assert_eq!(t1_after.quantity.as_deref(), Some("2"));
		assert_eq!(t1_after.unit.as_deref(), Some("kg"));
		assert_eq!(t1_after.budget_id, Some(bid));
		assert_eq!(t1_after.payment_method.as_deref(), Some("Maya Black"));

		// Explicit merge combines both categories without changing total.
		let merged = merge_categories(
			&db,
			&MergeCategoryInput {
				source_category: "Cat litter".into(),
				target_category: "Cat food".into(),
			},
		)
		.unwrap();
		assert_eq!(merged.moved_count, 1);

		let review = review_service::get_spending_review(&db, &SpendingReviewQuery::default()).unwrap();
		assert_eq!(review.net_recorded, 77_000);
		assert_eq!(review.categories.len(), 1);
		assert_eq!(review.categories[0].category, "Cat food");
	}

	#[test]
	fn grouped_purchase_mixed_budget_never_double_counts_checkout_total() {
		let db = sample_db();
		let bid = budgets::create_budget(
			&db,
			&BudgetInput {
				name: "Jan".into(),
				amount: 500_000,
				start_date: "2027-01-01".into(),
				end_date: "2027-01-31".into(),
				payday_id: None,
				currency: Some("PHP".into()),
			},
		)
		.unwrap();

		let group = create_group(
			&db,
			&CreatePurchaseGroupInput {
				title: "Grocery purchase".into(),
				occurred_on: "2027-01-02".into(),
				payment_method: Some("Maya Black".into()),
				note: "Weekly run".into(),
				// Deliberately higher than sum of tracked items (770.00): must NEVER be counted!
				checkout_total: Some(150_000),
				currency: Some("PHP".into()),
				items: vec![
					GroupItemInput {
						id: None,
						tx_type: "EXPENSE".into(),
						amount: 42_000,
						category: "Cat food".into(),
						merchant: "Cat food".into(),
						note: "".into(),
						budget_id: Some(bid),
						auto_budget: None,
						quantity: Some("1".into()),
						unit: Some("kg".into()),
						billing_period_start: None,
						billing_period_end: None,
					},
					GroupItemInput {
						id: None,
						tx_type: "EXPENSE".into(),
						amount: 35_000,
						category: "Cat litter".into(),
						merchant: "Cat litter".into(),
						note: "".into(),
						budget_id: None,
						auto_budget: Some(false),
						quantity: None,
						unit: None,
						billing_period_start: None,
						billing_period_end: None,
					},
				],
			},
		)
		.unwrap();

		assert_eq!(group.item_count, 2);
		assert_eq!(group.net_recorded, 77_000);
		assert_eq!(group.budget_included_net, 42_000);
		assert_eq!(group.excluded_net, 35_000);
		assert_eq!(group.checkout_total, Some(150_000));

		// Spending review counts tracked items ONCE (770.00), never checkout_total (1500.00).
		let review = review_service::get_spending_review(&db, &SpendingReviewQuery::default()).unwrap();
		assert_eq!(review.net_recorded, 77_000);
		assert_eq!(review.budget_included_net, 42_000);
		assert_eq!(review.excluded_net, 35_000);
		assert!(review.entries.iter().all(|e| e.purchase_group_id == Some(group.id)));

		// Add a discount/refund inside the same group.
		let updated = add_group_item(
			&db,
			group.id,
			&GroupItemInput {
				id: None,
				tx_type: "REFUND".into(),
				amount: 5_000,
				category: "Cat food".into(),
				merchant: "Store discount".into(),
				note: "".into(),
				budget_id: Some(bid),
				auto_budget: None,
				quantity: None,
				unit: None,
				billing_period_start: None,
				billing_period_end: None,
			},
		)
		.unwrap();
		assert_eq!(updated.item_count, 3);
		assert_eq!(updated.net_recorded, 72_000);
		assert_eq!(updated.budget_included_net, 37_000);

		// Receipt upload/download/delete.
		let meta = upload_receipt(
			&db,
			group.id,
			&UploadReceiptInput {
				filename: "../evil/receipt.png".into(),
				mime_type: "image/png".into(),
				data_base64: "iVBORw0KGgo=".into(),
			},
		)
		.unwrap();
		assert_eq!(meta.filename, "receipt.png");
		let (fname, mime, bytes) = get_receipt(&db, group.id).unwrap();
		assert_eq!(fname, "receipt.png");
		assert_eq!(mime, "image/png");
		assert!(!bytes.is_empty());
		delete_receipt(&db, group.id).unwrap();
		assert!(get_receipt(&db, group.id).is_err());

		// Updating group metadata propagates occurred_on & payment_method to children.
		let moved = update_group(
			&db,
			group.id,
			&UpdatePurchaseGroupInput {
				title: "Updated grocery run".into(),
				occurred_on: "2027-01-05".into(),
				payment_method: Some("BDO credit card".into()),
				note: "edited".into(),
				checkout_total: None,
				items: None,
			},
		)
		.unwrap();
		assert!(moved.items.iter().all(|i| i.occurred_on == "2027-01-05"));
		assert!(moved.items.iter().all(|i| i.payment_method.as_deref() == Some("BDO credit card")));

		// Atomic item edit + add + remove in update_group: keep first item (edited to 400.00),
		// remove the second item and refund, and add a new item (320.00) so net stays 720.00.
		let first_id = moved.items[0].id;
		let replaced = update_group(
			&db,
			group.id,
			&UpdatePurchaseGroupInput {
				title: "Updated grocery run".into(),
				occurred_on: "2027-01-05".into(),
				payment_method: Some("BDO credit card".into()),
				note: "edited items".into(),
				checkout_total: Some(150_000),
				items: Some(vec![
					GroupItemInput {
						id: Some(first_id),
						tx_type: "EXPENSE".into(),
						amount: 40_000,
						category: "Cat food".into(),
						merchant: "Cat food".into(),
						note: "".into(),
						budget_id: Some(bid),
						auto_budget: None,
						quantity: Some("1.5".into()),
						unit: Some("kg".into()),
						billing_period_start: None,
						billing_period_end: None,
					},
					GroupItemInput {
						id: None,
						tx_type: "EXPENSE".into(),
						amount: 32_000,
						category: "Cat treats".into(),
						merchant: "Cat treats".into(),
						note: "".into(),
						budget_id: None,
						auto_budget: Some(false),
						quantity: None,
						unit: None,
						billing_period_start: None,
						billing_period_end: None,
					},
				]),
			},
		)
		.unwrap();
		assert_eq!(replaced.item_count, 2);
		assert_eq!(replaced.items[0].id, first_id);
		assert_eq!(replaced.net_recorded, 72_000);
		assert_eq!(replaced.budget_included_net, 40_000);

		// Retiring a payment method hides it from suggestions but keeps historical records.
		retire_payment_method(&db, "BDO credit card").unwrap();
		let active_pms = list_payment_methods(&db, false).unwrap();
		assert!(active_pms.is_empty());
		let all_pms = list_payment_methods(&db, true).unwrap();
		assert_eq!(all_pms.len(), 1);
		assert!(all_pms[0].retired);

		let filtered = review_service::get_spending_review(
			&db,
			&SpendingReviewQuery {
				payment_method: Some("BDO credit card".into()),
				..Default::default()
			},
		)
		.unwrap();
		assert_eq!(filtered.net_recorded, 72_000);
	}
}
