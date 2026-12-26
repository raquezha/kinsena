use crate::auth::AuthService;
use crate::db::Db;
use std::path::PathBuf;
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct AppState {
	pub db: Db,
	pub auth: AuthService,
	pub db_path: PathBuf,
	pub sync_events: broadcast::Sender<(String, String)>,
}
