use crate::{
	auth::{AuthSession, now_ms},
	error::AppError,
	services::spending::{self as review_service, SpendingReview, SpendingReviewQuery},
	state::AppState,
};
use axum::{Json, extract::{Path, Query}, http::StatusCode};
use chrono::NaiveDate;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// All spending routes share the same workspace gate, including direct API calls.
pub struct SpendingSession {
	db: crate::db::Db,
}

impl SpendingSession {
	pub fn db_ref(&self) -> &crate::db::Db {
		&self.db
	}
}

impl axum::extract::FromRequestParts<AppState> for SpendingSession {
	type Rejection = AppError;

	async fn from_request_parts(parts: &mut axum::http::request::Parts, state: &AppState) -> Result<Self, AppError> {
		let auth = AuthSession::from_request_parts(parts, state).await?;
		if !crate::services::get_settings(&auth.db)?.spending_enabled {
			return Err(AppError {
				status: StatusCode::FORBIDDEN,
				message: "Spending is off".into(),
			});
		}
		Ok(Self { db: auth.db })
	}
}

const MAX_AMOUNT: i64 = 1_000_000_000_000;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BudgetInput {
	/// Optional origin on creation. Editing the budget preserves the original link.
	payday_id: Option<i64>,
	name: String,
	amount: i64,
	start_date: String,
	end_date: String,
}
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
	payday_title: Option<String>,
	id: i64,
	name: String,
	amount: i64,
	start_date: String,
	end_date: String,
	net_spent: i64,
}

fn date_valid(value: &str) -> bool {
	NaiveDate::parse_from_str(value, "%Y-%m-%d")
		.is_ok_and(|d| d.format("%Y-%m-%d").to_string() == value)
}
fn validate_budget(input: &BudgetInput) -> Result<(), AppError> {
	if input.name.trim().is_empty()
		|| input.name.chars().count() > 80
		|| input.amount < 0
		|| input.amount > MAX_AMOUNT
		|| !date_valid(&input.start_date)
		|| !date_valid(&input.end_date)
		|| input.start_date > input.end_date
	{
		return Err(AppError::bad_request(
			"Enter a valid name, amount, and date range",
		));
	}
	Ok(())
}

