use crate::auth::AuthSession;
use crate::icons::{BrandCatalog, BrandMatchResponse, BrandSearchHit, ResolvedBrandIcon};
use crate::state::AppState;
use axum::extract::Query;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

static CATALOG: LazyLock<BrandCatalog> = LazyLock::new(BrandCatalog::embedded);

#[derive(Deserialize, IntoParams)]
pub struct BrandMatchQuery {
	pub name: Option<String>,
}

#[derive(Deserialize, IntoParams)]
pub struct BrandSearchQuery {
	pub q: Option<String>,
	pub limit: Option<usize>,
}

#[derive(Serialize, ToSchema)]
pub struct BrandSearchResponse {
	pub results: Vec<BrandSearchHit>,
}

#[utoipa::path(
	get,
	path = "/icons/brand",
	tag = "defaults",
	security(("bearer_auth" = [])),
	params(BrandMatchQuery),
	responses((status = 200, description = "Resolve brand icon from item name", body = BrandMatchResponse))
)]
pub async fn match_brand(
	_auth: AuthSession,
	Query(query): Query<BrandMatchQuery>,
) -> Json<BrandMatchResponse> {
	let name = query.name.unwrap_or_default();
	Json(CATALOG.resolve(name.trim()))
}

#[utoipa::path(
	get,
	path = "/icons/search",
	tag = "defaults",
	security(("bearer_auth" = [])),
	params(BrandSearchQuery),
	responses((status = 200, description = "Search curated brand icons", body = BrandSearchResponse))
)]
pub async fn search_brands(
	_auth: AuthSession,
	Query(query): Query<BrandSearchQuery>,
) -> Json<BrandSearchResponse> {
	let q = query.q.unwrap_or_default();
	let limit = query.limit.unwrap_or(24).clamp(1, 48);
	Json(BrandSearchResponse {
		results: CATALOG.search(&q, limit),
	})
}

#[derive(Deserialize, ToSchema)]
pub struct BrandBatchRequest {
	pub names: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct BrandBatchResponse {
	pub icons: std::collections::HashMap<String, ResolvedBrandIcon>,
}

#[utoipa::path(
	post,
	path = "/icons/resolve",
	tag = "defaults",
	security(("bearer_auth" = [])),
	request_body = BrandBatchRequest,
	responses((status = 200, description = "Batch resolve brand icons", body = BrandBatchResponse))
)]
pub async fn resolve_brands_batch(
	_auth: AuthSession,
	Json(input): Json<BrandBatchRequest>,
) -> Json<BrandBatchResponse> {
	let mut icons = std::collections::HashMap::new();
	for name in input.names.into_iter().take(200) {
		let trimmed = name.trim().to_string();
		if trimmed.is_empty() || icons.contains_key(&trimmed) {
			continue;
		}
		if let Some(icon) = CATALOG.resolve(&trimmed).brand_icon {
			icons.insert(trimmed, icon);
		}
	}
	Json(BrandBatchResponse { icons })
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new()
		.routes(routes!(match_brand))
		.routes(routes!(search_brands))
		.routes(routes!(resolve_brands_batch))
}
