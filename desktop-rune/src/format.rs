//! Shared money, currency symbol, and funding label formatting helpers.

pub(crate) fn funding_label(fund_from: &str) -> &'static str {
    // Exact funding label invariants matching web/src/lib/types.ts & AGENTS.md
    match fund_from {
        "EVERY" => "Split monthly",
        "BEFORE_DUE" => "Before due date",
        "MID_MONTH" => "Mid month",
        "MONTH_END" => "End of month",
        _ => "Before due date",
    }
}

pub(crate) fn currency_symbol(currency: &str) -> &'static str {
    match currency {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" => "¥",
        _ => "₱",
    }
}

pub(crate) fn group_digits(whole: u64) -> String {
    let digits = whole.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    grouped.chars().rev().collect()
}

pub(crate) fn format_money(cents: i64, currency: &str) -> String {
    let sym = currency_symbol(currency);
    let neg = cents < 0;
    let abs = cents.unsigned_abs();
    let whole = group_digits(abs / 100);
    let frac = abs % 100;
    if neg {
        format!("-{sym}{whole}.{frac:02}")
    } else {
        format!("{sym}{whole}.{frac:02}")
    }
}

pub(crate) fn format_short_money(cents: i64, currency: &str) -> String {
    let sym = currency_symbol(currency);
    let neg = cents < 0;
    let abs = cents.unsigned_abs() as f64 / 100.0;
    let body = if abs >= 1000.0 {
        let s = format!("{:.1}", abs / 1000.0);
        let trimmed = s.strip_suffix(".0").unwrap_or(&s);
        format!("{sym}{trimmed}k")
    } else {
        format!("{sym}{}", abs.round() as u64)
    };
    if neg { format!("-{body}") } else { body }
}

const LONG_MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];
const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun",
    "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub(crate) const CUSTOM_UNIT_MAX_LEN: usize = 24;

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap_year(y) { 29 } else { 28 },
        _ => 30,
    }
}

pub(crate) fn parse_iso_date(iso: &str) -> Option<(i32, u32, u32)> {
    let s = iso.trim();
    if s.len() != 10 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let y: i32 = s.get(0..4)?.parse().ok()?;
    let m: u32 = s.get(5..7)?.parse().ok()?;
    let d: u32 = s.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    Some((y, m, d))
}

fn format_iso(y: i32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

fn shift_days(y: i32, m: u32, d: u32, delta: i32) -> (i32, u32, u32) {
    let mut cy = y;
    let mut cm = m;
    let mut cd = d as i32 + delta;
    while cd < 1 {
        if cm == 1 {
            cy -= 1;
            cm = 12;
        } else {
            cm -= 1;
        }
        cd += days_in_month(cy, cm) as i32;
    }
    while cd > days_in_month(cy, cm) as i32 {
        cd -= days_in_month(cy, cm) as i32;
        if cm == 12 {
            cy += 1;
            cm = 1;
        } else {
            cm += 1;
        }
    }
    (cy, cm, cd as u32)
}

/// Day of week using Sakamoto's algorithm: 0 = Sunday, 1 = Monday, ..., 6 = Saturday.
fn day_of_week(y: i32, m: u32, d: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    ((yy + yy / 4 - yy / 100 + yy / 400 + T[(m - 1) as usize] + d as i32).rem_euclid(7)) as u32
}

/// Returns the inclusive Monday to Sunday calendar week containing `anchor_iso`.
pub(crate) fn week_range_monday(anchor_iso: &str) -> (String, String) {
    let Some((y, m, d)) = parse_iso_date(anchor_iso) else {
        return (anchor_iso.to_string(), anchor_iso.to_string());
    };
    let dow = day_of_week(y, m, d); // 0=Sun, 1=Mon..6=Sat
    let offset_from_mon = if dow == 0 { -6 } else { 1 - dow as i32 };
    let (sy, sm, sd) = shift_days(y, m, d, offset_from_mon);
    let (ey, em, ed) = shift_days(sy, sm, sd, 6);
    (format_iso(sy, sm, sd), format_iso(ey, em, ed))
}

/// Returns the inclusive first to last day of the calendar month containing `anchor_iso`.
pub(crate) fn month_range(anchor_iso: &str) -> (String, String) {
    let Some((y, m, _)) = parse_iso_date(anchor_iso) else {
        return (anchor_iso.to_string(), anchor_iso.to_string());
    };
    (format_iso(y, m, 1), format_iso(y, m, days_in_month(y, m)))
}

/// Formats an ISO calendar date (`YYYY-MM-DD`) as a readable local calendar date.
/// - `short = false`: `"January 1, 2027"`
/// - `short = true`: `"Jan 1, 2027"`
pub(crate) fn format_readable_date(iso: &str, short: bool) -> String {
    let Some((y, m, d)) = parse_iso_date(iso) else {
        return iso.to_string();
    };
    let month = if short {
        SHORT_MONTHS[(m - 1) as usize]
    } else {
        LONG_MONTHS[(m - 1) as usize]
    };
    format!("{month} {d}, {y}")
}

/// Formats an inclusive calendar date range consistently with Web, collapsing repeated months/years.
pub(crate) fn format_date_range(start: Option<&str>, end: Option<&str>, short: bool) -> String {
    let s = start.map(str::trim).unwrap_or("");
    let e = end.map(str::trim).unwrap_or("");
    if s.is_empty() && e.is_empty() {
        return "All recorded dates".to_string();
    }
    if !s.is_empty() && e.is_empty() {
        return format!("From {}", format_readable_date(s, short));
    }
    if s.is_empty() && !e.is_empty() {
        return format!("Through {}", format_readable_date(e, short));
    }
    let (Some((sy, sm, sd)), Some((ey, em, ed))) = (parse_iso_date(s), parse_iso_date(e)) else {
        return format!(
            "{} to {}",
            format_readable_date(s, short),
            format_readable_date(e, short)
        );
    };
    let months = if short { &SHORT_MONTHS } else { &LONG_MONTHS };
    let s_month = months[(sm - 1) as usize];
    let e_month = months[(em - 1) as usize];
    if s == e {
        format!("{s_month} {sd}, {sy}")
    } else if sy == ey && sm == em {
        format!("{s_month} {sd} to {ed}, {sy}")
    } else if sy == ey {
        format!("{s_month} {sd} to {e_month} {ed}, {sy}")
    } else {
        format!("{s_month} {sd}, {sy} to {e_month} {ed}, {ey}")
    }
}

pub(crate) fn format_billing_period(start: &str, end: &str) -> String {
    format_date_range(Some(start), Some(end), true)
}

pub(crate) fn normalize_unit_label(raw: &str) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return String::new();
    }
    if collapsed.eq_ignore_ascii_case("kwh") {
        "kWh".to_string()
    } else if collapsed == "m³" || collapsed.eq_ignore_ascii_case("m3") {
        "m³".to_string()
    } else if collapsed.eq_ignore_ascii_case("kg") {
        "kg".to_string()
    } else if collapsed.eq_ignore_ascii_case("l") {
        "L".to_string()
    } else {
        collapsed
    }
}

