use crate::auth::AuthSession;
use crate::error::AppError;
use crate::services;
use crate::services::models::{
	AddIncomeInput, ConfirmPaydayCurrencyInput, CreatePaydayInput, CreateRouteItemInput, Payday,
	PaydayDetail, ReorderItemsInput, RouteItem, UpdateIncomeBreakdownInput, UpdatePaydayInput,
};
use crate::state::AppState;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[derive(Deserialize, IntoParams)]
pub struct ListPaydaysQuery {
	pub closed: Option<bool>,
}

#[derive(Deserialize, IntoParams)]
pub struct HistorySummaryQuery {
	pub year: Option<i32>,
	pub currency: Option<String>,
}

#[utoipa::path(
	get,
	path = "/history/summary",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(HistorySummaryQuery),
	responses((status = 200, description = "Authoritative shared History summary", body = crate::services::history::HistorySummary))
)]
pub async fn history_summary(
	auth: AuthSession,
	Query(query): Query<HistorySummaryQuery>,
) -> Result<Json<crate::services::history::HistorySummary>, AppError> {
	Ok(Json(services::history::get_history_summary(
		&auth.db,
		query.year,
		query.currency.as_deref(),
	)?))
}

#[utoipa::path(
	get,
	path = "/paydays",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(ListPaydaysQuery),
	responses((status = 200, description = "List paydays", body = [Payday]))
)]
pub async fn list_paydays(
	auth: AuthSession,
	Query(query): Query<ListPaydaysQuery>,
) -> Result<Json<Vec<Payday>>, AppError> {
	Ok(Json(services::list_paydays(&auth.db, query.closed)?))
}

#[utoipa::path(
	post,
	path = "/paydays",
	tag = "paydays",
	security(("bearer_auth" = [])),
	request_body = CreatePaydayInput,
	responses((status = 201, description = "Created payday", body = Payday))
)]
pub async fn create_payday(
	auth: AuthSession,
	Json(input): Json<CreatePaydayInput>,
) -> Result<(StatusCode, Json<Payday>), AppError> {
	let created = services::create_payday(&auth.db, input)?;
	Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
	get,
	path = "/paydays/{id}",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	responses(
		(status = 200, description = "Payday detail with incomes, items, and summary", body = PaydayDetail),
		(status = 404, description = "Payday not found")
	)
)]
pub async fn get_payday(
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<Json<PaydayDetail>, AppError> {
	Ok(Json(services::get_payday_detail(&auth.db, id)?))
}

#[utoipa::path(
	post,
	path = "/paydays/{id}/incomes",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	request_body = AddIncomeInput,
	responses((status = 201, description = "Recorded money in", body = PaydayDetail))
)]
pub async fn add_income(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<AddIncomeInput>,
) -> Result<(StatusCode, Json<PaydayDetail>), AppError> {
	let detail = services::add_income(&auth.db, id, input)?;
	Ok((StatusCode::CREATED, Json(detail)))
}

#[utoipa::path(
	post,
	path = "/paydays/{id}/items",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	request_body = CreateRouteItemInput,
	responses((status = 201, description = "Added checklist item", body = RouteItem))
)]
pub async fn add_item(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<CreateRouteItemInput>,
) -> Result<(StatusCode, Json<RouteItem>), AppError> {
	let item = services::add_route_item(&auth.db, id, input)?;
	Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
	post,
	path = "/paydays/{id}/reorder",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	request_body = ReorderItemsInput,
	responses((status = 204, description = "Reordered open items"))
)]
pub async fn reorder_items(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<ReorderItemsInput>,
) -> Result<StatusCode, AppError> {
	services::reorder_items(&auth.db, id, &input.item_ids)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	post,
	path = "/paydays/{id}/sync-defaults",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	responses((status = 200, description = "Synced active defaults to payday", body = PaydayDetail))
)]
pub async fn sync_defaults(
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<Json<PaydayDetail>, AppError> {
	Ok(Json(services::sync_defaults_to_payday(&auth.db, id)?))
}

#[utoipa::path(
	post,
	path = "/paydays/{id}/finish",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	responses((status = 200, description = "Finished payday", body = Payday))
)]
pub async fn finish_payday(
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<Json<Payday>, AppError> {
	Ok(Json(services::finish_payday(&auth.db, id)?))
}

#[utoipa::path(
	patch,
	path = "/paydays/{id}",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	request_body = UpdatePaydayInput,
	responses((status = 200, description = "Updated payday", body = Payday))
)]
pub async fn update_payday(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<UpdatePaydayInput>,
) -> Result<Json<Payday>, AppError> {
	Ok(Json(services::update_payday(&auth.db, id, input)?))
}

