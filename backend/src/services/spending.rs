//! Thin application/data loader for recorded-expense Spending review.
//!
//! All financial and measurement calculations live in `crate::domain::spending`.

use crate::db::Db;
pub use crate::domain::spending::{
	ReviewCategorySummary, ReviewEntry, ReviewMonthlyBucket, ReviewUnitTotal, SpendingReview,
	SpendingReviewQuery, compute_spending_review,
};
use crate::domain::spending::ReviewTransactionInput;
use crate::error::AppError;
use rusqlite::OptionalExtension;

pub fn get_spending_review(
	db: &Db,
	query: &SpendingReviewQuery,
) -> Result<SpendingReview, AppError> {
	db.with_conn(|conn| {
		let default_currency: String = conn
			.query_row("SELECT currency FROM settings LIMIT 1", [], |r| r.get(0))
			.optional()
			.map_err(|e| e.to_string())?
			.unwrap_or_else(|| "PHP".to_string());

		let mut stmt = conn
			.prepare(
				"SELECT id, type, amount, currency, destination_id, to_destination_id, budget_id, route_item_id,
				        detached_from_route_item_id, category, merchant, note,
				        payment_method, quantity_scaled, unit,
				        billing_period_start, billing_period_end,
				        source, occurred_on, revision
				 FROM transactions
				 WHERE deleted_at IS NULL
				   AND type IN ('EXPENSE', 'REFUND')
				 ORDER BY occurred_on DESC, id DESC",
			)
			.map_err(|e| e.to_string())?;
		let rows = stmt
			.query_map([], |r| {
				Ok(ReviewTransactionInput {
					id: r.get(0)?,
					tx_type: r.get(1)?,
					amount: r.get(2)?,
					currency: r.get(3)?,
					destination_id: r.get(4)?,
					to_destination_id: r.get(5)?,
					budget_id: r.get(6)?,
					route_item_id: r.get(7)?,
					detached_from_route_item_id: r.get(8)?,
					category: r.get(9)?,
					merchant: r.get(10)?,
					note: r.get(11)?,
					payment_method: r.get(12)?,
					quantity_scaled: r.get(13)?,
					unit: r.get(14)?,
					billing_period_start: r.get(15)?,
					billing_period_end: r.get(16)?,
					source: r.get(17)?,
					occurred_on: r.get(18)?,
					revision: r.get(19)?,
				})
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;

		Ok(compute_spending_review(rows, query, &default_currency))
	})
	.map_err(AppError::internal)
}
