//! Pure, deterministic recorded-expense review calculations.
//!
//! No SQLite, HTTP, or UI dependencies. Both Web and Rune consume the typed
//! results computed here via `GET /api/v1/spending/review`.

use crate::domain::currency::{currencies_match, normalize_currency};
use crate::domain::measurements;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use utoipa::ToSchema;

pub const TREND_MIN_MEASURED_PERIODS: usize = 3;
const MAX_CONTIGUOUS_MONTHS: usize = 36;

#[derive(Debug, Clone)]
pub struct ReviewTransactionInput {
	pub id: i64,
	pub tx_type: String,
	pub amount: i64,
	pub currency: String,
	pub destination_id: Option<i64>,
	pub to_destination_id: Option<i64>,
	pub budget_id: Option<i64>,
	pub route_item_id: Option<i64>,
	pub detached_from_route_item_id: Option<i64>,
	pub category: String,
	pub merchant: String,
	pub note: String,
	pub payment_method: Option<String>,
	pub quantity_scaled: Option<i64>,
	pub unit: Option<String>,
	pub billing_period_start: Option<String>,
	pub billing_period_end: Option<String>,
	pub source: String,
	pub occurred_on: String,
	pub revision: i64,
	pub purchase_group_id: Option<i64>,
	pub purchase_group_title: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SpendingReviewQuery {
	pub category: Option<String>,
	pub start_date: Option<String>,
	pub end_date: Option<String>,
	pub payment_method: Option<String>,
	pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewUnitTotal {
	pub unit: String,
	pub expense_quantity: String,
	pub return_quantity: String,
	pub net_quantity: String,
	pub measured_count: usize,
	pub return_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCategorySummary {
	pub category: String,
	pub total_expenses: i64,
	pub total_refunds: i64,
	pub net_recorded: i64,
	pub budget_included_net: i64,
	pub excluded_net: i64,
	pub record_count: usize,
	pub expense_count: usize,
	pub refund_count: usize,
	pub measured_count: usize,
	pub cost_only_count: usize,
	pub unit_totals: Vec<ReviewUnitTotal>,
	/// "USAGE" (kWh/m³), "PURCHASED" (kg/L), "CUSTOM", "MIXED", or "NONE".
	pub measurement_kind: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewEntry {
	pub id: i64,
	#[serde(rename = "type")]
	pub tx_type: String,
	pub amount: i64,
	pub currency: String,
	pub category: String,
	pub merchant: String,
	pub note: String,
	pub payment_method: Option<String>,
	pub quantity: Option<String>,
	pub unit: Option<String>,
	pub billing_period_start: Option<String>,
	pub billing_period_end: Option<String>,
	pub destination_id: Option<i64>,
	pub to_destination_id: Option<i64>,
	pub budget_id: Option<i64>,
	pub route_item_id: Option<i64>,
	pub detached_from_route_item_id: Option<i64>,
	pub source: String,
	pub occurred_on: String,
	pub revision: i64,
	pub is_measured: bool,
	/// One of: "BILLING_PERIOD", "OCCURRED_ON", "MULTI_MONTH_EXCLUDED".
	pub monthly_basis: String,
	pub purchase_group_id: Option<i64>,
	pub purchase_group_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewMonthlyBucket {
	/// Chronological YYYY-MM key.
	pub key: String,
	/// Short display label, e.g. "Oct" or "Oct 26" across years.
	pub label: String,
	pub year: i32,
	pub month: u32,
	pub is_gap: bool,
	pub record_count: usize,
	pub measured_count: usize,
	pub cost_only_count: usize,
	pub total_expenses: Option<i64>,
	pub total_refunds: Option<i64>,
	pub net_recorded: Option<i64>,
	/// Present only when a single compatible unit is queried/present for this bucket.
	pub unit: Option<String>,
	/// None when no measured record exists in this month (gap, never zero).
	pub net_quantity: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SpendingReview {
	pub currency: String,
	pub available_currencies: Vec<String>,
	pub has_mixed_currencies: bool,
	pub selected_category: Option<String>,
	pub available_categories: Vec<String>,
	pub available_payment_methods: Vec<String>,
	pub start_date: Option<String>,
	pub end_date: Option<String>,
	pub payment_method: Option<String>,
	/// Explicit date basis used for monthly grouping.
	pub date_basis: String,
	pub total_expenses: i64,
	pub total_refunds: i64,
	pub net_recorded: i64,
	pub budget_included_expenses: i64,
	pub budget_included_refunds: i64,
	pub budget_included_net: i64,
	pub excluded_net: i64,
	pub record_count: usize,
	pub expense_count: usize,
	pub refund_count: usize,
	pub measured_count: usize,
	pub cost_only_count: usize,
	pub multi_month_excluded_count: usize,
	pub unit_totals: Vec<ReviewUnitTotal>,
	pub categories: Vec<ReviewCategorySummary>,
	pub entries: Vec<ReviewEntry>,
	pub monthly_series: Vec<ReviewMonthlyBucket>,
	pub trend_eligible: bool,
	pub trend_unit: Option<String>,
	pub trend_threshold: usize,
	pub measured_period_count: usize,
	pub series_truncated: bool,
	/// "USAGE" (kWh/m³), "PURCHASED" (kg/L), "CUSTOM", "MIXED", or "NONE".
	pub measurement_kind: String,
}

fn classify_measurement_kind(unit_totals: &[ReviewUnitTotal]) -> &'static str {
	if unit_totals.is_empty() {
		return "NONE";
	}
	let mut has_usage = false;
	let mut has_purchased = false;
	let mut has_custom = false;
	for u in unit_totals {
		match u.unit.as_str() {
			"kWh" | "m³" => has_usage = true,
			"kg" | "L" => has_purchased = true,
			_ => has_custom = true,
		}
	}
	match (has_usage, has_purchased, has_custom) {
		(true, false, false) => "USAGE",
		(false, true, false) => "PURCHASED",
		(false, false, true) => "CUSTOM",
		(false, false, false) => "NONE",
		_ => "MIXED",
	}
}

fn format_signed_quantity_scaled(scaled: i64) -> String {
	if scaled < 0 {
		format!("-{}", measurements::format_quantity_scaled(scaled.saturating_abs()))
	} else {
		measurements::format_quantity_scaled(scaled)
	}
}

fn month_key_to_ym(key: &str) -> Option<(i32, u32)> {
	let (y, m) = key.split_once('-')?;
	if y.len() != 4 || m.len() != 2 {
		return None;
	}
	let year = y.parse::<i32>().ok()?;
	let month = m.parse::<u32>().ok()?;
	if !(1..=12).contains(&month) {
		return None;
	}
	Some((year, month))
}

fn month_label(year: i32, month: u32, multi_year: bool) -> String {
	let short = match month {
		1 => "Jan",
		2 => "Feb",
		3 => "Mar",
		4 => "Apr",
		5 => "May",
		6 => "Jun",
		7 => "Jul",
		8 => "Aug",
		9 => "Sep",
		10 => "Oct",
		11 => "Nov",
		12 => "Dec",
		_ => "?",
	};
	if multi_year {
		format!("{short} {:02}", year.rem_euclid(100))
	} else {
		short.to_string()
	}
}

fn normalized_category(raw: &str) -> String {
	let trimmed = raw.trim();
	if trimmed.is_empty() {
		"Other".to_string()
	} else {
		trimmed.to_string()
	}
}

fn classify_monthly_basis(tx: &ReviewTransactionInput) -> (Option<String>, &'static str) {
	if let (Some(start), Some(end)) = (
		tx.billing_period_start.as_deref(),
		tx.billing_period_end.as_deref(),
	) {
		let s_ym = start.get(0..7);
		let e_ym = end.get(0..7);
		if let (Some(s), Some(e)) = (s_ym, e_ym) {
			if s == e {
				return (Some(s.to_string()), "BILLING_PERIOD");
			}
			// Multi-month billing period: never silently attribute to one month or prorate.
			return (None, "MULTI_MONTH_EXCLUDED");
		}
	}
	(
		tx.occurred_on.get(0..7).map(ToString::to_string),
		"OCCURRED_ON",
	)
}

#[derive(Default)]
struct UnitAccum {
	display_unit: String,
	expense_scaled: i64,
	return_scaled: i64,
	measured_count: usize,
	return_count: usize,
}

impl UnitAccum {
	fn add(&mut self, display_unit: &str, tx_type: &str, qty_scaled: i64) {
		if self.display_unit.is_empty() {
			self.display_unit = display_unit.to_string();
		}
		self.measured_count += 1;
		if tx_type == "REFUND" {
			self.return_scaled += qty_scaled;
			self.return_count += 1;
		} else {
			self.expense_scaled += qty_scaled;
		}
	}

	fn into_output(self) -> ReviewUnitTotal {
		let net = self.expense_scaled - self.return_scaled;
		ReviewUnitTotal {
			unit: self.display_unit,
			expense_quantity: measurements::format_quantity_scaled(self.expense_scaled),
			return_quantity: measurements::format_quantity_scaled(self.return_scaled),
			net_quantity: format_signed_quantity_scaled(net),
			measured_count: self.measured_count,
			return_count: self.return_count,
		}
	}
}

fn build_unit_totals(map: BTreeMap<String, UnitAccum>) -> Vec<ReviewUnitTotal> {
	map.into_values()
		.map(UnitAccum::into_output)
		.collect()
}

pub fn compute_spending_review(
	raw: Vec<ReviewTransactionInput>,
	query: &SpendingReviewQuery,
	default_currency: &str,
) -> SpendingReview {
	// Exclude transfers and income structurally by transaction type.
	let economic: Vec<ReviewTransactionInput> = raw
		.into_iter()
		.filter(|tx| matches!(tx.tx_type.as_str(), "EXPENSE" | "REFUND"))
		.collect();

	let mut currency_set: BTreeSet<String> = BTreeSet::new();
	let mut category_map: BTreeMap<String, String> = BTreeMap::new();
	let mut pm_set: BTreeSet<String> = BTreeSet::new();

	for tx in &economic {
		let cur = normalize_currency(&tx.currency);
		if !cur.is_empty() {
			currency_set.insert(cur);
		}
		let cat = normalized_category(&tx.category);
		category_map.entry(cat.to_ascii_lowercase()).or_insert(cat);
		if let Some(pm) = tx.payment_method.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
			pm_set.insert(pm.to_string());
		}
	}

	let available_currencies: Vec<String> = currency_set.iter().cloned().collect();
	let has_mixed_currencies = available_currencies.len() > 1;
	let selected_currency = match query.currency.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
		Some(c) => normalize_currency(c),
		None => {
			let def = normalize_currency(default_currency);
			if !def.is_empty() && (available_currencies.is_empty() || currency_set.contains(&def)) {
				def
			} else {
				available_currencies
					.first()
					.cloned()
					.unwrap_or_else(|| "PHP".to_string())
			}
		}
	};

	let selected_category = query
		.category
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);
	let start_date = query
		.start_date
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);
	let end_date = query
		.end_date
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);
	let payment_method = query
		.payment_method
		.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(ToString::to_string);

