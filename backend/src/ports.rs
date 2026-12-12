use chrono::{DateTime, NaiveDateTime, Utc};
use std::time::{SystemTime, UNIX_EPOCH};

/// Clean Architecture Port for time access (Dependency Inversion Principle).
/// Production uses `SystemClock`; tests and Playwright fixtures use `FixedClock` or `KINSENA_FAKE_NOW`.
pub trait Clock: Send + Sync {
	fn now_ms(&self) -> i64;
	fn today_iso(&self) -> String;
}

#[derive(Debug, Clone, Default)]
pub struct SystemClock {
	fake_now_ms: Option<i64>,
}

impl SystemClock {
	pub fn from_env() -> Self {
		let fake = std::env::var("KINSENA_FAKE_NOW")
			.ok()
			.and_then(|s| NaiveDateTime::parse_from_str(s.trim(), "%Y-%m-%dT%H:%M:%S").ok())
			.map(|dt| dt.and_utc().timestamp_millis());
		Self { fake_now_ms: fake }
	}
}

impl Clock for SystemClock {
	fn now_ms(&self) -> i64 {
		if let Some(ms) = self.fake_now_ms {
			return ms;
		}
		SystemTime::now()
			.duration_since(UNIX_EPOCH)
			.unwrap_or_default()
			.as_millis() as i64
	}

	fn today_iso(&self) -> String {
		let ms = self.now_ms();
		DateTime::from_timestamp_millis(ms)
			.unwrap_or_else(Utc::now)
			.date_naive()
			.format("%Y-%m-%d")
			.to_string()
	}
}
