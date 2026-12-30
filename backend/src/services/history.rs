use crate::db::Db;
use crate::domain::{Decision, PaydayCadence};
use crate::error::AppError;
use rusqlite::params;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPaydayRow {
	pub id: i64,
	pub title: String,
	pub cadence: PaydayCadence,
	pub scheduled_date: String,
	pub pay_date: String,
	pub expected_amount: Option<i64>,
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
	pub available_years: Vec<i32>,
	pub received_total: i64,
	pub checked_allocation_total: i64,
	pub actual_paid_total: i64,
	/// None when any included payday has missing routing details.
	pub free_total: Option<i64>,
	pub is_over_allocated: Option<bool>,
	/// Average kept-free percentage (0..100, 1 decimal). None when no routed payday with income exists.
	pub free_rate_pct: Option<f64>,
	pub finished_count: usize,
	pub open_with_activity_count: usize,
	pub coverage: HistoryCoverage,
	pub monthly_totals: Vec<HistoryMonthlyTotal>,
	pub destination_ranking: Vec<HistoryDestinationRank>,
	pub cutoff_comparison: Vec<HistoryCutoffBucket>,
	pub paydays: Vec<HistoryPaydayRow>,
}

fn month_short_label(ym: &str) -> String {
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

fn effective_amount(decision: Decision, full_amount: i64, chosen_amount: i64) -> i64 {
	match decision {
		Decision::Skipped => 0,
		Decision::Pending => full_amount,
		_ => chosen_amount,
	}
}

/// Authoritative shared History summary consumed by both Web and Rune.
///
/// Rules:
/// - Any payday that is closed OR has recorded income OR has checked non-skipped items is
///   included in financial totals, monthly totals, and destination rankings. Reopening a payday
///   never erases its recorded income or checked allocations from History.
/// - Only `is_closed = 1` paydays count toward `finished_count`.
/// - `monthly_totals` are keyed by `YYYY-MM` and sorted chronologically ascending, including
///   income-only paydays.
/// - `destination_ranking` uses historical checked non-skipped route items only (never defaults).
/// - `cutoff_comparison` groups strictly by `paydays.cadence`, never by title text.
pub fn get_history_summary(db: &Db, year: Option<i32>) -> Result<HistorySummary, AppError> {
	db.with_conn(|conn| {
		let mut dest_names: HashMap<i64, String> = HashMap::new();
		{
			let mut stmt = conn
				.prepare("SELECT id, name FROM destinations")
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
				.map_err(|e| e.to_string())?;
			for row in rows {
				let (id, name) = row.map_err(|e| e.to_string())?;
				dest_names.insert(id, name);
			}
		}

		struct RawPayday {
			id: i64,
			title: String,
			cadence: PaydayCadence,
			scheduled_date: String,
			pay_date: String,
			expected_amount: Option<i64>,
			year: i32,
			is_closed: bool,
			received_fallback: i64,
		}

		let mut raw_paydays = Vec::new();
		{
			let mut stmt = conn
				.prepare(
					"SELECT p.id, p.title, p.cadence, p.scheduled_date, p.pay_date, p.expected_amount,
					        p.is_closed, COALESCE(p.received_amount, 0)
					 FROM paydays p
					 WHERE p.is_closed = 1
					    OR COALESCE(p.received_amount, 0) > 0
					    OR EXISTS (SELECT 1 FROM payday_incomes pi WHERE pi.payday_id = p.id)
					    OR EXISTS (
					        SELECT 1 FROM route_items ri
					        WHERE ri.payday_id = p.id AND ri.is_done = 1 AND ri.decision != 'SKIPPED'
					    )
					 ORDER BY p.pay_date DESC, p.id DESC",
				)
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| {
					let pay_date: String = r.get(4)?;
					let y = pay_date
						.get(0..4)
						.and_then(|s| s.parse::<i32>().ok())
						.unwrap_or(0);
					Ok(RawPayday {
						id: r.get(0)?,
						title: r.get(1)?,
						cadence: PaydayCadence::from_db(&r.get::<_, String>(2)?),
						scheduled_date: r.get(3)?,
						pay_date,
						expected_amount: r.get(5)?,
						year: y,
						is_closed: r.get::<_, i64>(6)? != 0,
						received_fallback: r.get(7)?,
					})
				})
				.map_err(|e| e.to_string())?;
			for row in rows {
				raw_paydays.push(row.map_err(|e| e.to_string())?);
			}
		}

		let mut available_years: Vec<i32> = raw_paydays
			.iter()
			.map(|p| p.year)
			.filter(|&y| y > 0)
			.collect();
		available_years.sort_unstable_by(|a, b| b.cmp(a));
		available_years.dedup();

		let mut income_sums: HashMap<i64, (i64, usize)> = HashMap::new();
		{
			let mut stmt = conn
				.prepare("SELECT payday_id, SUM(amount), COUNT(*) FROM payday_incomes GROUP BY payday_id")
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| {
					Ok((
						r.get::<_, i64>(0)?,
						r.get::<_, i64>(1)?,
						r.get::<_, i64>(2)? as usize,
					))
				})
				.map_err(|e| e.to_string())?;
			for row in rows {
				let (pid, sum, count) = row.map_err(|e| e.to_string())?;
				income_sums.insert(pid, (sum, count));
			}
		}

		struct RawItem {
			payday_id: i64,
			destination_id: Option<i64>,
			name: String,
			decision: Decision,
			full_amount: i64,
			chosen_amount: i64,
			is_done: bool,
			actual_paid: Option<i64>,
		}

		let mut items_by_payday: HashMap<i64, Vec<RawItem>> = HashMap::new();
		{
			let mut stmt = conn
				.prepare(
					"SELECT ri.payday_id, ri.destination_id, ri.name, ri.decision,
					        ri.full_amount, ri.chosen_amount, ri.is_done, t.amount
					 FROM route_items ri
					 LEFT JOIN transactions t
					   ON t.route_item_id = ri.id AND t.deleted_at IS NULL
					 WHERE ri.payday_id IS NOT NULL",
				)
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| {
					Ok(RawItem {
						payday_id: r.get(0)?,
						destination_id: r.get(1)?,
						name: r.get(2)?,
						decision: Decision::from_db(&r.get::<_, String>(3)?),
						full_amount: r.get(4)?,
						chosen_amount: r.get(5)?,
						is_done: r.get::<_, i64>(6)? != 0,
						actual_paid: r.get(7)?,
					})
				})
				.map_err(|e| e.to_string())?;
			for row in rows {
				let item = row.map_err(|e| e.to_string())?;
				items_by_payday.entry(item.payday_id).or_default().push(item);
			}
		}

		let mut received_total: i64 = 0;
		let mut checked_allocation_total: i64 = 0;
		let mut actual_paid_total: i64 = 0;
		let mut finished_count = 0usize;
		let mut open_with_activity_count = 0usize;
		let mut income_only_count = 0usize;
		let mut missing_routing_count = 0usize;

		let mut monthly_map: BTreeMap<String, HistoryMonthlyTotal> = BTreeMap::new();
		let mut dest_map: HashMap<String, HistoryDestinationRank> = HashMap::new();
		let mut mid_bucket = (0usize, 0i64, 0i64);
		let mut end_bucket = (0usize, 0i64, 0i64);
		let mut payday_rows = Vec::new();

		for p in raw_paydays {
			if let Some(target_year) = year
				&& p.year != target_year
			{
				continue;
			}
			let received = income_sums
				.get(&p.id)
				.map(|(sum, cnt)| if *cnt > 0 { *sum } else { p.received_fallback })
				.unwrap_or(p.received_fallback);
			let p_items = items_by_payday.get(&p.id);
			let mut checked_alloc: i64 = 0;
			let mut actual_paid: i64 = 0;
			let mut has_routing = false;

			if let Some(list) = p_items {
				for item in list {
					if let Some(actual) = item.actual_paid {
						actual_paid += actual;
					}
					if item.is_done && item.decision != Decision::Skipped {
						has_routing = true;
						let amt = effective_amount(item.decision, item.full_amount, item.chosen_amount);
						checked_alloc += amt;
						if amt > 0 {
							let (key, label) = match item.destination_id {
								Some(did) => (
									format!("d:{did}"),
									dest_names
										.get(&did)
										.cloned()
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

			// Distinguish a legitimate income-only payday (explicitly closed with 0 items)
			// from an open/incomplete payday with missing routing details.
			let has_missing_details = p_items.is_none_or(|v| v.is_empty()) && !p.is_closed;
			let is_income_only = !has_routing && received > 0 && !has_missing_details;
			let routing_status = if has_missing_details {
				"MISSING_DETAILS"
			} else if has_routing {
				"ROUTED"
			} else {
				"INCOME_ONLY"
			};
			let free = if has_missing_details {
				None
			} else {
				Some(received - checked_alloc)
			};
			let is_over_allocated = free.map(|f| f < 0);

			received_total += received;
			checked_allocation_total += checked_alloc;
			actual_paid_total += actual_paid;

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
				year: p.year,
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
			m_entry.received += received;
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
				} else if received > 0 {
					m_entry.income_only_count += 1;
				}
			}

			match p.cadence {
				PaydayCadence::MidMonth => {
					mid_bucket.0 += 1;
					mid_bucket.1 += received;
					mid_bucket.2 += checked_alloc;
				}
				PaydayCadence::MonthEnd => {
					end_bucket.0 += 1;
					end_bucket.1 += received;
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
				year: p.year,
				is_closed: p.is_closed,
				received,
				checked_allocations: checked_alloc,
				actual_paid,
				free,
				is_over_allocated,
				has_routing,
				has_missing_details,
				routing_status: routing_status.to_string(),
			});
		}

		let (free_total, is_over_allocated) = if missing_routing_count > 0 {
			(None, None)
		} else {
			let f = received_total - checked_allocation_total;
			(Some(f), Some(f < 0))
		};
		let free_rate_pct = {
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

		let mut destination_ranking: Vec<HistoryDestinationRank> = dest_map.into_values().collect();
		destination_ranking.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.name.cmp(&b.name)));

		let mut cutoff_comparison = Vec::new();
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

		let monthly_totals: Vec<HistoryMonthlyTotal> = monthly_map.into_values().collect();
		let included_payday_count = payday_rows.len();

		let _ = params![];
		Ok(HistorySummary {
			selected_year: year,
			available_years,
			received_total,
			checked_allocation_total,
			actual_paid_total,
			free_total,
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
			monthly_totals,
			destination_ranking,
			cutoff_comparison,
			paydays: payday_rows,
		})
	})
	.map_err(AppError::internal)
}
