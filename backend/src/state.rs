use crate::auth::AuthService;
use crate::db::Db;

#[derive(Clone)]
pub struct AppState {
	pub db: Db,
	pub auth: AuthService,
}
