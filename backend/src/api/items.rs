use crate::auth::AuthSession;
use crate::error::AppError;
use crate::services;
use crate::services::models::{DecideItemInput, RouteItem, UpdateRouteItemInput};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[utoipa::path(
	post,
	path = "/items/{id}/decide",
	tag = "items",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	request_body = DecideItemInput,
	responses((status = 200, description = "Updated decision", body = RouteItem))
)]
pub async fn decide_item(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
	Json(input): Json<DecideItemInput>,
) -> Result<Json<RouteItem>, AppError> {
	Ok(Json(services::decide_route_item(&state.db, id, input)?))
}

#[utoipa::path(
	post,
	path = "/items/{id}/toggle-done",
	tag = "items",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	responses((status = 200, description = "Toggled done state", body = RouteItem))
)]
pub async fn toggle_done(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
) -> Result<Json<RouteItem>, AppError> {
	Ok(Json(services::toggle_item_done(&state.db, id)?))
}

#[utoipa::path(
	patch,
	path = "/items/{id}",
	tag = "items",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	request_body = UpdateRouteItemInput,
	responses((status = 200, description = "Updated route item", body = RouteItem))
)]
pub async fn update_item(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
	Json(input): Json<UpdateRouteItemInput>,
) -> Result<Json<RouteItem>, AppError> {
	Ok(Json(services::update_route_item(&state.db, id, input)?))
}

#[utoipa::path(
	delete,
	path = "/items/{id}",
	tag = "items",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	responses((status = 204, description = "Deleted route item"))
)]
pub async fn delete_item(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::remove_route_item(&state.db, id)?;
	Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(decide_item))
		.routes(routes!(toggle_done))
		.routes(routes!(update_item, delete_item))
}
