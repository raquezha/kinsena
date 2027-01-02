use crate::domain::dates::is_valid_iso_date as date_valid;

pub const PRESET_UNITS: &[&str] = &["kWh", "m³", "kg", "L"];
pub const MAX_QUANTITY_SCALED: i64 = 1_000_000_000; // 1,000,000.000
pub const MAX_CUSTOM_UNIT_LEN: usize = 24;

/// Parses a non-negative decimal quantity string with up to 3 decimal places into integer
/// thousandths (`quantity_scaled`). Preserves explicit `"0"` as `Ok(0)`.
pub fn parse_quantity_scaled(raw: &str) -> Result<i64, String> {
	let s = raw.trim();
	if s.is_empty() {
		return Err("Quantity cannot be empty".into());
	}
	if s.starts_with('-') || s.starts_with('+') {
		return Err("Quantity cannot be negative".into());
	}
	let (whole_str, frac_str) = match s.split_once('.') {
		Some((w, f)) => {
			if f.is_empty() || !f.chars().all(|c| c.is_ascii_digit()) {
				return Err("Enter a valid decimal quantity with up to 3 decimal places".into());
			}
			if f.len() > 3 {
				return Err("Quantity supports at most 3 decimal places".into());
			}
			(w, f)
		}
		None => (s, ""),
	};
	if whole_str.is_empty() || !whole_str.chars().all(|c| c.is_ascii_digit()) {
		return Err("Enter a valid decimal quantity with up to 3 decimal places".into());
	}
	let whole = whole_str
		.parse::<i64>()
		.map_err(|_| "Quantity is too large".to_string())?;
	let frac_padded = format!("{frac_str:0<3}");
	let frac = frac_padded
		.parse::<i64>()
		.map_err(|_| "Enter a valid decimal quantity".to_string())?;
	let scaled = whole
		.checked_mul(1000)
		.and_then(|v| v.checked_add(frac))
		.ok_or_else(|| "Quantity is too large".to_string())?;
	if scaled > MAX_QUANTITY_SCALED {
		return Err("Quantity exceeds maximum allowed value".into());
	}
	Ok(scaled)
}

/// Formats integer thousandths back into a canonical decimal string without trailing zeros.
pub fn format_quantity_scaled(scaled: i64) -> String {
	if scaled == 0 {
		return "0".into();
	}
	let whole = scaled / 1000;
	let frac = (scaled % 1000).abs();
	if frac == 0 {
		return whole.to_string();
	}
	let trimmed = format!("{frac:03}");
	let trimmed = trimmed.trim_end_matches('0');
	format!("{whole}.{trimmed}")
}

