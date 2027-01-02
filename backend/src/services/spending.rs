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
				"SELECT t.id, t.type, t.amount, t.currency, t.destination_id, t.to_destination_id, t.budget_id, t.route_item_id,
				        t.detached_from_route_item_id, t.category, t.merchant, t.note,
				        t.payment_method, t.quantity_scaled, t.unit,
				        t.billing_period_start, t.billing_period_end,
				        t.source, t.occurred_on, t.revision,
				        t.purchase_group_id, pg.title
				 FROM transactions t
				 LEFT JOIN purchase_groups pg ON pg.id = t.purchase_group_id AND pg.deleted_at IS NULL
				 WHERE t.deleted_at IS NULL
				   AND t.type IN ('EXPENSE', 'REFUND')
				 ORDER BY t.occurred_on DESC, t.id DESC",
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
					purchase_group_id: r.get(20)?,
					purchase_group_title: r.get(21)?,
				})
			})
			.map_err(|e| e.to_string())?
			.collect::<Result<Vec<_>, _>>()
			.map_err(|e| e.to_string())?;

		Ok(compute_spending_review(rows, query, &default_currency))
	})
	.map_err(AppError::internal)
}