	// Currency + date + payment method scope (used to build category summaries so switching
	// categories keeps the full list of categories in the selected period).
	let mut period_scoped: Vec<ReviewTransactionInput> = economic
		.into_iter()
		.filter(|tx| currencies_match(&tx.currency, &selected_currency))
		.filter(|tx| {
			if let Some(ref s) = start_date
				&& tx.occurred_on < *s
			{
				return false;
			}
			if let Some(ref e) = end_date
				&& tx.occurred_on > *e
			{
				return false;
			}
			if let Some(ref pm) = payment_method {
				let matches_pm = tx
					.payment_method
					.as_deref()
					.is_some_and(|v| v.trim().eq_ignore_ascii_case(pm));
				if !matches_pm {
					return false;
				}
			}
			true
		})
		.collect();

	// Chronological newest-first order.
	period_scoped.sort_by(|a, b| b.occurred_on.cmp(&a.occurred_on).then_with(|| b.id.cmp(&a.id)));

	struct CatAccum {
		label: String,
		total_expenses: i64,
		total_refunds: i64,
		budget_included_net: i64,
		excluded_net: i64,
		record_count: usize,
		expense_count: usize,
		refund_count: usize,
		measured_count: usize,
		cost_only_count: usize,
		units: BTreeMap<String, UnitAccum>,
	}