pub(crate) fn validate_unit_label(raw: &str) -> Result<String, &'static str> {
    if raw.chars().any(char::is_control) {
        return Err("Unit cannot contain control characters.");
    }
    let normalized = normalize_unit_label(raw);
    if normalized.is_empty() {
        return Err("Enter a custom unit label or choose No unit.");
    }
    if normalized.chars().count() > CUSTOM_UNIT_MAX_LEN {
        return Err("Custom unit must be 24 characters or fewer.");
    }
    let ok = normalized.chars().all(|ch| {
        ch.is_alphanumeric()
            || ch == ' '
            || matches!(
                ch,
                '/' | '·' | '^' | '°' | '²' | '³' | 'µ' | 'μ' | '-' | '_' | '.' | '%' | '(' | ')'
            )
    });
    if !ok {
        return Err("Custom unit can only include letters, numbers, spaces, and common unit symbols.");
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_readable_dates_and_ranges() {
        assert_eq!(format_readable_date("2027-01-01", false), "January 1, 2027");
        assert_eq!(format_readable_date("2027-01-01", true), "Jan 1, 2027");
        assert_eq!(
            format_date_range(Some("2026-11-28"), Some("2027-01-05"), true),
            "Nov 28, 2026 to Jan 5, 2027"
        );
        assert_eq!(
            format_date_range(Some("2026-12-01"), Some("2026-12-31"), true),
            "Dec 1 to 31, 2026"
        );
        assert_eq!(
            format_date_range(Some("2027-01-01"), Some("2027-01-01"), false),
            "January 1, 2027"
        );
        assert_eq!(format_date_range(None, None, false), "All recorded dates");
    }

    #[test]
    fn calculates_monday_week_and_month_ranges() {
        assert_eq!(
            week_range_monday("2027-01-02"),
            ("2026-12-28".into(), "2027-01-03".into())
        );
        assert_eq!(
            week_range_monday("2027-01-03"),
            ("2026-12-28".into(), "2027-01-03".into())
        );
        assert_eq!(
            week_range_monday("2027-01-04"),
            ("2027-01-04".into(), "2027-01-10".into())
        );
        assert_eq!(
            month_range("2028-02-14"),
            ("2028-02-01".into(), "2028-02-29".into())
        );
    }

    #[test]
    fn validates_custom_unit_labels() {
        assert_eq!(validate_unit_label("kwh").unwrap(), "kWh");
        assert_eq!(validate_unit_label("  fl   oz  ").unwrap(), "fl oz");
        assert!(validate_unit_label("").is_err());
        assert!(validate_unit_label(&"a".repeat(25)).is_err());
        assert!(validate_unit_label("bad\nunit").is_err());
    }
}
