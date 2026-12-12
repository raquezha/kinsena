use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
	pub error: String,
}

#[derive(Debug)]
pub struct AppError {
	pub status: StatusCode,
	pub message: String,
}

impl AppError {
	pub fn bad_request(msg: impl Into<String>) -> Self {
		Self {
			status: StatusCode::BAD_REQUEST,
			message: msg.into(),
		}
	}

	pub fn unauthorized(msg: impl Into<String>) -> Self {
		Self {
			status: StatusCode::UNAUTHORIZED,
			message: msg.into(),
		}
	}

	pub fn not_found(msg: impl Into<String>) -> Self {
		Self {
			status: StatusCode::NOT_FOUND,
			message: msg.into(),
		}
	}

	pub fn too_many_requests(msg: impl Into<String>) -> Self {
		Self {
			status: StatusCode::TOO_MANY_REQUESTS,
			message: msg.into(),
		}
	}

	pub fn internal(msg: impl Into<String>) -> Self {
		Self {
			status: StatusCode::INTERNAL_SERVER_ERROR,
			message: msg.into(),
		}
	}
}

impl IntoResponse for AppError {
	fn into_response(self) -> Response {
		(self.status, Json(ErrorBody { error: self.message })).into_response()
	}
}