	let mut cat_map: BTreeMap<String, CatAccum> = BTreeMap::new();
	for tx in &period_scoped {
		let cat = normalized_category(&tx.category);
		let key = cat.to_ascii_lowercase();
		let acc = cat_map.entry(key).or_insert(CatAccum {
			label: cat,
			total_expenses: 0,
			total_refunds: 0,
			budget_included_net: 0,
			excluded_net: 0,
			record_count: 0,
			expense_count: 0,
			refund_count: 0,
			measured_count: 0,
			cost_only_count: 0,
			units: BTreeMap::new(),
		});
		acc.record_count += 1;
		let signed_amt = if tx.tx_type == "REFUND" {
			acc.total_refunds += tx.amount;
			acc.refund_count += 1;
			-tx.amount
		} else {
			acc.total_expenses += tx.amount;
			acc.expense_count += 1;
			tx.amount
		};
		if tx.budget_id.is_some() {
			acc.budget_included_net += signed_amt;
		} else {
			acc.excluded_net += signed_amt;
		}
		if let (Some(q), Some(u)) = (tx.quantity_scaled, tx.unit.as_deref()) {
			let unit_key = measurements::unit_aggregation_key(u);
			acc.measured_count += 1;
			acc.units.entry(unit_key).or_default().add(u, &tx.tx_type, q);
		} else {
			acc.cost_only_count += 1;
		}
	}

