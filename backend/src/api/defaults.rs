use crate::auth::AuthSession;
use crate::error::AppError;
use crate::services;
use crate::services::models::{
	CreateDestinationInput, CreateTemplateInput, Destination, TemplateItem, UpdateDestinationInput,
	UpdateTemplateInput,
};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[utoipa::path(
	get,
	path = "/defaults",
	tag = "defaults",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "List recurring templates", body = [TemplateItem]))
)]
pub async fn list_defaults(
	_auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<Vec<TemplateItem>>, AppError> {
	Ok(Json(services::list_templates(&state.db)?))
}

#[utoipa::path(
	post,
	path = "/defaults",
	tag = "defaults",
	security(("bearer_auth" = [])),
	request_body = CreateTemplateInput,
	responses((status = 201, description = "Created recurring template", body = TemplateItem))
)]
pub async fn create_default(
	_auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<CreateTemplateInput>,
) -> Result<(StatusCode, Json<TemplateItem>), AppError> {
	let created = services::create_template(&state.db, input)?;
	Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
	get,
	path = "/destinations",
	tag = "defaults",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "List accounts and billers", body = [Destination]))
)]
pub async fn list_destinations(
	_auth: AuthSession,
	State(state): State<AppState>,
) -> Result<Json<Vec<Destination>>, AppError> {
	Ok(Json(services::list_destinations(&state.db)?))
}

#[utoipa::path(
	post,
	path = "/destinations",
	tag = "defaults",
	security(("bearer_auth" = [])),
	request_body = CreateDestinationInput,
	responses((status = 201, description = "Created destination", body = Destination))
)]
pub async fn create_destination(
	_auth: AuthSession,
	State(state): State<AppState>,
	Json(input): Json<CreateDestinationInput>,
) -> Result<(StatusCode, Json<Destination>), AppError> {
	let created = services::create_destination(&state.db, input)?;
	Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
	patch,
	path = "/defaults/{id}",
	tag = "defaults",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Template ID")),
	request_body = UpdateTemplateInput,
	responses((status = 200, description = "Updated recurring template", body = TemplateItem))
)]
pub async fn update_default(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
	Json(input): Json<UpdateTemplateInput>,
) -> Result<Json<TemplateItem>, AppError> {
	Ok(Json(services::update_template(&state.db, id, input)?))
}

#[utoipa::path(
	post,
	path = "/defaults/{id}/toggle-active",
	tag = "defaults",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Template ID")),
	responses((status = 200, description = "Toggled active state", body = TemplateItem))
)]
pub async fn toggle_default_active(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
) -> Result<Json<TemplateItem>, AppError> {
	Ok(Json(services::toggle_template_active(&state.db, id)?))
}

#[utoipa::path(
	delete,
	path = "/defaults/{id}",
	tag = "defaults",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Template ID")),
	responses((status = 204, description = "Archived template"))
)]
pub async fn delete_default(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::archive_template(&state.db, id)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	patch,
	path = "/destinations/{id}",
	tag = "defaults",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Destination ID")),
	request_body = UpdateDestinationInput,
	responses((status = 200, description = "Updated destination", body = Destination))
)]
pub async fn update_destination(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
	Json(input): Json<UpdateDestinationInput>,
) -> Result<Json<Destination>, AppError> {
	Ok(Json(services::update_destination(&state.db, id, input)?))
}

#[utoipa::path(
	delete,
	path = "/destinations/{id}",
	tag = "defaults",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Destination ID")),
	responses((status = 204, description = "Archived destination"))
)]
pub async fn delete_destination(
	_auth: AuthSession,
	State(state): State<AppState>,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::archive_destination(&state.db, id)?;
	Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(list_defaults, create_default))
		.routes(routes!(update_default, delete_default))
		.routes(routes!(toggle_default_active))
		.routes(routes!(list_destinations, create_destination))
		.routes(routes!(update_destination, delete_destination))
}
