use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
	pub host: String,
	pub port: u16,
	pub db_path: PathBuf,
	pub password_file: PathBuf,
	pub static_dir: Option<String>,
}

impl Config {
	pub fn from_env() -> Result<Self, String> {
		let host = std::env::var("HOST")
			.or_else(|_| std::env::var("IP"))
			.unwrap_or_else(|_| "127.0.0.1".to_string());
		let port = std::env::var("PORT")
			.ok()
			.and_then(|v| v.parse::<u16>().ok())
			.unwrap_or(8080);
		let db_path = std::env::var("DB_PATH")
			.map(PathBuf::from)
			.unwrap_or_else(|_| PathBuf::from("data/kinsena.db"));
		let password_file = std::env::var("KINSENA_PASSWORD_FILE")
			.map(PathBuf::from)
			.map_err(|_| "Set KINSENA_PASSWORD_FILE to a private passphrase file".to_string())?;
		let static_dir = std::env::var("STATIC_DIR").ok().filter(|s| !s.is_empty());

		Ok(Self {
			host,
			port,
			db_path,
			password_file,
			static_dir,
		})
	}

	pub fn socket_addr(&self) -> Result<SocketAddr, String> {
		let trimmed = self.host.trim().trim_start_matches('[').trim_end_matches(']');
		let ip: IpAddr = trimmed
			.parse()
			.map_err(|e| format!("Invalid HOST '{}': {e}", self.host))?;
		Ok(SocketAddr::new(ip, self.port))
	}
}