	let mut categories: Vec<ReviewCategorySummary> = cat_map
		.into_values()
		.map(|acc| {
			let unit_totals = build_unit_totals(acc.units);
			let measurement_kind = classify_measurement_kind(&unit_totals).to_string();
			ReviewCategorySummary {
				category: acc.label,
				total_expenses: acc.total_expenses,
				total_refunds: acc.total_refunds,
				net_recorded: acc.total_expenses - acc.total_refunds,
				budget_included_net: acc.budget_included_net,
				excluded_net: acc.excluded_net,
				record_count: acc.record_count,
				expense_count: acc.expense_count,
				refund_count: acc.refund_count,
				measured_count: acc.measured_count,
				cost_only_count: acc.cost_only_count,
				unit_totals,
				measurement_kind,
			}
		})
		.collect();
	categories.sort_by(|a, b| {
		b.net_recorded
			.cmp(&a.net_recorded)
			.then_with(|| a.category.cmp(&b.category))
	});

	let filtered: Vec<ReviewTransactionInput> = match selected_category {
		Some(ref cat) => period_scoped
			.into_iter()
			.filter(|tx| normalized_category(&tx.category).eq_ignore_ascii_case(cat))
			.collect(),
		None => period_scoped,
	};

	let mut total_expenses = 0i64;
	let mut total_refunds = 0i64;
	let mut budget_included_expenses = 0i64;
	let mut budget_included_refunds = 0i64;
	let mut expense_count = 0usize;
	let mut refund_count = 0usize;
	let mut measured_count = 0usize;
	let mut cost_only_count = 0usize;
	let mut multi_month_excluded_count = 0usize;
	let mut overall_units: BTreeMap<String, UnitAccum> = BTreeMap::new();

