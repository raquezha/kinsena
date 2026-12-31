use chrono::NaiveDate;

pub const PRESET_UNITS: &[&str] = &["kWh", "m³", "kg", "L"];
pub const MAX_QUANTITY_SCALED: i64 = 1_000_000_000; // 1,000,000.000

fn date_valid(value: &str) -> bool {
	NaiveDate::parse_from_str(value, "%Y-%m-%d")
		.is_ok_and(|d| d.format("%Y-%m-%d").to_string() == value)
}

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

/// Normalizes allowed preset units only: `kWh`, `m³`, `kg`, `L`.
pub fn normalize_unit(raw: &str) -> Result<&'static str, String> {
	let trimmed = raw.trim();
	if trimmed.eq_ignore_ascii_case("kwh") {
		Ok("kWh")
	} else if trimmed == "m³" || trimmed.eq_ignore_ascii_case("m3") {
		Ok("m³")
	} else if trimmed.eq_ignore_ascii_case("kg") {
		Ok("kg")
	} else if trimmed.eq_ignore_ascii_case("l") {
		Ok("L")
	} else {
		Err("Unit must be one of: kWh, m³, kg, L".into())
	}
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
	fn normalizes_only_approved_preset_units() {
		assert_eq!(normalize_unit("kwh").unwrap(), "kWh");
		assert_eq!(normalize_unit("kWh").unwrap(), "kWh");
		assert_eq!(normalize_unit("m3").unwrap(), "m³");
		assert_eq!(normalize_unit("M3").unwrap(), "m³");
		assert_eq!(normalize_unit("m³").unwrap(), "m³");
		assert_eq!(normalize_unit("KG").unwrap(), "kg");
		assert_eq!(normalize_unit("l").unwrap(), "L");
		assert_eq!(normalize_unit("L").unwrap(), "L");
		assert!(normalize_unit("oz").is_err());
		assert!(normalize_unit("gallons").is_err());
		assert!(normalize_unit("").is_err());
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
