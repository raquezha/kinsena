use crate::auth::AuthSession;
use crate::error::AppError;
use crate::services;
use crate::services::models::{
	ActivityEvent, CreateHolidayInput, Holiday, PayDateOverride, SetPayOverrideInput, Settings,
	UpdateSettingsInput,
};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[derive(Deserialize, IntoParams)]
pub struct ActivityQuery {
	pub limit: Option<i64>,
}

#[derive(Deserialize, IntoParams)]
pub struct HolidayQuery {
	pub year: Option<i32>,
}

#[utoipa::path(
	get,
	path = "/settings",
	tag = "settings",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Current settings", body = Settings))
)]
pub async fn get_settings(
	_auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<Settings>, AppError> {
	Ok(Json(services::get_settings(&state.db)?))
}

#[utoipa::path(
	patch,
	path = "/settings",
	tag = "settings",
	security(("bearer_auth" = [])),
	request_body = UpdateSettingsInput,
	responses((status = 200, description = "Updated settings", body = Settings))
)]
pub async fn update_settings(
	_auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<UpdateSettingsInput>,
) -> Result<Json<Settings>, AppError> {
	Ok(Json(services::update_settings(&state.db, input)?))
}

#[utoipa::path(
	get,
	path = "/holidays",
	tag = "settings",
	security(("bearer_auth" = [])),
	params(HolidayQuery),
	responses((status = 200, description = "List holidays", body = [Holiday]))
)]
pub async fn list_holidays(
	_auth: AuthSession,
	State(state): State<AppState>,
	Query(query): Query<HolidayQuery>,
) -> Result<Json<Vec<Holiday>>, AppError> {
	Ok(Json(services::list_holidays_for_year(&state.db, query.year)?))
}

#[utoipa::path(
	post,
	path = "/holidays",
	tag = "settings",
	security(("bearer_auth" = [])),
	request_body = CreateHolidayInput,
	responses((status = 201, description = "Added holiday", body = Holiday))
)]
pub async fn add_holiday(
	_auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<CreateHolidayInput>,
) -> Result<(StatusCode, Json<Holiday>), AppError> {
	let created = services::add_holiday(&state.db, input)?;
	Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
	get,
	path = "/feed",
	tag = "history",
	security(("bearer_auth" = [])),
	params(ActivityQuery),
	responses((status = 200, description = "Newest-first activity log (blocker-safe alias for /activity)", body = [ActivityEvent]))
)]
pub async fn list_feed(
	_auth: AuthSession,
	State(state): State<AppState>,
	Query(query): Query<ActivityQuery>,
) -> Result<Json<Vec<ActivityEvent>>, AppError> {
	Ok(Json(services::list_activity(
		&state.db,
		query.limit.unwrap_or(100),
	)?))
}

#[utoipa::path(
	get,
	path = "/activity",
	tag = "history",
	security(("bearer_auth" = [])),
	params(ActivityQuery),
	responses((status = 200, description = "Newest-first activity log", body = [ActivityEvent]))
)]
pub async fn list_activity(
	_auth: AuthSession,
	State(state): State<AppState>,
	Query(query): Query<ActivityQuery>,
) -> Result<Json<Vec<ActivityEvent>>, AppError> {
	Ok(Json(services::list_activity(
		&state.db,
		query.limit.unwrap_or(100),
	)?))
}

#[utoipa::path(
	delete,
	path = "/holidays/{id}",
	tag = "settings",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Holiday ID")),
	responses((status = 204, description = "Deleted holiday"))
)]
pub async fn delete_holiday(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::remove_holiday(&state.db, id)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	get,
	path = "/pay-overrides",
	tag = "settings",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "List pay-date overrides", body = [PayDateOverride]))
)]
pub async fn list_pay_overrides(
	_auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<Vec<PayDateOverride>>, AppError> {
	Ok(Json(services::list_pay_overrides(&state.db)?))
}

#[utoipa::path(
	put,
	path = "/pay-overrides",
	tag = "settings",
	security(("bearer_auth" = [])),
	request_body = SetPayOverrideInput,
	responses((status = 200, description = "Set pay-date override", body = PayDateOverride))
)]
pub async fn set_pay_override(
	_auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<SetPayOverrideInput>,
) -> Result<Json<PayDateOverride>, AppError> {
	Ok(Json(services::set_pay_override(&state.db, input)?))
}

#[utoipa::path(
	delete,
	path = "/pay-overrides/{scheduled_date}",
	tag = "settings",
	security(("bearer_auth" = [])),
	params(("scheduled_date" = String, Path, description = "Scheduled YYYY-MM-DD date")),
	responses((status = 204, description = "Cleared pay-date override"))
)]
pub async fn delete_pay_override(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(scheduled_date): Path<String>,
) -> Result<StatusCode, AppError> {
	services::clear_pay_override(&state.db, &scheduled_date)?;
	Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(get_settings, update_settings))
		.routes(routes!(list_holidays, add_holiday))
		.routes(routes!(delete_holiday))
		.routes(routes!(list_pay_overrides, set_pay_override))
		.routes(routes!(delete_pay_override))
		.routes(routes!(list_activity))
		.routes(routes!(list_feed))
}
