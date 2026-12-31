//! Pure, authoritative budget calculations and participation rules.
//!
//! No SQLite, HTTP, or UI dependencies.

use crate::domain::currency::{currencies_match, normalize_currency};
use serde::Serialize;
use std::collections::BTreeMap;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BudgetCurrencyStatus {
	Confirmed,
	LegacyUnknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyTotal {
	pub currency: String,
	pub total_expenses: i64,
	pub total_refunds: i64,
	pub net_spent: i64,
}

#[derive(Debug, Clone)]
pub struct BudgetTxInput {
	pub tx_type: String,
	pub amount: i64,
	pub currency: String,
	pub category: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetTotals {
	pub currency_status: BudgetCurrencyStatus,
	/// Authoritative net spent in the confirmed budget currency.
	/// `None` when the budget currency is unknown (`LEGACY_UNKNOWN`).
	pub net_spent: Option<i64>,
	pub total_expenses: Option<i64>,
	pub total_refunds: Option<i64>,
	pub remaining: Option<i64>,
	pub percent_used: Option<i64>,
	pub is_overspent: Option<bool>,
	/// Number of active attached transactions excluded because their currency
	/// does not match the confirmed budget currency.
	pub mismatched_currency_count: usize,
	/// Per-currency breakdown of active attached transactions.
	/// Useful for legacy unconfirmed budgets and mismatch inspection without
	/// ever summing incompatible currencies together.
	pub recorded_by_currency: Vec<CurrencyTotal>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CategorySpend {
	pub category: String,
	pub amount: i64,
}

#[derive(Debug, Clone)]
pub struct PaydayVarianceBillInput {
	pub route_item_id: i64,
	pub name: String,
	pub planned_amount: i64,
	pub actual_amount: i64,
	pub actual_currency: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BillVariance {
	pub route_item_id: i64,
	pub name: String,
	pub planned_amount: i64,
	pub actual_amount: i64,
	pub actual_currency: String,
	pub is_currency_mismatch: bool,
	/// `Some(actual - planned)` only when `budget_currency` is confirmed and matches `actual_currency`.
	pub variance: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaydayVariance {
	pub payday_id: i64,
	pub payday_title: String,
	pub payday_currency: Option<String>,
	pub planned_total: Option<i64>,
	pub actual_total: Option<i64>,
	pub variance: Option<i64>,
	pub mismatched_currency_count: usize,
	pub bills: Vec<BillVariance>,
}

/// Computes planned vs actual Payday bill variance safely across currencies.
///
/// - When `budget_currency` or `payday_currency` is `None`: returns `None` for
///   all totals and per-bill variances because the currency cannot be verified.
/// - When `payday_currency` does not match `budget_currency`, or a linked expense
///   has a different currency than `budget_currency`: marks
///   `is_currency_mismatch = true`, omits `variance`, and sets aggregate totals
///   to `None` so incompatible currencies are never compared or summed.
pub fn compute_payday_variance(
	budget_currency: Option<&str>,
	payday_currency: Option<&str>,
	payday_id: i64,
	payday_title: String,
	inputs: &[PaydayVarianceBillInput],
) -> PaydayVariance {
	let confirmed_budget = budget_currency
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(normalize_currency);
	let confirmed_payday = payday_currency
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(normalize_currency);
	let plan_matches_budget = match (&confirmed_budget, &confirmed_payday) {
		(Some(bc), Some(pc)) => Some(currencies_match(pc, bc)),
		_ => None,
	};
	let mut mismatched_currency_count = 0usize;
	let mut bills = Vec::with_capacity(inputs.len());
	let mut planned_sum = 0i64;
	let mut actual_sum = 0i64;

	for b in inputs {
		let actual_currency = normalize_currency(&b.actual_currency);
		let (is_mismatch, variance) = match (&confirmed_budget, plan_matches_budget) {
			(Some(_), Some(false)) => {
				mismatched_currency_count += 1;
				(true, None)
			}
			(Some(bc), Some(true)) if currencies_match(&actual_currency, bc) => {
				planned_sum += b.planned_amount;
				actual_sum += b.actual_amount;
				(false, Some(b.actual_amount - b.planned_amount))
			}
			(Some(bc), _) if !currencies_match(&actual_currency, bc) => {
				mismatched_currency_count += 1;
				(true, None)
			}
			_ => (false, None),
		};
		bills.push(BillVariance {
			route_item_id: b.route_item_id,
			name: b.name.clone(),
			planned_amount: b.planned_amount,
			actual_amount: b.actual_amount,
			actual_currency,
			is_currency_mismatch: is_mismatch,
			variance,
		});
	}

	let totals_valid =
		confirmed_budget.is_some() && plan_matches_budget == Some(true) && mismatched_currency_count == 0;
	PaydayVariance {
		payday_id,
		payday_title,
		payday_currency: confirmed_payday,
		planned_total: totals_valid.then_some(planned_sum),
		actual_total: totals_valid.then_some(actual_sum),
		variance: totals_valid.then_some(actual_sum - planned_sum),
		mismatched_currency_count,
		bills,
	}
}

/// Computes authoritative budget totals for a single budget.
///
/// - When `budget_currency` is `Some(code)`: only transactions matching `code`
///   contribute to `total_expenses`, `total_refunds`, `net_spent`, `remaining`,
///   `percent_used`, and `is_overspent`. Mismatched legacy rows are preserved
///   in `recorded_by_currency` and counted in `mismatched_currency_count`.
/// - When `budget_currency` is `None`: the budget's historical currency is
///   unknown, so all derived single-currency fields return `None` while
///   `recorded_by_currency` reports each currency separately.
pub fn compute_budget_totals(
	budget_amount: i64,
	budget_currency: Option<&str>,
	txs: &[BudgetTxInput],
) -> BudgetTotals {
	let mut by_currency: BTreeMap<String, (i64, i64)> = BTreeMap::new();
	for tx in txs {
		let cur = normalize_currency(&tx.currency);
		let entry = by_currency.entry(cur).or_insert((0, 0));
		match tx.tx_type.as_str() {
			"EXPENSE" => entry.0 += tx.amount,
			"REFUND" => entry.1 += tx.amount,
			_ => {}
		}
	}

	let recorded_by_currency: Vec<CurrencyTotal> = by_currency
		.into_iter()
		.map(|(currency, (total_expenses, total_refunds))| CurrencyTotal {
			currency,
			total_expenses,
			total_refunds,
			net_spent: total_expenses - total_refunds,
		})
		.collect();

	let Some(confirmed) = budget_currency.map(str::trim).filter(|s| !s.is_empty()) else {
		return BudgetTotals {
			currency_status: BudgetCurrencyStatus::LegacyUnknown,
			net_spent: None,
			total_expenses: None,
			total_refunds: None,
			remaining: None,
			percent_used: None,
			is_overspent: None,
			mismatched_currency_count: 0,
			recorded_by_currency,
		};
	};

	let mut total_expenses = 0i64;
	let mut total_refunds = 0i64;
	let mut mismatched_currency_count = 0usize;
	for tx in txs {
		if !matches!(tx.tx_type.as_str(), "EXPENSE" | "REFUND") {
			continue;
		}
		if !currencies_match(&tx.currency, confirmed) {
			mismatched_currency_count += 1;
			continue;
		}
		if tx.tx_type == "EXPENSE" {
			total_expenses += tx.amount;
		} else {
			total_refunds += tx.amount;
		}
	}

	let net_spent = total_expenses - total_refunds;
	let remaining = budget_amount - net_spent;
	let percent_used = if budget_amount > 0 {
		(net_spent.max(0) * 100) / budget_amount
	} else {
		0
	};

	BudgetTotals {
		currency_status: BudgetCurrencyStatus::Confirmed,
		net_spent: Some(net_spent),
		total_expenses: Some(total_expenses),
		total_refunds: Some(total_refunds),
		remaining: Some(remaining),
		percent_used: Some(percent_used),
		is_overspent: Some(net_spent > budget_amount),
		mismatched_currency_count,
		recorded_by_currency,
	}
}

/// Top positive spending categories for a confirmed-currency budget.
/// Returns an empty list for unconfirmed legacy budgets so incompatible
/// currencies are never combined.
pub fn compute_top_categories(
	budget_currency: Option<&str>,
	txs: &[BudgetTxInput],
	limit: usize,
) -> Vec<CategorySpend> {
	let Some(confirmed) = budget_currency.map(str::trim).filter(|s| !s.is_empty()) else {
		return Vec::new();
	};
	let mut map: BTreeMap<String, i64> = BTreeMap::new();
	for tx in txs {
		if !currencies_match(&tx.currency, confirmed) {
			continue;
		}
		let delta = match tx.tx_type.as_str() {
			"EXPENSE" => tx.amount,
			"REFUND" => -tx.amount,
			_ => continue,
		};
		let cat = {
			let trimmed = tx.category.trim();
			if trimmed.is_empty() { "Other" } else { trimmed }
		};
		*map.entry(cat.to_string()).or_insert(0) += delta;
	}
	let mut out: Vec<CategorySpend> = map
		.into_iter()
		.filter(|(_, net)| *net > 0)
		.map(|(category, amount)| CategorySpend { category, amount })
		.collect();
	out.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.category.cmp(&b.category)));
	out.truncate(limit);
	out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetParticipation {
	/// Attach to a specific budget ID (after currency & confirmation checks).
	Specific(i64),
	/// Explicitly exclude from any budget (`budget_id = NULL`).
	Excluded,
	/// Auto-match an active confirmed-currency budget covering `occurred_on`.
	AutoMatch,
	/// Preserve existing `budget_id` on update.
	Preserve,
}

/// Resolves the authoritative three-state budget participation rule for create and update.
///
/// Precedence table:
/// - Non-EXPENSE/REFUND types: always `Excluded`.
/// - `route_item_id` present on create: `Excluded` (preserves Phase 1 bill-payment rule).
/// - `budgetId: Some(None)` + `autoBudget: Some(true)` -> `Err` (contradictory).
/// - `budgetId: Some(Some(id))` + `autoBudget: Some(true)` -> `Err` (contradictory).
/// - `budgetId: Some(Some(id))` + `autoBudget: None | Some(false)` -> `Specific(id)`
///   (preserves backward compatibility with Web's `serializeBudgetChoice`).
/// - `budgetId: Some(None)` + `autoBudget: None | Some(false)` -> `Excluded`.
/// - `budgetId: None` + `autoBudget: Some(false)` -> `Excluded`.
/// - `budgetId: None` + `autoBudget: Some(true)` -> `AutoMatch` for `EXPENSE`, `Excluded` for `REFUND`.
/// - `budgetId: None` + `autoBudget: None`:
///   - on create: `AutoMatch` for `EXPENSE`, `Excluded` for `REFUND`.
///   - on update: `Preserve`.
pub fn resolve_budget_participation(
	tx_type: &str,
	has_route_item_on_create: bool,
	budget_id: Option<Option<i64>>,
	auto_budget: Option<bool>,
	is_edit: bool,
) -> Result<BudgetParticipation, String> {
	if !matches!(tx_type, "EXPENSE" | "REFUND") {
		return Ok(BudgetParticipation::Excluded);
	}
	if !is_edit && has_route_item_on_create {
		return Ok(BudgetParticipation::Excluded);
	}
	match (budget_id, auto_budget) {
		(Some(None), Some(true)) => Err(
			"Conflicting budget options: cannot both exclude (budgetId: null) and enable autoBudget."
				.into(),
		),
		(Some(Some(_)), Some(true)) => Err(
			"Conflicting budget options: specify either budgetId or autoBudget: true, not both."
				.into(),
		),
		(Some(Some(id)), None | Some(false)) => Ok(BudgetParticipation::Specific(id)),
		(Some(None), None | Some(false)) => Ok(BudgetParticipation::Excluded),
		(None, Some(false)) => Ok(BudgetParticipation::Excluded),
		(None, Some(true)) => {
			if tx_type == "EXPENSE" {
				Ok(BudgetParticipation::AutoMatch)
			} else {
				Ok(BudgetParticipation::Excluded)
			}
		}
		(None, None) => {
			if is_edit {
				Ok(BudgetParticipation::Preserve)
			} else if tx_type == "EXPENSE" {
				Ok(BudgetParticipation::AutoMatch)
			} else {
				Ok(BudgetParticipation::Excluded)
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn tx(tx_type: &str, amount: i64, currency: &str, category: &str) -> BudgetTxInput {
		BudgetTxInput {
			tx_type: tx_type.into(),
			amount,
			currency: currency.into(),
			category: category.into(),
		}
	}

	#[test]
	fn confirmed_budget_excludes_mismatched_currency_from_totals() {
		let txs = vec![
			tx("EXPENSE", 50000, "PHP", "Food"),
			tx("REFUND", 10000, "PHP", "Food"),
			tx("EXPENSE", 1999, "USD", "Bills"),
		];
		let totals = compute_budget_totals(100000, Some("PHP"), &txs);
		assert_eq!(totals.currency_status, BudgetCurrencyStatus::Confirmed);
		assert_eq!(totals.total_expenses, Some(50000));
		assert_eq!(totals.total_refunds, Some(10000));
		assert_eq!(totals.net_spent, Some(40000));
		assert_eq!(totals.remaining, Some(60000));
		assert_eq!(totals.percent_used, Some(40));
		assert_eq!(totals.is_overspent, Some(false));
		assert_eq!(totals.mismatched_currency_count, 1);
		assert_eq!(totals.recorded_by_currency.len(), 2);
	}

	#[test]
	fn legacy_unknown_budget_never_calculates_derived_single_currency_values() {
		let txs = vec![tx("EXPENSE", 25000, "PHP", "Food")];
		let totals = compute_budget_totals(100000, None, &txs);
		assert_eq!(totals.currency_status, BudgetCurrencyStatus::LegacyUnknown);
		assert_eq!(totals.net_spent, None);
		assert_eq!(totals.total_expenses, None);
		assert_eq!(totals.total_refunds, None);
		assert_eq!(totals.remaining, None);
		assert_eq!(totals.percent_used, None);
		assert_eq!(totals.is_overspent, None);
		assert_eq!(totals.recorded_by_currency.len(), 1);
		assert_eq!(totals.recorded_by_currency[0].currency, "PHP");
		assert_eq!(totals.recorded_by_currency[0].net_spent, 25000);
		assert!(compute_top_categories(None, &txs, 5).is_empty());
	}

	#[test]
	fn top_categories_filters_currency_and_orders_desc() {
		let txs = vec![
			tx("EXPENSE", 2000, "PHP", "Food"),
			tx("EXPENSE", 9000, "USD", "Bills"),
			tx("EXPENSE", 5000, "PHP", "Transport"),
			tx("REFUND", 2500, "PHP", "Food"),
		];
		let cats = compute_top_categories(Some("PHP"), &txs, 5);
		assert_eq!(cats.len(), 1);
		assert_eq!(cats[0].category, "Transport");
		assert_eq!(cats[0].amount, 5000);
	}

	#[test]
	fn payday_variance_isolates_mismatched_and_unknown_currencies() {
		let bills = vec![
			PaydayVarianceBillInput {
				route_item_id: 1,
				name: "Electric".into(),
				planned_amount: 300_000,
				actual_amount: 320_000,
				actual_currency: "PHP".into(),
			},
			PaydayVarianceBillInput {
				route_item_id: 2,
				name: "Cloud".into(),
				planned_amount: 100_000,
				actual_amount: 1_999,
				actual_currency: "USD".into(),
			},
		];
		// Confirmed PHP budget + PHP payday: Electric has +20_000 variance, Cloud is flagged mismatched,
		// and aggregate totals are None rather than mixing PHP and USD.
		let pv = compute_payday_variance(Some("PHP"), Some("PHP"), 10, "Jan 15".into(), &bills);
		assert_eq!(pv.payday_currency.as_deref(), Some("PHP"));
		assert_eq!(pv.mismatched_currency_count, 1);
		assert_eq!(pv.planned_total, None);
		assert_eq!(pv.actual_total, None);
		assert_eq!(pv.variance, None);
		assert_eq!(pv.bills[0].variance, Some(20_000));
		assert!(!pv.bills[0].is_currency_mismatch);
		assert_eq!(pv.bills[1].variance, None);
		assert!(pv.bills[1].is_currency_mismatch);
		assert_eq!(pv.bills[1].actual_currency, "USD");

		// Legacy unconfirmed budget: no variance or aggregate totals computed.
		let legacy = compute_payday_variance(None, Some("PHP"), 10, "Jan 15".into(), &bills[..1]);
		assert_eq!(legacy.planned_total, None);
		assert_eq!(legacy.actual_total, None);
		assert_eq!(legacy.variance, None);
		assert_eq!(legacy.bills[0].variance, None);
		assert!(!legacy.bills[0].is_currency_mismatch);

		// Legacy unconfirmed payday: no variance or aggregate totals computed.
		let legacy_payday = compute_payday_variance(Some("PHP"), None, 10, "Jan 15".into(), &bills[..1]);
		assert_eq!(legacy_payday.payday_currency, None);
		assert_eq!(legacy_payday.planned_total, None);
		assert_eq!(legacy_payday.actual_total, None);
		assert_eq!(legacy_payday.variance, None);
		assert_eq!(legacy_payday.bills[0].variance, None);
		assert!(!legacy_payday.bills[0].is_currency_mismatch);

		// PHP-planned payday linked to USD budget with USD actual expense: never subtracts PHP from USD.
		let cross = compute_payday_variance(Some("USD"), Some("PHP"), 10, "Jan 15".into(), &bills[1..2]);
		assert_eq!(cross.mismatched_currency_count, 1);
		assert_eq!(cross.planned_total, None);
		assert_eq!(cross.actual_total, None);
		assert_eq!(cross.variance, None);
		assert_eq!(cross.bills[0].variance, None);
		assert!(cross.bills[0].is_currency_mismatch);

		// All matching PHP bills produce clean totals.
		let clean = compute_payday_variance(Some("PHP"), Some("PHP"), 10, "Jan 15".into(), &bills[..1]);
		assert_eq!(clean.mismatched_currency_count, 0);
		assert_eq!(clean.planned_total, Some(300_000));
		assert_eq!(clean.actual_total, Some(320_000));
		assert_eq!(clean.variance, Some(20_000));
	}

	#[test]
	fn participation_precedence_covers_all_combinations() {
		use BudgetParticipation::*;
		// Contradictory combinations rejected
		assert!(resolve_budget_participation("EXPENSE", false, Some(None), Some(true), false).is_err());
		assert!(resolve_budget_participation("EXPENSE", false, Some(Some(1)), Some(true), false).is_err());
		// Explicit budgetId wins over autoBudget: false
		assert_eq!(resolve_budget_participation("EXPENSE", false, Some(Some(7)), Some(false), false).unwrap(), Specific(7));
		assert_eq!(resolve_budget_participation("EXPENSE", false, Some(Some(7)), None, true).unwrap(), Specific(7));
		// Explicit opt-out via autoBudget: false or budgetId: null
		assert_eq!(resolve_budget_participation("EXPENSE", false, None, Some(false), false).unwrap(), Excluded);
		assert_eq!(resolve_budget_participation("EXPENSE", false, None, Some(false), true).unwrap(), Excluded);
		assert_eq!(resolve_budget_participation("EXPENSE", false, Some(None), None, false).unwrap(), Excluded);
		// Auto match
		assert_eq!(resolve_budget_participation("EXPENSE", false, None, Some(true), true).unwrap(), AutoMatch);
		assert_eq!(resolve_budget_participation("EXPENSE", false, None, None, false).unwrap(), AutoMatch);
		// Omitted on edit preserves existing budget
		assert_eq!(resolve_budget_participation("EXPENSE", false, None, None, true).unwrap(), Preserve);
		// Refunds never auto-match
		assert_eq!(resolve_budget_participation("REFUND", false, None, None, false).unwrap(), Excluded);
		assert_eq!(resolve_budget_participation("REFUND", false, None, Some(true), false).unwrap(), Excluded);
		// Linked route item on create stays excluded
		assert_eq!(resolve_budget_participation("EXPENSE", true, None, None, false).unwrap(), Excluded);
		// Transfers and income are always excluded
		assert_eq!(resolve_budget_participation("TRANSFER", false, None, Some(true), false).unwrap(), Excluded);
		assert_eq!(resolve_budget_participation("INCOME", false, None, None, false).unwrap(), Excluded);
	}
}
