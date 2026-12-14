use crate::auth::AuthSession;
use crate::state::AppState;
use axum::extract::State;
use std::convert::Infallible;
use axum::response::sse::{Event, KeepAlive, Sse};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{StreamExt, wrappers::errors::BroadcastStreamRecvError};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

#[utoipa::path(
	get,
	path = "/sync/events",
	tag = "system",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Live change notifications"))
)]
pub async fn events(
	_auth: AuthSession,
	State(state): State<AppState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
	let stream = BroadcastStream::new(state.sync_events.subscribe()).filter_map(|message| match message {
		Ok(()) | Err(BroadcastStreamRecvError::Lagged(_)) => {
			Some(Ok(Event::default().event("changed").data("1")))
		}
	});
	Sse::new(stream).keep_alive(KeepAlive::default())
}

pub fn router() -> OpenApiRouter<AppState> {
	OpenApiRouter::new().routes(routes!(events))
}
