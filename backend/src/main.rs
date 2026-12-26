use kinsena_server::config::Config;
use kinsena_server::db::backup;
use kinsena_server::{build_app, init_state};
use std::path::PathBuf;

#[tokio::main]
async fn main() {
	let args: Vec<String> = std::env::args().collect();
	if args.len() >= 3 && args[1] == "--backup" {
		let db_path = std::env::var("DB_PATH")
			.map(PathBuf::from)
			.unwrap_or_else(|_| PathBuf::from("data/kinsena.db"));
		let dest = PathBuf::from(&args[2]);
		match backup::create_backup(&db_path, &dest) {
			Ok(path) => {
				println!("Backup written to {}", path.display());
				return;
			}
			Err(err) => {
				eprintln!("Backup failed: {err}");
				std::process::exit(1);
			}
		}
	}
	if args.len() >= 3 && args[1] == "--restore" {
		let db_path = std::env::var("DB_PATH")
			.map(PathBuf::from)
			.unwrap_or_else(|_| PathBuf::from("data/kinsena.db"));
		let src = PathBuf::from(&args[2]);
		match backup::restore_backup(&src, &db_path) {
			Ok(()) => {
				println!("Restored {} from {}", db_path.display(), src.display());
				return;
			}
			Err(err) => {
				eprintln!("Restore failed: {err}");
				std::process::exit(1);
			}
		}
	}

	let config = Config::from_env().unwrap_or_else(|err| {
		eprintln!("Configuration error: {err}");
		std::process::exit(1);
	});
	let addr = config.socket_addr().unwrap_or_else(|err| {
		eprintln!("{err}");
		std::process::exit(1);
	});
	let state = init_state(&config).unwrap_or_else(|err| {
		eprintln!("Startup error: {err}");
		std::process::exit(1);
	});

	let app = build_app(state, config.static_dir.as_deref());
	let listener = tokio::net::TcpListener::bind(addr)
		.await
		.unwrap_or_else(|err| {
			eprintln!("Failed to bind {addr}: {err}");
			std::process::exit(1);
		});

	println!("Kinsena Rust server listening on http://{addr}");
	axum::serve(listener, app).await.unwrap();
}