#[utoipa::path(get, path="/spending/budgets", tag="spending", security(("bearer_auth"=[])),
responses((status=200, description="Spending budgets", body=[Budget])))]
pub async fn budgets(auth: SpendingSession) -> Result<Json<Vec<Budget>>, AppError> {
	let data = auth.db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT b.id, b.name, b.amount, b.start_date, b.end_date,
                    COALESCE(SUM(CASE t.type WHEN 'EXPENSE' THEN t.amount WHEN 'REFUND' THEN -t.amount ELSE 0 END), 0),
                    p.title
             FROM spending_budgets b
             LEFT JOIN paydays p ON p.id = b.payday_id
             LEFT JOIN transactions t
               ON t.budget_id = b.id
              AND t.deleted_at IS NULL
             GROUP BY b.id
             ORDER BY b.start_date DESC, b.id DESC",
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |r| Ok(Budget { id:r.get(0)?, name:r.get(1)?, amount:r.get(2)?, start_date:r.get(3)?, end_date:r.get(4)?, net_spent:r.get(5)?, payday_title:r.get(6)? })).map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())
    }).map_err(AppError::internal)?;
	Ok(Json(data))
}
#[utoipa::path(post, path="/spending/budgets", tag="spending", security(("bearer_auth"=[])), request_body=BudgetInput,
responses((status=201, description="Budget created")))]
pub async fn create_budget(
	auth: SpendingSession,
	Json(input): Json<BudgetInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
	validate_budget(&input)?;
	let id = auth.db.with_conn(|conn| {
		let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
			.map_err(|e| e.to_string())?;
		if let Some(payday) = input.payday_id {
			// Pending bills reserve their full amount. Routing a bill never reserves it twice.
			let available: Option<i64> = tx.query_row(
				"SELECT COALESCE((SELECT SUM(amount) FROM payday_incomes WHERE payday_id=p.id),0)
				 - COALESCE((SELECT SUM(CASE decision WHEN 'PENDING' THEN full_amount ELSE chosen_amount END)
				 FROM route_items WHERE payday_id=p.id AND decision != 'SKIPPED'),0)
				 FROM paydays p WHERE p.id=?1 AND is_closed=0",
				[payday], |r| r.get(0),
			).optional().map_err(|e| e.to_string())?;
			let Some(available) = available else { return Err("PAYDAY".into()); };
			if input.amount <= 0 || input.amount > available { return Err("AMOUNT".into()); }
			let linked: bool = tx.query_row(
				"SELECT EXISTS(SELECT 1 FROM spending_budgets WHERE payday_id=?1)",
				[payday], |r| r.get(0),
			).map_err(|e| e.to_string())?;
			if linked { return Err("LINKED".into()); }
		}
		let overlap: bool = tx.query_row(
			"SELECT EXISTS(SELECT 1 FROM spending_budgets WHERE start_date <= ?1 AND end_date >= ?2)",
			params![input.end_date,input.start_date], |r| r.get(0),
		).map_err(|e| e.to_string())?;
		if overlap { return Err("OVERLAP".into()); }
		tx.execute(
			"INSERT INTO spending_budgets (name,amount,start_date,end_date,created_at,payday_id)
			 VALUES (?1,?2,?3,?4,?5,?6)",
			params![input.name.trim(),input.amount,input.start_date,input.end_date,now_ms(),input.payday_id],
		).map_err(|e| e.to_string())?;
		let id = tx.last_insert_rowid();
		tx.commit().map_err(|e| e.to_string())?;
		Ok(id)
	}).map_err(|e| match e.as_str() {
		"PAYDAY" => AppError::bad_request("Select an open payday."),
		"AMOUNT" => AppError::bad_request("Check the amount left after bills and try again."),
		"LINKED" => AppError::bad_request("This payday already has a budget. Refresh to view it."),
		"OVERLAP" => AppError::bad_request("These dates overlap another budget. Adjust the dates or review Spending."),
		_ => AppError::internal(e),
	})?;
	Ok((StatusCode::CREATED, Json(serde_json::json!({"id":id}))))
}
#[utoipa::path(put, path="/spending/budgets/{id}", tag="spending", security(("bearer_auth"=[])),
params(("id"=i64,Path,description="Budget ID")), request_body=BudgetInput, responses((status=204,description="Budget updated")))]
pub async fn update_budget(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<BudgetInput>,
) -> Result<StatusCode, AppError> {
	validate_budget(&input)?;
	let updated=auth.db.with_conn(|conn| {
        let tx=conn.transaction().map_err(|e| e.to_string())?;
        let overlap: bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM spending_budgets WHERE id != ?1 AND start_date <= ?2 AND end_date >= ?3)",params![id,input.end_date,input.start_date],|r| r.get(0)).map_err(|e| e.to_string())?;
        if overlap { return Err("OVERLAP".into()); }
        let n=tx.execute("UPDATE spending_budgets SET name=?1,amount=?2,start_date=?3,end_date=?4 WHERE id=?5",params![input.name.trim(),input.amount,input.start_date,input.end_date,id]).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?; Ok(n)
    }).map_err(|e| if e=="OVERLAP" { AppError::bad_request("Budget periods cannot overlap") } else { AppError::internal(e) })?;
	if updated == 0 {
		return Err(AppError::not_found("Budget not found"));
	}
	Ok(StatusCode::NO_CONTENT)
}
#[utoipa::path(delete, path="/spending/budgets/{id}", tag="spending", security(("bearer_auth"=[])),
params(("id"=i64,Path,description="Budget ID")), responses((status=204,description="Budget deleted; entries remain")))]
pub async fn delete_budget(auth: SpendingSession, Path(id): Path<i64>) -> Result<StatusCode, AppError> {
	let n = auth
		.db
		.with_conn(|c| {
			c.execute("DELETE FROM spending_budgets WHERE id=?1", [id])
				.map_err(|e| e.to_string())
		})
		.map_err(AppError::internal)?;
	if n == 0 {
		return Err(AppError::not_found("Budget not found"));
	}
	Ok(StatusCode::NO_CONTENT)
}
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CategorySpend {
	category: String,
	amount: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BillVariance {
	route_item_id: i64,
	name: String,
	planned_amount: i64,
	actual_amount: i64,
	variance: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaydayVariance {
	payday_id: i64,
	payday_title: String,
	planned_total: i64,
	actual_total: i64,
	variance: i64,
	bills: Vec<BillVariance>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BudgetRecap {
	budget_id: i64,
	name: String,
	start_date: String,
	end_date: String,
	budget_amount: i64,
	total_expenses: i64,
	total_refunds: i64,
	net_spent: i64,
	remaining: i64,
	percent_used: i64,
	is_overspent: bool,
	top_categories: Vec<CategorySpend>,
	payday_variance: Option<PaydayVariance>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CarryoverInput {
	target_budget_id: i64,
	amount: Option<i64>,
}

#[utoipa::path(
	get,
	path = "/spending/budgets/{id}/recap",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Budget ID")),
	responses(
		(status = 200, description = "Computed period recap and payday planned vs actual variance", body = BudgetRecap),
		(status = 404, description = "Budget not found")
	)
)]
pub async fn budget_recap(
	auth: SpendingSession,
	Path(id): Path<i64>,
) -> Result<Json<BudgetRecap>, AppError> {
	let recap = auth
		.db
		.with_conn(|conn| {
			let header: Option<(String, String, String, i64, Option<i64>)> = conn
				.query_row(
					"SELECT name, start_date, end_date, amount, payday_id
					 FROM spending_budgets WHERE id = ?1",
					[id],
					|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some((name, start_date, end_date, budget_amount, payday_id)) = header else {
				return Ok(None);
			};

			let (total_expenses, total_refunds): (i64, i64) = conn
				.query_row(
					"SELECT
					     COALESCE(SUM(CASE WHEN type = 'EXPENSE' THEN amount ELSE 0 END), 0),
					     COALESCE(SUM(CASE WHEN type = 'REFUND' THEN amount ELSE 0 END), 0)
					 FROM transactions
					 WHERE budget_id = ?1 AND deleted_at IS NULL",
					[id],
					|r| Ok((r.get(0)?, r.get(1)?)),
				)
				.map_err(|e| e.to_string())?;

			let net_spent = total_expenses - total_refunds;
			let remaining = budget_amount - net_spent;
			let percent_used = if budget_amount > 0 {
				(net_spent.max(0) * 100) / budget_amount
			} else {
				0
			};

			let mut cat_stmt = conn
				.prepare(
					"SELECT COALESCE(NULLIF(TRIM(category), ''), 'Other') AS cat,
					        SUM(CASE type WHEN 'EXPENSE' THEN amount WHEN 'REFUND' THEN -amount ELSE 0 END) AS net
					 FROM transactions
					 WHERE budget_id = ?1 AND deleted_at IS NULL
					 GROUP BY cat
					 HAVING net > 0
					 ORDER BY net DESC, cat ASC
					 LIMIT 5",
				)
				.map_err(|e| e.to_string())?;
			let top_categories = cat_stmt
				.query_map([id], |r| {
					Ok(CategorySpend {
						category: r.get(0)?,
						amount: r.get(1)?,
					})
				})
				.map_err(|e| e.to_string())?
				.collect::<Result<Vec<_>, _>>()
				.map_err(|e| e.to_string())?;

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
				total_expenses,
				total_refunds,
				net_spent,
				remaining,
				percent_used,
				is_overspent: net_spent > budget_amount,
				top_categories,
				payday_variance,
			}))
		})
		.map_err(AppError::internal)?
		.ok_or_else(|| AppError::not_found("Budget not found"))?;
	Ok(Json(recap))
}

