//! Authoritative ISO 4217 currency validation and normalization.

/// Commonly used active ISO 4217 currency codes.
/// Rejects arbitrary 3-letter strings such as `"ZZZ"` or `"ABC"`.
const ISO_4217_CODES: &[&str] = &[
	"AED", "AFN", "ALL", "AMD", "ANG", "AOA", "ARS", "AUD", "AWG", "AZN", "BAM", "BBD", "BDT",
	"BGN", "BHD", "BIF", "BMD", "BND", "BOB", "BRL", "BSD", "BTN", "BWP", "BYN", "BZD", "CAD",
	"CDF", "CHF", "CLP", "CNY", "COP", "CRC", "CUP", "CVE", "CZK", "DJF", "DKK", "DOP", "DZD",
	"EGP", "ERN", "ETB", "EUR", "FJD", "FKP", "GBP", "GEL", "GHS", "GIP", "GMD", "GNF", "GTQ",
	"GYD", "HKD", "HNL", "HTG", "HUF", "IDR", "ILS", "INR", "IQD", "IRR", "ISK", "JMD", "JOD",
	"JPY", "KES", "KGS", "KHR", "KMF", "KPW", "KRW", "KWD", "KYD", "KZT", "LAK", "LBP", "LKR",
	"LRD", "LSL", "LYD", "MAD", "MDL", "MGA", "MKD", "MMK", "MNT", "MOP", "MRU", "MUR", "MVR",
	"MWK", "MXN", "MYR", "MZN", "NAD", "NGN", "NIO", "NOK", "NPR", "NZD", "OMR", "PAB", "PEN",
	"PGK", "PHP", "PKR", "PLN", "PYG", "QAR", "RON", "RSD", "RUB", "RWF", "SAR", "SBD", "SCR",
	"SDG", "SEK", "SGD", "SHP", "SLE", "SLL", "SOS", "SRD", "SSP", "STN", "SYP", "SZL", "THB",
	"TJS", "TMT", "TND", "TOP", "TRY", "TTD", "TWD", "TZS", "UAH", "UGX", "USD", "UYU", "UZS",
	"VES", "VND", "VUV", "WST", "XAF", "XCD", "XOF", "XPF", "YER", "ZAR", "ZMW", "ZWL",
];

/// Trims and uppercases a raw currency code without validating membership.
/// Use when reading historical stored values for comparison or display.
pub fn normalize_currency(raw: &str) -> String {
	raw.trim().to_ascii_uppercase()
}

/// Validates and normalizes an ISO 4217 currency code.
pub fn parse_currency(raw: &str) -> Result<String, String> {
	let code = normalize_currency(raw);
	if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
		return Err("Currency must be a valid 3-letter ISO 4217 code".into());
	}
	if ISO_4217_CODES.binary_search(&code.as_str()).is_err() {
		return Err(format!("Unsupported currency code: {code}"));
	}
	Ok(code)
}

/// Case-insensitive equality after trimming whitespace.
pub fn currencies_match(a: &str, b: &str) -> bool {
	let na = a.trim();
	let nb = b.trim();
	!na.is_empty() && !nb.is_empty() && na.eq_ignore_ascii_case(nb)
}

#[cfg(test)]
mod tests {
	use super::{ISO_4217_CODES, currencies_match, normalize_currency, parse_currency};

	#[test]
	fn iso_table_is_sorted_for_binary_search() {
		assert!(ISO_4217_CODES.windows(2).all(|w| w[0] < w[1]));
	}

	#[test]
	fn validates_real_iso_codes_and_rejects_fake_three_letter_strings() {
		assert_eq!(parse_currency(" php ").unwrap(), "PHP");
		assert_eq!(parse_currency("usd").unwrap(), "USD");
		assert_eq!(parse_currency("EUR").unwrap(), "EUR");
		assert!(parse_currency("ZZZ").is_err());
		assert!(parse_currency("ABC").is_err());
		assert!(parse_currency("PH").is_err());
		assert!(parse_currency("PHPP").is_err());
		assert!(parse_currency("123").is_err());
	}

	#[test]
	fn normalizes_and_matches_case_insensitively() {
		assert_eq!(normalize_currency(" jpy "), "JPY");
		assert!(currencies_match("php", " PHP "));
		assert!(!currencies_match("PHP", "USD"));
		assert!(!currencies_match("", ""));
	}
}