/// Collapses consecutive whitespace into single ASCII spaces and trims ends.
pub fn collapse_unit_whitespace(raw: &str) -> String {
	raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Returns the canonical aggregation key for a unit label so equivalent labels
/// (case differences or repeated whitespace) group together without inferring conversions.
pub fn unit_aggregation_key(raw: &str) -> String {
	let collapsed = collapse_unit_whitespace(raw);
	if collapsed.eq_ignore_ascii_case("kwh") {
		"kwh".to_string()
	} else if collapsed == "m³" || collapsed.eq_ignore_ascii_case("m3") {
		"m³".to_string()
	} else if collapsed.eq_ignore_ascii_case("kg") {
		"kg".to_string()
	} else if collapsed.eq_ignore_ascii_case("l") {
		"l".to_string()
	} else {
		collapsed.to_lowercase()
	}
}

fn is_allowed_custom_unit_char(ch: char) -> bool {
	if ch.is_alphanumeric() || ch == ' ' {
		return true;
	}
	matches!(
		ch,
		'/' | '·' | '^' | '°' | '²' | '³' | 'µ' | 'μ' | '-' | '_' | '.' | '%' | '(' | ')'
	)
}

/// Normalizes preset units (`kWh`, `m³`, `kg`, `L`) and validates optional custom unit labels.
///
/// Normalization policy:
/// - Trims leading/trailing whitespace and collapses internal runs to a single space.
/// - Matches preset aliases case-insensitively (`kwh` -> `kWh`, `m3`/`m³` -> `m³`, `kg` -> `kg`, `l` -> `L`).
/// - Custom units must be non-empty, at most `MAX_CUSTOM_UNIT_LEN` (24) characters, contain no
///   control characters, and use only letters, digits, spaces, or common unit punctuation.
pub fn normalize_unit(raw: &str) -> Result<String, String> {
	if raw.chars().any(char::is_control) {
		return Err("Unit cannot contain control characters.".into());
	}
	let collapsed = collapse_unit_whitespace(raw);
	if collapsed.is_empty() {
		return Err("Unit cannot be empty.".into());
	}
	if collapsed.eq_ignore_ascii_case("kwh") {
		return Ok("kWh".to_string());
	}
	if collapsed == "m³" || collapsed.eq_ignore_ascii_case("m3") {
		return Ok("m³".to_string());
	}
	if collapsed.eq_ignore_ascii_case("kg") {
		return Ok("kg".to_string());
	}
	if collapsed.eq_ignore_ascii_case("l") {
		return Ok("L".to_string());
	}
	if collapsed.chars().count() > MAX_CUSTOM_UNIT_LEN {
		return Err(format!(
			"Custom unit must be {MAX_CUSTOM_UNIT_LEN} characters or fewer."
		));
	}
	if !collapsed.chars().all(is_allowed_custom_unit_char) {
		return Err(
			"Custom unit can only include letters, numbers, spaces, and common unit symbols."
				.into(),
		);
	}
	Ok(collapsed)
}

/// Validates that quantity and unit are either both present or both absent.
pub fn validate_measurement_pair(
	quantity_scaled: Option<i64>,
	unit: Option<&str>,
) -> Result<(), String> {
	match (quantity_scaled, unit) {
		(Some(_), Some(_)) | (None, None) => Ok(()),
		(Some(_), None) => Err("Select a unit for the quantity.".into()),
		(None, Some(_)) => Err("Enter a quantity for the selected unit.".into()),
	}
}

/// Validates optional billing period dates: require both or neither, valid ISO YYYY-MM-DD,
/// and start <= end.
pub fn validate_billing_period(start: Option<&str>, end: Option<&str>) -> Result<(), String> {
	match (start, end) {
		(None, None) => Ok(()),
		(Some(_), None) | (None, Some(_)) => {
			Err("Enter both billing period start and end dates.".into())
		}
		(Some(s), Some(e)) => {
			if !date_valid(s) || !date_valid(e) {
				return Err("Enter valid YYYY-MM-DD billing period dates.".into());
			}
			if s > e {
				return Err("Billing period start date cannot be after end date.".into());
			}
			Ok(())
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_and_formats_exact_thousandths_and_zero() {
		assert_eq!(parse_quantity_scaled("0").unwrap(), 0);
		assert_eq!(parse_quantity_scaled("0.000").unwrap(), 0);
		assert_eq!(format_quantity_scaled(0), "0");

		assert_eq!(parse_quantity_scaled("185.5").unwrap(), 185_500);
		assert_eq!(format_quantity_scaled(185_500), "185.5");

		assert_eq!(parse_quantity_scaled("2.375").unwrap(), 2_375);
		assert_eq!(format_quantity_scaled(2_375), "2.375");

		assert_eq!(parse_quantity_scaled("12").unwrap(), 12_000);
		assert_eq!(format_quantity_scaled(12_000), "12");

		assert!(parse_quantity_scaled("").is_err());
		assert!(parse_quantity_scaled("-1").is_err());
		assert!(parse_quantity_scaled("1.2345").is_err());
		assert!(parse_quantity_scaled("1.").is_err());
		assert!(parse_quantity_scaled("NaN").is_err());
	}

	#[test]
	fn normalizes_preset_and_custom_units() {
		assert_eq!(normalize_unit("kwh").unwrap(), "kWh");
		assert_eq!(normalize_unit("kWh").unwrap(), "kWh");
		assert_eq!(normalize_unit("m3").unwrap(), "m³");
		assert_eq!(normalize_unit("M3").unwrap(), "m³");
		assert_eq!(normalize_unit("m³").unwrap(), "m³");
		assert_eq!(normalize_unit("KG").unwrap(), "kg");
		assert_eq!(normalize_unit("l").unwrap(), "L");
		assert_eq!(normalize_unit("L").unwrap(), "L");

		// Custom units preserve user casing while trimming and collapsing whitespace
		assert_eq!(normalize_unit("  oz  ").unwrap(), "oz");
		assert_eq!(normalize_unit("fl   oz").unwrap(), "fl oz");
		assert_eq!(normalize_unit("gallons").unwrap(), "gallons");
		assert_eq!(normalize_unit("mg/dL").unwrap(), "mg/dL");
		assert_eq!(normalize_unit("°C").unwrap(), "°C");
		assert_eq!(normalize_unit("pack").unwrap(), "pack");

		// Aggregation keys group equivalent labels
		assert_eq!(unit_aggregation_key("pack"), unit_aggregation_key("  PACK "));
		assert_eq!(unit_aggregation_key("fl  oz"), unit_aggregation_key("FL OZ"));
		assert_eq!(unit_aggregation_key("m3"), unit_aggregation_key("m³"));

		// Invalid units
		assert!(normalize_unit("").is_err());
		assert!(normalize_unit("   ").is_err());
		assert!(normalize_unit("bad\nunit").is_err());
		assert!(normalize_unit("unit<script>").is_err());
		assert!(normalize_unit(&"a".repeat(MAX_CUSTOM_UNIT_LEN + 1)).is_err());
		assert!(normalize_unit(&"a".repeat(MAX_CUSTOM_UNIT_LEN)).is_ok());
	}

	#[test]
	fn validates_pair_and_billing_period() {
		assert!(validate_measurement_pair(None, None).is_ok());
		assert!(validate_measurement_pair(Some(0), Some("kWh")).is_ok());
		assert!(validate_measurement_pair(Some(1000), None).is_err());
		assert!(validate_measurement_pair(None, Some("kWh")).is_err());

		assert!(validate_billing_period(None, None).is_ok());
		assert!(validate_billing_period(Some("2026-12-01"), Some("2026-12-31")).is_ok());
		assert!(validate_billing_period(Some("2026-12-01"), Some("2026-12-01")).is_ok());
		assert!(validate_billing_period(Some("2026-12-01"), None).is_err());
		assert!(validate_billing_period(None, Some("2026-12-31")).is_err());
		assert!(validate_billing_period(Some("2026-12-31"), Some("2026-12-01")).is_err());
		assert!(validate_billing_period(Some("2026-02-30"), Some("2026-03-01")).is_err());
	}
}
