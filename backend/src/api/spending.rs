use crate::{
	auth::AuthSession,
	domain::dates::is_valid_iso_date,
	error::AppError,
	services::{
		budgets::{
			self as budget_service, Budget, BudgetInput, BudgetRecap, CarryoverInput,
			CarryoverResult, ConfirmBudgetCurrencyInput,
		},
		purchase_groups::{
			self as pg_service, CategorySummary, CreatePurchaseGroupInput, GroupItemInput,
			MergeCategoryInput, MergeCategoryResult, PaymentMethodSummary,
			PaymentMethodToggleInput, PurchaseGroup, PurchaseGroupReceiptMeta,
			RenameCategoryInput, RenameCategoryResult, SpendingSuggestions,
			UpdatePurchaseGroupInput, UploadReceiptInput,
		},
		spending::{self as review_service, SpendingReview, SpendingReviewQuery},
	},
	state::AppState,
};
use axum::{
	Json,
	extract::{Path, Query},
	http::{HeaderValue, StatusCode, header},
	response::Response,
};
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

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct SearchQueryParams {
	pub q: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMethodParams {
	#[serde(default)]
	pub include_retired: bool,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct DeleteGroupParams {
	#[serde(default = "default_true")]
	pub delete_items: bool,
}

fn default_true() -> bool {
	true
}

#[utoipa::path(
	get,
	path = "/spending/categories",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(SearchQueryParams),
	responses((status = 200, description = "Used Spending categories sorted by recency", body = [CategorySummary]))
)]
pub async fn list_categories(
	auth: SpendingSession,
	Query(params): Query<SearchQueryParams>,
) -> Result<Json<Vec<CategorySummary>>, AppError> {
	Ok(Json(pg_service::list_categories(
		auth.db_ref(),
		params.q.as_deref(),
	)?))
}

#[utoipa::path(
	post,
	path = "/spending/categories/rename",
	tag = "spending",
	security(("bearer_auth" = [])),
	request_body = RenameCategoryInput,
	responses(
		(status = 200, description = "Category renamed across active Spending entries", body = RenameCategoryResult),
		(status = 409, description = "Target category already exists; use merge instead")
	)
)]
pub async fn rename_category(
	auth: SpendingSession,
	Json(input): Json<RenameCategoryInput>,
) -> Result<Json<RenameCategoryResult>, AppError> {
	Ok(Json(pg_service::rename_category(auth.db_ref(), &input)?))
}

#[utoipa::path(
	post,
	path = "/spending/categories/merge",
	tag = "spending",
	security(("bearer_auth" = [])),
	request_body = MergeCategoryInput,
	responses((status = 200, description = "Source category merged into target", body = MergeCategoryResult))
)]
pub async fn merge_categories(
	auth: SpendingSession,
	Json(input): Json<MergeCategoryInput>,
) -> Result<Json<MergeCategoryResult>, AppError> {
	Ok(Json(pg_service::merge_categories(auth.db_ref(), &input)?))
}

#[utoipa::path(
	get,
	path = "/spending/suggestions",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(SearchQueryParams),
	responses((status = 200, description = "Recently used categories, merchants, and payment methods", body = SpendingSuggestions))
)]
pub async fn suggestions(
	auth: SpendingSession,
	Query(params): Query<SearchQueryParams>,
) -> Result<Json<SpendingSuggestions>, AppError> {
	Ok(Json(pg_service::get_suggestions(
		auth.db_ref(),
		params.q.as_deref(),
	)?))
}

#[utoipa::path(
	get,
	path = "/spending/payment-methods",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(PaymentMethodParams),
	responses((status = 200, description = "Recorded payment method history", body = [PaymentMethodSummary]))
)]
pub async fn list_payment_methods(
	auth: SpendingSession,
	Query(params): Query<PaymentMethodParams>,
) -> Result<Json<Vec<PaymentMethodSummary>>, AppError> {
	Ok(Json(pg_service::list_payment_methods(
		auth.db_ref(),
		params.include_retired,
	)?))
}

#[utoipa::path(
	post,
	path = "/spending/payment-methods/retire",
	tag = "spending",
	security(("bearer_auth" = [])),
	request_body = PaymentMethodToggleInput,
	responses((status = 204, description = "Payment method hidden from future suggestions; history preserved"))
)]
pub async fn retire_payment_method(
	auth: SpendingSession,
	Json(input): Json<PaymentMethodToggleInput>,
) -> Result<StatusCode, AppError> {
	pg_service::retire_payment_method(auth.db_ref(), &input.name)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	post,
	path = "/spending/payment-methods/restore",
	tag = "spending",
	security(("bearer_auth" = [])),
	request_body = PaymentMethodToggleInput,
	responses((status = 204, description = "Payment method restored to suggestions"))
)]
pub async fn restore_payment_method(
	auth: SpendingSession,
	Json(input): Json<PaymentMethodToggleInput>,
) -> Result<StatusCode, AppError> {
	pg_service::restore_payment_method(auth.db_ref(), &input.name)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	get,
	path = "/spending/groups",
	tag = "spending",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Grouped purchases", body = [PurchaseGroup]))
)]
pub async fn list_groups(auth: SpendingSession) -> Result<Json<Vec<PurchaseGroup>>, AppError> {
	Ok(Json(pg_service::list_groups(auth.db_ref())?))
}

