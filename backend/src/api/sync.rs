use crate::auth::AuthSession;
use crate::state::AppState;
use axum::extract::{Query, State};
use serde::Deserialize;
use std::convert::Infallible;
use axum::response::sse::{Event, KeepAlive, Sse};
use tokio_stream::wrappers::{BroadcastStream, IntervalStream};
use tokio_stream::{StreamExt, wrappers::errors::BroadcastStreamRecvError};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[derive(Deserialize)]
pub struct SyncQuery {
	client: Option<String>,
}

#[utoipa::path(
	get,
	path = "/sync/events",
	tag = "system",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Live change notifications"))
)]
pub async fn events(
	auth: AuthSession,
	State(state): State<AppState>,
	Query(query): Query<SyncQuery>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
	let client = query.client.unwrap_or_default();
	let workspace = auth.workspace.clone();
	let changes = BroadcastStream::new(state.sync_events.subscribe()).filter_map(move |message| {
		match message {
			Ok((scope, origin)) if scope == workspace && (client.is_empty() || origin != client) => Some(Some(Event::default().event("changed").data("1"))),
			Ok(_) => None,
			Err(BroadcastStreamRecvError::Lagged(_)) => None,
		}
	});
	let checks = IntervalStream::new(tokio::time::interval(std::time::Duration::from_secs(15)))
		.map(|_| None);
	let stream = changes.merge(checks)
		.take_while(move |_| state.auth.is_valid_session(&auth.token))
		.filter_map(|event| event.map(Ok));
	Sse::new(stream).keep_alive(KeepAlive::default())
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new().routes(routes!(events))
}
