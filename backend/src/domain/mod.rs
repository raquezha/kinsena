use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;

pub const MAX_CENTS: i64 = 9_999_999_999;
pub const MAX_EXPRESSION_LENGTH: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAmount {
	pub cents: i64,
	pub expression: String,
}

#[derive(Debug, Clone)]
struct ScaledTerm {
	digits: i128,
	scale: usize,
}

fn parse_term(raw: &str) -> Result<ScaledTerm, String> {
	let term = raw.trim();
	if term.is_empty() {
		return Err("Enter an amount or add amounts with +".into());
	}
	let (whole_raw, frac) = match term.split_once('.') {
		Some((w, f)) => {
			if f.is_empty() || !f.chars().all(|c| c.is_ascii_digit()) {
				return Err("Enter an amount or add amounts with +".into());
			}
			(w, f)
		}
		None => (term, ""),
	};
	if !is_valid_whole(whole_raw) {
		return Err("Enter an amount or add amounts with +".into());
	}
	let whole_clean: String = whole_raw.chars().filter(|&c| c != ',').collect();
	let combined = format!("{whole_clean}{frac}");
	let digits = combined
		.parse::<i128>()
		.map_err(|_| "Amount is too large".to_string())?;
	Ok(ScaledTerm {
		digits,
		scale: frac.len(),
	})
}

fn is_valid_whole(whole: &str) -> bool {
	if whole.is_empty() {
		return false;
	}
	if whole.contains(',') {
		let mut parts = whole.split(',');
		let Some(first) = parts.next() else {
			return false;
		};
		if first.is_empty() || first.len() > 3 || !first.chars().all(|c| c.is_ascii_digit()) {
			return false;
		}
		for group in parts {
			if group.len() != 3 || !group.chars().all(|c| c.is_ascii_digit()) {
				return false;
			}
		}
		true
	} else {
		whole.chars().all(|c| c.is_ascii_digit())
	}
}

fn sum_to_cents(terms: &[ScaledTerm]) -> Result<i64, String> {
	let scale = terms.iter().map(|t| t.scale).max().unwrap_or(2).max(2);
	let mut total: i128 = 0;
	for term in terms {
		let factor = 10_i128
			.checked_pow((scale - term.scale) as u32)
			.ok_or_else(|| "Amount is too large".to_string())?;
		let scaled = term
			.digits
			.checked_mul(factor)
			.ok_or_else(|| "Amount is too large".to_string())?;
		total = total
			.checked_add(scaled)
			.ok_or_else(|| "Amount is too large".to_string())?;
	}
	let divisor = 10_i128
		.checked_pow((scale - 2) as u32)
		.ok_or_else(|| "Amount is too large".to_string())?;
	let remainder = total % divisor;
	let round_up = divisor > 1 && remainder * 2 >= divisor;
	let cents = total / divisor + if round_up { 1 } else { 0 };
	if cents > i128::from(MAX_CENTS) {
		return Err("Amount is too large".into());
	}
	Ok(cents as i64)
}

pub fn parse_amount(raw: Option<&str>) -> Result<ParsedAmount, String> {
	let input = raw.unwrap_or("");
	if input.trim().is_empty() {
		return Ok(ParsedAmount {
			cents: 0,
			expression: String::new(),
		});
	}
	if input.len() > MAX_EXPRESSION_LENGTH {
		return Err("Amount is too long".into());
	}
	let expression = input.trim().to_string();
	let terms: Vec<ScaledTerm> = expression
		.split('+')
		.map(parse_term)
		.collect::<Result<_, _>>()?;
	let cents = sum_to_cents(&terms)?;
	Ok(ParsedAmount { cents, expression })
}