	#[derive(Default)]
	struct MonthAccum {
		record_count: usize,
		measured_count: usize,
		cost_only_count: usize,
		total_expenses: i64,
		total_refunds: i64,
		units: BTreeMap<String, UnitAccum>,
	}
	let mut month_map: BTreeMap<String, MonthAccum> = BTreeMap::new();
	let mut entries = Vec::with_capacity(filtered.len());

	for tx in filtered {
		let cat = normalized_category(&tx.category);
		let is_measured = tx.quantity_scaled.is_some() && tx.unit.is_some();
		let (month_key, basis) = classify_monthly_basis(&tx);
		if basis == "MULTI_MONTH_EXCLUDED" {
			multi_month_excluded_count += 1;
		}
		if tx.tx_type == "REFUND" {
			total_refunds += tx.amount;
			refund_count += 1;
			if tx.budget_id.is_some() {
				budget_included_refunds += tx.amount;
			}
		} else {
			total_expenses += tx.amount;
			expense_count += 1;
			if tx.budget_id.is_some() {
				budget_included_expenses += tx.amount;
			}
		}
		if let (Some(q), Some(u)) = (tx.quantity_scaled, tx.unit.as_deref()) {
			let unit_key = measurements::unit_aggregation_key(u);
			measured_count += 1;
			overall_units
				.entry(unit_key)
				.or_default()
				.add(u, &tx.tx_type, q);
		} else {
			cost_only_count += 1;
		}
		if let Some(mk) = month_key {
			let m = month_map.entry(mk).or_default();
			m.record_count += 1;
			if tx.tx_type == "REFUND" {
				m.total_refunds += tx.amount;
			} else {
				m.total_expenses += tx.amount;
			}
			if let (Some(q), Some(u)) = (tx.quantity_scaled, tx.unit.as_deref()) {
				let unit_key = measurements::unit_aggregation_key(u);
				m.measured_count += 1;
				m.units.entry(unit_key).or_default().add(u, &tx.tx_type, q);
			} else {
				m.cost_only_count += 1;
			}
		}
		entries.push(ReviewEntry {
			id: tx.id,
			tx_type: tx.tx_type,
			amount: tx.amount,
			currency: tx.currency,
			category: cat,
			merchant: tx.merchant,
			note: tx.note,
			payment_method: tx.payment_method,
			quantity: tx.quantity_scaled.map(measurements::format_quantity_scaled),
			unit: tx.unit,
			billing_period_start: tx.billing_period_start,
			billing_period_end: tx.billing_period_end,
			destination_id: tx.destination_id,
			to_destination_id: tx.to_destination_id,
			budget_id: tx.budget_id,
			route_item_id: tx.route_item_id,
			detached_from_route_item_id: tx.detached_from_route_item_id,
			source: tx.source,
			occurred_on: tx.occurred_on,
			revision: tx.revision,
			is_measured,
			monthly_basis: basis.to_string(),
			purchase_group_id: tx.purchase_group_id,
			purchase_group_title: tx.purchase_group_title,
		});
	}

	let unit_totals = build_unit_totals(overall_units);
	let single_unit = if unit_totals.len() == 1 {
		Some(unit_totals[0].unit.clone())
	} else {
		None
	};

