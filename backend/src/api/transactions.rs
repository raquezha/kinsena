use crate::{
	api::spending::SpendingSession,
	auth::AuthSession,
	error::AppError,
	services::transactions::{
		self, BillPaymentInput, LinkTransactionInput, Transaction, TransactionInput,
		UndoBillPaymentInput,
	},
};
use axum::{Json, extract::Path, http::StatusCode};
use utoipa_axum::{router::OpenApiRouter, routes};

#[utoipa::path(
	get,
	path = "/transactions",
	tag = "transactions",
	security(("bearer_auth" = [])),
	responses((status = 200, description = "Active transactions", body = [Transaction]))
)]
pub async fn list_transactions(auth: SpendingSession) -> Result<Json<Vec<Transaction>>, AppError> {
	Ok(Json(transactions::list_transactions(auth.db_ref())?))
}

#[utoipa::path(
	post,
	path = "/transactions",
	tag = "transactions",
	security(("bearer_auth" = [])),
	request_body = TransactionInput,
	responses((status = 201, description = "Created transaction", body = Transaction))
)]
pub async fn create_transaction(
	auth: SpendingSession,
	Json(input): Json<TransactionInput>,
) -> Result<(StatusCode, Json<Transaction>), AppError> {
	Ok((
		StatusCode::CREATED,
		Json(transactions::create_transaction(auth.db_ref(), &input)?),
	))
}

#[utoipa::path(
	put,
	path = "/transactions/{id}",
	tag = "transactions",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Transaction ID")),
	request_body = TransactionInput,
	responses((status = 200, description = "Updated transaction", body = Transaction))
)]
pub async fn update_transaction(
	auth: SpendingSession,
	Path(id): Path<i64>,
	Json(input): Json<TransactionInput>,
) -> Result<Json<Transaction>, AppError> {
	Ok(Json(transactions::update_transaction(auth.db_ref(), id, &input)?))
}

#[utoipa::path(
	delete,
	path = "/transactions/{id}",
	tag = "transactions",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Transaction ID")),
	responses((status = 204, description = "Soft-deleted transaction"))
)]
pub async fn delete_transaction(
	auth: SpendingSession,
	Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
	transactions::delete_transaction(auth.db_ref(), id)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	post,
	path = "/items/{id}/pay",
	tag = "transactions",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	request_body = BillPaymentInput,
	responses((status = 200, description = "Bill marked paid with optional linked transaction", body = Option<Transaction>))
)]
pub async fn pay_item(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<BillPaymentInput>,
) -> Result<Json<Option<Transaction>>, AppError> {
	Ok(Json(transactions::record_bill_payment(&auth.db, id, &input)?))
}

#[utoipa::path(
	post,
	path = "/items/{id}/undo-pay",
	tag = "transactions",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	request_body = UndoBillPaymentInput,
	responses((status = 204, description = "Bill unmarked and linked transaction removed or detached"))
)]
pub async fn undo_pay_item(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<UndoBillPaymentInput>,
) -> Result<StatusCode, AppError> {
	transactions::undo_bill_payment(&auth.db, id, &input)?;
	Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
	post,
	path = "/items/{id}/link-transaction",
	tag = "transactions",
	security(("bearer_auth" = [])),
	params(("id" = i64, Path, description = "Route item ID")),
	request_body = LinkTransactionInput,
	responses((status = 200, description = "Existing expense linked to route item", body = Transaction))
)]
pub async fn link_transaction(
	auth: AuthSession,
	Path(id): Path<i64>,
	Json(input): Json<LinkTransactionInput>,
) -> Result<Json<Transaction>, AppError> {
	Ok(Json(transactions::link_transaction_to_item(&auth.db, id, &input)?))
}

pub fn router() -> OpenApiRouter<crate::state::AppState> {
	OpenApiRouter::new()
		.routes(routes!(list_transactions, create_transaction))
		.routes(routes!(update_transaction, delete_transaction))
		.routes(routes!(pay_item))
		.routes(routes!(undo_pay_item))
		.routes(routes!(link_transaction))
}
