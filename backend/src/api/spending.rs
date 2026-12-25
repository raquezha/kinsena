use crate::{
	auth::{AuthSession, now_ms},
	error::AppError,
	state::AppState,
};
use axum::{Json, extract::Path, http::StatusCode};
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
              AND t.route_item_id IS NULL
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
pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(budgets, create_budget))
		.routes(routes!(update_budget, delete_budget))
}
