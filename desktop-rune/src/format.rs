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
