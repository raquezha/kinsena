//! Pure, deterministic Payday scheduling, allocation, and summary rules.
//!
//! No SQLite, HTTP, or UI dependencies.

use crate::domain::currency::currencies_match;
use crate::domain::{Decision, PayRule, PaydayCadence};
use chrono::{Datelike, NaiveDate};

/// Authoritative reservation amount for a route item, independent of actual payment.
///
/// - `Skipped` items reserve `0`.
/// - `Pending` items reserve their `full_amount`.
/// - All other decisions (`Full`, `Minimum`, `Custom`) reserve `chosen_amount`.
pub fn effective_allocation_amount(
    decision: Decision,
    full_amount: i64,
    chosen_amount: i64,
) -> i64 {
    match decision {
        Decision::Skipped => 0,
        Decision::Pending => full_amount,
        Decision::Full | Decision::Minimum | Decision::Custom => chosen_amount,
    }
}

/// Lightweight input projection for `compute_payday_summary`.
#[derive(Debug, Clone, Copy)]
pub struct PaydayItemSummaryInput<'a> {
    pub decision: Decision,
    pub full_amount: i64,
    pub full_amount_expr: Option<&'a str>,
    pub chosen_amount: i64,
    pub is_done: bool,
    pub actual_paid_amount: Option<i64>,
    pub actual_paid_currency: Option<&'a str>,
}

/// Pure summary totals computed from a payday's incomes and route items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaydaySummaryTotals {
    pub money_in: i64,
    pub planned: i64,
    pub routed: i64,
    pub left_to_route: i64,
    pub effective_planned: i64,
    pub checked_amount: i64,
    pub open_amount: i64,
    /// `None` when linked payments exist and either the parent payday currency is
    /// unknown or any linked payment currency differs from it.
    pub actual_paid_total: Option<i64>,
    pub linked_payment_count: usize,
    pub mismatched_payment_count: usize,
    pub done_count: usize,
    pub open_count: usize,
    pub blank_count: usize,
}

