use crate::{
	auth::AuthSession,
	domain::dates::is_valid_iso_date,
	error::AppError,
	services::{
		budgets::{
			self as budget_service, Budget, BudgetInput, BudgetRecap, CarryoverInput,
			CarryoverResult, ConfirmBudgetCurrencyInput,
		},
		spending::{self as review_service, SpendingReview, SpendingReviewQuery},
	},
	state::AppState,
};
use axum::{Json, extract::{Path, Query}, http::StatusCode};
use serde::Deserialize;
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

	async fn from_request_parts(
		parts: &mut axum::http::request::Parts,
		state: &AppState,
	) -> Result<Self, AppError> {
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

#[utoipa::path(
	get,
	path = "/spending/budgets",
	tag = "spending",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Spending budgets", body = [Budget]))
)]
pub async fn budgets(auth: SpendingSession) -> Result<Json<Vec<Budget>>, AppError> {
	Ok(Json(budget_service::list_budgets(auth.db_ref())?))
}

#[utoipa::path(
	post,
	path = "/spending/budgets",
	tag = "spending",
	security(("bearer_auth" = [])),
	request_body = BudgetInput,
	responses((status = 201, description = "Budget created"))
)]
pub async fn create_budget(
	auth: SpendingSession,
	Json(input): Json<BudgetInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
	let id = budget_service::create_budget(auth.db_ref(), &input)?;
	Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))))
}

#[utoipa::path(
	put,
	path = "/spending/budgets/{id}",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Budget ID")),
	request_body = BudgetInput,
	responses((status = 204, description = "Budget updated"))
)]
pub async fn update_budget(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<BudgetInput>,
) -> Result<StatusCode, AppError> {
	budget_service::update_budget(auth.db_ref(), id, &input)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	post,
	path = "/spending/budgets/{id}/confirm-currency",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Budget ID")),
	request_body = ConfirmBudgetCurrencyInput,
	responses(
		(status = 204, description = "Legacy budget currency confirmed"),
		(status = 400, description = "Invalid or already confirmed currency"),
		(status = 404, description = "Budget not found")
	)
)]
pub async fn confirm_budget_currency(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<ConfirmBudgetCurrencyInput>,
) -> Result<StatusCode, AppError> {
	budget_service::confirm_budget_currency(auth.db_ref(), id, &input)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	delete,
	path = "/spending/budgets/{id}",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Budget ID")),
	responses((status = 204, description = "Budget deleted; entries remain"))
)]
pub async fn delete_budget(
	auth: SpendingSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	budget_service::delete_budget(auth.db_ref(), id)?;
	Ok(StatusCode::NO_CONTENT)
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
	Ok(Json(budget_service::get_budget_recap(auth.db_ref(), id)?))
}

#[utoipa::path(
	post,
	path = "/spending/budgets/{id}/carryover",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Source budget ID")),
	request_body = CarryoverInput,
	responses(
		(status = 200, description = "Carryover added to target budget (never recorded as income)", body = CarryoverResult),
		(status = 400, description = "Invalid carryover target, unconfirmed currency, mismatch, or amount")
	)
)]
pub async fn carryover_budget(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<CarryoverInput>,
) -> Result<Json<CarryoverResult>, AppError> {
	Ok(Json(budget_service::carryover_budget(auth.db_ref(), id, &input)?))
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
		&& !is_valid_iso_date(s.trim())
	{
		return Err(AppError::bad_request("Enter a valid YYYY-MM-DD start date"));
	}
	if let Some(ref e) = params.end_date
		&& !e.trim().is_empty()
		&& !is_valid_iso_date(e.trim())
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
		.routes(routes!(confirm_budget_currency))
		.routes(routes!(budget_recap))
		.routes(routes!(carryover_budget))
		.routes(routes!(spending_review))
}
