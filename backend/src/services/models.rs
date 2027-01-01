use crate::domain::{Decision, DestinationKind, FundFrom, HolidayKind, IncomeSource, PayRule, PaydayCadence};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DestinationCurrencyBalance {
	pub currency: String,
	pub balance: i64,
	pub transaction_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
	pub id: i64,
	pub name: String,
	pub kind: DestinationKind,
	/// Legacy opening balance without an established currency in the schema.
	pub opening_balance: i64,
	/// False because `destinations` does not store an opening balance currency column.
	pub opening_balance_currency_known: bool,
	/// None whenever nonzero opening balance currency is unknown or multiple currencies exist.
	pub current_balance: Option<i64>,
	/// Confirmed currency of `current_balance` when single-currency and unambiguous.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub current_balance_currency: Option<String>,
	/// Confirmed per-currency net balances derived strictly from non-deleted transactions.
	#[serde(default)]
	pub balances_by_currency: Vec<DestinationCurrencyBalance>,
	pub is_archived: bool,
	pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TemplateItem {
	pub id: i64,
	pub name: String,
	pub default_amount: Option<i64>,
	pub minimum_amount: Option<i64>,
	pub due_day: Option<i64>,
	pub fund_from: FundFrom,
	pub destination_id: Option<i64>,
	pub installment_count: Option<i64>,
	pub installments_completed: i64,
	pub installment_per_payday: bool,
	pub is_active: bool,
	pub icon: Option<String>,
	pub is_archived: bool,
	pub balance_snapshot: Option<i64>,
	pub balance_updated_at: Option<String>,
	pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Payday {
	pub id: i64,
	pub title: String,
	pub cadence: PaydayCadence,
	pub scheduled_date: String,
	pub pay_date: String,
	pub expected_amount: Option<i64>,
	pub received_amount: Option<i64>,
	pub received_at: Option<String>,
	pub note: Option<String>,
	pub is_closed: bool,
	pub currency: Option<String>,
	pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PayslipLineKind {
	Earning,
	Deduction,
	Savings,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayslipLine {
	pub label: String,
	pub amount: i64,
	pub kind: PayslipLineKind,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaydayIncome {
	pub id: i64,
	pub payday_id: i64,
	pub amount: i64,
	pub source: IncomeSource,
	pub note: Option<String>,
	pub received_at: String,
	pub gross_amount: Option<i64>,
	pub breakdown: Option<Vec<PayslipLine>>,
	pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteItem {
	pub id: i64,
	pub payday_id: Option<i64>,
	pub destination_id: Option<i64>,
	pub name: String,
	pub full_amount: i64,
	pub full_amount_expr: Option<String>,
	pub minimum_amount: Option<i64>,
	pub chosen_amount: i64,
	pub decision: Decision,
	pub decision_reason: Option<String>,
	pub due_date: Option<String>,
	pub is_done: bool,
	pub revision: i64,
	pub sort_order: i64,
	pub template_id: Option<i64>,
	pub icon: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub linked_transaction_id: Option<i64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub actual_paid_amount: Option<i64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub actual_paid_currency: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub paid_on: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub payment_method: Option<String>,
	#[serde(default)]
	pub has_kept_expense: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub kept_expense_amount: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaydaySummary {
	pub money_in: i64,
	/// Legacy sum of full amounts for non-skipped items.
	pub planned: i64,
	/// Legacy sum of chosen amounts for completed, non-skipped items.
	pub routed: i64,
	pub left_to_route: i64,
	/// Effective plan for all non-skipped items (pending uses full, otherwise chosen).
	pub effective_planned: i64,
	/// Effective plan for checked items. This is not a recorded payment total.
	pub checked_amount: i64,
	/// Effective plan for open items.
	pub open_amount: i64,
	/// Sum of actual recorded linked payment transactions for items in this payday.
	/// None when payday currency is unknown or any linked payment uses a different currency.
	pub actual_paid_total: Option<i64>,
	pub linked_payment_count: usize,
	pub mismatched_payment_count: usize,
	pub done_count: usize,
	pub open_count: usize,
	pub blank_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaydayDetail {
	pub spending_budget_id: Option<i64>,
	pub payday: Payday,
	pub incomes: Vec<PaydayIncome>,
	pub items: Vec<RouteItem>,
	pub summary: PaydaySummary,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
	pub spending_enabled: bool,
	pub currency: String,
	pub mid_month_salary: Option<i64>,
	pub month_end_salary: Option<i64>,
	pub pay_rule: PayRule,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Holiday {
	pub id: i64,
	pub date: String,
	pub name: String,
	pub kind: HolidayKind,
	pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEvent {
	pub id: i64,
	pub created_at: i64,
	pub action: String,
	pub payday_id: Option<i64>,
	pub entity_type: String,
	pub entity_id: Option<i64>,
	pub summary: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePaydayInput {
	pub title: String,
	pub cadence: PaydayCadence,
	pub scheduled_date: String,
	pub pay_date: Option<String>,
	pub expected_amount: Option<String>,
	pub note: Option<String>,
	#[serde(default)]
	pub currency: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmPaydayCurrencyInput {
	pub currency: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddIncomeInput {
	pub amount: String,
	pub source: IncomeSource,
	pub note: Option<String>,
	pub received_at: Option<String>,
	pub gross_amount: Option<String>,
	pub breakdown: Option<Vec<PayslipLine>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateIncomeBreakdownInput {
	pub gross_amount: Option<String>,
	pub breakdown: Option<Vec<PayslipLine>>,
	pub amount: Option<String>,
	pub received_at: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateRouteItemInput {
	pub name: String,
	pub full_amount: Option<String>,
	pub minimum_amount: Option<String>,
	pub destination_id: Option<i64>,
	pub due_date: Option<String>,
	pub icon: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SetDoneInput {
	pub is_done: bool,
	pub expected_revision: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DecideItemInput {
	pub decision: Decision,
	pub custom_amount: Option<String>,
	pub reason: Option<String>,
	pub move_to_next: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReorderItemsInput {
	pub item_ids: Vec<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateTemplateInput {
	pub name: String,
	pub default_amount: Option<String>,
	pub minimum_amount: Option<String>,
	pub due_day: Option<i64>,
	pub fund_from: FundFrom,
	pub destination_id: Option<i64>,
	pub installment_count: Option<i64>,
	pub installments_completed: Option<i64>,
	pub installment_per_payday: Option<bool>,
	pub icon: Option<String>,
	pub balance_snapshot: Option<String>,
	pub balance_updated_at: Option<String>,
	pub apply_to_open: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateDestinationInput {
	pub name: String,
	pub kind: DestinationKind,
	#[serde(default)]
	pub opening_balance: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsInput {
	pub spending_enabled: Option<bool>,
	pub currency: Option<String>,
	pub mid_month_salary: Option<String>,
	pub month_end_salary: Option<String>,
	pub pay_rule: Option<PayRule>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateHolidayInput {
	pub date: String,
	pub name: String,
	pub kind: HolidayKind,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePaydayInput {
	pub expected_amount: Option<String>,
	pub note: Option<String>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
	T: Deserialize<'de>,
	D: serde::Deserializer<'de>,
{
	Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRouteItemInput {
	pub name: Option<String>,
	pub full_amount: Option<String>,
	pub minimum_amount: Option<String>,
	/// Nested option: omit = leave unchanged, `null` = clear, number = set.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<i64>)]
	pub destination_id: Option<Option<i64>>,
	pub due_date: Option<String>,
	pub icon: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTemplateInput {
	pub name: Option<String>,
	pub default_amount: Option<String>,
	pub minimum_amount: Option<String>,
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<i64>)]
	pub due_day: Option<Option<i64>>,
	pub fund_from: Option<FundFrom>,
	/// Nested option: omit = leave unchanged, `null` = clear, number = set.
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<i64>)]
	pub destination_id: Option<Option<i64>>,
	#[serde(default, deserialize_with = "deserialize_double_option")]
	#[schema(value_type = Option<i64>)]
	pub installment_count: Option<Option<i64>>,
	pub installments_completed: Option<i64>,
	pub installment_per_payday: Option<bool>,
	pub icon: Option<String>,
	pub balance_snapshot: Option<String>,
	pub balance_updated_at: Option<String>,
	pub apply_to_open: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDestinationInput {
	pub name: Option<String>,
	pub kind: Option<DestinationKind>,
	#[serde(default)]
	pub opening_balance: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SetPayOverrideInput {
	pub scheduled_date: String,
	pub pay_date: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayDateOverride {
	pub scheduled_date: String,
	pub pay_date: String,
}