/// Computes all Payday summary aggregates from income amounts and route items.
pub fn compute_payday_summary(
    payday_currency: Option<&str>,
    income_amounts: impl IntoIterator<Item = i64>,
    items: &[PaydayItemSummaryInput<'_>],
) -> PaydaySummaryTotals {
    let money_in: i64 = income_amounts.into_iter().sum();
    let confirmed_currency = payday_currency.map(str::trim).filter(|s| !s.is_empty());
    let mut planned: i64 = 0;
    let mut routed: i64 = 0;
    let mut checked_amount: i64 = 0;
    let mut open_amount: i64 = 0;
    let mut actual_paid_sum: i64 = 0;
    let mut linked_payment_count = 0usize;
    let mut mismatched_payment_count = 0usize;
    let mut has_unverified_payment = false;
    let mut done_count = 0usize;
    let mut open_count = 0usize;
    let mut blank_count = 0usize;

    for item in items {
        if let Some(actual) = item.actual_paid_amount {
            linked_payment_count += 1;
            match (confirmed_currency, item.actual_paid_currency.map(str::trim).filter(|s| !s.is_empty())) {
                (Some(pc), Some(tc)) if currencies_match(pc, tc) => {
                    actual_paid_sum += actual;
                }
                (Some(_), _) => {
                    mismatched_payment_count += 1;
                    has_unverified_payment = true;
                }
                (None, _) => {
                    has_unverified_payment = true;
                }
            }
        }
        if item.decision != Decision::Skipped {
            if item.full_amount == 0 && item.full_amount_expr.unwrap_or("").is_empty() {
                blank_count += 1;
            }
            planned += item.full_amount;
            let effective =
                effective_allocation_amount(item.decision, item.full_amount, item.chosen_amount);
            if item.is_done {
                routed += item.chosen_amount;
                checked_amount += effective;
                done_count += 1;
            } else {
                open_amount += effective;
                open_count += 1;
            }
        }
    }

    let actual_paid_total = if has_unverified_payment {
        None
    } else {
        Some(actual_paid_sum)
    };

    PaydaySummaryTotals {
        money_in,
        planned,
        routed,
        left_to_route: money_in - routed,
        effective_planned: checked_amount + open_amount,
        checked_amount,
        open_amount,
        actual_paid_total,
        linked_payment_count,
        mismatched_payment_count,
        done_count,
        open_count,
        blank_count,
    }
}

/// Computes the balance remaining after all non-skipped effective reservations.
/// Matches `money_in - effective_planned` from `compute_payday_summary`.
pub fn compute_available_balance(
    payday_currency: Option<&str>,
    income_amounts: impl IntoIterator<Item = i64>,
    items: &[PaydayItemSummaryInput<'_>],
) -> i64 {
    let summary = compute_payday_summary(payday_currency, income_amounts, items);
    summary.money_in - summary.effective_planned
}

/// Clamps `day` to the last valid calendar day of `(year, month)`.
pub fn clamp_day(year: i32, month: u32, day: u8) -> NaiveDate {
    let mut d = day as u32;
    loop {
        if let Some(date) = NaiveDate::from_ymd_opt(year, month, d) {
            return date;
        }
        d -= 1;
    }
}

/// Computes the next scheduled payday slot strictly after `after` for `rule`.
pub fn next_scheduled_slot(after: NaiveDate, rule: &PayRule) -> (NaiveDate, PaydayCadence, String) {
    let [d1, d2] = rule.days_of_month;
    let first_this = clamp_day(after.year(), after.month(), d1);
    if first_this > after {
        return (
            first_this,
            PaydayCadence::MidMonth,
            format!(
                "{} Payday",
                first_this.format("%B %e").to_string().replace("  ", " ")
            ),
        );
    }
    let second_this = clamp_day(after.year(), after.month(), d2);
    if second_this > after {
        return (
            second_this,
            PaydayCadence::MonthEnd,
            format!(
                "{} Payday",
                second_this.format("%B %e").to_string().replace("  ", " ")
            ),
        );
    }
    let (ny, nm) = if after.month() == 12 {
        (after.year() + 1, 1)
    } else {
        (after.year(), after.month() + 1)
    };
    let first_next = clamp_day(ny, nm, d1);
    (
        first_next,
        PaydayCadence::MidMonth,
        format!(
            "{} Payday",
            first_next.format("%B %e").to_string().replace("  ", " ")
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_allocation_matches_decision_rules() {
        assert_eq!(effective_allocation_amount(Decision::Skipped, 500, 300), 0);
        assert_eq!(effective_allocation_amount(Decision::Pending, 500, 0), 500);
        assert_eq!(
            effective_allocation_amount(Decision::Pending, 500, 999),
            500
        );
        assert_eq!(effective_allocation_amount(Decision::Full, 500, 500), 500);
        assert_eq!(
            effective_allocation_amount(Decision::Minimum, 500, 150),
            150
        );
        assert_eq!(effective_allocation_amount(Decision::Custom, 500, 275), 275);
    }

    #[test]
    fn summary_and_available_balance_aggregate_consistent_reservations() {
        let incomes = [2_500_000_i64, 50_000_i64];
        let items = [
            // Pending open item reserves full_amount (500_000)
            PaydayItemSummaryInput {
                decision: Decision::Pending,
                full_amount: 500_000,
                full_amount_expr: Some("5000.00"),
                chosen_amount: 0,
                is_done: false,
                actual_paid_amount: None,
                actual_paid_currency: None,
            },
            // Done custom item reserves chosen_amount (180_000) with different actual payment (195_000)
            PaydayItemSummaryInput {
                decision: Decision::Custom,
                full_amount: 200_000,
                full_amount_expr: Some("2000.00"),
                chosen_amount: 180_000,
                is_done: true,
                actual_paid_amount: Some(195_000),
                actual_paid_currency: Some("PHP"),
            },
            // Skipped item reserves 0 and does not count as open/done/blank
            PaydayItemSummaryInput {
                decision: Decision::Skipped,
                full_amount: 0,
                full_amount_expr: None,
                chosen_amount: 100_000,
                is_done: false,
                actual_paid_amount: None,
                actual_paid_currency: None,
            },
            // Blank pending item counts toward blank_count and open_count
            PaydayItemSummaryInput {
                decision: Decision::Pending,
                full_amount: 0,
                full_amount_expr: None,
                chosen_amount: 0,
                is_done: false,
                actual_paid_amount: None,
                actual_paid_currency: None,
            },
        ];

        let summary = compute_payday_summary(Some("PHP"), incomes, &items);
        assert_eq!(summary.money_in, 2_550_000);
        assert_eq!(summary.planned, 700_000);
        assert_eq!(summary.routed, 180_000);
        assert_eq!(summary.left_to_route, 2_370_000);
        assert_eq!(summary.checked_amount, 180_000);
        assert_eq!(summary.open_amount, 500_000);
        assert_eq!(summary.effective_planned, 680_000);
        assert_eq!(summary.actual_paid_total, Some(195_000));
        assert_eq!(summary.linked_payment_count, 1);
        assert_eq!(summary.mismatched_payment_count, 0);
        assert_eq!(summary.done_count, 1);
        assert_eq!(summary.open_count, 2);
        assert_eq!(summary.blank_count, 1);

        let available = compute_available_balance(Some("PHP"), incomes, &items);
        assert_eq!(available, 2_550_000 - 680_000);
        assert_eq!(available, summary.money_in - summary.effective_planned);

        // Mixed currency linked payment makes actual_paid_total unavailable (None).
        let mixed = [PaydayItemSummaryInput {
            decision: Decision::Full,
            full_amount: 100_000,
            full_amount_expr: None,
            chosen_amount: 100_000,
            is_done: true,
            actual_paid_amount: Some(50_000),
            actual_paid_currency: Some("USD"),
        }];
        let mixed_summary = compute_payday_summary(Some("PHP"), incomes, &mixed);
        assert_eq!(mixed_summary.actual_paid_total, None);
        assert_eq!(mixed_summary.mismatched_payment_count, 1);
        assert_eq!(mixed_summary.linked_payment_count, 1);

        // Unknown parent payday currency also makes actual_paid_total unavailable.
        let unknown_summary = compute_payday_summary(None, incomes, &items);
        assert_eq!(unknown_summary.actual_paid_total, None);
        assert_eq!(unknown_summary.linked_payment_count, 1);
    }

    #[test]
    fn next_scheduled_slot_advances_across_month_and_year_boundaries() {
        let rule = PayRule::default();
        let jan15 = NaiveDate::from_ymd_opt(2027, 1, 15).unwrap();
        let (d, c, title) = next_scheduled_slot(jan15, &rule);
        assert_eq!(d, NaiveDate::from_ymd_opt(2027, 1, 30).unwrap());
        assert_eq!(c, PaydayCadence::MonthEnd);
        assert_eq!(title, "January 30 Payday");

        let feb15 = NaiveDate::from_ymd_opt(2027, 2, 15).unwrap();
        let (d2, c2, _) = next_scheduled_slot(feb15, &rule);
        assert_eq!(d2, NaiveDate::from_ymd_opt(2027, 2, 28).unwrap());
        assert_eq!(c2, PaydayCadence::MonthEnd);

        let dec30 = NaiveDate::from_ymd_opt(2027, 12, 30).unwrap();
        let (d3, c3, title3) = next_scheduled_slot(dec30, &rule);
        assert_eq!(d3, NaiveDate::from_ymd_opt(2028, 1, 15).unwrap());
        assert_eq!(c3, PaydayCadence::MidMonth);
        assert_eq!(title3, "January 15 Payday");
    }
}