pub fn parse_optional_amount(raw: Option<&str>) -> Result<Option<i64>, String> {
	let parsed = parse_amount(raw)?;
	if parsed.expression.is_empty() {
		Ok(None)
	} else {
		Ok(Some(parsed.cents))
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaydayCadence {
	MidMonth,
	MonthEnd,
	Other,
}

impl PaydayCadence {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::MidMonth => "MID_MONTH",
			Self::MonthEnd => "MONTH_END",
			Self::Other => "OTHER",
		}
	}

	pub fn from_db(s: &str) -> Self {
		match s {
			"MID_MONTH" => Self::MidMonth,
			"MONTH_END" => Self::MonthEnd,
			_ => Self::Other,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Decision {
	Pending,
	Full,
	Minimum,
	Custom,
	Skipped,
}

impl Decision {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Pending => "PENDING",
			Self::Full => "FULL",
			Self::Minimum => "MINIMUM",
			Self::Custom => "CUSTOM",
			Self::Skipped => "SKIPPED",
		}
	}

	pub fn from_db(s: &str) -> Self {
		match s {
			"FULL" => Self::Full,
			"MINIMUM" => Self::Minimum,
			"CUSTOM" => Self::Custom,
			"SKIPPED" => Self::Skipped,
			_ => Self::Pending,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DestinationKind {
	Account,
	Biller,
}

impl DestinationKind {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Account => "ACCOUNT",
			Self::Biller => "BILLER",
		}
	}

	pub fn from_db(s: &str) -> Self {
		match s {
			"BILLER" => Self::Biller,
			_ => Self::Account,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FundFrom {
	MidMonth,
	MonthEnd,
	BeforeDue,
	Every,
}

impl FundFrom {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::MidMonth => "MID_MONTH",
			Self::MonthEnd => "MONTH_END",
			Self::BeforeDue => "BEFORE_DUE",
			Self::Every => "EVERY",
		}
	}

	pub fn from_db(s: &str) -> Self {
		match s {
			"MID_MONTH" => Self::MidMonth,
			"MONTH_END" => Self::MonthEnd,
			"EVERY" => Self::Every,
			_ => Self::BeforeDue,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IncomeSource {
	Salary,
	Other,
}

impl IncomeSource {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Salary => "SALARY",
			Self::Other => "OTHER",
		}
	}

	pub fn from_db(s: &str) -> Self {
		match s {
			"SALARY" => Self::Salary,
			_ => Self::Other,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ShiftDirection {
	Previous,
	Next,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HolidayKind {
	National,
	Local,
}

impl HolidayKind {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::National => "NATIONAL",
			Self::Local => "LOCAL",
		}
	}

	pub fn from_db(s: &str) -> Self {
		match s {
			"LOCAL" => Self::Local,
			_ => Self::National,
		}
	}
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayRule {
	pub days_of_month: [u8; 2],
	pub short_month_policy: String,
	pub shift_on_non_working: bool,
	pub shift: ShiftDirection,
	pub weekend_days: Vec<u8>,
	pub include_national_holidays: bool,
	pub include_local_holidays: bool,
}

impl Default for PayRule {
	fn default() -> Self {
		Self {
			days_of_month: [15, 30],
			short_month_policy: "LAST_DAY".to_string(),
			shift_on_non_working: true,
			shift: ShiftDirection::Previous,
			weekend_days: vec![0, 6],
			include_national_holidays: true,
			include_local_holidays: true,
		}
	}
}

impl PayRule {
	pub fn normalized(&self) -> Self {
		let mut d = self.days_of_month;
		if d[0] < 1 || d[0] > 31 || d[1] < 1 || d[1] > 31 || d[0] == d[1] {
			d = [15, 30];
		} else if d[0] > d[1] {
			d.swap(0, 1);
		}
		let mut seen = HashSet::new();
		let mut weekends = Vec::new();
		for &w in &self.weekend_days {
			if w <= 6 && seen.insert(w) {
				weekends.push(w);
			}
		}
		Self {
			days_of_month: d,
			short_month_policy: "LAST_DAY".to_string(),
			shift_on_non_working: self.shift_on_non_working,
			shift: self.shift,
			weekend_days: weekends,
			include_national_holidays: self.include_national_holidays,
			include_local_holidays: self.include_local_holidays,
		}
	}
}

pub fn weekday_index(date: NaiveDate) -> u8 {
	match date.weekday() {
		Weekday::Sun => 0,
		Weekday::Mon => 1,
		Weekday::Tue => 2,
		Weekday::Wed => 3,
		Weekday::Thu => 4,
		Weekday::Fri => 5,
		Weekday::Sat => 6,
	}
}

pub fn parse_iso_date(s: &str) -> Result<NaiveDate, String> {
	NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
		.map_err(|_| "Enter a valid YYYY-MM-DD date".to_string())
}

pub fn shift_pay_date(
	scheduled: NaiveDate,
	rule: &PayRule,
	holidays: &HashMap<NaiveDate, HolidayKind>,
	overrides: &HashMap<NaiveDate, NaiveDate>,
) -> NaiveDate {
	if let Some(&forced) = overrides.get(&scheduled) {
		return forced;
	}
	if !rule.shift_on_non_working {
		return scheduled;
	}
	let step = match rule.shift {
		ShiftDirection::Previous => Duration::days(-1),
		ShiftDirection::Next => Duration::days(1),
	};
	let mut cur = scheduled;
	for _ in 0..31 {
		let is_weekend = rule.weekend_days.contains(&weekday_index(cur));
		let is_holiday = match holidays.get(&cur) {
			Some(HolidayKind::National) => rule.include_national_holidays,
			Some(HolidayKind::Local) => rule.include_local_holidays,
			None => false,
		};
		if !is_weekend && !is_holiday {
			return cur;
		}
		cur += step;
	}
	scheduled
}

/// Splits a monthly amount across two paydays in a month; remainder centavo goes to the first payday.
pub fn split_every_amount(monthly_cents: i64, is_first_payday_of_month: bool) -> i64 {
	let half = monthly_cents / 2;
	let rem = monthly_cents % 2;
	if is_first_payday_of_month {
		half + rem
	} else {
		half
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_plain_and_sum_expressions_half_up() {
		assert_eq!(parse_amount(Some("")).unwrap().cents, 0);
		assert_eq!(parse_amount(Some("1,500.25")).unwrap().cents, 150_025);
		assert_eq!(parse_amount(Some("10,538.91 + 3403")).unwrap().cents, 1_394_191);
		assert_eq!(parse_amount(Some("0.10 + 0.20")).unwrap().cents, 30);
		assert_eq!(parse_amount(Some("0.005")).unwrap().cents, 1);
		assert_eq!(parse_optional_amount(Some("  ")).unwrap(), None);
		assert!(parse_amount(Some("abc")).is_err());
	}

	#[test]
	fn shifts_weekend_pay_dates_previous() {
		let rule = PayRule::default();
		let sat = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
		let fri = NaiveDate::from_ymd_opt(2026, 8, 14).unwrap();
		assert_eq!(
			shift_pay_date(sat, &rule, &HashMap::new(), &HashMap::new()),
			fri
		);
	}

	#[test]
	fn splits_every_amounts_cleanly() {
		assert_eq!(split_every_amount(101, true), 51);
		assert_eq!(split_every_amount(101, false), 50);
	}
}
