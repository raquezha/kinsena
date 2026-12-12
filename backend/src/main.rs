use kinsena_server::config::Config;
use kinsena_server::{build_app, init_state};

#[tokio::main]
async fn main() {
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