	// Build contiguous monthly series with explicit null gaps (never zero-filled).
	let mut monthly_series = Vec::new();
	let mut measured_period_count = 0usize;
	let mut series_truncated = false;
	if let (Some(first_key), Some(last_key)) = (month_map.keys().next().cloned(), month_map.keys().last().cloned())
		&& let (Some((sy, sm)), Some((ey, em))) = (month_key_to_ym(&first_key), month_key_to_ym(&last_key))
	{
		let start_idx = sy * 12 + (sm as i32 - 1);
		let end_idx = ey * 12 + (em as i32 - 1);
		let multi_year = sy != ey;
		let span = (end_idx - start_idx + 1).max(0) as usize;
		let iter_start = if span > MAX_CONTIGUOUS_MONTHS {
			series_truncated = true;
			end_idx - (MAX_CONTIGUOUS_MONTHS as i32 - 1)
		} else {
			start_idx
		};
		for idx in iter_start..=end_idx {
			let y = idx.div_euclid(12);
			let m = (idx.rem_euclid(12) + 1) as u32;
			let key = format!("{y:04}-{m:02}");
			let label = month_label(y, m, multi_year);
			if let Some(acc) = month_map.remove(&key) {
				let (unit_opt, net_qty_opt) = if let Some(ref u) = single_unit {
					let unit_key = measurements::unit_aggregation_key(u);
					if let Some(uacc) = acc.units.get(&unit_key) {
						measured_period_count += 1;
						(
							Some(u.clone()),
							Some(format_signed_quantity_scaled(
								uacc.expense_scaled - uacc.return_scaled,
							)),
						)
					} else {
						(Some(u.clone()), None)
					}
				} else {
					(None, None)
				};
				monthly_series.push(ReviewMonthlyBucket {
					key,
					label,
					year: y,
					month: m,
					is_gap: false,
					record_count: acc.record_count,
					measured_count: acc.measured_count,
					cost_only_count: acc.cost_only_count,
					total_expenses: Some(acc.total_expenses),
					total_refunds: Some(acc.total_refunds),
					net_recorded: Some(acc.total_expenses - acc.total_refunds),
					unit: unit_opt,
					net_quantity: net_qty_opt,
				});
			} else {
				monthly_series.push(ReviewMonthlyBucket {
					key,
					label,
					year: y,
					month: m,
					is_gap: true,
					record_count: 0,
					measured_count: 0,
					cost_only_count: 0,
					total_expenses: None,
					total_refunds: None,
					net_recorded: None,
					unit: single_unit.clone(),
					net_quantity: None,
				});
			}
		}
	}

	let net_recorded = total_expenses - total_refunds;
	let budget_included_net = budget_included_expenses - budget_included_refunds;
	let excluded_net = net_recorded - budget_included_net;
	let trend_eligible = selected_category.is_some()
		&& single_unit.is_some()
		&& measured_period_count >= TREND_MIN_MEASURED_PERIODS;
	let trend_unit = if trend_eligible {
		single_unit.clone()
	} else {
		None
	};
	let measurement_kind = classify_measurement_kind(&unit_totals).to_string();

