use crate::auth::AuthSession;
use crate::error::AppError;
use crate::services;
use crate::services::models::{DecideItemInput, RouteItem, SetDoneInput, UpdateRouteItemInput};
use crate::state::AppState;
use axum::extract::Path;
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
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<DecideItemInput>,
) -> Result<Json<RouteItem>, AppError> {
	Ok(Json(services::decide_route_item(&auth.db, id, input)?))
}

#[utoipa::path(
	put,
	path = "/items/{id}/done",
	tag = "items",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	request_body = SetDoneInput,
	responses(
		(status = 200, description = "Current item, including a repeated confirmation", body = RouteItem),
		(status = 409, description = "Item changed. Refresh before confirming again.")
	)
)]
pub async fn set_done(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<SetDoneInput>,
) -> Result<Json<RouteItem>, AppError> {
	Ok(Json(services::set_item_done(&auth.db, id, input)?))
}

/// Legacy toggle for existing clients. Use PUT /items/{id}/done for retry safety.
#[utoipa::path(
	post,
	path = "/items/{id}/toggle-done",
	tag = "items",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	responses((status = 200, description = "Toggled done state", body = RouteItem))
)]
pub async fn toggle_done(
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<Json<RouteItem>, AppError> {
	Ok(Json(services::toggle_item_done(&auth.db, id)?))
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
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<UpdateRouteItemInput>,
) -> Result<Json<RouteItem>, AppError> {
	Ok(Json(services::update_route_item(&auth.db, id, input)?))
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
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::remove_route_item(&auth.db, id)?;
	Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(decide_item))
		.routes(routes!(set_done))
		.routes(routes!(toggle_done))
		.routes(routes!(update_item, delete_item))
}
