//! Shared ISO date validation helpers.

use chrono::NaiveDate;

/// Parses a strict `YYYY-MM-DD` calendar date string.
pub fn parse_iso_date(value: &str) -> Option<NaiveDate> {
	let parsed = NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
	(parsed.format("%Y-%m-%d").to_string() == value).then_some(parsed)
}

/// Returns true only when `value` is a canonical, valid `YYYY-MM-DD` calendar date.
pub fn is_valid_iso_date(value: &str) -> bool {
	parse_iso_date(value).is_some()
}

#[cfg(test)]
mod tests {
	use super::{is_valid_iso_date, parse_iso_date};

	#[test]
	fn accepts_canonical_dates_and_rejects_non_canonical_or_invalid() {
		assert!(is_valid_iso_date("2027-01-15"));
		assert!(parse_iso_date("2024-02-29").is_some());
		assert!(!is_valid_iso_date("2025-02-29"));
		assert!(!is_valid_iso_date("2027-1-5"));
		assert!(!is_valid_iso_date("2027-01-15 "));
		assert!(!is_valid_iso_date(""));
	}
}