	SpendingReview {
		currency: selected_currency,
		available_currencies,
		has_mixed_currencies,
		selected_category,
		available_categories: category_map.into_values().collect(),
		available_payment_methods: pm_set.into_iter().collect(),
		start_date,
		end_date,
		payment_method,
		date_basis: "billing_period_or_occurred_on".to_string(),
		total_expenses,
		total_refunds,
		net_recorded,
		budget_included_expenses,
		budget_included_refunds,
		budget_included_net,
		excluded_net,
		record_count: entries.len(),
		expense_count,
		refund_count,
		measured_count,
		cost_only_count,
		multi_month_excluded_count,
		unit_totals,
		categories,
		entries,
		monthly_series,
		trend_eligible,
		trend_unit,
		trend_threshold: TREND_MIN_MEASURED_PERIODS,
		measured_period_count,
		series_truncated,
		measurement_kind,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn tx(id: i64, tx_type: &str, amount: i64, category: &str, date: &str) -> ReviewTransactionInput {
		ReviewTransactionInput {
			id,
			tx_type: tx_type.into(),
			amount,
			currency: "PHP".into(),
			destination_id: None,
			to_destination_id: None,
			budget_id: None,
			route_item_id: None,
			detached_from_route_item_id: None,
			category: category.into(),
			merchant: "Test".into(),
			note: "".into(),
			payment_method: None,
			quantity_scaled: None,
			unit: None,
			billing_period_start: None,
			billing_period_end: None,
			source: "MANUAL".into(),
			occurred_on: date.into(),
			revision: 0,
			purchase_group_id: None,
			purchase_group_title: None,
		}
	}

	#[test]
	fn excludes_transfers_and_separates_budget_vs_recorded() {
		let mut groceries = tx(1, "EXPENSE", 300_000, "Groceries", "2026-12-05");
		groceries.budget_id = Some(10);
		let mut elec = tx(2, "EXPENSE", 245_000, "Electricity", "2026-12-06");
		elec.payment_method = Some("Credit card".into());
		elec.quantity_scaled = Some(185_500);
		elec.unit = Some("kWh".into());
		let transfer = tx(3, "TRANSFER", 500_000, "Savings", "2026-12-07");
		let income = tx(4, "INCOME", 1_000_000, "Salary", "2026-12-01");

		let review = compute_spending_review(
			vec![groceries, elec, transfer, income],
			&SpendingReviewQuery::default(),
			"PHP",
		);
		assert_eq!(review.budget_included_net, 300_000);
		assert_eq!(review.excluded_net, 245_000);
		assert_eq!(review.net_recorded, 545_000);
		assert_eq!(review.record_count, 2);
		assert_eq!(review.measured_count, 1);
		assert_eq!(review.cost_only_count, 1);
	}

	#[test]
	fn missing_month_is_gap_and_three_measured_periods_enable_trend() {
		let mut oct = tx(1, "EXPENSE", 230_000, "Electricity", "2026-10-15");
		oct.quantity_scaled = Some(172_000);
		oct.unit = Some("kWh".into());
		let nov = tx(2, "EXPENSE", 270_000, "Electricity", "2026-11-15");
		let mut dec = tx(3, "EXPENSE", 245_000, "Electricity", "2026-12-15");
		dec.quantity_scaled = Some(185_500);
		dec.unit = Some("kWh".into());

		let q = SpendingReviewQuery {
			category: Some("Electricity".into()),
			..Default::default()
		};
		let r2 = compute_spending_review(vec![oct.clone(), nov.clone(), dec.clone()], &q, "PHP");
		assert_eq!(r2.net_recorded, 745_000);
		assert_eq!(r2.measured_count, 2);
		assert_eq!(r2.cost_only_count, 1);
		assert_eq!(r2.unit_totals[0].net_quantity, "357.5");
		assert_eq!(r2.monthly_series.len(), 3);
		assert_eq!(r2.monthly_series[1].net_quantity, None);
		assert!(!r2.trend_eligible);

		let mut sep = tx(4, "EXPENSE", 210_000, "Electricity", "2026-09-15");
		sep.quantity_scaled = Some(160_000);
		sep.unit = Some("kWh".into());
		let r3 = compute_spending_review(vec![sep, oct, nov, dec], &q, "PHP");
		assert!(r3.trend_eligible);
		assert_eq!(r3.trend_unit.as_deref(), Some("kWh"));
		assert_eq!(r3.measured_period_count, 3);
	}

	#[test]
	fn financial_refund_does_not_reverse_quantity_unless_explicit() {
		let mut purchase = tx(1, "EXPENSE", 100_000, "Pet food", "2026-12-01");
		purchase.quantity_scaled = Some(4_000);
		purchase.unit = Some("kg".into());
		let fin_refund = tx(2, "REFUND", 15_000, "Pet food", "2026-12-02");
		let mut qty_return = tx(3, "REFUND", 25_000, "Pet food", "2026-12-03");
		qty_return.quantity_scaled = Some(1_000);
		qty_return.unit = Some("kg".into());

		let r = compute_spending_review(vec![purchase, fin_refund, qty_return], &SpendingReviewQuery::default(), "PHP");
		assert_eq!(r.net_recorded, 60_000);
		assert_eq!(r.unit_totals[0].expense_quantity, "4");
		assert_eq!(r.unit_totals[0].return_quantity, "1");
		assert_eq!(r.unit_totals[0].net_quantity, "3");
		assert_eq!(r.measured_count, 2);
		assert_eq!(r.cost_only_count, 1);
	}

	#[test]
	fn multi_month_billing_period_not_attributed_to_single_month() {
		let mut multi = tx(1, "EXPENSE", 500_000, "Electricity", "2026-12-05");
		multi.quantity_scaled = Some(300_000);
		multi.unit = Some("kWh".into());
		multi.billing_period_start = Some("2026-10-15".into());
		multi.billing_period_end = Some("2026-12-14".into());

		let r = compute_spending_review(vec![multi], &SpendingReviewQuery::default(), "PHP");
		assert_eq!(r.multi_month_excluded_count, 1);
		assert_eq!(r.unit_totals[0].net_quantity, "300");
		assert!(r.monthly_series.is_empty());
		assert_eq!(r.entries[0].monthly_basis, "MULTI_MONTH_EXCLUDED");
	}

	#[test]
	fn category_grouping_is_case_insensitive_like_filtering() {
		let a = tx(1, "EXPENSE", 100_000, "Bills", "2026-12-01");
		let b = tx(2, "EXPENSE", 50_000, "bills", "2026-12-02");
		let r = compute_spending_review(vec![a, b], &SpendingReviewQuery::default(), "PHP");
		assert_eq!(r.available_categories.len(), 1);
		assert!(r.available_categories[0].eq_ignore_ascii_case("Bills"));
		assert_eq!(r.categories.len(), 1);
		assert!(r.categories[0].category.eq_ignore_ascii_case("Bills"));
		assert_eq!(r.categories[0].net_recorded, 150_000);
		assert_eq!(r.categories[0].record_count, 2);

		let filtered = compute_spending_review(
			vec![
				tx(1, "EXPENSE", 100_000, "Bills", "2026-12-01"),
				tx(2, "EXPENSE", 50_000, "bills", "2026-12-02"),
			],
			&SpendingReviewQuery {
				category: Some("bills".into()),
				..Default::default()
			},
			"PHP",
		);
		assert_eq!(filtered.net_recorded, r.categories[0].net_recorded);
		assert_eq!(filtered.record_count, r.categories[0].record_count);
	}

	#[test]
	fn custom_units_group_equivalent_labels_and_never_mix_unlike_units() {
		let mut a = tx(1, "EXPENSE", 100_000, "Supplies", "2026-12-01");
		a.quantity_scaled = Some(2_500);
		a.unit = Some("pack".into());
		let mut b = tx(2, "EXPENSE", 200_000, "Supplies", "2026-12-02");
		b.quantity_scaled = Some(1_500);
		b.unit = Some("  PACK ".into());
		let mut c = tx(3, "REFUND", 50_000, "Supplies", "2026-12-03");
		c.quantity_scaled = Some(1_000);
		c.unit = Some("Pack".into());
		let mut d = tx(4, "EXPENSE", 75_000, "Supplies", "2026-12-04");
		d.quantity_scaled = Some(3_000);
		d.unit = Some("box".into());

		let r = compute_spending_review(vec![a, b, c, d], &SpendingReviewQuery::default(), "PHP");
		assert_eq!(r.measurement_kind, "CUSTOM");
		assert_eq!(r.unit_totals.len(), 2);
		let box_total = r.unit_totals.iter().find(|u| u.unit.eq_ignore_ascii_case("box")).unwrap();
		assert_eq!(box_total.net_quantity, "3");
		let pack_total = r.unit_totals.iter().find(|u| u.unit.eq_ignore_ascii_case("pack")).unwrap();
		assert_eq!(pack_total.net_quantity, "3");
		assert_eq!(pack_total.expense_quantity, "4");
		assert_eq!(pack_total.return_quantity, "1");
		assert_eq!(pack_total.measured_count, 3);
		assert_eq!(pack_total.return_count, 1);
	}
}
