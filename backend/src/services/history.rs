//! Thin application/data loader for History summaries.
//!
//! All financial calculations live in `crate::domain::history`.

use crate::db::Db;
pub use crate::domain::history::{
	HistoryCoverage, HistoryCurrencyTotal, HistoryCutoffBucket, HistoryDestinationRank,
	HistoryMonthlyTotal, HistoryPaydayRow, HistorySummary, HistoryYearlyTotal,
};
use crate::domain::history::{HistoryItemInput, HistoryPaydayInput, compute_history_summary};
use crate::domain::{Decision, PaydayCadence};
use crate::error::AppError;
use std::collections::HashMap;

pub fn get_history_summary(
	db: &Db,
	year: Option<i32>,
	currency: Option<&str>,
) -> Result<HistorySummary, AppError> {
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

		let mut items_by_payday: HashMap<i64, Vec<HistoryItemInput>> = HashMap::new();
		{
			let mut stmt = conn
				.prepare(
					"SELECT ri.payday_id, ri.destination_id, ri.name, ri.decision,
					        ri.full_amount, ri.chosen_amount, ri.is_done, t.amount, t.currency
					 FROM route_items ri
					 LEFT JOIN transactions t
					   ON t.route_item_id = ri.id AND t.deleted_at IS NULL AND t.type = 'EXPENSE'
					 WHERE ri.payday_id IS NOT NULL",
				)
				.map_err(|e| e.to_string())?;
			let rows = stmt
				.query_map([], |r| {
					let pid: i64 = r.get(0)?;
					let dest_id: Option<i64> = r.get(1)?;
					Ok((
						pid,
						HistoryItemInput {
							destination_id: dest_id,
							destination_name: dest_id.and_then(|id| dest_names.get(&id).cloned()),
							name: r.get(2)?,
							decision: Decision::from_db(&r.get::<_, String>(3)?),
							full_amount: r.get(4)?,
							chosen_amount: r.get(5)?,
							is_done: r.get::<_, i64>(6)? != 0,
							actual_paid: r.get(7)?,
							actual_paid_currency: r.get(8)?,
						},
					))
				})
				.map_err(|e| e.to_string())?;
			for row in rows {
				let (pid, item) = row.map_err(|e| e.to_string())?;
				items_by_payday.entry(pid).or_default().push(item);
			}
		}

		let mut raw_paydays = Vec::new();
		{
			let mut stmt = conn
				.prepare(
					"SELECT p.id, p.title, p.cadence, p.scheduled_date, p.pay_date, p.expected_amount,
					        p.is_closed, COALESCE(p.received_amount, 0), p.currency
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
					let id: i64 = r.get(0)?;
					let fallback_received: i64 = r.get(7)?;
					let received = income_sums
						.get(&id)
						.map(|(sum, cnt)| if *cnt > 0 { *sum } else { fallback_received })
						.unwrap_or(fallback_received);
					Ok(HistoryPaydayInput {
						id,
						title: r.get(1)?,
						cadence: PaydayCadence::from_db(&r.get::<_, String>(2)?),
						scheduled_date: r.get(3)?,
						pay_date: r.get(4)?,
						expected_amount: r.get(5)?,
						is_closed: r.get::<_, i64>(6)? != 0,
						currency: r.get(8)?,
						received,
						routing_unavailable: false,
						items: items_by_payday.remove(&id).unwrap_or_default(),
					})
				})
				.map_err(|e| e.to_string())?;
			for row in rows {
				raw_paydays.push(row.map_err(|e| e.to_string())?);
			}
		}

		Ok(compute_history_summary(raw_paydays, year, currency))
	})
	.map_err(AppError::internal)
}