#[utoipa::path(
	post,
	path = "/paydays/ensure-upcoming",
	tag = "paydays",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Ensure next 2 scheduled paydays exist", body = [Payday]))
)]
pub async fn ensure_upcoming(
	auth: AuthSession,
) -> Result<Json<Vec<Payday>>, AppError> {
	use crate::ports::{Clock, SystemClock};
	let clock = SystemClock::from_env();
	Ok(Json(services::ensure_upcoming_paydays(
		&auth.db,
		&clock.today_iso(),
	)?))
}

#[utoipa::path(
	post,
	path = "/paydays/{id}/reopen",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	responses((status = 200, description = "Reopened payday", body = Payday))
)]
pub async fn reopen_payday(
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<Json<Payday>, AppError> {
	Ok(Json(services::reopen_payday(&auth.db, id)?))
}

#[utoipa::path(
	delete,
	path = "/paydays/{id}",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	responses((status = 204, description = "Deleted custom payday"))
)]
pub async fn delete_payday(
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::delete_payday(&auth.db, id)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	patch,
	path = "/paydays/{id}/incomes/{income_id}",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(
		("id" = i64, Path, description = "Payday ID"),
		("income_id" = i64, Path, description = "Income ID")
	),
	request_body = UpdateIncomeBreakdownInput,
	responses((status = 200, description = "Updated payslip breakdown", body = PaydayDetail))
)]
pub async fn update_income_breakdown(
	auth: AuthSession,
	Path((id, income_id)): Path<(i64, i64)>,
	Json(input): Json<UpdateIncomeBreakdownInput>,
) -> Result<Json<PaydayDetail>, AppError> {
	Ok(Json(services::update_income_breakdown(
		&auth.db, id, income_id, input,
	)?))
}

#[utoipa::path(
	delete,
	path = "/paydays/{id}/incomes/{income_id}",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(
		("id" = i64, Path, description = "Payday ID"),
		("income_id" = i64, Path, description = "Income ID")
	),
	responses((status = 200, description = "Removed income entry", body = PaydayDetail))
)]
pub async fn remove_income(
	auth: AuthSession,
	Path((id, income_id)): Path<(i64, i64)>,
) -> Result<Json<PaydayDetail>, AppError> {
	Ok(Json(services::remove_income(&auth.db, id, income_id)?))
}

#[utoipa::path(
	post,
	path = "/paydays/{id}/confirm-currency",
	tag = "paydays",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Payday ID")),
	request_body = ConfirmPaydayCurrencyInput,
	responses((status = 200, description = "Confirmed payday currency", body = Payday))
)]
pub async fn confirm_payday_currency(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<ConfirmPaydayCurrencyInput>,
) -> Result<Json<Payday>, AppError> {
	Ok(Json(services::confirm_payday_currency(
		&auth.db,
		id,
		&input.currency,
	)?))
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(list_paydays, create_payday))
		.routes(routes!(history_summary))
		.routes(routes!(ensure_upcoming))
		.routes(routes!(get_payday, update_payday, delete_payday))
		.routes(routes!(add_income))
		.routes(routes!(update_income_breakdown, remove_income))
		.routes(routes!(add_item))
		.routes(routes!(reorder_items))
		.routes(routes!(sync_defaults))
		.routes(routes!(finish_payday))
		.routes(routes!(reopen_payday))
		.routes(routes!(confirm_payday_currency))
}
