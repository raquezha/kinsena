pub mod auth;
pub mod defaults;
pub mod icons;
pub mod items;
pub mod paydays;
pub mod settings;
pub mod sync;
pub mod spending;
pub mod transactions;
pub mod users;

use crate::state::AppState;
use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[derive(Serialize, ToSchema)]
pub struct HealthResponse {
	pub status: &'static str,
	pub version: &'static str,
}

#[utoipa::path(
	get,
	path = "/health",
	tag = "system",
	responses(
		(status = 200, description = "Service is healthy", body = HealthResponse)
	)
)]
pub async fn health() -> Json<HealthResponse> {
	Json(HealthResponse {
		status: "ok",
		version: env!("CARGO_PKG_VERSION"),
	})
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(health))
		.merge(auth::router())
		.merge(paydays::router())
		.merge(items::router())
		.merge(defaults::router())
		.merge(icons::router())
		.merge(settings::router())
		.merge(sync::router())
		.merge(spending::router())
		.merge(transactions::router())
		.merge(users::router())
}
