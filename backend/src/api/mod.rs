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
use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
	pub status: &'static str,
	pub version: &'static str,
	pub server_name: String,
	pub maintenance_mode: bool,
	pub demo_enabled: bool,
}

#[utoipa::path(
	get,
	path = "/health",
	tag = "system",
	responses(
		(status = 200, description = "Service is healthy", body = HealthResponse)
	)
)]
pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
	let (_, _, _, maintenance_mode) = state.auth.server_limits();
	Json(HealthResponse {
		status: "ok",
		version: env!("CARGO_PKG_VERSION"),
		server_name: state.auth.server_name(),
		maintenance_mode,
		demo_enabled: state.auth.demo_enabled(),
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
