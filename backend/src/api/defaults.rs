use crate::auth::AuthSession;
use crate::error::AppError;
use crate::services;
use crate::services::models::{
	CreateDestinationInput, CreateTemplateInput, Destination, TemplateItem, UpdateDestinationInput,
	UpdateTemplateInput,
};
use crate::state::AppState;
use axum::extract::{Path};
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
	auth: AuthSession,
) -> Result<Json<Vec<TemplateItem>>, AppError> {
	Ok(Json(services::list_templates(&auth.db)?))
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
	auth: AuthSession,
	Json(input): Json<CreateTemplateInput>,
) -> Result<(StatusCode, Json<TemplateItem>), AppError> {
	let created = services::create_template(&auth.db, input)?;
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
	auth: AuthSession,
) -> Result<Json<Vec<Destination>>, AppError> {
	Ok(Json(services::list_destinations(&auth.db)?))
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
	auth: AuthSession,
	Json(input): Json<CreateDestinationInput>,
) -> Result<(StatusCode, Json<Destination>), AppError> {
	let created = services::create_destination(&auth.db, input)?;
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
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<UpdateTemplateInput>,
) -> Result<Json<TemplateItem>, AppError> {
	Ok(Json(services::update_template(&auth.db, id, input)?))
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
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<Json<TemplateItem>, AppError> {
	Ok(Json(services::toggle_template_active(&auth.db, id)?))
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
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::archive_template(&auth.db, id)?;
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
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<UpdateDestinationInput>,
) -> Result<Json<Destination>, AppError> {
	Ok(Json(services::update_destination(&auth.db, id, input)?))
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
	auth: AuthSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	services::archive_destination(&auth.db, id)?;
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
