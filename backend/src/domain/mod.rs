pub mod budgets;
pub mod currency;
pub mod dates;
pub mod history;
pub mod measurements;
pub mod money;
pub mod paydays;
pub mod spending;

pub use paydays::effective_allocation_amount;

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
	sign: i128,
	digits: i128,
	scale: usize,
}

fn parse_term(raw: &str, sign: i128) -> Result<ScaledTerm, String> {
	let term = raw.trim();
	if term.is_empty() {
		return Err("Enter an amount or use + and -".into());
	}
	let (whole_raw, frac) = match term.split_once('.') {
		Some((w, f)) => {
			if f.is_empty() || !f.chars().all(|c| c.is_ascii_digit()) {
				return Err("Enter an amount or use + and -".into());
			}
			(w, f)
		}
		None => (term, ""),
	};
	if !is_valid_whole(whole_raw) {
		return Err("Enter an amount or use + and -".into());
	}
	let whole_clean: String = whole_raw.chars().filter(|&c| c != ',').collect();
	let combined = format!("{whole_clean}{frac}");
	let digits = combined
		.parse::<i128>()
		.map_err(|_| "Amount is too large".to_string())?;
	Ok(ScaledTerm {
		sign,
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
			.checked_add(term.sign * scaled)
			.ok_or_else(|| "Amount is too large".to_string())?;
	}
	let divisor = 10_i128
		.checked_pow((scale - 2) as u32)
		.ok_or_else(|| "Amount is too large".to_string())?;
	let neg = total < 0;
	let abs_total = total.unsigned_abs();
	let abs_div = divisor as u128;
	let remainder = abs_total % abs_div;
	let round_up = abs_div > 1 && remainder * 2 >= abs_div;
	let abs_cents = abs_total / abs_div + if round_up { 1 } else { 0 };
	let cents = if neg { -(abs_cents as i128) } else { abs_cents as i128 };
	if cents.unsigned_abs() > MAX_CENTS as u128 {
		return Err("Amount is too large".into());
	}
	if cents < 0 {
		return Err("Amount cannot be negative".into());
	}
	Ok(cents as i64)
}

fn split_signed_terms(expression: &str) -> Result<Vec<(i128, &str)>, String> {
	let mut parts = Vec::new();
	let mut start = 0usize;
	let mut sign = 1_i128;
	let bytes = expression.as_bytes();
	for (i, &b) in bytes.iter().enumerate() {
		if b == b'+' || b == b'-' {
			let slice = expression[start..i].trim();
			if !slice.is_empty() || i > 0 {
				parts.push((sign, slice));
			}
			sign = if b == b'-' { -1 } else { 1 };
			start = i + 1;
		}
	}
	parts.push((sign, expression[start..].trim()));
	Ok(parts)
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
	let terms: Vec<ScaledTerm> = split_signed_terms(&expression)?
		.into_iter()
		.map(|(sign, part)| parse_term(part, sign))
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

fn gregorian_easter(year: i32) -> Option<NaiveDate> {
	let a = year.rem_euclid(19);
	let b = year / 100;
	let c = year.rem_euclid(100);
	let d = b / 4;
	let e = b.rem_euclid(4);
	let f = (b + 8) / 25;
	let g = (b - f + 1) / 3;
	let h = (19 * a + b - d - g + 15).rem_euclid(30);
	let i = c / 4;
	let k = c.rem_euclid(4);
	let l = (32 + 2 * e + 2 * i - h - k).rem_euclid(7);
	let m = (a + 11 * h + 22 * l) / 451;
	let month = ((h + l - 7 * m + 114) / 31) as u32;
	let day = (((h + l - 7 * m + 114).rem_euclid(31)) + 1) as u32;
	NaiveDate::from_ymd_opt(year, month, day)
}

fn chinese_new_year(year: i32) -> Option<NaiveDate> {
	let (m, d) = match year {
		2026 => (2, 17),
		2027 => (2, 6),
		2028 => (1, 26),
		2029 => (2, 13),
		2030 => (2, 3),
		2031 => (1, 23),
		2032 => (2, 11),
		2033 => (1, 31),
		2034 => (2, 19),
		2035 => (2, 8),
		_ => return None,
	};
	NaiveDate::from_ymd_opt(year, m, d)
}

/// Official Philippine national holidays for any calendar year.
pub fn ph_national_holidays(year: i32) -> Vec<(NaiveDate, &'static str)> {
	let mut out = Vec::new();
	let fixed = [
		(1, 1, "New Year's Day"),
		(4, 9, "Araw ng Kagitingan"),
		(5, 1, "Labor Day"),
		(6, 12, "Independence Day"),
		(8, 21, "Ninoy Aquino Day"),
		(11, 1, "All Saints' Day"),
		(11, 2, "All Souls' Day"),
		(11, 30, "Bonifacio Day"),
		(12, 8, "Feast of the Immaculate Conception of Mary"),
		(12, 24, "Christmas Eve"),
		(12, 25, "Christmas Day"),
		(12, 30, "Rizal Day"),
		(12, 31, "Last Day of the Year"),
	];
	for (m, d, name) in fixed {
		if let Some(date) = NaiveDate::from_ymd_opt(year, m, d) {
			out.push((date, name));
		}
	}
	if let Some(cny) = chinese_new_year(year) {
		out.push((cny, "Chinese New Year"));
	}
	if let Some(easter) = gregorian_easter(year) {
		out.push((easter - Duration::days(3), "Maundy Thursday"));
		out.push((easter - Duration::days(2), "Good Friday"));
		out.push((easter - Duration::days(1), "Black Saturday"));
	}
	if let Some(mut aug_end) = NaiveDate::from_ymd_opt(year, 8, 31) {
		while aug_end.weekday() != Weekday::Mon {
			aug_end -= Duration::days(1);
		}
		out.push((aug_end, "National Heroes Day"));
	}
	out.sort_by_key(|(d, _)| *d);
	out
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

fn days_in_month(year: i32, month: u32) -> u32 {
	let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
	NaiveDate::from_ymd_opt(ny, nm, 1)
		.unwrap()
		.pred_opt()
		.unwrap()
		.day()
}

fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
	let idx = year * 12 + (month as i32 - 1) + delta;
	let new_year = idx.div_euclid(12);
	let new_month = (idx.rem_euclid(12) + 1) as u32;
	(new_year, new_month)
}

fn due_date_in_month(year: i32, month: u32, due_day: i64) -> NaiveDate {
	let last = days_in_month(year, month) as i64;
	let clamped = due_day.clamp(1, last) as u32;
	NaiveDate::from_ymd_opt(year, month, clamped).unwrap()
}

fn fund_payday_date(due: NaiveDate) -> NaiveDate {
	let (year, month, day) = (due.year(), due.month(), due.day());
	let end_day = 30.min(days_in_month(year, month));
	if day >= end_day {
		return NaiveDate::from_ymd_opt(year, month, end_day).unwrap();
	}
	if day >= 15 {
		return NaiveDate::from_ymd_opt(year, month, 15).unwrap();
	}
	let (py, pm) = add_months(year, month, -1);
	let prev_end = 30.min(days_in_month(py, pm));
	NaiveDate::from_ymd_opt(py, pm, prev_end).unwrap()
}

/// Computes the due date (`YYYY-MM-DD`) to stamp on a synced route item, matching `dueDateForPayday`.
pub fn due_date_for_payday(
	fund_from: FundFrom,
	due_day: Option<i64>,
	cadence: PaydayCadence,
	scheduled_date: NaiveDate,
) -> Option<String> {
	if cadence == PaydayCadence::Other {
		return None;
	}
	let due_day = due_day?;
	let same_slot = matches!(
		(fund_from, cadence),
		(FundFrom::Every, _)
			| (FundFrom::MidMonth, PaydayCadence::MidMonth)
			| (FundFrom::MonthEnd, PaydayCadence::MonthEnd)
	);
	if same_slot {
		return Some(
			due_date_in_month(scheduled_date.year(), scheduled_date.month(), due_day)
				.format("%Y-%m-%d")
				.to_string(),
		);
	}
	if fund_from != FundFrom::BeforeDue {
		return None;
	}
	for offset in [-1, 0, 1] {
		let (cy, cm) = add_months(scheduled_date.year(), scheduled_date.month(), offset);
		let due = due_date_in_month(cy, cm, due_day);
		if fund_payday_date(due) == scheduled_date {
			return Some(due.format("%Y-%m-%d").to_string());
		}
	}
	None
}

/// Mirrors `templateFitsPayday` from the frontend domain model.
pub fn template_fits_payday(
	fund_from: FundFrom,
	due_day: Option<i64>,
	cadence: PaydayCadence,
	scheduled_date: NaiveDate,
) -> bool {
	if cadence == PaydayCadence::Other {
		return false;
	}
	let same_slot = matches!(
		(fund_from, cadence),
		(FundFrom::Every, _)
			| (FundFrom::MidMonth, PaydayCadence::MidMonth)
			| (FundFrom::MonthEnd, PaydayCadence::MonthEnd)
	);
	if same_slot {
		return true;
	}
	if fund_from != FundFrom::BeforeDue {
		return false;
	}
	if due_day.is_none() {
		return true;
	}
	due_date_for_payday(fund_from, due_day, cadence, scheduled_date).is_some()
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
		assert_eq!(parse_amount(Some("500 - 80")).unwrap().cents, 42_000);
		assert_eq!(parse_amount(Some("300 + 120 - 20.50")).unwrap().cents, 39_950);
		assert!(parse_amount(Some("10 - 20")).is_err());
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
