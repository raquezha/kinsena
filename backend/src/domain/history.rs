//! Pure, deterministic History financial rules.
//!
//! No SQLite, HTTP, or UI dependencies. Both Web and Rune consume the typed
//! results computed here via `GET /api/v1/history/summary`.

use crate::domain::currency::{currencies_match, normalize_currency};
use crate::domain::{Decision, PaydayCadence};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use utoipa::ToSchema;

#[derive(Debug, Clone)]
pub struct HistoryItemInput {
	pub destination_id: Option<i64>,
	pub destination_name: Option<String>,
	pub name: String,
	pub decision: Decision,
	pub full_amount: i64,
	pub chosen_amount: i64,
	pub is_done: bool,
	pub actual_paid: Option<i64>,
	pub actual_paid_currency: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HistoryPaydayInput {
	pub id: i64,
	pub title: String,
	pub cadence: PaydayCadence,
	pub scheduled_date: String,
	pub pay_date: String,
	pub expected_amount: Option<i64>,
	pub is_closed: bool,
	pub currency: Option<String>,
	pub received: i64,
	/// True only when routing items could not be loaded or verified.
	/// A zero-item payday with recorded income is `INCOME_ONLY`, regardless of open/closed state.
	pub routing_unavailable: bool,
	pub items: Vec<HistoryItemInput>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPaydayRow {
	pub id: i64,
	pub title: String,
	pub cadence: PaydayCadence,
	pub scheduled_date: String,
	pub pay_date: String,
	pub expected_amount: Option<i64>,
	pub currency: Option<String>,
	pub year: i32,
	pub is_closed: bool,
	pub received: i64,
	pub checked_allocations: i64,
	pub actual_paid: i64,
	/// None when routing details are missing so unknown routing never masquerades as free money.
	pub free: Option<i64>,
	pub is_over_allocated: Option<bool>,
	pub has_routing: bool,
	pub has_missing_details: bool,
	/// One of: "ROUTED", "INCOME_ONLY", "MISSING_DETAILS".
	pub routing_status: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCurrencyTotal {
	pub currency: String,
	pub received_total: i64,
	pub checked_allocation_total: i64,
	pub actual_paid_total: Option<i64>,
	pub free_total: Option<i64>,
	pub payday_count: usize,
	pub finished_count: usize,
	pub free_rate_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryMonthlyTotal {
	/// Chronological sortable key in YYYY-MM format.
	pub key: String,
	/// Short display month label (e.g. "Jan").
	pub label: String,
	pub year: i32,
	pub received: i64,
	pub checked_allocations: i64,
	pub actual_paid: i64,
	/// None if any payday in this month has missing routing details.
	pub free: Option<i64>,
	pub is_over_allocated: Option<bool>,
	pub payday_count: usize,
	pub routed_count: usize,
	pub income_only_count: usize,
	pub missing_routing_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryYearlyTotal {
	pub year: i32,
	pub received: i64,
	pub checked_allocations: i64,
	pub actual_paid: i64,
	pub free: Option<i64>,
	pub payday_count: usize,
	pub finished_count: usize,
	pub missing_routing_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDestinationRank {
	pub key: String,
	pub destination_id: Option<i64>,
	pub name: String,
	pub amount: i64,
	pub item_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCutoffBucket {
	pub cadence: PaydayCadence,
	pub label: String,
	pub payday_count: usize,
	pub received_total: i64,
	pub checked_total: i64,
	pub average_received: i64,
	pub average_checked: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCoverage {
	pub included_payday_count: usize,
	pub finished_count: usize,
	pub open_with_activity_count: usize,
	pub income_only_count: usize,
	pub missing_routing_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistorySummary {
	pub selected_year: Option<i32>,
	pub selected_currency: Option<String>,
	pub available_years: Vec<i32>,
	pub available_currencies: Vec<String>,
	pub has_mixed_currencies: bool,
	pub unknown_currency_count: usize,
	pub currency_totals: Vec<HistoryCurrencyTotal>,
	pub received_total: Option<i64>,
	pub checked_allocation_total: Option<i64>,
	pub actual_paid_total: Option<i64>,
	pub average_received: Option<i64>,
	/// None when any included payday has missing routing details or currencies are mixed/unknown.
	pub free_total: Option<i64>,
	pub average_free: Option<i64>,
	pub is_over_allocated: Option<bool>,
	/// Average kept-free percentage (0..100, 1 decimal). None when no routed payday with income exists or currencies are mixed/unknown.
	pub free_rate_pct: Option<f64>,
	pub finished_count: usize,
	pub open_with_activity_count: usize,
	pub coverage: HistoryCoverage,
	pub monthly_totals: Vec<HistoryMonthlyTotal>,
	pub yearly_totals: Vec<HistoryYearlyTotal>,
	pub destination_ranking: Vec<HistoryDestinationRank>,
	pub cutoff_comparison: Vec<HistoryCutoffBucket>,
	pub paydays: Vec<HistoryPaydayRow>,
}

pub use crate::domain::paydays::effective_allocation_amount;

pub fn month_short_label(ym: &str) -> String {
	let month = ym.get(5..7).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
	match month {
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
		_ => ym,
	}
	.to_string()
}

/// Classifies a payday's routing coverage without changing meaning on reopen.
/// Closing or reopening only changes editability; a zero-item payday with income
/// stays `INCOME_ONLY` in both states unless routing details are genuinely unavailable.
pub fn classify_routing_status(has_routing: bool, routing_unavailable: bool) -> &'static str {
	if routing_unavailable {
		"MISSING_DETAILS"
	} else if has_routing {
		"ROUTED"
	} else {
		"INCOME_ONLY"
	}
}

pub fn compute_history_summary(
	raw_paydays: Vec<HistoryPaydayInput>,
	year: Option<i32>,
	currency: Option<&str>,
) -> HistorySummary {
	let selected_currency = currency
		.map(normalize_currency)
		.filter(|s| !s.is_empty());

	let mut available_years: Vec<i32> = raw_paydays
		.iter()
		.filter_map(|p| p.pay_date.get(0..4).and_then(|s| s.parse::<i32>().ok()))
		.filter(|&y| y > 0)
		.collect();
	available_years.sort_unstable_by(|a, b| b.cmp(a));
	available_years.dedup();

	let mut available_currency_set: BTreeSet<String> = BTreeSet::new();
	for p in &raw_paydays {
		let p_year = p
			.pay_date
			.get(0..4)
			.and_then(|s| s.parse::<i32>().ok())
			.unwrap_or(0);
		if let Some(target_year) = year
			&& p_year != target_year
		{
			continue;
		}
		if let Some(c) = p.currency.as_deref().map(normalize_currency).filter(|s| !s.is_empty()) {
			available_currency_set.insert(c);
		}
	}
	let available_currencies: Vec<String> = available_currency_set.into_iter().collect();

	let mut received_total: i64 = 0;
	let mut checked_allocation_total: i64 = 0;
	let mut actual_paid_total: i64 = 0;
	let mut finished_count = 0usize;
	let mut open_with_activity_count = 0usize;
	let mut income_only_count = 0usize;
	let mut missing_routing_count = 0usize;
	let mut unknown_currency_count = 0usize;

	#[derive(Default)]
	struct CurrencyAccum {
		received: i64,
		checked: i64,
		actual_paid: i64,
		has_mismatch: bool,
		has_missing: bool,
		payday_count: usize,
		finished_count: usize,
		routed_received: i64,
		routed_checked: i64,
	}
	let mut per_currency_map: BTreeMap<String, CurrencyAccum> = BTreeMap::new();
	let mut monthly_map: BTreeMap<String, HistoryMonthlyTotal> = BTreeMap::new();
	let mut yearly_map: BTreeMap<i32, HistoryYearlyTotal> = BTreeMap::new();
	let mut dest_map: HashMap<String, HistoryDestinationRank> = HashMap::new();
	let mut mid_bucket = (0usize, 0i64, 0i64);
	let mut end_bucket = (0usize, 0i64, 0i64);
	let mut payday_rows = Vec::new();

	for p in raw_paydays {
		let p_year = p
			.pay_date
			.get(0..4)
			.and_then(|s| s.parse::<i32>().ok())
			.unwrap_or(0);
		if let Some(target_year) = year
			&& p_year != target_year
		{
			continue;
		}
		let normalized_cur = p
			.currency
			.as_deref()
			.map(normalize_currency)
			.filter(|s| !s.is_empty());
		if let Some(ref filter_cur) = selected_currency {
			match normalized_cur.as_deref() {
				Some(pc) if currencies_match(pc, filter_cur) => {}
				_ => continue,
			}
		}

		let mut checked_alloc: i64 = 0;
		let mut actual_paid: i64 = 0;
		let mut has_mismatched_tx = false;
		let mut has_routing = false;

		if !p.routing_unavailable {
			for item in &p.items {
				if let Some(actual) = item.actual_paid {
					match (
						normalized_cur.as_deref(),
						item.actual_paid_currency
							.as_deref()
							.map(normalize_currency)
							.filter(|s| !s.is_empty()),
					) {
						(Some(pc), Some(tc)) if currencies_match(pc, &tc) => {
							actual_paid += actual;
						}
						_ => {
							has_mismatched_tx = true;
						}
					}
				}
				if item.is_done && item.decision != Decision::Skipped {
					has_routing = true;
					let amt = effective_allocation_amount(item.decision, item.full_amount, item.chosen_amount);
					checked_alloc += amt;
					if amt > 0 {
						let (key, label) = match item.destination_id {
							Some(did) => (
								format!("d:{did}"),
								item.destination_name
									.clone()
									.unwrap_or_else(|| item.name.trim().to_string()),
							),
							None => {
								let n = item.name.trim();
								let fallback = if n.is_empty() { "Other" } else { n };
								(format!("n:{}", fallback.to_lowercase()), fallback.to_string())
							}
						};
						let entry = dest_map.entry(key.clone()).or_insert(HistoryDestinationRank {
							key,
							destination_id: item.destination_id,
							name: label,
							amount: 0,
							item_count: 0,
						});
						entry.amount += amt;
						entry.item_count += 1;
					}
				}
			}
		}

		let routing_status = classify_routing_status(has_routing, p.routing_unavailable);
		let has_missing_details = routing_status == "MISSING_DETAILS";
		let is_income_only = routing_status == "INCOME_ONLY" && p.received > 0;
		let free = if has_missing_details {
			None
		} else {
			Some(p.received - checked_alloc)
		};
		let is_over_allocated = free.map(|f| f < 0);

		received_total += p.received;
		checked_allocation_total += checked_alloc;
		actual_paid_total += actual_paid;

		if let Some(ref cur) = normalized_cur {
			let c_entry = per_currency_map.entry(cur.clone()).or_default();
			c_entry.received += p.received;
			c_entry.checked += checked_alloc;
			c_entry.actual_paid += actual_paid;
			if has_mismatched_tx {
				c_entry.has_mismatch = true;
			}
			if has_missing_details {
				c_entry.has_missing = true;
			}
			c_entry.payday_count += 1;
			if p.is_closed {
				c_entry.finished_count += 1;
			}
			if has_routing && p.received > 0 {
				c_entry.routed_received += p.received;
				c_entry.routed_checked += checked_alloc;
			}
		} else {
			unknown_currency_count += 1;
		}

		if p.is_closed {
			finished_count += 1;
		} else {
			open_with_activity_count += 1;
		}
		if is_income_only {
			income_only_count += 1;
		}
		if has_missing_details {
			missing_routing_count += 1;
		}

		let ym = p.pay_date.get(0..7).unwrap_or(&p.pay_date).to_string();
		let m_entry = monthly_map.entry(ym.clone()).or_insert_with(|| HistoryMonthlyTotal {
			label: month_short_label(&ym),
			key: ym,
			year: p_year,
			received: 0,
			checked_allocations: 0,
			actual_paid: 0,
			free: Some(0),
			is_over_allocated: Some(false),
			payday_count: 0,
			routed_count: 0,
			income_only_count: 0,
			missing_routing_count: 0,
		});
		m_entry.received += p.received;
		m_entry.checked_allocations += checked_alloc;
		m_entry.actual_paid += actual_paid;
		m_entry.payday_count += 1;
		if has_missing_details {
			m_entry.missing_routing_count += 1;
			m_entry.free = None;
			m_entry.is_over_allocated = None;
		} else {
			if m_entry.missing_routing_count == 0 {
				let f = m_entry.received - m_entry.checked_allocations;
				m_entry.free = Some(f);
				m_entry.is_over_allocated = Some(f < 0);
			}
			if has_routing {
				m_entry.routed_count += 1;
			} else if p.received > 0 {
				m_entry.income_only_count += 1;
			}
		}

		if p_year > 0 {
			let y_entry = yearly_map.entry(p_year).or_insert(HistoryYearlyTotal {
				year: p_year,
				received: 0,
				checked_allocations: 0,
				actual_paid: 0,
				free: Some(0),
				payday_count: 0,
				finished_count: 0,
				missing_routing_count: 0,
			});
			y_entry.received += p.received;
			y_entry.checked_allocations += checked_alloc;
			y_entry.actual_paid += actual_paid;
			y_entry.payday_count += 1;
			if p.is_closed {
				y_entry.finished_count += 1;
			}
			if has_missing_details {
				y_entry.missing_routing_count += 1;
				y_entry.free = None;
			} else if y_entry.missing_routing_count == 0 {
				y_entry.free = Some(y_entry.received - y_entry.checked_allocations);
			}
		}

		match p.cadence {
			PaydayCadence::MidMonth => {
				mid_bucket.0 += 1;
				mid_bucket.1 += p.received;
				mid_bucket.2 += checked_alloc;
			}
			PaydayCadence::MonthEnd => {
				end_bucket.0 += 1;
				end_bucket.1 += p.received;
				end_bucket.2 += checked_alloc;
			}
			PaydayCadence::Other => {}
		}

		payday_rows.push(HistoryPaydayRow {
			id: p.id,
			title: p.title,
			cadence: p.cadence,
			scheduled_date: p.scheduled_date,
			pay_date: p.pay_date,
			expected_amount: p.expected_amount,
			currency: normalized_cur,
			year: p_year,
			is_closed: p.is_closed,
			received: p.received,
			checked_allocations: checked_alloc,
			actual_paid,
			free,
			is_over_allocated,
			has_routing,
			has_missing_details,
			routing_status: routing_status.to_string(),
		});
	}

	let currency_totals: Vec<HistoryCurrencyTotal> = per_currency_map
		.into_iter()
		.map(|(cur, acc)| {
			let free_rate_pct = if acc.routed_received > 0 {
				let pct = ((acc.routed_received - acc.routed_checked) as f64
					/ acc.routed_received as f64)
					* 100.0;
				Some((pct * 10.0).round() / 10.0)
			} else {
				None
			};
			HistoryCurrencyTotal {
				currency: cur,
				received_total: acc.received,
				checked_allocation_total: acc.checked,
				actual_paid_total: if acc.has_mismatch {
					None
				} else {
					Some(acc.actual_paid)
				},
				free_total: if acc.has_missing {
					None
				} else {
					Some(acc.received - acc.checked)
				},
				payday_count: acc.payday_count,
				finished_count: acc.finished_count,
				free_rate_pct,
			}
		})
		.collect();

	let has_mixed_currencies = currency_totals.len() > 1;
	let currency_totals_has_mismatch = currency_totals
		.iter()
		.any(|c| c.actual_paid_total.is_none());
	let single_currency_safe = !has_mixed_currencies && unknown_currency_count == 0;

	let included_payday_count = payday_rows.len();
	let average_received = (single_currency_safe && included_payday_count > 0)
		.then(|| received_total / included_payday_count as i64);
	let (free_total, average_free, is_over_allocated) =
		if !single_currency_safe || missing_routing_count > 0 {
			(None, None, None)
		} else {
			let f = received_total - checked_allocation_total;
			let avg_f = (included_payday_count > 0).then(|| f / included_payday_count as i64);
			(Some(f), avg_f, Some(f < 0))
		};

	let free_rate_pct = if !single_currency_safe {
		None
	} else {
		let routed_received: i64 = payday_rows
			.iter()
			.filter(|r| r.has_routing && r.received > 0)
			.map(|r| r.received)
			.sum();
		let routed_checked: i64 = payday_rows
			.iter()
			.filter(|r| r.has_routing && r.received > 0)
			.map(|r| r.checked_allocations)
			.sum();
		if routed_received > 0 {
			let pct = ((routed_received - routed_checked) as f64 / routed_received as f64) * 100.0;
			Some((pct * 10.0).round() / 10.0)
		} else {
			None
		}
	};

	let destination_ranking = if !single_currency_safe {
		Vec::new()
	} else {
		let mut ranking: Vec<HistoryDestinationRank> = dest_map.into_values().collect();
		ranking.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.name.cmp(&b.name)));
		ranking
	};

	let mut cutoff_comparison = Vec::new();
	if single_currency_safe {
		if mid_bucket.0 > 0 {
			cutoff_comparison.push(HistoryCutoffBucket {
				cadence: PaydayCadence::MidMonth,
				label: "Mid-month".into(),
				payday_count: mid_bucket.0,
				received_total: mid_bucket.1,
				checked_total: mid_bucket.2,
				average_received: mid_bucket.1 / mid_bucket.0 as i64,
				average_checked: mid_bucket.2 / mid_bucket.0 as i64,
			});
		}
		if end_bucket.0 > 0 {
			cutoff_comparison.push(HistoryCutoffBucket {
				cadence: PaydayCadence::MonthEnd,
				label: "Month-end".into(),
				payday_count: end_bucket.0,
				received_total: end_bucket.1,
				checked_total: end_bucket.2,
				average_received: end_bucket.1 / end_bucket.0 as i64,
				average_checked: end_bucket.2 / end_bucket.0 as i64,
			});
		}
	}

	HistorySummary {
		selected_year: year,
		selected_currency,
		available_years,
		available_currencies,
		has_mixed_currencies,
		unknown_currency_count,
		currency_totals,
		received_total: single_currency_safe.then_some(received_total),
		checked_allocation_total: single_currency_safe.then_some(checked_allocation_total),
		actual_paid_total: (single_currency_safe && !currency_totals_has_mismatch).then_some(actual_paid_total),
		average_received,
		free_total,
		average_free,
		is_over_allocated,
		free_rate_pct,
		finished_count,
		open_with_activity_count,
		coverage: HistoryCoverage {
			included_payday_count,
			finished_count,
			open_with_activity_count,
			income_only_count,
			missing_routing_count,
		},
		monthly_totals: if single_currency_safe {
			monthly_map.into_values().collect()
		} else {
			Vec::new()
		},
		yearly_totals: if single_currency_safe {
			yearly_map.into_values().collect()
		} else {
			Vec::new()
		},
		destination_ranking,
		cutoff_comparison,
		paydays: payday_rows,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn income_only_payday_keeps_meaning_when_reopened() {
		let closed = HistoryPaydayInput {
			id: 1,
			title: "13th Month Bonus".into(),
			cadence: PaydayCadence::Other,
			scheduled_date: "2026-12-15".into(),
			pay_date: "2026-12-15".into(),
			expected_amount: Some(1_500_000),
			is_closed: true,
			currency: Some("PHP".into()),
			received: 1_500_000,
			routing_unavailable: false,
			items: vec![],
		};
		let mut reopened = closed.clone();
		reopened.is_closed = false;

		let s_closed = compute_history_summary(vec![closed], None, None);
		let s_open = compute_history_summary(vec![reopened], None, None);

		assert_eq!(s_closed.paydays[0].routing_status, "INCOME_ONLY");
		assert_eq!(s_open.paydays[0].routing_status, "INCOME_ONLY");
		assert_eq!(s_closed.paydays[0].free, Some(1_500_000));
		assert_eq!(s_open.paydays[0].free, Some(1_500_000));
		assert_eq!(s_closed.finished_count, 1);
		assert_eq!(s_open.finished_count, 0);
	}

	#[test]
	fn missing_routing_details_propagates_none_to_month_year_and_totals() {
		let p = HistoryPaydayInput {
			id: 2,
			title: "Jan 15".into(),
			cadence: PaydayCadence::MidMonth,
			scheduled_date: "2026-01-15".into(),
			pay_date: "2026-01-15".into(),
			expected_amount: Some(3_000_000),
			is_closed: false,
			currency: Some("PHP".into()),
			received: 3_000_000,
			routing_unavailable: true,
			items: vec![],
		};
		let s = compute_history_summary(vec![p], None, None);
		assert_eq!(s.paydays[0].routing_status, "MISSING_DETAILS");
		assert_eq!(s.paydays[0].free, None);
		assert_eq!(s.free_total, None);
		assert_eq!(s.average_free, None);
		assert_eq!(s.monthly_totals[0].free, None);
		assert_eq!(s.yearly_totals[0].free, None);
	}
}