#[utoipa::path(
	post,
	path = "/spending/groups",
	tag = "spending",
	security(("bearer_auth" = [])),
	request_body = CreatePurchaseGroupInput,
	responses((status = 201, description = "Purchase group created", body = PurchaseGroup))
)]
pub async fn create_group(
	auth: SpendingSession,
	Json(input): Json<CreatePurchaseGroupInput>,
) -> Result<(StatusCode, Json<PurchaseGroup>), AppError> {
	let group = pg_service::create_group(auth.db_ref(), &input)?;
	Ok((StatusCode::CREATED, Json(group)))
}

#[utoipa::path(
	get,
	path = "/spending/groups/{id}",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Purchase group ID")),
	responses((status = 200, description = "Purchase group detail", body = PurchaseGroup))
)]
pub async fn get_group(
	auth: SpendingSession,
	Path(id): Path<i64>,
) -> Result<Json<PurchaseGroup>, AppError> {
	Ok(Json(pg_service::get_group(auth.db_ref(), id)?))
}

#[utoipa::path(
	put,
	path = "/spending/groups/{id}",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Purchase group ID")),
	request_body = UpdatePurchaseGroupInput,
	responses((status = 200, description = "Purchase group updated", body = PurchaseGroup))
)]
pub async fn update_group(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<UpdatePurchaseGroupInput>,
) -> Result<Json<PurchaseGroup>, AppError> {
	Ok(Json(pg_service::update_group(auth.db_ref(), id, &input)?))
}

#[utoipa::path(
	delete,
	path = "/spending/groups/{id}",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Purchase group ID"), DeleteGroupParams),
	responses((status = 204, description = "Purchase group deleted"))
)]
pub async fn delete_group(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Query(params): Query<DeleteGroupParams>,
) -> Result<StatusCode, AppError> {
	pg_service::delete_group(auth.db_ref(), id, params.delete_items)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	post,
	path = "/spending/groups/{id}/items",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Purchase group ID")),
	request_body = GroupItemInput,
	responses((status = 201, description = "Item added to purchase group", body = PurchaseGroup))
)]
pub async fn add_group_item(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<GroupItemInput>,
) -> Result<(StatusCode, Json<PurchaseGroup>), AppError> {
	let group = pg_service::add_group_item(auth.db_ref(), id, &input)?;
	Ok((StatusCode::CREATED, Json(group)))
}

#[utoipa::path(
	post,
	path = "/spending/groups/{id}/receipt",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Purchase group ID")),
	request_body = UploadReceiptInput,
	responses((status = 200, description = "Private receipt attached", body = PurchaseGroupReceiptMeta))
)]
pub async fn upload_receipt(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<UploadReceiptInput>,
) -> Result<Json<PurchaseGroupReceiptMeta>, AppError> {
	Ok(Json(pg_service::upload_receipt(auth.db_ref(), id, &input)?))
}

#[utoipa::path(
	get,
	path = "/spending/groups/{id}/receipt",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Purchase group ID")),
	responses((status = 200, description = "Private receipt bytes"))
)]
pub async fn get_receipt(
	auth: SpendingSession,
	Path(id): Path<i64>,
) -> Result<Response, AppError> {
	let (filename, mime, data) = pg_service::get_receipt(auth.db_ref(), id)?;
	let mut res = Response::new(axum::body::Body::from(data));
	if let Ok(ct) = HeaderValue::from_str(&mime) {
		res.headers_mut().insert(header::CONTENT_TYPE, ct);
	}
	let disp = format!("attachment; filename=\"{filename}\"");
	if let Ok(cd) = HeaderValue::from_str(&disp) {
		res.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
	}
	res.headers_mut().insert(
		header::X_CONTENT_TYPE_OPTIONS,
		HeaderValue::from_static("nosniff"),
	);
	Ok(res)
}

#[utoipa::path(
	delete,
	path = "/spending/groups/{id}/receipt",
	tag = "spending",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Purchase group ID")),
	responses((status = 204, description = "Receipt removed"))
)]
pub async fn delete_receipt(
	auth: SpendingSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	pg_service::delete_receipt(auth.db_ref(), id)?;
	Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(budgets, create_budget))
		.routes(routes!(update_budget, delete_budget))
		.routes(routes!(confirm_budget_currency))
		.routes(routes!(budget_recap))
		.routes(routes!(carryover_budget))
		.routes(routes!(spending_review))
		.routes(routes!(list_categories))
		.routes(routes!(rename_category))
		.routes(routes!(merge_categories))
		.routes(routes!(suggestions))
		.routes(routes!(list_payment_methods))
		.routes(routes!(retire_payment_method))
		.routes(routes!(restore_payment_method))
		.routes(routes!(list_groups, create_group))
		.routes(routes!(get_group, update_group, delete_group))
		.routes(routes!(add_group_item))
		.routes(routes!(upload_receipt, get_receipt, delete_receipt))
}