#[utoipa::path(
	post,
	path = "/spending/budgets/{id}/carryover",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Source budget ID")),
	request_body = CarryoverInput,
	responses(
		(status = 200, description = "Carryover added to target budget (never recorded as income)"),
		(status = 400, description = "Invalid carryover target or amount")
	)
)]
pub async fn carryover_budget(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<CarryoverInput>,
) -> Result<Json<serde_json::Value>, AppError> {
	if input.target_budget_id == id {
		return Err(AppError::bad_request("Choose a different budget for carryover."));
	}
	let carried = auth
		.db
		.with_conn(|conn| {
			let tx = conn
				.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
				.map_err(|e| e.to_string())?;
			let remaining: Option<i64> = tx
				.query_row(
					"SELECT b.amount - COALESCE(SUM(CASE t.type WHEN 'EXPENSE' THEN t.amount WHEN 'REFUND' THEN -t.amount ELSE 0 END), 0)
					 FROM spending_budgets b
					 LEFT JOIN transactions t
					   ON t.budget_id = b.id AND t.deleted_at IS NULL
					 WHERE b.id = ?1
					 GROUP BY b.id",
					[id],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some(remaining) = remaining else {
				return Err("SRC_NOT_FOUND".into());
			};
			if remaining <= 0 {
				return Err("NO_REMAINING".into());
			}
			let amount = input.amount.unwrap_or(remaining);
			if amount <= 0 || amount > remaining {
				return Err("BAD_AMOUNT".into());
			}
			let target_amount: Option<i64> = tx
				.query_row(
					"SELECT amount FROM spending_budgets WHERE id = ?1",
					[input.target_budget_id],
					|r| r.get(0),
				)
				.optional()
				.map_err(|e| e.to_string())?;
			let Some(target_amount) = target_amount else {
				return Err("TARGET_NOT_FOUND".into());
			};
			let new_target = target_amount
				.checked_add(amount)
				.filter(|&v| v <= MAX_AMOUNT)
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
			"NO_REMAINING" => AppError::bad_request("This budget has no remaining balance to carry over."),
			"BAD_AMOUNT" => AppError::bad_request("Carryover amount must be between 1 and remaining balance."),
			_ => AppError::internal(e),
		})?;
	Ok(Json(serde_json::json!({
		"carriedAmount": carried,
		"targetBudgetId": input.target_budget_id,
	})))
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ReviewParams {
	pub category: Option<String>,
	pub start_date: Option<String>,
	pub end_date: Option<String>,
	pub payment_method: Option<String>,
	pub currency: Option<String>,
}

#[utoipa::path(
	get,
	path = "/spending/review",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(ReviewParams),
	responses((status = 200, description = "Recorded-expense review across budget membership, payment method, and Payday linkage", body = SpendingReview))
)]
pub async fn spending_review(
	auth: SpendingSession,
	Query(params): Query<ReviewParams>,
) -> Result<Json<SpendingReview>, AppError> {
	if let Some(ref s) = params.start_date
		&& !s.trim().is_empty()
		&& !date_valid(s.trim())
	{
		return Err(AppError::bad_request("Enter a valid YYYY-MM-DD start date"));
	}
	if let Some(ref e) = params.end_date
		&& !e.trim().is_empty()
		&& !date_valid(e.trim())
	{
		return Err(AppError::bad_request("Enter a valid YYYY-MM-DD end date"));
	}
	if let (Some(s), Some(e)) = (params.start_date.as_deref(), params.end_date.as_deref()) {
		let s = s.trim();
		let e = e.trim();
		if !s.is_empty() && !e.is_empty() && s > e {
			return Err(AppError::bad_request("Start date cannot be after end date"));
		}
	}
	let review = review_service::get_spending_review(
		auth.db_ref(),
		&SpendingReviewQuery {
			category: params.category,
			start_date: params.start_date,
			end_date: params.end_date,
			payment_method: params.payment_method,
			currency: params.currency,
		},
	)?;
	Ok(Json(review))
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(budgets, create_budget))
		.routes(routes!(update_budget, delete_budget))
		.routes(routes!(budget_recap))
		.routes(routes!(carryover_budget))
		.routes(routes!(spending_review))
}
